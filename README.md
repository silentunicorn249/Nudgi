# Smart Pomodoro

Smart Pomodoro runs in the Windows system tray or macOS menu bar and counts down to your next break reminder automatically. Select **Start break** when the reminder appears to begin the break countdown.

## Run from source

Install Node.js, Rust, and the [Tauri prerequisites for your OS](https://v2.tauri.app/start/prerequisites/). Run these commands from the project directory.

```sh
npm ci
npm run tauri dev
```

Close the main window to keep reminders running in the background. Open it again from the tray or menu bar. Choose **Quit** there to stop the app.

The development build leaves OS startup settings alone. The packaged app attempts to enable launch at sign-in on first use. If device policy prevents startup, launch the app manually.

## Build and check

```sh
cargo test --workspace
npm run build
npm run tauri build
```

Run `cargo test -p pomodoro-core -p pomodoro-platform -p pomodoro-runtime` to check the Rust backend on its own.

Build on each target OS to produce its installer or app bundle. Follow the platform's signing and approval process when distributing to managed computers. The system webview also needs to be available.

## Verification

The Windows development executable was built with the Rust GNU toolchain and MinGW. The automated tests cover the work deadline, break acceptance, snooze, idle confirmation, and resuming after a break.

The Rust backend type-checks for Apple Silicon. Testing a signed Mac build, actual sign-in and sleep transitions, and managed-device policies still requires target devices.

## Design

- [Product requirements](REQUIREMENTS.md)
- [Architecture decisions](ARCHITECTURE.md)
- [Platform research and device checks](https://chatgpt.com/space/page_f00c4d11cc4081918fea8ba59929069a)
