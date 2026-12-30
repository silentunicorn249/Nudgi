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

## Keyboard commands

The runtime maps semantic commands to existing controls and prompt answers. Shortcut settings are separate from timer durations. Merge changed bindings into a copy of the saved preferences, validate the complete set, and atomically save before publishing a revision. Empty bindings mean disabled. Older settings inherit defaults. The original Pause binding also answers Resume so the desktop registers it once.

Tauri owns native registrations through the global shortcut plugin. This keeps platform event loops in the desktop host. The runtime remains independent of Tauri and maps commands to the current timer or prompt ID. Register on press and ignore release events. Reconcile only changed combinations, releasing old keys before a swap. Track rejected combinations separately so the remaining bindings work. Global controls remain registered while the app runs. Extra bindings follow the choices offered in the visible floating window or an open, unminimized main window. When only the main window shows a question, a successful answer brings it forward.

## Floating timer lifecycle

The existing reminder webview alternates between a 164 logical pixel dial and the reminder card. Both dials use the same phase, countdown, theme and progress calculation. The dial dispatches pause or resume on click without a delay. A separate sibling button appears on hover or keyboard focus and opens the main window. Keeping the buttons separate prevents expand clicks from toggling the timer or initiating a drag. Keep the stored hide binding for the main window toggle. A pointer move of five pixels begins a native drag and suppresses the click. The tray toggle provides access when the keyboard binding is disabled.

The desktop tracks the current question ID and one monotonic return deadline. Hiding a question leaves its answer and chime state untouched. Check the deadline from the existing desktop observer even if the countdown is frozen. Persist dial visibility and monitor-relative right and bottom offsets only when they change. While visible, compare work areas and stable positions once per second. Clamp the window inside the available area without overwriting the saved anchor during monitor changes.

## Desktop windows

The main window and reminder view use a custom draggable header. The main window alone can call the minimize and hide APIs. The reminder keeps its existing non-activating presentation. Limiting these permissions to the UI host keeps layout and window behavior independent of the Rust timer and activity detection.

## Timer state and activity

`pomodoro-core` owns work, breaks, and the two work extensions. It starts work on launch. Accepting a reminder or skipping work starts a full break. The countdown stores elapsed time and its current dial scale independently of the saved defaults. Pausing freezes elapsed time. The engine also reports accepted extension count and active work seconds for the current uninterrupted work streak. Starting a real break resets both values. The engine sends both the remaining seconds and the dial scale to the UI so a deferred settings change cannot freeze or distort the ring.

`pomodoro-platform` reads native signals. The engine measures sustained use between input observations and allows short reading gaps. A click followed by silence cannot qualify on its own. A break can expire while the app waits for the first new input. On unlock, input at or after the break deadline can confirm activity even if it preceded the unlock notification. Answering **No** requires a new period of sustained activity before another prompt.

`pomodoro-runtime` connects the engine to the platform and stores preferences locally. The backend uses a monotonic clock that includes system sleep on both platforms. Lock and sleep interrupt sustained activity and ordinary work inactivity checks. Hold prompts until the computer is awake and unlocked. Tauri handles presentation, the event loop, and bringing the existing window forward on a second launch.

For an untimed break, the engine tracks the last input across work expiry, lock and sleep. Check the previous gap before replacing it with a return input. A single interval covers overlapping power and lock events. Evaluate this rule before asking about work inactivity at expiry, preserving any question already asked. Without idle readings, measure how long the break offer has been waiting. Only measured gaps supply `inactiveMinutes` to the UI.

The `BreakChoice` prompt gets a fresh prompt ID so both windows rebuild their actions and the runtime rejects stale answers. Keep the prompt while input resumes, freeze its displayed duration on return and reuse the existing actions and shortcut bindings. No extra settings or stored activity history are needed.

Windows uses a per-user Run entry for launch at sign-in. macOS uses a per-user LaunchAgent for the packaged app. Registration remains subject to OS policy. The macOS unlock notification is best effort. If activity detection is unavailable, the same work deadline still drives break reminders.

## Commands and settings

Both windows consume the same status snapshot. The runtime checks a timer ID for direct controls and a prompt ID for reminder answers. Normal countdown ticks keep the timer ID stable. A delayed drag or a click in an older prompt cannot change the next session. Replacing a prompt in place preserves a reminder window the user has moved.

Settings updates carry changed fields only. The runtime validates and persists the merged settings before updating the engine. A failed save keeps the last confirmed configuration. Earlier settings files use defaults for missing activity thresholds and extension lengths.

The runtime stores the appearance preference alongside timer settings so all three windows receive the same committed value in the status snapshot. The main window saves appearance independently of the Settings form. A single reusable Settings webview hides on close to preserve drafts. Both sidebar panels share a form and reveal hidden validation errors before focusing a field. The timer engine has no appearance setting. Each webview uses the OS colour scheme while the preference is System, and updates its palette when that scheme changes. Light and Dark set the palette explicitly.

## Reminder sounds

The runtime identifies a work reminder by the monotonic time the engine first offered the break. This stays the same when the two-button prompt changes to three actions, even though the prompt ID changes. Scheduled break completion has a separate count because the return question can appear later. Work-related prompts carry a minute-based chime deadline in the runtime. Return, away and paused-timer prompts do not schedule repeating chimes. The desktop host plays the bundled sound on a single audio thread. Updating multiple windows, changing an activity question, or restoring a visible prompt after unlock cannot replay a previously handled sound.

## Related documents

- [Product requirements](REQUIREMENTS.md)
