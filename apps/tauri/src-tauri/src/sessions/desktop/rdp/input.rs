use ironrdp_pdu::{
    input::{
        fast_path::{FastPathInputEvent, KeyboardFlags},
        mouse::PointerFlags,
        scan_code, unicode, InputEvent, InputEventPdu, MousePdu, ScanCodePdu, UnicodePdu,
    },
    rdp::{
        capability_sets::InputFlags,
        headers::{encode_share_data, ShareDataPdu},
    },
};
use ironrdp_session::{image::DecodedImage, ActiveStage, ActiveStageOutput};
use tokio::sync::mpsc;

use crate::sessions::desktop::DesktopInput;

pub(super) struct InputPath {
    pub flags: InputFlags,
    pub user: u16,
    pub io: u16,
    pub share: u32,
}

impl InputPath {
    pub(super) fn encode(
        &self,
        stage: &mut ActiveStage,
        image: &mut DecodedImage,
        events: &[FastPathInputEvent],
    ) -> Result<Vec<ActiveStageOutput>, String> {
        if self
            .flags
            .intersects(InputFlags::FASTPATH_INPUT | InputFlags::FASTPATH_INPUT_2)
        {
            let mut output = Vec::new();
            for batch in events.chunks(100) {
                output.extend(
                    stage
                        .process_fastpath_input(image, batch)
                        .map_err(|e| e.to_string())?,
                );
            }
            return Ok(output);
        }

        let events = events
            .iter()
            .filter_map(|event| match *event {
                FastPathInputEvent::KeyboardEvent(flags, code) => {
                    let mut slow = scan_code::KeyboardFlags::empty();
                    slow.set(
                        scan_code::KeyboardFlags::EXTENDED,
                        flags.contains(KeyboardFlags::EXTENDED),
                    );
                    slow.set(
                        scan_code::KeyboardFlags::RELEASE,
                        flags.contains(KeyboardFlags::RELEASE),
                    );
                    slow.set(
                        scan_code::KeyboardFlags::DOWN,
                        !flags.contains(KeyboardFlags::RELEASE),
                    );
                    Some(InputEvent::ScanCode(ScanCodePdu {
                        flags: slow,
                        key_code: u16::from(code),
                    }))
                }
                FastPathInputEvent::UnicodeKeyboardEvent(flags, code) => {
                    let mut slow = unicode::KeyboardFlags::empty();
                    slow.set(
                        unicode::KeyboardFlags::RELEASE,
                        flags.contains(KeyboardFlags::RELEASE),
                    );
                    Some(InputEvent::Unicode(UnicodePdu {
                        flags: slow,
                        unicode_code: code,
                    }))
                }
                FastPathInputEvent::MouseEvent(mouse) => Some(InputEvent::Mouse(mouse)),
                _ => None,
            })
            .collect();
        let mut frame = ironrdp_core::WriteBuf::new();
        encode_share_data(
            self.user,
            self.io,
            self.share,
            ShareDataPdu::Input(InputEventPdu(events)),
            &mut frame,
        )
        .map_err(|e| e.to_string())?;
        Ok(vec![ActiveStageOutput::ResponseFrame(
            frame.filled().to_vec(),
        )])
    }
}

fn mouse(x: u16, y: u16, flags: PointerFlags, delta: i16) -> FastPathInputEvent {
    FastPathInputEvent::MouseEvent(MousePdu {
        flags,
        number_of_wheel_rotation_units: delta,
        x_position: x,
        y_position: y,
    })
}

pub(super) fn batch_input(
    first: DesktopInput,
    commands: &mut mpsc::Receiver<DesktopInput>,
    deferred: &mut Option<DesktopInput>,
    buttons: &mut u8,
) -> Vec<FastPathInputEvent> {
    let is_discrete_text = matches!(first, DesktopInput::Text { .. });
    let mut events = map_input(first, buttons);
    if is_discrete_text {
        return events;
    }
    for _ in 1..64 {
        match commands.try_recv() {
            Ok(
                input @ (DesktopInput::Key { .. }
                | DesktopInput::Pointer { .. }
                | DesktopInput::Scroll { .. }),
            ) => {
                for next in map_input(input, buttons) {
                    push_coalesced(&mut events, next);
                }
            }
            Ok(input) => {
                *deferred = Some(input);
                break;
            }
            Err(_) => break,
        }
    }
    events
}

fn push_coalesced(events: &mut Vec<FastPathInputEvent>, next: FastPathInputEvent) {
    if let (Some(FastPathInputEvent::MouseEvent(prev)), FastPathInputEvent::MouseEvent(curr)) =
        (events.last_mut(), &next)
    {
        if prev.flags == PointerFlags::MOVE && curr.flags == PointerFlags::MOVE {
            prev.x_position = curr.x_position;
            prev.y_position = curr.y_position;
            return;
        }
        if (prev.flags == PointerFlags::VERTICAL_WHEEL
            || prev.flags == PointerFlags::HORIZONTAL_WHEEL)
            && prev.flags == curr.flags
        {
            if let Some(sum) = prev
                .number_of_wheel_rotation_units
                .checked_add(curr.number_of_wheel_rotation_units)
                .filter(|sum| (-240..=240).contains(sum))
            {
                if sum == 0 {
                    events.pop();
                } else {
                    prev.x_position = curr.x_position;
                    prev.y_position = curr.y_position;
                    prev.number_of_wheel_rotation_units = sum;
                }
                return;
            }
        }
    }
    events.push(next);
}

fn map_input(input: DesktopInput, buttons: &mut u8) -> Vec<FastPathInputEvent> {
    match input {
        DesktopInput::Key {
            code,
            extended,
            down,
            ..
        } if code != 0 => {
            let mut flags = KeyboardFlags::empty();
            flags.set(KeyboardFlags::EXTENDED, extended);
            flags.set(KeyboardFlags::RELEASE, !down);
            vec![FastPathInputEvent::KeyboardEvent(flags, code as u8)]
        }
        DesktopInput::Pointer {
            x,
            y,
            buttons: next,
        } => {
            let mut out = Vec::new();
            for (bit, mut flag) in [
                (1, PointerFlags::LEFT_BUTTON),
                (2, PointerFlags::MIDDLE_BUTTON_OR_WHEEL),
                (4, PointerFlags::RIGHT_BUTTON),
            ] {
                if (*buttons ^ next) & bit != 0 {
                    flag.set(PointerFlags::DOWN, next & bit != 0);
                    out.push(mouse(x, y, flag, 0));
                }
            }
            if out.is_empty() {
                out.push(mouse(x, y, PointerFlags::MOVE, 0));
            }
            *buttons = next;
            out
        }
        DesktopInput::Scroll {
            x,
            y,
            delta,
            horizontal,
        } => vec![mouse(
            x,
            y,
            if horizontal {
                PointerFlags::HORIZONTAL_WHEEL
            } else {
                PointerFlags::VERTICAL_WHEEL
            },
            delta,
        )],
        DesktopInput::Text { text } => text
            .encode_utf16()
            .flat_map(|c| {
                [
                    FastPathInputEvent::UnicodeKeyboardEvent(KeyboardFlags::empty(), c),
                    FastPathInputEvent::UnicodeKeyboardEvent(KeyboardFlags::RELEASE, c),
                ]
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_batch_preserves_button_transitions_and_stops_at_control_commands() {
        let (sender, mut commands) = mpsc::channel(8);
        let pointer = |buttons| DesktopInput::Pointer {
            x: 5,
            y: 8,
            buttons,
        };
        sender.try_send(pointer(0)).unwrap();
        sender
            .try_send(DesktopInput::Resize {
                width: 1280,
                height: 800,
                scale: None,
            })
            .unwrap();
        sender.try_send(pointer(0)).unwrap();
        let mut buttons = 0;
        let mut deferred = None;
        let events = batch_input(pointer(1), &mut commands, &mut deferred, &mut buttons);
        assert!(matches!(&events[..], [
            FastPathInputEvent::MouseEvent(down),
            FastPathInputEvent::MouseEvent(up),
        ] if down.flags.contains(PointerFlags::LEFT_BUTTON | PointerFlags::DOWN)
            && up.flags == PointerFlags::LEFT_BUTTON));
        assert!(matches!(deferred, Some(DesktopInput::Resize { .. })));
        assert_eq!(buttons, 0);
        assert!(matches!(
            commands.try_recv(),
            Ok(DesktopInput::Pointer { .. })
        ));
    }

    #[test]
    fn input_batch_coalesces_consecutive_moves_and_scrolls_while_preserving_clicks() {
        let (sender, mut commands) = mpsc::channel(16);
        sender
            .try_send(DesktopInput::Pointer {
                x: 20,
                y: 30,
                buttons: 0,
            })
            .unwrap();
        sender
            .try_send(DesktopInput::Pointer {
                x: 45,
                y: 60,
                buttons: 0,
            })
            .unwrap();
        sender
            .try_send(DesktopInput::Scroll {
                x: 45,
                y: 60,
                delta: 120,
                horizontal: false,
            })
            .unwrap();
        sender
            .try_send(DesktopInput::Scroll {
                x: 45,
                y: 60,
                delta: 120,
                horizontal: false,
            })
            .unwrap();
        sender
            .try_send(DesktopInput::Pointer {
                x: 45,
                y: 60,
                buttons: 1,
            })
            .unwrap();

        let mut buttons = 0;
        let mut deferred = None;
        let events = batch_input(
            DesktopInput::Pointer {
                x: 10,
                y: 10,
                buttons: 0,
            },
            &mut commands,
            &mut deferred,
            &mut buttons,
        );
        assert!(matches!(
            &events[..],
            [
                FastPathInputEvent::MouseEvent(mv),
                FastPathInputEvent::MouseEvent(wheel),
                FastPathInputEvent::MouseEvent(down),
            ] if mv.flags == PointerFlags::MOVE
                && mv.x_position == 45
                && mv.y_position == 60
                && wheel.flags == PointerFlags::VERTICAL_WHEEL
                && wheel.number_of_wheel_rotation_units == 240
                && down.flags.contains(PointerFlags::LEFT_BUTTON | PointerFlags::DOWN)
        ));
    }
}
