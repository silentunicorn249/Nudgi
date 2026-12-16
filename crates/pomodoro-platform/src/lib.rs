use std::sync::mpsc::Sender;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Locked,
    Unlocked,
    Suspended,
    Resumed,
}

/// A monotonic clock in seconds. On desktop targets it advances through system sleep.
pub fn elapsed_seconds() -> u64 {
    #[cfg(target_os = "windows")]
    return windows::elapsed_seconds();
    #[cfg(target_os = "macos")]
    return macos::elapsed_seconds();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        use std::{sync::OnceLock, time::Instant};
        static EPOCH: OnceLock<Instant> = OnceLock::new();
        EPOCH.get_or_init(Instant::now).elapsed().as_secs()
    }
}

/// Time since session input, rounded down. A failed reading is unknown.
pub fn idle_seconds() -> Option<u64> {
    #[cfg(target_os = "windows")]
    return windows::idle_seconds();
    #[cfg(target_os = "macos")]
    return macos::idle_seconds();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    None
}

/// Start the process-lifetime session and power listener.
/// On macOS, call this on the main thread with an active AppKit run loop.
pub fn listen(sender: Sender<Event>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    return windows::listen(sender);
    #[cfg(target_os = "macos")]
    return macos::listen(sender);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        drop(sender);
        Err("Session and power notifications are unavailable on this platform.".into())
    }
}

/// Read the registered startup state. The OS can still suppress the launch.
pub fn autostart_enabled() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    return windows::autostart_enabled();
    #[cfg(target_os = "macos")]
    return macos::autostart_enabled();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    Err("Sign-in launch is unavailable on this platform.".into())
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    return windows::set_autostart(enabled);
    #[cfg(target_os = "macos")]
    return macos::set_autostart(enabled);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = enabled;
        Err("Sign-in launch is unavailable on this platform.".into())
    }
}
