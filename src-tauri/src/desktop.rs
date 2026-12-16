use std::sync::Mutex;

use pomodoro_runtime::Changes;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewWindow,
};

#[derive(Default)]
struct ShownPrompt(Mutex<Option<u64>>);

pub fn install_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Smart Pomodoro", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
    app.manage(ShownPrompt::default());
    TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("Smart Pomodoro")
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => open_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if cfg!(windows)
                && matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                )
            {
                open_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn open_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn present(app: &AppHandle, changes: Changes) {
    let _ = app.emit("timer-state", changes.status);
    if let Some(window) = app.get_webview_window("reminder") {
        let state = app.state::<ShownPrompt>();
        let mut shown = state.0.lock().expect("visible reminder");
        if changes.prompt.is_some() && *shown != Some(changes.prompt_id) {
            if let Err(error) = show_quietly(&window) {
                eprintln!("Cannot display reminder: {error}");
            }
            *shown = Some(changes.prompt_id);
        } else if changes.prompt.is_none() && shown.take().is_some() {
            if let Err(error) = hide_reminder(&window) {
                eprintln!("Cannot hide reminder: {error}");
            }
        }
    }
    if changes.ring {
        ring();
    }
}

fn show_quietly(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::PhysicalPosition;

    if let Some(monitor) = prompt_monitor(window) {
        let area = monitor.work_area();
        let size = window.outer_size()?;
        let margin = (20.0 * monitor.scale_factor()) as i32;
        let x =
            area.position.x + (area.size.width.saturating_sub(size.width) as i32 - margin).max(0);
        let y = area.position.y + margin;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    show_without_activation(window)
}

fn prompt_monitor(window: &WebviewWindow) -> Option<tauri::Monitor> {
    let cursor = window.cursor_position().ok();
    cursor
        .and_then(|point| window.monitor_from_point(point.x, point.y).ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten())
}

#[cfg(windows)]
fn show_without_activation(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_SHOWWINDOW};
    set_reminder_position(window, HWND_TOPMOST, SWP_SHOWWINDOW)
}

#[cfg(windows)]
fn hide_reminder(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_HIDEWINDOW, SWP_NOZORDER};

    // Use the same native path as showing. Tao tracks visibility for its own API calls.
    set_reminder_position(window, std::ptr::null_mut(), SWP_HIDEWINDOW | SWP_NOZORDER)
}

#[cfg(windows)]
fn set_reminder_position(
    window: &WebviewWindow,
    insert_after: windows_sys::Win32::Foundation::HWND,
    flags: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };
    let hwnd = window.hwnd()?.0;
    let result = unsafe {
        SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | flags,
        )
    };
    if result == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn show_without_activation(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    use objc2_app_kit::NSWindow;

    let native = window.ns_window()?.cast::<NSWindow>();
    // The window handle belongs to Tauri and presentation runs on AppKit's main thread.
    let native =
        unsafe { native.as_ref() }.ok_or(std::io::Error::other("Missing native window"))?;
    native.orderFrontRegardless();
    Ok(())
}

#[cfg(target_os = "macos")]
fn hide_reminder(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    use objc2_app_kit::NSWindow;

    let native = window.ns_window()?.cast::<NSWindow>();
    // AppKit window access stays on the main thread while Tauri owns the window.
    let native =
        unsafe { native.as_ref() }.ok_or(std::io::Error::other("Missing native window"))?;
    native.orderOut(None);
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn show_without_activation(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    Ok(window.show()?)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn hide_reminder(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    Ok(window.hide()?)
}

#[cfg(windows)]
fn ring() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    static CHIME: &[u8] = include_bytes!("../chime.wav");
    // PlaySound retains the buffer during asynchronous playback. The bytes are static.
    unsafe {
        PlaySoundW(
            CHIME.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
        );
    }
}

#[cfg(target_os = "macos")]
fn ring() {
    use std::io::Write;

    std::thread::spawn(|| -> std::io::Result<()> {
        let mut file = tempfile::Builder::new().suffix(".wav").tempfile()?;
        file.write_all(include_bytes!("../chime.wav"))?;
        std::process::Command::new("/usr/bin/afplay")
            .arg(file.path())
            .status()?;
        Ok(())
    });
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ring() {}
