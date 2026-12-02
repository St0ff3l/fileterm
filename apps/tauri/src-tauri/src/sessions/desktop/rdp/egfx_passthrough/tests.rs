use super::*;
use ironrdp_core::encode_vec;
use ironrdp_egfx::pdu::{
    CapabilitiesAdvertisePdu, CapabilitiesConfirmPdu, Color, CreateSurfacePdu, EndFramePdu,
    MapSurfaceToOutputPdu, PixelFormat, QuantQuality, ResetGraphicsPdu, SolidFillPdu,
    StartFramePdu, WireToSurface1Pdu,
};
use ironrdp_graphics::zgfx;
use ironrdp_pdu::geometry::ExclusiveRectangle;
use std::sync::Mutex;

use crate::sessions::desktop::gpu_queue::{GpuQueue, GPU_PACKET_FLAG};

#[test]
fn advertises_avc_thin_client_caps_and_forwards_avc420_to_gpu_queue() {
    let queue = Arc::new(Mutex::new(GpuQueue::default()));
    let notify = Arc::new(Notify::new());
    let seen = Arc::new(AtomicU16::new(0));
    let mut client = EgfxPassthroughClient::new(queue.clone(), notify, seen.clone());

    let start = client.start(1).unwrap();
    assert_eq!(start.len(), 1);
    let advertised = ironrdp_core::decode::<GfxPdu>(&encode_vec(start[0].as_ref()).unwrap()).unwrap();
    let GfxPdu::CapabilitiesAdvertise(adv) = advertised else {
        panic!("expected CapabilitiesAdvertise");
    };
    assert!(matches!(
        adv.0.first().and_then(|c| c.parsed().ok().flatten()),
        Some(CapabilitySet::V10_7 { flags }) if flags.contains(CapabilitiesV107Flags::AVC_THIN_CLIENT)
    ));

    let confirm_raw = CapabilitiesAdvertisePdu::from_typed(&[CapabilitySet::V10_7 {
        flags: CapabilitiesV107Flags::AVC_THIN_CLIENT,
    }])
    .0
    .into_iter()
    .next()
    .unwrap();
    let pdus = vec![
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu(confirm_raw)),
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 1280,
            height: 720,
            monitors: Vec::new(),
        }),
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 1,
            width: 1280,
            height: 720,
            pixel_format: PixelFormat::XRgb,
        }),
        GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
            surface_id: 1,
            output_origin_x: 0,
            output_origin_y: 0,
        }),
        GfxPdu::StartFrame(StartFramePdu {
            timestamp: ironrdp_egfx::pdu::Timestamp {
                milliseconds: 1,
                seconds: 0,
                minutes: 0,
                hours: 0,
            },
            frame_id: 7,
        }),
        GfxPdu::SolidFill(SolidFillPdu {
            surface_id: 1,
            fill_pixel: Color {
                b: 10,
                g: 20,
                r: 30,
                xa: 255,
            },
            rectangles: vec![ExclusiveRectangle {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 720,
            }],
        }),
        GfxPdu::WireToSurface1(WireToSurface1Pdu {
            surface_id: 1,
            codec_id: Codec1Type::Avc420,
            pixel_format: PixelFormat::XRgb,
            destination_rectangle: ExclusiveRectangle {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 720,
            },
            bitmap_data: encode_vec(&Avc420BitmapStream {
                rectangles: vec![ExclusiveRectangle {
                    left: 0,
                    top: 0,
                    right: 640,
                    bottom: 360,
                }],
                quant_qual_vals: vec![QuantQuality {
                    quantization_parameter: 22,
                    progressive: false,
                    quality: 100,
                }],
                data: &[0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1e, 0, 0, 0, 1, 0x65, 0x88],
            })
            .unwrap(),
        }),
        GfxPdu::EndFrame(EndFramePdu { frame_id: 7 }),
    ];

    let mut uncompressed = Vec::new();
    for pdu in &pdus {
        uncompressed.extend(encode_vec(pdu).unwrap());
    }
    let mut compressor = zgfx::Compressor::new();
    let compressed = compressor.compress(&uncompressed).unwrap();
    let wrapped = zgfx::wrap_compressed(&compressed);

    let acks = client.process(1, &wrapped).unwrap();
    assert_eq!(acks.len(), 1);
    assert!(client.is_active());
    assert!(client.take_frame_committed());
    assert_eq!(client.take_output_reset(), Some((1280, 720)));
    assert_ne!(seen.load(Ordering::Relaxed) & codec_bit(CODEC_AVC420), 0);

    let packet = lock_gpu_queue(&queue).take_packet(9);
    assert!(!packet.is_empty());
    let flags_and_count = u32::from_le_bytes(packet[8..12].try_into().unwrap());
    assert_ne!(flags_and_count & GPU_PACKET_FLAG, 0);
    assert_eq!(flags_and_count & !GPU_PACKET_FLAG, 6);
}

#[test]
fn suspends_acks_on_fast_path_and_resumes_on_backpressure() {
    let queue = Arc::new(Mutex::new(GpuQueue::default()));
    let notify = Arc::new(Notify::new());
    let seen = Arc::new(AtomicU16::new(0));
    let mut client = EgfxPassthroughClient::new(queue.clone(), notify, seen);

    let confirm_raw = CapabilitiesAdvertisePdu::from_typed(&[CapabilitySet::V10_7 {
        flags: CapabilitiesV107Flags::AVC_THIN_CLIENT,
    }])
    .0
    .into_iter()
    .next()
    .unwrap();

    let wrap_pdus = |pdus: &[GfxPdu]| {
        let mut raw = Vec::new();
        for pdu in pdus {
            raw.extend(encode_vec(pdu).unwrap());
        }
        zgfx::wrap_uncompressed(&raw)
    };

    let init = wrap_pdus(&[
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu(confirm_raw)),
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 1280,
            height: 720,
            monitors: Vec::new(),
        }),
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 1,
            width: 1280,
            height: 720,
            pixel_format: PixelFormat::XRgb,
        }),
        GfxPdu::EndFrame(EndFramePdu { frame_id: 1 }),
    ]);
    let acks = client.process(1, &init).unwrap();
    assert_eq!(acks.len(), 1);
    let GfxPdu::FrameAcknowledge(ack1) =
        ironrdp_core::decode::<GfxPdu>(&encode_vec(acks[0].as_ref()).unwrap()).unwrap()
    else {
        panic!("expected FrameAcknowledge");
    };
    assert_eq!(ack1.queue_depth, QueueDepth::Suspend);
    assert!(!client.take_must_send_ack());

    let frame_only = |id| wrap_pdus(&[GfxPdu::EndFrame(EndFramePdu { frame_id: id })]);
    assert!(client.process(1, &frame_only(2)).unwrap().is_empty());

    for id in 3..=crate::sessions::desktop::gpu_queue::MAX_IN_FLIGHT_GPU_FRAMES as u32 {
        let acks = client.process(1, &frame_only(id)).unwrap();
        if id < crate::sessions::desktop::gpu_queue::MAX_IN_FLIGHT_GPU_FRAMES as u32 {
            assert!(acks.is_empty());
        } else {
            assert_eq!(acks.len(), 1);
            let GfxPdu::FrameAcknowledge(ack_resume) =
                ironrdp_core::decode::<GfxPdu>(&encode_vec(acks[0].as_ref()).unwrap()).unwrap()
            else {
                panic!("expected resume FrameAcknowledge");
            };
            assert!(matches!(ack_resume.queue_depth, QueueDepth::AvailableBytes(_)));
            assert!(client.take_must_send_ack());
        }
    }

    let _ = lock_gpu_queue(&queue).take_packet(1);
    let acks = client.process(1, &frame_only(99)).unwrap();
    assert_eq!(acks.len(), 1);
    let GfxPdu::FrameAcknowledge(ack_resuspend) =
        ironrdp_core::decode::<GfxPdu>(&encode_vec(acks[0].as_ref()).unwrap()).unwrap()
    else {
        panic!("expected re-suspend FrameAcknowledge");
    };
    assert_eq!(ack_resuspend.queue_depth, QueueDepth::Suspend);
}
