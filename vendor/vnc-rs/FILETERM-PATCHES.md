# FileTerm patch to vnc-rs 0.6.1

Based on the crates.io vnc-rs 0.6.1 package at upstream commit
`24aa0072d7c49b72e30acd0c9f69eee8b2f220a7`, licensed MIT OR Apache-2.0.

The decoder emits `VncEvent::FramebufferUpdateEnd` after all rectangles and
layout events in each successfully decoded RFB FramebufferUpdate. This covers
both counted updates and updates terminated by LastRect, including empty
updates. FileTerm uses the event to publish the complete desktop update.
