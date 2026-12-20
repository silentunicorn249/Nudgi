use std::sync::{mpsc, Mutex};

use pomodoro_core::Prompt;
use pomodoro_runtime::Changes;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, LogicalSize, Manager, WebviewWindow,
};

#[derive(Default)]
struct VisibleReminder(Mutex<Option<Prompt>>);

struct ChimePlayer(mpsc::Sender<()>);

pub fn install_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Nudgi", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
    app.manage(VisibleReminder::default());
    let (play, chimes) = mpsc::channel();
    app.manage(ChimePlayer(play));
    std::thread::spawn(move || {
        while chimes.recv().is_ok() {
            play_chime();
        }
    });
    TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("Nudgi")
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
        let state = app.state::<VisibleReminder>();
        let mut visible = state.0.lock().expect("visible reminder");
        if *visible != changes.prompt {
            let result = update_reminder_window(&window, *visible, changes.prompt);
            match result {
                Ok(()) => *visible = changes.prompt,
                Err(error) => eprintln!("Cannot update reminder window: {error}"),
            }
        }
    }
    if changes.chimes > 0 {
        let player = app.state::<ChimePlayer>();
        for _ in 0..changes.chimes {
            if player.0.send(()).is_err() {
                eprintln!("Cannot queue reminder chime");
                break;
            }
        }
    }
}

fn update_reminder_window(
    window: &WebviewWindow,
    visible: Option<Prompt>,
    next: Option<Prompt>,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(prompt) = next else {
        return hide_reminder(window);
    };
    let height = match prompt {
        Prompt::BreakComplete => 148.0,
        Prompt::Away => 192.0,
        Prompt::ResumePaused => 208.0,
        Prompt::BreakActivity => 236.0,
        Prompt::TakeBreak => 248.0,
    };
    window.set_size(LogicalSize::new(400.0, height))?;
    if visible.is_none() {
        show_quietly(window)?;
    }
    Ok(())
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
fn play_chime() {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};

    static CHIME: &[u8] = include_bytes!("../chime.wav");
    // The static WAV bytes remain valid throughout synchronous playback on the audio thread.
    unsafe {
        PlaySoundW(
            CHIME.as_ptr().cast(),
            std::ptr::null_mut(),
            SND_SYNC | SND_MEMORY | SND_NODEFAULT,
        );
    }
}

#[cfg(target_os = "macos")]
fn play_chime() {
    use std::io::Write;

    let result = (|| -> std::io::Result<()> {
        let mut file = tempfile::Builder::new().suffix(".wav").tempfile()?;
        file.write_all(include_bytes!("../chime.wav"))?;
        let status = std::process::Command::new("/usr/bin/afplay")
            .arg(file.path())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(status.to_string()))
        }
    })();
    if let Err(error) = result {
        eprintln!("Cannot play reminder chime: {error}");
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn play_chime() {}
