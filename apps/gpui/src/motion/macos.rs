use block2::RcBlock;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification};
use objc2_foundation::{NSNotification, NSObjectProtocol, NSOperationQueue};
use std::ptr::NonNull;

pub(super) fn reduced() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

struct Observer(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Drop for Observer {
    fn drop(&mut self) {
        // SAFETY: This token belongs to the shared workspace center and is removed once.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver((*self.0).as_ref());
        }
    }
}

pub(super) fn observe(send: impl Fn(bool) + Send + Sync + 'static) -> impl Drop {
    let callback = RcBlock::new(move |_: NonNull<NSNotification>| send(reduced()));
    // SAFETY: AppKit retains the block and delivers notifications on the main queue.
    Observer(unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &callback,
            )
    })
}
