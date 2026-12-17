# Nudgi

Nudgi runs in the Windows system tray or macOS menu bar and counts down to your next break reminder automatically. Select **Start break** when the reminder appears to begin the break countdown.

## Using the timer

- Click the time to enter minutes or a value such as `2:30`. Press Enter to apply it or Escape to cancel. You can also drag the ring. These edits affect only the time left in this session.
- Open **Settings** to change defaults and activity thresholds. If the new duration exceeds elapsed time, the current countdown adjusts immediately. Otherwise it keeps running on its existing schedule until the next session or an explicit reset.
- Choose **System**, **Light**, or **Dark** under **Settings → Appearance** and select **Save changes**. System follows your computer’s appearance and is the default.
- **Pause** freezes the countdown. **Resume** continues it. **Reset** restores the full configured duration and preserves a pause. **Skip work** and **Skip break** start the opposite session immediately.
- During a break or pause, sustained computer use can trigger a reminder. Choose **Continue the break** or **Stay paused** to dismiss it. Another full period of activity is required before it repeats.
- After a scheduled break, confirm your return to start work. If activity signals are unavailable, the question appears as soon as the break ends. Use **Resume work** if you return to reading without touching the keyboard or mouse.

## Run from source

Install Node.js, Rust, and the [Tauri prerequisites for your OS](https://v2.tauri.app/start/prerequisites/). Run these commands from the project directory.

```sh
npm ci
npm run tauri dev
```

Close the main window to keep reminders running in the background. Open it again from the tray or menu bar. Choose **Quit** there to stop the app.

On Windows, the debug app opens without a separate Command Prompt window. The development build leaves OS startup settings alone. The packaged app attempts to enable launch at sign-in on first use. If device policy prevents startup, launch the app manually.

## Build and check

```sh
cargo test --workspace
npm test
npm run build
npm run tauri build
```

Run `cargo test -p pomodoro-core -p pomodoro-platform -p pomodoro-runtime` to check the Rust backend on its own.

Build on each target OS to produce its installer or app bundle. Follow the platform's signing and approval process when distributing to managed computers. The system webview also needs to be available.

## Verification

The Windows development executable was built with the Rust GNU toolchain and MinGW. Rust tests exercise the countdown, activity signals, settings, stale actions and chime decisions. Frontend tests cover time parsing, dial math, labels and prompt choices. See [implementation and verification notes](IMPLEMENTATION_PLAN.md) for the desktop checks.

The Rust backend type-checks for Apple Silicon. Testing a signed Mac build, actual sign-in and sleep transitions, and managed-device policies still requires target devices.

## Design

- [Product requirements](REQUIREMENTS.md)
- [Architecture decisions](ARCHITECTURE.md)
- [Platform research and device checks](https://chatgpt.com/space/page_f00c4d11cc4081918fea8ba59929069a)
