use std::{
    ffi::c_void,
    ptr, slice,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
};

use ironrdp_egfx::decode::{DecodedFrame, DecoderError, DecoderResult, H264Decoder, Yuv420Frame};

use super::nal::{nv12_to_yuv420_frame, parse_h264_to_avcc, planar_to_yuv420_frame, YuvPlane};
use super::{HW_ACCELERATED, HW_SOFTWARE};

const K_CF_NUMBER_SINT32_TYPE: isize = 3;
const K_CV_PIXEL_BUFFER_LOCK_READ_ONLY: u64 = 1;
const K_CV_PIXEL_FORMAT_420_PLANAR_FULL_RANGE: i32 = u32::from_be_bytes(*b"f420") as i32;
const K_CV_PIXEL_FORMAT_420_BIPLANAR_FULL_RANGE: i32 = u32::from_be_bytes(*b"420f") as i32;
const K_VT_INVALID_SESSION_ERR: i32 = -12903;

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

impl CMTime {
    #[cfg(test)]
    const INVALID: Self = Self {
        value: 0,
        timescale: 0,
        flags: 0,
        epoch: 0,
    };
}

type VTDecompressionOutputCallback = extern "C" fn(
    decompression_output_ref_con: *mut c_void,
    source_frame_ref_con: *mut c_void,
    status: i32,
    info_flags: u32,
    image_buffer: *mut c_void,
    presentation_time_stamp: CMTime,
    presentation_duration: CMTime,
);

#[repr(C)]
struct VTDecompressionOutputCallbackRecord {
    decompression_output_callback: Option<VTDecompressionOutputCallback>,
    decompression_output_ref_con: *mut c_void,
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFAllocatorDefault: *const c_void;
    static kCFAllocatorNull: *const c_void;
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;

    fn CFRelease(cf: *const c_void);
    fn CFBooleanGetValue(boolean: *const c_void) -> u8;
    fn CFNumberCreate(
        allocator: *const c_void,
        the_type: isize,
        value_ptr: *const c_void,
    ) -> *const c_void;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
}

#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: *const c_void;

    fn CVPixelBufferLockBaseAddress(pixel_buffer: *mut c_void, lock_flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(pixel_buffer: *mut c_void, unlock_flags: u64) -> i32;
    fn CVPixelBufferGetWidth(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetHeight(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetPlaneCount(pixel_buffer: *mut c_void) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(
        pixel_buffer: *mut c_void,
        plane_index: usize,
    ) -> *const u8;
    fn CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer: *mut c_void, plane_index: usize) -> usize;
}

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMVideoFormatDescriptionCreateFromH264ParameterSets(
        allocator: *const c_void,
        parameter_set_count: usize,
        parameter_set_pointers: *const *const u8,
        parameter_set_sizes: *const usize,
        nal_unit_header_length: i32,
        format_description_out: *mut *const c_void,
    ) -> i32;

    fn CMBlockBufferCreateWithMemoryBlock(
        structure_allocator: *const c_void,
        memory_block: *mut c_void,
        block_length: usize,
        block_allocator: *const c_void,
        custom_block_source: *const c_void,
        offset_to_data: usize,
        data_length: usize,
        flags: u32,
        block_buffer_out: *mut *mut c_void,
    ) -> i32;

    fn CMSampleBufferCreateReady(
        allocator: *const c_void,
        data_buffer: *mut c_void,
        format_description: *const c_void,
        num_samples: isize,
        num_sample_timing_entries: isize,
        sample_timing_array: *const c_void,
        num_sample_size_entries: isize,
        sample_size_array: *const usize,
        sample_buffer_out: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "VideoToolbox", kind = "framework")]
extern "C" {
    static kVTVideoDecoderSpecification_EnableHardwareAcceleratedVideoDecoder: *const c_void;
    static kVTDecompressionPropertyKey_RealTime: *const c_void;
    static kVTDecompressionPropertyKey_UsingHardwareAcceleratedVideoDecoder: *const c_void;

    fn VTDecompressionSessionCreate(
        allocator: *const c_void,
        video_format_description: *const c_void,
        video_decoder_specification: *const c_void,
        destination_image_buffer_attributes: *const c_void,
        output_callback: *const VTDecompressionOutputCallbackRecord,
        decompression_session_out: *mut *mut c_void,
    ) -> i32;

    fn VTDecompressionSessionDecodeFrame(
        session: *mut c_void,
        sample_buffer: *mut c_void,
        decode_flags: u32,
        source_frame_ref_con: *mut c_void,
        info_flags_out: *mut u32,
    ) -> i32;

    fn VTDecompressionSessionInvalidate(session: *mut c_void);
    fn VTSessionSetProperty(
        session: *mut c_void,
        property_key: *const c_void,
        property_value: *const c_void,
    ) -> i32;
    fn VTSessionCopyProperty(
        session: *mut c_void,
        property_key: *const c_void,
        allocator: *const c_void,
        property_value_out: *mut *const c_void,
    ) -> i32;
}

struct CfGuard(*const c_void);

impl Drop for CfGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

struct CallbackOutput {
    result: Option<DecoderResult<Yuv420Frame>>,
}

/// Hardware-accelerated H.264 decoder backed by Apple VideoToolbox.
pub(super) struct VideoToolboxDecoder {
    session: *mut c_void,
    format_desc: *const c_void,
    sps: Vec<u8>,
    pps: Vec<u8>,
    avcc_buf: Vec<u8>,
    hw_accelerated: Arc<AtomicU8>,
}

// All VideoToolbox/CoreMedia handles are owned exclusively by `VideoToolboxDecoder`
// and accessed only under `&mut self`.
unsafe impl Send for VideoToolboxDecoder {}

impl VideoToolboxDecoder {
    pub(super) fn new(hw_accelerated: Arc<AtomicU8>) -> Self {
        Self {
            session: ptr::null_mut(),
            format_desc: ptr::null(),
            sps: Vec::new(),
            pps: Vec::new(),
            avcc_buf: Vec::new(),
            hw_accelerated,
        }
    }

    #[cfg(test)]
    pub(super) fn is_hardware_accelerated(&self) -> Option<bool> {
        match self.hw_accelerated.load(Ordering::Relaxed) {
            HW_ACCELERATED => Some(true),
            HW_SOFTWARE => Some(false),
            _ => None,
        }
    }

    fn release_session(&mut self) {
        if !self.session.is_null() {
            unsafe {
                VTDecompressionSessionInvalidate(self.session);
                CFRelease(self.session.cast());
            }
            self.session = ptr::null_mut();
        }
        if !self.format_desc.is_null() {
            unsafe { CFRelease(self.format_desc) };
            self.format_desc = ptr::null();
        }
    }

    fn create_session_for_format(
        format_desc: *const c_void,
        decoder_spec: *const c_void,
        callback: &VTDecompressionOutputCallbackRecord,
        pixel_format: i32,
    ) -> Result<(*mut c_void, bool), i32> {
        let attrs = create_pixel_format_dict(pixel_format);
        let mut session: *mut c_void = ptr::null_mut();
        let status = unsafe {
            VTDecompressionSessionCreate(
                kCFAllocatorDefault,
                format_desc,
                decoder_spec,
                attrs.0,
                callback,
                &mut session,
            )
        };
        if status != 0 || session.is_null() {
            return Err(status);
        }
        unsafe {
            let _ = VTSessionSetProperty(
                session,
                kVTDecompressionPropertyKey_RealTime,
                kCFBooleanTrue,
            );
        }
        let hw = query_hardware_accelerated(session);
        Ok((session, hw))
    }

    fn ensure_session(&mut self) -> DecoderResult<()> {
        if self.sps.is_empty() || self.pps.is_empty() {
            return Err(DecoderError::msg("H.264 decoder missing SPS/PPS"));
        }
        self.release_session();

        let ptrs = [self.sps.as_ptr(), self.pps.as_ptr()];
        let sizes = [self.sps.len(), self.pps.len()];
        let mut format_desc: *const c_void = ptr::null();
        let status = unsafe {
            CMVideoFormatDescriptionCreateFromH264ParameterSets(
                kCFAllocatorDefault,
                2,
                ptrs.as_ptr(),
                sizes.as_ptr(),
                4,
                &mut format_desc,
            )
        };
        if status != 0 || format_desc.is_null() {
            return Err(DecoderError::msg(format!(
                "CMVideoFormatDescriptionCreateFromH264ParameterSets failed: {status}"
            )));
        }
        self.format_desc = format_desc;

        let decoder_spec = unsafe {
            let keys = [kVTVideoDecoderSpecification_EnableHardwareAcceleratedVideoDecoder];
            let values = [kCFBooleanTrue];
            CfGuard(CFDictionaryCreate(
                kCFAllocatorDefault,
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            ))
        };

        let callback = VTDecompressionOutputCallbackRecord {
            decompression_output_callback: Some(decompression_output_callback),
            decompression_output_ref_con: ptr::null_mut(),
        };

        // Prefer 3-plane full-range YUV 4:2:0 ('f420') when hardware-accelerated;
        // if VideoToolbox only hardware-accelerates NV12 ('420f'), upgrade to it.
        match Self::create_session_for_format(
            self.format_desc,
            decoder_spec.0,
            &callback,
            K_CV_PIXEL_FORMAT_420_PLANAR_FULL_RANGE,
        ) {
            Ok((session, true)) => {
                self.session = session;
                self.hw_accelerated.store(HW_ACCELERATED, Ordering::Relaxed);
                Ok(())
            }
            Ok((sw_session, false)) => {
                if let Ok((nv12_session, nv12_hw)) = Self::create_session_for_format(
                    self.format_desc,
                    decoder_spec.0,
                    &callback,
                    K_CV_PIXEL_FORMAT_420_BIPLANAR_FULL_RANGE,
                ) {
                    if nv12_hw {
                        unsafe {
                            VTDecompressionSessionInvalidate(sw_session);
                            CFRelease(sw_session.cast());
                        }
                        self.session = nv12_session;
                        self.hw_accelerated.store(HW_ACCELERATED, Ordering::Relaxed);
                        return Ok(());
                    }
                    unsafe {
                        VTDecompressionSessionInvalidate(nv12_session);
                        CFRelease(nv12_session.cast());
                    }
                }
                self.session = sw_session;
                self.hw_accelerated.store(HW_SOFTWARE, Ordering::Relaxed);
                Ok(())
            }
            Err(_) => {
                match Self::create_session_for_format(
                    self.format_desc,
                    decoder_spec.0,
                    &callback,
                    K_CV_PIXEL_FORMAT_420_BIPLANAR_FULL_RANGE,
                ) {
                    Ok((session, hw)) => {
                        self.session = session;
                        self.hw_accelerated.store(
                            if hw { HW_ACCELERATED } else { HW_SOFTWARE },
                            Ordering::Relaxed,
                        );
                        Ok(())
                    }
                    Err(last_status) => {
                        self.release_session();
                        Err(DecoderError::msg(format!(
                            "VTDecompressionSessionCreate failed: {last_status}"
                        )))
                    }
                }
            }
        }
    }

    fn decode_avcc_sample(&self, output: &mut CallbackOutput) -> i32 {
        let len = self.avcc_buf.len();
        let mut block_buf: *mut c_void = ptr::null_mut();
        let status = unsafe {
            CMBlockBufferCreateWithMemoryBlock(
                kCFAllocatorDefault,
                self.avcc_buf.as_ptr().cast_mut().cast(),
                len,
                kCFAllocatorNull,
                ptr::null(),
                0,
                len,
                0,
                &mut block_buf,
            )
        };
        if status != 0 || block_buf.is_null() {
            return status;
        }
        let _block_guard = CfGuard(block_buf.cast());

        let mut sample_buf: *mut c_void = ptr::null_mut();
        let sample_size = len;
        let status = unsafe {
            CMSampleBufferCreateReady(
                kCFAllocatorDefault,
                block_buf,
                self.format_desc,
                1,
                0,
                ptr::null(),
                1,
                &sample_size,
                &mut sample_buf,
            )
        };
        if status != 0 || sample_buf.is_null() {
            return status;
        }
        let _sample_guard = CfGuard(sample_buf.cast());

        let mut info_flags = 0u32;
        unsafe {
            VTDecompressionSessionDecodeFrame(
                self.session,
                sample_buf,
                0,
                ptr::from_mut(output).cast(),
                &mut info_flags,
            )
        }
    }
}

impl Drop for VideoToolboxDecoder {
    fn drop(&mut self) {
        self.release_session();
    }
}

impl H264Decoder for VideoToolboxDecoder {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        self.decode_yuv420(data).map(|frame| frame.to_rgba())
    }

    fn decode_yuv420(&mut self, data: &[u8]) -> DecoderResult<Yuv420Frame> {
        let parsed = parse_h264_to_avcc(data, &mut self.avcc_buf);
        let mut params_changed = false;
        if let Some(sps) = parsed.sps {
            if self.sps != sps {
                self.sps = sps;
                params_changed = true;
            }
        }
        if let Some(pps) = parsed.pps {
            if self.pps != pps {
                self.pps = pps;
                params_changed = true;
            }
        }

        if (params_changed || self.session.is_null())
            && !self.sps.is_empty()
            && !self.pps.is_empty()
        {
            self.ensure_session()?;
        }

        if !parsed.has_vcl || self.avcc_buf.is_empty() {
            return Err(DecoderError::msg(
                "H.264 access unit contained no video slice",
            ));
        }

        if self.session.is_null() {
            return Err(DecoderError::msg("H.264 decoder awaiting SPS/PPS"));
        }

        let mut output = CallbackOutput { result: None };
        let mut status = self.decode_avcc_sample(&mut output);
        if status == K_VT_INVALID_SESSION_ERR {
            self.ensure_session()?;
            output.result = None;
            status = self.decode_avcc_sample(&mut output);
        }
        if status != 0 {
            return Err(DecoderError::msg(format!(
                "VTDecompressionSessionDecodeFrame failed: {status}"
            )));
        }

        output
            .result
            .unwrap_or_else(|| Err(DecoderError::msg("VideoToolbox returned no decoded frame")))
    }

    fn supports_yuv420(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.release_session();
        self.sps.clear();
        self.pps.clear();
        self.avcc_buf.clear();
    }
}

fn query_hardware_accelerated(session: *mut c_void) -> bool {
    let mut value: *const c_void = ptr::null();
    let status = unsafe {
        VTSessionCopyProperty(
            session,
            kVTDecompressionPropertyKey_UsingHardwareAcceleratedVideoDecoder,
            kCFAllocatorDefault,
            &mut value,
        )
    };
    if status != 0 || value.is_null() {
        return false;
    }
    let _guard = CfGuard(value);
    unsafe { CFBooleanGetValue(value) != 0 }
}

fn create_pixel_format_dict(pixel_format: i32) -> CfGuard {
    unsafe {
        let format_num = CfGuard(CFNumberCreate(
            kCFAllocatorDefault,
            K_CF_NUMBER_SINT32_TYPE,
            (&raw const pixel_format).cast(),
        ));
        let keys = [kCVPixelBufferPixelFormatTypeKey];
        let values = [format_num.0];
        CfGuard(CFDictionaryCreate(
            kCFAllocatorDefault,
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        ))
    }
}

extern "C" fn decompression_output_callback(
    _decompression_output_ref_con: *mut c_void,
    source_frame_ref_con: *mut c_void,
    status: i32,
    _info_flags: u32,
    image_buffer: *mut c_void,
    _presentation_time_stamp: CMTime,
    _presentation_duration: CMTime,
) {
    if source_frame_ref_con.is_null() {
        return;
    }
    let output = unsafe { &mut *source_frame_ref_con.cast::<CallbackOutput>() };
    if status != 0 || image_buffer.is_null() {
        output.result = Some(Err(DecoderError::msg(format!(
            "VideoToolbox callback error status={status}"
        ))));
        return;
    }

    let lock_status =
        unsafe { CVPixelBufferLockBaseAddress(image_buffer, K_CV_PIXEL_BUFFER_LOCK_READ_ONLY) };
    if lock_status != 0 {
        output.result = Some(Err(DecoderError::msg(format!(
            "CVPixelBufferLockBaseAddress failed: {lock_status}"
        ))));
        return;
    }

    let result = extract_pixel_buffer(image_buffer);
    unsafe { CVPixelBufferUnlockBaseAddress(image_buffer, K_CV_PIXEL_BUFFER_LOCK_READ_ONLY) };
    output.result = Some(result);
}

fn extract_pixel_buffer(image_buffer: *mut c_void) -> DecoderResult<Yuv420Frame> {
    let width = unsafe { CVPixelBufferGetWidth(image_buffer) };
    let height = unsafe { CVPixelBufferGetHeight(image_buffer) };
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(DecoderError::msg(
            "decoded VideoToolbox frame exceeds u16 bounds",
        ));
    };
    let planes = unsafe { CVPixelBufferGetPlaneCount(image_buffer) };
    if planes >= 3 {
        let (y_ptr, y_stride) = plane_slice_parts(image_buffer, 0)?;
        let (u_ptr, u_stride) = plane_slice_parts(image_buffer, 1)?;
        let (v_ptr, v_stride) = plane_slice_parts(image_buffer, 2)?;
        let y_slice = unsafe { slice::from_raw_parts(y_ptr, y_stride * height) };
        let chroma_h = height.div_ceil(2);
        let u_slice = unsafe { slice::from_raw_parts(u_ptr, u_stride * chroma_h) };
        let v_slice = unsafe { slice::from_raw_parts(v_ptr, v_stride * chroma_h) };
        planar_to_yuv420_frame(
            w,
            h,
            YuvPlane {
                data: y_slice,
                stride: y_stride,
            },
            YuvPlane {
                data: u_slice,
                stride: u_stride,
            },
            YuvPlane {
                data: v_slice,
                stride: v_stride,
            },
        )
    } else if planes == 2 {
        let (y_ptr, y_stride) = plane_slice_parts(image_buffer, 0)?;
        let (uv_ptr, uv_stride) = plane_slice_parts(image_buffer, 1)?;
        let y_slice = unsafe { slice::from_raw_parts(y_ptr, y_stride * height) };
        let chroma_h = height.div_ceil(2);
        let uv_slice = unsafe { slice::from_raw_parts(uv_ptr, uv_stride * chroma_h) };
        nv12_to_yuv420_frame(w, h, y_slice, y_stride, uv_slice, uv_stride)
    } else {
        Err(DecoderError::msg(format!(
            "unexpected VideoToolbox pixel buffer plane count: {planes}"
        )))
    }
}

fn plane_slice_parts(image_buffer: *mut c_void, index: usize) -> DecoderResult<(*const u8, usize)> {
    let ptr = unsafe { CVPixelBufferGetBaseAddressOfPlane(image_buffer, index) };
    let stride = unsafe { CVPixelBufferGetBytesPerRowOfPlane(image_buffer, index) };
    if ptr.is_null() || stride == 0 {
        return Err(DecoderError::msg(format!(
            "VideoToolbox plane {index} pointer is unavailable"
        )));
    }
    Ok((ptr, stride))
}

#[cfg(test)]
mod tests {
    use super::*;

    const K_CM_VIDEO_CODEC_TYPE_H264: u32 = u32::from_be_bytes(*b"avc1");

    extern "C" {
        fn CVPixelBufferCreate(
            allocator: *const c_void,
            width: usize,
            height: usize,
            pixel_format_type: i32,
            pixel_buffer_attributes: *const c_void,
            pixel_buffer_out: *mut *mut c_void,
        ) -> i32;
        fn CVPixelBufferGetBaseAddress(pixel_buffer: *mut c_void) -> *mut u8;
        fn CVPixelBufferGetBytesPerRow(pixel_buffer: *mut c_void) -> usize;

        fn VTCompressionSessionCreate(
            allocator: *const c_void,
            width: i32,
            height: i32,
            codec_type: u32,
            encoder_specification: *const c_void,
            source_image_buffer_attributes: *const c_void,
            compressed_data_allocator: *const c_void,
            output_callback: extern "C" fn(
                *mut c_void,
                *mut c_void,
                i32,
                u32,
                *mut c_void,
            ),
            output_callback_ref_con: *mut c_void,
            compression_session_out: *mut *mut c_void,
        ) -> i32;
        fn VTCompressionSessionEncodeFrame(
            session: *mut c_void,
            image_buffer: *mut c_void,
            presentation_time_stamp: CMTime,
            duration: CMTime,
            frame_properties: *const c_void,
            source_frame_ref_con: *mut c_void,
            info_flags_out: *mut u32,
        ) -> i32;
        fn VTCompressionSessionCompleteFrames(
            session: *mut c_void,
            complete_until_pts: CMTime,
        ) -> i32;
        fn VTCompressionSessionInvalidate(session: *mut c_void);

        fn CMSampleBufferGetFormatDescription(sample_buffer: *mut c_void) -> *const c_void;
        fn CMSampleBufferGetDataBuffer(sample_buffer: *mut c_void) -> *mut c_void;
        fn CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
            video_desc: *const c_void,
            parameter_set_index: usize,
            parameter_set_pointer_out: *mut *const u8,
            parameter_set_size_out: *mut usize,
            parameter_set_count_out: *mut usize,
            nal_unit_header_length_out: *mut i32,
        ) -> i32;
        fn CMBlockBufferGetDataPointer(
            the_buffer: *mut c_void,
            offset: usize,
            length_at_offset_out: *mut usize,
            total_length_out: *mut usize,
            data_pointer_out: *mut *const u8,
        ) -> i32;
    }

    extern "C" fn capture_encoded_annex_b(
        ref_con: *mut c_void,
        _source_ref_con: *mut c_void,
        status: i32,
        _info_flags: u32,
        sample_buffer: *mut c_void,
    ) {
        if status != 0 || sample_buffer.is_null() || ref_con.is_null() {
            return;
        }
        let out = unsafe { &mut *ref_con.cast::<Vec<u8>>() };
        unsafe {
            let desc = CMSampleBufferGetFormatDescription(sample_buffer);
            if !desc.is_null() {
                let mut count = 0usize;
                let mut nal_len = 0i32;
                let mut ptr = ptr::null();
                let mut size = 0usize;
                if CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                    desc,
                    0,
                    &mut ptr,
                    &mut size,
                    &mut count,
                    &mut nal_len,
                ) == 0
                {
                    for idx in 0..count {
                        if CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                            desc,
                            idx,
                            &mut ptr,
                            &mut size,
                            ptr::null_mut(),
                            ptr::null_mut(),
                        ) == 0
                            && !ptr.is_null()
                        {
                            out.extend_from_slice(&[0, 0, 0, 1]);
                            out.extend_from_slice(slice::from_raw_parts(ptr, size));
                        }
                    }
                }
            }
            let block = CMSampleBufferGetDataBuffer(sample_buffer);
            if !block.is_null() {
                let mut total = 0usize;
                let mut data_ptr = ptr::null();
                if CMBlockBufferGetDataPointer(block, 0, ptr::null_mut(), &mut total, &mut data_ptr)
                    == 0
                    && !data_ptr.is_null()
                {
                    let bytes = slice::from_raw_parts(data_ptr, total);
                    let mut off = 0usize;
                    while off + 4 <= bytes.len() {
                        let len = u32::from_be_bytes([
                            bytes[off],
                            bytes[off + 1],
                            bytes[off + 2],
                            bytes[off + 3],
                        ]) as usize;
                        off += 4;
                        if off + len <= bytes.len() {
                            out.extend_from_slice(&[0, 0, 0, 1]);
                            out.extend_from_slice(&bytes[off..off + len]);
                            off += len;
                        } else {
                            break;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn videotoolbox_decodes_real_h264_annex_b_frame_into_yuv420() {
        const W: usize = 64;
        const H: usize = 64;
        const K_CV_PIXEL_FORMAT_BGRA: i32 = u32::from_be_bytes(*b"BGRA") as i32;

        let mut annex_b = Vec::new();
        let mut comp_session: *mut c_void = ptr::null_mut();
        let create_status = unsafe {
            VTCompressionSessionCreate(
                kCFAllocatorDefault,
                W as i32,
                H as i32,
                K_CM_VIDEO_CODEC_TYPE_H264,
                ptr::null(),
                ptr::null(),
                kCFAllocatorDefault,
                capture_encoded_annex_b,
                ptr::from_mut(&mut annex_b).cast(),
                &mut comp_session,
            )
        };
        assert_eq!(create_status, 0);

        let mut src_buf: *mut c_void = ptr::null_mut();
        let pb_status = unsafe {
            CVPixelBufferCreate(
                kCFAllocatorDefault,
                W,
                H,
                K_CV_PIXEL_FORMAT_BGRA,
                ptr::null(),
                &mut src_buf,
            )
        };
        assert_eq!(pb_status, 0);
        let _src_guard = CfGuard(src_buf.cast());

        unsafe {
            assert_eq!(CVPixelBufferLockBaseAddress(src_buf, 0), 0);
            let base = CVPixelBufferGetBaseAddress(src_buf);
            let stride = CVPixelBufferGetBytesPerRow(src_buf);
            for row in 0..H {
                let line = slice::from_raw_parts_mut(base.add(row * stride), W * 4);
                for px in line.chunks_exact_mut(4) {
                    px.copy_from_slice(&[32, 200, 100, 255]);
                }
            }
            assert_eq!(CVPixelBufferUnlockBaseAddress(src_buf, 0), 0);

            let pts = CMTime {
                value: 0,
                timescale: 30,
                flags: 1,
                epoch: 0,
            };
            assert_eq!(
                VTCompressionSessionEncodeFrame(
                    comp_session,
                    src_buf,
                    pts,
                    CMTime::INVALID,
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                ),
                0
            );
            assert_eq!(
                VTCompressionSessionCompleteFrames(comp_session, CMTime::INVALID),
                0
            );
            VTCompressionSessionInvalidate(comp_session);
            CFRelease(comp_session.cast());
        }

        assert!(!annex_b.is_empty());
        let hw_flag = Arc::new(AtomicU8::new(super::super::HW_UNKNOWN));
        let mut decoder = VideoToolboxDecoder::new(hw_flag);
        assert!(decoder.supports_yuv420());
        let frame = decoder.decode_yuv420(&annex_b).unwrap();
        let hw = decoder.is_hardware_accelerated();
        eprintln!("VideoToolbox hardware accelerated: {hw:?}");
        assert!(hw.is_some());
        assert_eq!((frame.width(), frame.height()), (64, 64));
        let y_row = frame.luma_row(32).unwrap();
        assert_eq!(y_row.len(), 64);
        assert!(y_row[32] > 100 && y_row[32] < 220);

        let rgba = decoder.decode(&annex_b).unwrap();
        assert_eq!((rgba.width(), rgba.height()), (64, 64));
        assert_eq!(rgba.data().len(), 64 * 64 * 4);

        decoder.reset();
    }
}
