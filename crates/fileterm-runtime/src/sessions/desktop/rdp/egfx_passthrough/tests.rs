use super::*;
use ironrdp_core::encode_vec;
use ironrdp_egfx::pdu::{
    Avc444BitmapStream, CapabilitiesAdvertisePdu, CapabilitiesConfirmPdu, Color, CreateSurfacePdu,
    Encoding as Avc444Encoding, EndFramePdu, MapSurfaceToOutputPdu, PixelFormat, QuantQuality,
    ResetGraphicsPdu, SolidFillPdu, StartFramePdu, WireToSurface1Pdu,
};
use ironrdp_graphics::zgfx;
use ironrdp_pdu::geometry::ExclusiveRectangle;
use std::sync::Mutex;

use super::super::egfx_wire::{AVC_MODE_444_V2_AUX, AVC_MODE_444_V2_MAIN, OP_AVC420_FRAME};
use crate::sessions::desktop::gpu_queue::{GpuQueue, GPU_PACKET_FLAG};

#[test]
fn advertises_full_desktop_caps_and_forwards_avc420_to_gpu_queue() {
    let queue = Arc::new(Mutex::new(GpuQueue::default()));
    let notify = Arc::new(Notify::new());
    let seen = Arc::new(AtomicU16::new(0));
    let mut client = EgfxPassthroughClient::new(queue.clone(), notify, seen.clone(), false);

    let start = client.start(1).unwrap();
    assert_eq!(start.len(), 1);
    let advertised =
        ironrdp_core::decode::<GfxPdu>(&encode_vec(start[0].as_ref()).unwrap()).unwrap();
    let GfxPdu::CapabilitiesAdvertise(adv) = advertised else {
        panic!("expected CapabilitiesAdvertise");
    };
    assert!(matches!(
        adv.0.first().and_then(|c| c.parsed().ok().flatten()),
        Some(CapabilitySet::V10_7 { flags }) if !flags.contains(CapabilitiesV107Flags::AVC_THIN_CLIENT)
    ));

    let confirm_raw = CapabilitiesAdvertisePdu::from_typed(&[CapabilitySet::V10_7 {
        flags: CapabilitiesV107Flags::empty(),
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
fn emits_per_frame_acks_with_queue_bytes_and_tracks_backpressure() {
    let queue = Arc::new(Mutex::new(GpuQueue::default()));
    let notify = Arc::new(Notify::new());
    let seen = Arc::new(AtomicU16::new(0));
    let mut client = EgfxPassthroughClient::new(queue.clone(), notify, seen, false);

    let confirm_raw = CapabilitiesAdvertisePdu::from_typed(&[CapabilitySet::V10_7 {
        flags: CapabilitiesV107Flags::empty(),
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
    assert!(matches!(ack1.queue_depth, QueueDepth::Unavailable));

    let frame_only = |id| wrap_pdus(&[GfxPdu::EndFrame(EndFramePdu { frame_id: id })]);
    for id in 2..=crate::sessions::desktop::gpu_queue::MAX_IN_FLIGHT_GPU_FRAMES as u32 {
        let acks = client.process(1, &frame_only(id)).unwrap();
        assert_eq!(acks.len(), 1);
        let GfxPdu::FrameAcknowledge(ack) =
            ironrdp_core::decode::<GfxPdu>(&encode_vec(acks[0].as_ref()).unwrap()).unwrap()
        else {
            panic!("expected FrameAcknowledge");
        };
        assert_eq!(ack.frame_id, id);
        assert!(matches!(ack.queue_depth, QueueDepth::Unavailable));
    }
    assert!(client.take_stats().backpressure >= 1);

    let _ = lock_gpu_queue(&queue).take_packet(1);
    let _ = client.process(1, &frame_only(98)).unwrap();
    let drained_ack = client
        .process(
            1,
            &wrap_pdus(&[
                GfxPdu::StartFrame(StartFramePdu {
                    timestamp: ironrdp_egfx::pdu::Timestamp {
                        milliseconds: 2,
                        seconds: 0,
                        minutes: 0,
                        hours: 0,
                    },
                    frame_id: 99,
                }),
                GfxPdu::EndFrame(EndFramePdu { frame_id: 99 }),
            ]),
        )
        .unwrap();
    let _ = lock_gpu_queue(&queue).take_packet(2);
    assert_eq!(drained_ack.len(), 1);

    let post_drain = client.process(1, &frame_only(100)).unwrap();
    let GfxPdu::FrameAcknowledge(ack_post_drain) =
        ironrdp_core::decode::<GfxPdu>(&encode_vec(post_drain[0].as_ref()).unwrap()).unwrap()
    else {
        panic!("expected FrameAcknowledge");
    };
    assert!(matches!(
        ack_post_drain.queue_depth,
        QueueDepth::Unavailable
    ));

    let mut smooth_client = EgfxPassthroughClient::new(
        Arc::new(Mutex::new(GpuQueue::default())),
        Arc::new(Notify::new()),
        Arc::new(AtomicU16::new(0)),
        true,
    );
    let smooth_start = smooth_client.start(1).unwrap();
    let GfxPdu::CapabilitiesAdvertise(smooth_adv) =
        ironrdp_core::decode::<GfxPdu>(&encode_vec(smooth_start[0].as_ref()).unwrap()).unwrap()
    else {
        panic!("expected CapabilitiesAdvertise");
    };
    assert!(matches!(
        smooth_adv.0.first().and_then(|c| c.parsed().ok().flatten()),
        Some(CapabilitySet::V10_7 { flags }) if flags.contains(CapabilitiesV107Flags::AVC_THIN_CLIENT)
    ));
}

#[test]
fn forwards_avc444v2_main_and_aux_modes_with_blits() {
    let queue = Arc::new(Mutex::new(GpuQueue::default()));
    let notify = Arc::new(Notify::new());
    let seen = Arc::new(AtomicU16::new(0));
    let mut client = EgfxPassthroughClient::new(queue.clone(), notify, seen.clone(), false);

    let confirm_raw = CapabilitiesAdvertisePdu::from_typed(&[CapabilitySet::V10_7 {
        flags: CapabilitiesV107Flags::empty(),
    }])
    .0
    .into_iter()
    .next()
    .unwrap();
    let rect_list = vec![ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 320,
        bottom: 240,
    }];
    let quants = vec![QuantQuality {
        quantization_parameter: 20,
        progressive: false,
        quality: 100,
    }];
    let pdus = vec![
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu(confirm_raw)),
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 1280,
            height: 720,
            monitors: Vec::new(),
        }),
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 2,
            width: 1280,
            height: 720,
            pixel_format: PixelFormat::XRgb,
        }),
        GfxPdu::StartFrame(StartFramePdu {
            timestamp: ironrdp_egfx::pdu::Timestamp {
                milliseconds: 1,
                seconds: 0,
                minutes: 0,
                hours: 0,
            },
            frame_id: 1,
        }),
        GfxPdu::WireToSurface1(WireToSurface1Pdu {
            surface_id: 2,
            codec_id: Codec1Type::Avc444v2,
            pixel_format: PixelFormat::XRgb,
            destination_rectangle: ExclusiveRectangle {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 720,
            },
            bitmap_data: encode_vec(&Avc444BitmapStream {
                encoding: Avc444Encoding::LUMA_AND_CHROMA,
                stream1: Avc420BitmapStream {
                    rectangles: rect_list.clone(),
                    quant_qual_vals: quants.clone(),
                    data: &[0, 0, 0, 1, 0x65, 0x88],
                },
                stream2: Some(Avc420BitmapStream {
                    rectangles: rect_list,
                    quant_qual_vals: quants,
                    data: &[0, 0, 0, 1, 0x41, 0x99],
                }),
            })
            .unwrap(),
        }),
        GfxPdu::EndFrame(EndFramePdu { frame_id: 1 }),
    ];

    let mut raw = Vec::new();
    for pdu in &pdus {
        raw.extend(encode_vec(pdu).unwrap());
    }
    client.process(1, &zgfx::wrap_uncompressed(&raw)).unwrap();

    let packet = lock_gpu_queue(&queue).take_packet(1);
    let mut offset = 12;
    let mut modes = Vec::new();
    while offset + 8 <= packet.len() {
        let opcode = packet[offset];
        let payload_len =
            u32::from_le_bytes(packet[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let payload_start = offset + 8;
        if opcode == OP_AVC420_FRAME {
            let blit_count =
                u16::from_le_bytes(packet[payload_start..payload_start + 2].try_into().unwrap());
            let avc_mode = u16::from_le_bytes(
                packet[payload_start + 2..payload_start + 4]
                    .try_into()
                    .unwrap(),
            );
            modes.push((blit_count, avc_mode));
        }
        offset = payload_start + payload_len;
    }
    assert_eq!(
        modes,
        vec![(1, AVC_MODE_444_V2_MAIN), (1, AVC_MODE_444_V2_AUX)]
    );
    assert_ne!(seen.load(Ordering::Relaxed) & codec_bit(CODEC_AVC444V2), 0);
}

#[test]
fn clips_avc_blits_to_destination_rectangle_in_surface_coords() {
    let queue = Arc::new(Mutex::new(GpuQueue::default()));
    let notify = Arc::new(Notify::new());
    let seen = Arc::new(AtomicU16::new(0));
    let mut client = EgfxPassthroughClient::new(queue.clone(), notify, seen, false);

    let confirm_raw = CapabilitiesAdvertisePdu::from_typed(&[CapabilitySet::V10_7 {
        flags: CapabilitiesV107Flags::empty(),
    }])
    .0
    .into_iter()
    .next()
    .unwrap();
    let pdus = vec![
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu(confirm_raw)),
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 1280,
            height: 800,
            monitors: Vec::new(),
        }),
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 1,
            width: 1280,
            height: 800,
            pixel_format: PixelFormat::XRgb,
        }),
        GfxPdu::WireToSurface1(WireToSurface1Pdu {
            surface_id: 1,
            codec_id: Codec1Type::Avc420,
            pixel_format: PixelFormat::XRgb,
            destination_rectangle: ExclusiveRectangle {
                left: 100,
                top: 50,
                right: 910,
                bottom: 724,
            },
            bitmap_data: encode_vec(&Avc420BitmapStream {
                // Surface-coordinate regions overlapping and macroblock-padded past destination bounds.
                rectangles: vec![
                    ExclusiveRectangle {
                        left: 80,
                        top: 30,
                        right: 200,
                        bottom: 150,
                    },
                    ExclusiveRectangle {
                        left: 100,
                        top: 50,
                        right: 912,
                        bottom: 736,
                    },
                ],
                quant_qual_vals: vec![
                    QuantQuality {
                        quantization_parameter: 22,
                        progressive: false,
                        quality: 100,
                    },
                    QuantQuality {
                        quantization_parameter: 22,
                        progressive: false,
                        quality: 100,
                    },
                ],
                data: &[0, 0, 0, 1, 0x65, 0x88],
            })
            .unwrap(),
        }),
        GfxPdu::EndFrame(EndFramePdu { frame_id: 1 }),
    ];

    let mut raw = Vec::new();
    for pdu in &pdus {
        raw.extend(encode_vec(pdu).unwrap());
    }
    client.process(1, &zgfx::wrap_uncompressed(&raw)).unwrap();

    let packet = lock_gpu_queue(&queue).take_packet(1);
    let mut offset = 12;
    let mut blits = Vec::new();
    while offset + 8 <= packet.len() {
        let opcode = packet[offset];
        let payload_len =
            u32::from_le_bytes(packet[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let payload_start = offset + 8;
        if opcode == OP_AVC420_FRAME {
            let blit_count =
                u16::from_le_bytes(packet[payload_start..payload_start + 2].try_into().unwrap());
            for b in 0..usize::from(blit_count) {
                let off = payload_start + 4 + b * 12;
                let words: Vec<u16> = (0..6)
                    .map(|idx| {
                        u16::from_le_bytes(
                            packet[off + idx * 2..off + idx * 2 + 2].try_into().unwrap(),
                        )
                    })
                    .collect();
                blits.push((words[0], words[1], words[2], words[3], words[4], words[5]));
            }
        }
        offset = payload_start + payload_len;
    }
    assert_eq!(
        blits,
        vec![(100, 50, 100, 50, 100, 100), (100, 50, 100, 50, 810, 674)]
    );
}
