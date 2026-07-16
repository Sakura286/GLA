mod adapter;
mod shortcut;
mod worker;

pub use adapter::LinuxCaptureBackend;
pub use shortcut::{
    GlobalShortcutRegistration, ShortcutFallback, ShortcutMode, ShortcutRegistration,
    register_manual_recognize_shortcut, shortcut_mode_for_portal_version,
    try_register_manual_recognize_shortcut,
};
