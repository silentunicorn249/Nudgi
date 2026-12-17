<p align="center">
  <img src="src-tauri/icons/icon.png" width="96" height="96" alt="Nudgi app icon">
</p>

<h1 align="center">Nudgi</h1>

<p align="center">
  <strong>A Pomodoro timer you don’t have to remember to start.</strong><br>
  Runs in the Windows system tray or macOS menu bar.
</p>

<p align="center">
  <a href="#how-it-works">How it works</a> ·
  <a href="#run-from-source">Run from source</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <img src="docs/screenshots/timer-light.png" width="46%" alt="Nudgi in Light mode, showing the focus countdown and timer controls">
  <img src="docs/screenshots/timer-dark.png" width="46%" alt="Nudgi in Dark mode, showing the focus countdown and timer controls">
</p>

## How it works

1. **Open Nudgi.** Your focus countdown starts automatically. Close the window to keep reminders running in the background.
2. **Take a break when you’re ready.** After 25 minutes by default, Nudgi chimes and offers a 5-minute break. Select **Start break** or give yourself more time.
3. **Pick up where you left off.** Nudgi chimes when a scheduled break ends and asks before starting your next focus session. If you return quietly to read, select **Resume work**.

<p align="center">
  <img src="docs/screenshots/break-reminder.png" width="360" alt="Time for a break reminder with Start break and In 5 minutes buttons">
</p>

Nudgi uses keyboard and mouse activity timing when the OS makes it available. It can ask whether you were away after a long idle stretch or offer to resume when it detects sustained activity during a break or pause.

## Make it yours

- **Adjust the current timer** by clicking the time and typing minutes or a value like `2:30`. Press Enter to apply it or Escape to cancel. You can also drag the ring.
- **Pause, resume, reset, or skip** with the controls beneath the dial. Reset restores your configured duration and preserves a pause. Skipping starts the other session immediately.
- **Set your defaults** in Settings. Change work and break lengths, extension lengths, activity thresholds, and launch at sign-in. Choose **System**, **Light**, or **Dark** under Appearance. System follows your computer’s theme.

## Run from source

Install Node.js 22.12 or later, Rust, and the [Tauri prerequisites for your OS](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/silentunicorn249/Nudgi.git
cd Nudgi
npm ci
npm run tauri dev
```

Reopen Nudgi from the tray or menu bar if you close the window. Choose **Quit** there to stop the app. Launch at sign-in is available in packaged builds where OS policy permits it.

## Contributing

Bug reports and pull requests are welcome. For desktop issues, include your OS version, the steps to reproduce the issue, and what you expected to happen when you file a report in [GitHub Issues](https://github.com/silentunicorn249/Nudgi/issues).

Run the Rust and frontend checks before opening a pull request.

```sh
cargo test --workspace
npm test
npm run build
```

Run `npm run tauri build` on the target OS to create its installer or app bundle.

Nudgi uses Tauri and TypeScript for the desktop interface and Rust for the timer, settings, and platform integrations. Windows desktop behavior was tested with WebView2. The Rust backend was type-checked for Apple Silicon, and the native app still needs verification on a Mac. See the [implementation and verification notes](IMPLEMENTATION_PLAN.md).

[Product requirements](REQUIREMENTS.md) · [Architecture](ARCHITECTURE.md)

## License

Nudgi is released under the [MIT License](LICENSE).
