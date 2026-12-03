use ironrdp_egfx::decode::{DecoderError, DecoderResult, Yuv420Frame};

/// Metadata and extracted parameter sets from a single H.264 access unit.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ParsedAccessUnit {
    pub sps: Option<Vec<u8>>,
    pub pps: Option<Vec<u8>>,
    pub has_vcl: bool,
}

/// Converts an Annex B or AVCC H.264 access unit into 4-byte BE length-prefixed AVCC
/// NAL units (excluding parameter sets and AUDs, which are returned out-of-band).
pub(super) fn parse_h264_to_avcc(data: &[u8], avcc_out: &mut Vec<u8>) -> ParsedAccessUnit {
    avcc_out.clear();
    let mut parsed = ParsedAccessUnit::default();

    if looks_like_annex_b(data) {
        let mut current = next_start_code(data, 0);
        while let Some((start_len, nal_start)) = current {
            let body_start = nal_start + start_len;
            let next = next_start_code(data, body_start);
            let body_end = next.map(|(_, pos)| pos).unwrap_or(data.len());
            record_nal(&data[body_start..body_end], &mut parsed, avcc_out);
            current = next;
        }
        return parsed;
    }

    // Fallback: parse length-prefixed AVCC (4-byte big-endian length).
    let mut offset = 0usize;
    while offset + 4 <= data.len() {
        let len = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;
        if len == 0 || offset.checked_add(len).is_none_or(|end| end > data.len()) {
            avcc_out.clear();
            return ParsedAccessUnit::default();
        }
        record_nal(&data[offset..offset + len], &mut parsed, avcc_out);
        offset += len;
    }
    parsed
}

fn looks_like_annex_b(data: &[u8]) -> bool {
    data.starts_with(&[0, 0, 1])
        || data.starts_with(&[0, 0, 0, 1])
        || next_start_code(data, 0).is_some() && !is_valid_avcc_stream(data)
}

fn is_valid_avcc_stream(data: &[u8]) -> bool {
    if data.len() < 5 {
        return false;
    }
    let mut offset = 0usize;
    while offset + 4 <= data.len() {
        let len = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        offset += 4;
        if len == 0 || offset.checked_add(len).is_none_or(|end| end > data.len()) {
            return false;
        }
        offset += len;
    }
    offset == data.len()
}

fn next_start_code(data: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut i = from;
    while i + 2 < data.len() {
        if data[i + 2] > 1 {
            i += 3;
            continue;
        }
        if data[i] == 0 && data[i + 1] == 0 {
            if data[i + 2] == 1 {
                return Some((3, i));
            }
            if i + 3 < data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                return Some((4, i));
            }
        }
        i += 1;
    }
    None
}

fn record_nal(nal: &[u8], parsed: &mut ParsedAccessUnit, avcc_out: &mut Vec<u8>) {
    let Some(&header) = nal.first() else {
        return;
    };
    let nal_type = header & 0x1F;
    match nal_type {
        7 => parsed.sps = Some(nal.to_vec()),
        8 => parsed.pps = Some(nal.to_vec()),
        9 => {}
        _ => {
            let Ok(len) = u32::try_from(nal.len()) else {
                return;
            };
            if (1..=5).contains(&nal_type) {
                parsed.has_vcl = true;
            }
            avcc_out.extend_from_slice(&len.to_be_bytes());
            avcc_out.extend_from_slice(nal);
        }
    }
}

/// A 2D YUV plane slice paired with its row stride in bytes.
pub(super) struct YuvPlane<'a> {
    pub data: &'a [u8],
    pub stride: usize,
}

/// Copies a 3-plane YUV 4:2:0 buffer, passing equal chroma strides directly to avoid per-row loops.
pub(super) fn planar_to_yuv420_frame(
    width: u16,
    height: u16,
    y_plane: YuvPlane<'_>,
    u_plane: YuvPlane<'_>,
    v_plane: YuvPlane<'_>,
) -> DecoderResult<Yuv420Frame> {
    let w = usize::from(width);
    let h = usize::from(height);
    let chroma_w = usize::from(width.div_ceil(2));
    let chroma_h = usize::from(height.div_ceil(2));

    if h > 0
        && chroma_h > 0
        && u_plane.stride == v_plane.stride
        && y_plane.stride >= w
        && u_plane.stride >= chroma_w
        && y_plane.data.len() >= y_plane.stride * h
        && u_plane.data.len() >= u_plane.stride * chroma_h
        && v_plane.data.len() >= v_plane.stride * chroma_h
    {
        return Yuv420Frame::new(
            width,
            height,
            y_plane.data[..y_plane.stride * h].to_vec(),
            y_plane.stride,
            u_plane.data[..u_plane.stride * chroma_h].to_vec(),
            v_plane.data[..v_plane.stride * chroma_h].to_vec(),
            u_plane.stride,
        );
    }

    let y = copy_plane(y_plane.data, y_plane.stride, w, h, "Y")?;
    let u = copy_plane(u_plane.data, u_plane.stride, chroma_w, chroma_h, "U")?;
    let v = copy_plane(v_plane.data, v_plane.stride, chroma_w, chroma_h, "V")?;

    Yuv420Frame::new(width, height, y, w, u, v, chroma_w)
}

/// Deinterleaves an NV12 pixel buffer (Y + interleaved UV) into a planar `Yuv420Frame`.
pub(super) fn nv12_to_yuv420_frame(
    width: u16,
    height: u16,
    y_plane: &[u8],
    y_stride: usize,
    uv_plane: &[u8],
    uv_stride: usize,
) -> DecoderResult<Yuv420Frame> {
    let w = usize::from(width);
    let h = usize::from(height);
    let chroma_w = usize::from(width.div_ceil(2));
    let chroma_h = usize::from(height.div_ceil(2));

    let y = copy_plane(y_plane, y_stride, w, h, "Y")?;
    let uv_row_bytes = chroma_w * 2;
    if uv_stride < uv_row_bytes
        || (chroma_h > 0 && uv_plane.len() < (chroma_h - 1) * uv_stride + uv_row_bytes)
    {
        return Err(DecoderError::msg("NV12 chroma plane shorter than expected"));
    }

    let mut u = vec![0u8; chroma_w * chroma_h];
    let mut v = vec![0u8; chroma_w * chroma_h];
    for row in 0..chroma_h {
        let start = row * uv_stride;
        let dst_start = row * chroma_w;
        let u_row = &mut u[dst_start..dst_start + chroma_w];
        let v_row = &mut v[dst_start..dst_start + chroma_w];
        for (col, pair) in uv_plane[start..start + uv_row_bytes]
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
        {
            u_row[col] = pair[0];
            v_row[col] = pair[1];
        }
    }

    Yuv420Frame::new(width, height, y, w, u, v, chroma_w)
}

fn copy_plane(
    src: &[u8],
    stride: usize,
    width: usize,
    height: usize,
    name: &str,
) -> DecoderResult<Vec<u8>> {
    if stride < width || (height > 0 && src.len() < (height - 1) * stride + width) {
        return Err(DecoderError::msg(format!(
            "YUV {name} plane shorter than expected"
        )));
    }
    if height == 0 || width == 0 {
        return Ok(Vec::new());
    }
    if stride == width {
        return Ok(src[..width * height].to_vec());
    }
    let mut dst = Vec::with_capacity(width * height);
    for row in 0..height {
        let start = row * stride;
        dst.extend_from_slice(&src[start..start + width]);
    }
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_annex_b_three_and_four_byte_start_codes_and_extracts_sps_pps() {
        let mut annex_b = Vec::new();
        annex_b.extend_from_slice(&[0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1e]); // SPS
        annex_b.extend_from_slice(&[0, 0, 1, 0x68, 0xce, 0x3c, 0x80]); // PPS
        annex_b.extend_from_slice(&[0, 0, 0, 1, 0x09, 0x10]); // AUD (ignored)
        annex_b.extend_from_slice(&[0, 0, 1, 0x65, 0x88, 0x84, 0x21]); // IDR slice

        let mut avcc = Vec::new();
        let parsed = parse_h264_to_avcc(&annex_b, &mut avcc);
        assert_eq!(
            parsed.sps.as_deref(),
            Some([0x67, 0x42, 0x00, 0x1e].as_slice())
        );
        assert_eq!(
            parsed.pps.as_deref(),
            Some([0x68, 0xce, 0x3c, 0x80].as_slice())
        );
        assert!(parsed.has_vcl);
        assert_eq!(avcc, vec![0, 0, 0, 4, 0x65, 0x88, 0x84, 0x21]);
    }

    #[test]
    fn parses_avcc_multi_slice_input_and_preserves_vcl_nals() {
        let avcc_in = vec![
            0, 0, 0, 3, 0x67, 0x4d, 0x40, // SPS
            0, 0, 0, 2, 0x68, 0xee, // PPS
            0, 0, 0, 2, 0x41, 0x9a, // slice 1
            0, 0, 0, 2, 0x41, 0x9b, // slice 2
        ];
        let mut avcc_out = Vec::new();
        let parsed = parse_h264_to_avcc(&avcc_in, &mut avcc_out);
        assert_eq!(parsed.sps.as_deref(), Some([0x67, 0x4d, 0x40].as_slice()));
        assert_eq!(parsed.pps.as_deref(), Some([0x68, 0xee].as_slice()));
        assert!(parsed.has_vcl);
        assert_eq!(
            avcc_out,
            vec![0, 0, 0, 2, 0x41, 0x9a, 0, 0, 0, 2, 0x41, 0x9b]
        );
    }

    #[test]
    fn converts_strided_nv12_and_planar_buffers_to_yuv420_frame() {
        let y_padded = vec![
            10, 20, 30, 40, 255, 255, // row 0 (stride 6)
            50, 60, 70, 80, 255, 255, // row 1
        ];
        let uv_padded = vec![100, 200, 110, 210, 99, 99]; // 1 chroma row, stride 6
        let nv12 = nv12_to_yuv420_frame(4, 2, &y_padded, 6, &uv_padded, 6).unwrap();
        assert_eq!(nv12.luma_row(0), Some([10, 20, 30, 40].as_slice()));
        assert_eq!(nv12.luma_row(1), Some([50, 60, 70, 80].as_slice()));
        assert_eq!(nv12.u_row(0), Some([100, 110].as_slice()));
        assert_eq!(nv12.v_row(0), Some([200, 210].as_slice()));

        let u_padded = vec![100, 110, 99];
        let v_padded = vec![200, 210, 99];
        let planar = planar_to_yuv420_frame(
            4,
            2,
            YuvPlane {
                data: &y_padded,
                stride: 6,
            },
            YuvPlane {
                data: &u_padded,
                stride: 3,
            },
            YuvPlane {
                data: &v_padded,
                stride: 3,
            },
        )
        .unwrap();
        assert_eq!(planar.luma_row(1), Some([50, 60, 70, 80].as_slice()));
        assert_eq!(planar.u_row(0), Some([100, 110].as_slice()));
        assert_eq!(planar.v_row(0), Some([200, 210].as_slice()));
    }
}
