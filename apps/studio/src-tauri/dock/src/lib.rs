//! The Dock's icon while the app runs. Once it has quit, the Dock shows the app's own again: nothing in the app is changed.
#![cfg(target_os = "macos")]

use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage};
use objc2_foundation::NSData;

/// A PNG, or `None` for the app's own. False: not on the main thread, or the bytes are no picture; then nothing changes.
pub fn set_icon(png: Option<&[u8]>) -> bool {
    let Some(main) = MainThreadMarker::new() else { return false };
    let image = match png {
        None => None,
        Some(bytes) => match NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes)) {
            Some(image) => Some(image),
            None => return false,
        },
    };
    // SAFETY: on the main thread, as `main` says. The image is a whole one that we made, or nil, which AppKit takes for the app's own.
    unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(image.as_deref()) };
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn off_the_main_thread_nothing_is_done() {
        assert!(!super::set_icon(Some(b"no picture")) && !super::set_icon(None));
    }
}
