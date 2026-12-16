# Smart Pomodoro architecture

## UI and backend boundary

**Decided 14 December 2026.** Tauri is the initial desktop UI host. The Rust backend can run and be tested without Tauri so a future UI replacement can reuse the timer and activity detection. The backend and UI host can run in the same process.

| Component | Responsibilities |
| --- | --- |
| Rust backend | Work and break deadlines, activity interpretation, permission fallback, and decisions about when to prompt |
| Platform integrations | Read idle time, receive session and power events, and handle startup registration through Windows and macOS APIs or libraries |
| Tauri UI host | Render settings and prompts, present the tray or menu bar interface, and pass user actions to the backend |

The backend exposes its state and reminder events using Rust types. The UI host translates those into its own commands and events. Native calls that operate on UI windows, such as showing a prompt without taking keyboard focus, belong in the UI host.

Evaluate existing maintained crates and OS bindings before adding platform code. Prefer integrations that work independently of Tauri. If a native capability has no practical independent route and Tauri provides one, isolate its use at the host boundary and record the reason and replacement options here.

## Planned window changes

The [planned enhancements](REQUIREMENTS.md#tbd-enhancements) replace the OS title bar on both the main window and the reminder. The UI host owns both custom headers and their window actions. This keeps window layout and platform conventions independent of the Rust timer and activity detection.

## Current implementation

`pomodoro-core` owns the timer and accepts observations and actions. It starts the work interval on launch and starts a break only after the user accepts a break reminder. `pomodoro-platform` reads native signals. `pomodoro-runtime` wires them together and stores preferences locally. The backend uses a monotonic clock that includes system sleep on both platforms and holds prompts while the session is known to be locked. Tauri handles presentation, the event loop, and bringing the existing window forward on a second launch.

Windows uses a per-user Run entry for launch at sign-in. macOS uses a per-user LaunchAgent for the packaged app. Registration remains subject to OS policy. The macOS unlock notification is best effort. If activity detection is unavailable, the same work deadline still drives break reminders.

## Related documents

- [Product requirements](REQUIREMENTS.md)
- [Desktop stack comparison and native API research](https://chatgpt.com/space/page_f00c4d11cc4081918fea8ba59929069a)
