use std::{
    cell::{Cell, RefCell},
    io,
    ptr::{null, null_mut},
    sync::mpsc::{self, Sender},
    thread,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Power::{RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification},
        RemoteDesktop::{
            WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
            NOTIFY_FOR_THIS_SESSION,
        },
        Rpc::RPC_S_INVALID_BINDING,
        SystemInformation::GetTickCount64,
    },
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
            KillTimer, PostQuitMessage, RegisterClassW, SetTimer, UnregisterClassW,
            DEVICE_NOTIFY_WINDOW_HANDLE, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, WM_DESTROY,
            WM_POWERBROADCAST, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_OVERLAPPED,
            WTS_SESSION_LOCK, WTS_SESSION_LOGON, WTS_SESSION_UNLOCK,
        },
    },
};

use crate::Event;

const SESSION_RETRY_TIMER: usize = 1;
const STARTUP_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_ENTRY: &str = "SmartPomodoro";
const FILE_NOT_FOUND_HRESULT: i32 = 0x8007_0002_u32 as i32;

thread_local! {
    static EVENTS: RefCell<Option<Sender<Event>>> = const { RefCell::new(None) };
    static SESSION_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn elapsed_seconds() -> u64 {
    // SAFETY: GetTickCount64 has no preconditions.
    unsafe { GetTickCount64() / 1_000 }
}

pub(super) fn idle_seconds() -> Option<u64> {
    let mut input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: input points to writable memory with the required size.
    if unsafe { GetLastInputInfo(&mut input) } == 0 {
        return None;
    }
    // SAFETY: GetTickCount64 has no preconditions.
    let uptime = unsafe { GetTickCount64() };
    idle_milliseconds(uptime, input.dwTime).map(|milliseconds| milliseconds / 1_000)
}

fn idle_milliseconds(uptime: u64, input_tick: u32) -> Option<u64> {
    let elapsed = u64::from((uptime as u32).wrapping_sub(input_tick));
    // Reject an input tick that appears to be in the future, including near a rollover.
    (elapsed <= uptime && elapsed <= i32::MAX as u64).then_some(elapsed)
}

pub(super) fn autostart_enabled() -> Result<bool, String> {
    use windows_registry::CURRENT_USER;

    match CURRENT_USER
        .open(STARTUP_KEY)
        .and_then(|key| key.get_string(STARTUP_ENTRY))
    {
        Ok(_) => Ok(true),
        Err(error) if error.code().0 == FILE_NOT_FOUND_HRESULT => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

pub(super) fn set_autostart(enabled: bool) -> Result<(), String> {
    use windows_registry::CURRENT_USER;

    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let path = executable
            .to_str()
            .ok_or("The executable path cannot be registered for sign-in launch.")?;
        let command = format!("\"{path}\" --background");
        let key = CURRENT_USER
            .create(STARTUP_KEY)
            .map_err(|error| error.to_string())?;
        if key
            .get_string(STARTUP_ENTRY)
            .is_ok_and(|current| current == command)
        {
            return Ok(());
        }
        // Leave any OS-managed startup approval alone.
        key.set_string(STARTUP_ENTRY, &command)
            .map_err(|error| error.to_string())
    } else {
        match CURRENT_USER
            .options()
            .write()
            .open(STARTUP_KEY)
            .and_then(|key| key.remove_value(STARTUP_ENTRY))
        {
            Ok(()) => Ok(()),
            Err(error) if error.code().0 == FILE_NOT_FOUND_HRESULT => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

pub(super) fn listen(sender: Sender<Event>) -> Result<(), String> {
    let (ready, status) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("pomodoro-session".into())
        .spawn(move || {
            EVENTS.with(|events| events.replace(Some(sender)));
            let window = match ListenerWindow::new() {
                Ok(window) => {
                    let _ = ready.send(Ok(()));
                    window
                }
                Err(error) => {
                    let _ = ready.send(Err(error.to_string()));
                    return;
                }
            };
            window.run();
        })
        .map_err(|error| error.to_string())?;
    status
        .recv()
        .map_err(|_| "Windows session listener exited during initialization.".to_string())?
}

struct ListenerWindow {
    handle: HWND,
    class_name: Vec<u16>,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    power_registration: windows_sys::Win32::System::Power::HPOWERNOTIFY,
}

impl ListenerWindow {
    fn new() -> io::Result<Self> {
        let class_name: Vec<u16> = "SmartPomodoroSessionListener\0".encode_utf16().collect();
        // SAFETY: null requests the process module. The class name remains valid for registration.
        let instance = unsafe { GetModuleHandleW(null()) };
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class_name.as_ptr(),
            ..Default::default()
        };
        // SAFETY: class points to valid data and the callback uses the Win32 window ABI.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: the Win32 class has been registered, and the strings are null-terminated.
        // A hidden top-level window can receive power broadcasts without presenting any UI.
        let handle = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if handle.is_null() {
            let error = io::Error::last_os_error();
            // SAFETY: this class was registered on the same thread and has no window.
            unsafe { UnregisterClassW(class_name.as_ptr(), instance) };
            return Err(error);
        }

        if should_retry_registration(handle) {
            // SAFETY: the handle belongs to the calling thread. WM_TIMER is handled below.
            if unsafe { SetTimer(handle, SESSION_RETRY_TIMER, 2_000, None) } == 0 {
                eprintln!(
                    "Could not retry Windows session registration: {}",
                    io::Error::last_os_error()
                );
            }
        }

        // SAFETY: the live window is the recipient for as long as the registration is held.
        let power_registration =
            unsafe { RegisterSuspendResumeNotification(handle, DEVICE_NOTIFY_WINDOW_HANDLE) };
        if power_registration == 0 {
            // Windows can still broadcast classic sleep events to a top-level window.
            eprintln!(
                "Could not register Windows power listener: {}",
                io::Error::last_os_error()
            );
        }
        Ok(Self {
            handle,
            class_name,
            instance,
            power_registration,
        })
    }

    fn run(&self) {
        let mut message = MSG::default();
        loop {
            // SAFETY: the message storage is valid. This thread owns the window.
            match unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } {
                -1 => {
                    eprintln!(
                        "Windows session listener stopped: {}",
                        io::Error::last_os_error()
                    );
                    break;
                }
                0 => break,
                // SAFETY: GetMessageW supplied the message before dispatch.
                _ => unsafe { DispatchMessageW(&message) },
            };
        }
    }
}

impl Drop for ListenerWindow {
    fn drop(&mut self) {
        // SAFETY: all native resources were allocated for this window on the current thread.
        unsafe {
            if self.power_registration != 0 {
                UnregisterSuspendResumeNotification(self.power_registration);
            }
            if SESSION_REGISTERED.with(Cell::get) {
                WTSUnRegisterSessionNotification(self.handle);
            }
            KillTimer(self.handle, SESSION_RETRY_TIMER);
            DestroyWindow(self.handle);
            UnregisterClassW(self.class_name.as_ptr(), self.instance);
        }
    }
}

fn should_retry_registration(handle: HWND) -> bool {
    // SAFETY: the live window belongs to the current interactive session.
    if unsafe { WTSRegisterSessionNotification(handle, NOTIFY_FOR_THIS_SESSION) } != 0 {
        SESSION_REGISTERED.with(|registered| registered.set(true));
        return false;
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(RPC_S_INVALID_BINDING) {
        // Remote Desktop Services can still be starting during sign-in.
        return true;
    }
    eprintln!("Could not register Windows lock and unlock notifications: {error}");
    false
}

unsafe extern "system" fn window_proc(
    handle: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let event = match message {
        WM_WTSSESSION_CHANGE => match wparam as u32 {
            WTS_SESSION_LOCK => Some(Event::Locked),
            WTS_SESSION_UNLOCK | WTS_SESSION_LOGON => Some(Event::Unlocked),
            _ => None,
        },
        WM_POWERBROADCAST => match wparam as u32 {
            PBT_APMSUSPEND => Some(Event::Suspended),
            PBT_APMRESUMEAUTOMATIC => Some(Event::Resumed),
            _ => None,
        },
        WM_TIMER if wparam == SESSION_RETRY_TIMER => {
            if !should_retry_registration(handle) {
                // SAFETY: this callback runs on the window's owning thread.
                unsafe { KillTimer(handle, SESSION_RETRY_TIMER) };
            }
            return 0;
        }
        WM_DESTROY => {
            // SAFETY: this callback is running on the window's own message thread.
            unsafe { PostQuitMessage(0) };
            return 0;
        }
        _ => {
            // SAFETY: Win32 supplied these arguments for this window callback.
            return unsafe { DefWindowProcW(handle, message, wparam, lparam) };
        }
    };
    if let Some(event) = event {
        EVENTS.with_borrow(|events| {
            if let Some(sender) = events {
                let _ = sender.send(event);
            }
        });
    }
    isize::from(message == WM_POWERBROADCAST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_idle_tick_before_rollover() {
        let uptime = u64::from(u32::MAX) + 10;
        assert_eq!(idle_milliseconds(uptime, u32::MAX - 20), Some(30));
    }

    #[test]
    fn rejects_future_ticks() {
        assert_eq!(idle_milliseconds(1_000, 1_001), None);
        assert_eq!(idle_milliseconds(u64::from(u32::MAX), 1), None);
    }
}
