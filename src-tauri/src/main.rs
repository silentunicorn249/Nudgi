#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod desktop;
mod floating;
mod keys;
mod visibility;

use std::{
    sync::{mpsc, Mutex},
    time::Duration,
};

use pomodoro_core::{Action, Control};
use pomodoro_runtime::{DesktopState, SettingsPatch, Status};
use tauri::{AppHandle, Manager};

type State = Mutex<DesktopState>;

#[tauri::command]
fn double_click_ms() -> u32 {
    #[cfg(windows)]
    // SAFETY: GetDoubleClickTime has no arguments or caller preconditions.
    unsafe {
        windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime()
    }
    #[cfg(target_os = "macos")]
    {
        (objc2_app_kit::NSEvent::doubleClickInterval() * 1000.0).round() as u32
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        0
    }
}

#[tauri::command]
fn show_settings(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("settings")
        .ok_or("Settings window unavailable")?;
    window
        .unminimize()
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn show_main(app: AppHandle) {
    desktop::open_main(&app);
}

#[tauri::command]
fn status(state: tauri::State<'_, State>) -> Status {
    state.lock().expect("timer state").status().clone()
}

#[tauri::command]
fn act(
    app: AppHandle,
    state: tauri::State<'_, State>,
    action: Action,
    prompt_id: u64,
) -> Result<Status, String> {
    let result = state.lock().expect("timer state").act(action, prompt_id);
    schedule_update(&app);
    result
}

#[tauri::command]
fn control_timer(
    app: AppHandle,
    state: tauri::State<'_, State>,
    action: Control,
    timer_id: u64,
    seconds_remaining: Option<u64>,
) -> Result<Status, String> {
    let result = state
        .lock()
        .expect("timer state")
        .control(action, timer_id, seconds_remaining);
    schedule_update(&app);
    result
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: tauri::State<'_, State>,
    settings: SettingsPatch,
) -> Result<Status, String> {
    let result = state.lock().expect("timer state").save_settings(settings);
    schedule_update(&app);
    result
}

fn schedule_update(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let changes = handle
            .state::<State>()
            .lock()
            .expect("timer state")
            .take_changes();
        if let Some(changes) = changes {
            desktop::present(&handle, changes);
        } else {
            let status = handle.state::<State>().lock().unwrap().status().clone();
            floating::refresh(&handle, &status);
            keys::sync(&handle, &status);
        }
    });
}

fn observe(app: AppHandle, events: mpsc::Receiver<pomodoro_platform::Event>) {
    std::thread::spawn(move || loop {
        let event = events.recv_timeout(Duration::from_millis(250));
        let state = app.state::<State>();
        let mut state = state.lock().expect("timer state");
        if let Ok(event) = event {
            state.on_event(event);
            for event in events.try_iter() {
                state.on_event(event);
            }
        }
        let changed = state.tick();
        drop(state);
        if changed || keys::changed() || floating::needs_refresh(&app) {
            schedule_update(&app);
        }
        if matches!(event, Err(mpsc::RecvTimeoutError::Disconnected)) {
            // The elapsed timer continues when every session observer is unavailable.
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == "--background") {
                desktop::open_main(app);
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(Mutex::new(keys::Registry::default()))
        .invoke_handler(tauri::generate_handler![
            double_click_ms,
            show_main,
            show_settings,
            status,
            act,
            control_timer,
            save_settings,
            keys::unavailable_shortcuts
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let (send, events) = mpsc::channel();
            if let Err(error) = pomodoro_platform::listen(send) {
                eprintln!("Session events are unavailable: {error}");
            }
            let smoke_test = std::env::var_os("SMART_POMODORO_TEST").is_some();
            let directory = if smoke_test {
                std::env::temp_dir().join(format!("smart-pomodoro-test-{}", std::process::id()))
            } else {
                let directory = app.path().app_config_dir()?;
                if cfg!(debug_assertions) {
                    directory.join("development")
                } else {
                    directory
                }
            };
            let state = DesktopState::load(directory, !cfg!(debug_assertions) && !smoke_test)?;
            let background = std::env::args().any(|arg| arg == "--background");
            if background && !state.startup_requested() {
                app.handle().exit(0);
                return Ok(());
            }
            app.manage(Mutex::new(state));
            floating::install(app.handle());
            desktop::install_tray(app.handle())?;
            if !background {
                desktop::open_main(app.handle());
            }
            observe(app.handle().clone(), events);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(
                    event,
                    tauri::WindowEvent::Focused(_) | tauri::WindowEvent::Resized(_)
                )
                && window.try_state::<State>().is_some()
            {
                keys::WINDOWS_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if matches!(window.label(), "main" | "settings") {
                    let _ = window.hide();
                    keys::WINDOWS_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("run Smart Pomodoro");
}
