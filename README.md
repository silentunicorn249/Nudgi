<p align="center">
  <img src="src-tauri/icons/icon.png" width="80" height="80" alt="">
</p>

<h1 align="center">Nudgi</h1>

<p align="center">
  <a href="https://github.com/silentunicorn249/Nudgi/releases/download/v0.1.1/Nudgi_0.1.1_x64-setup.exe"><img src="https://img.shields.io/badge/Download-Windows%20installer-2f6f4e?style=for-the-badge" alt="Download Nudgi for Windows"></a>
  <a href="https://github.com/silentunicorn249/Nudgi/releases/download/v0.1.1/Nudgi_0.1.1_x64-setup.exe.sha256"><img src="https://img.shields.io/badge/SHA--256-checksum-6b7280?style=for-the-badge" alt="Download the Windows installer checksum"></a>
  <img src="https://img.shields.io/badge/version-0.1.1-8b5cf6?style=for-the-badge" alt="Nudgi version 0.1.1">
</p>

<p align="center">
  <strong>A Pomodoro timer that asks before counting quiet time as a break.</strong><br>
  Windows system tray · macOS menu bar · MIT license
</p>

<p align="center">
  <a href="#run-from-source">Run from source</a> ·
  <a href="docs/install-windows.md">Install on Windows</a> ·
  <a href="#timer-controls">Timer controls</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <img src="docs/screenshots/demo.gif" width="640" alt="Nudgi starts automatically. Set the timer to 15 minutes. After 10 quiet minutes, choosing I was away starts a fresh 25 minutes. I was working leaves 5 minutes. Start a break, then resume when ready.">
</p>

## Reading or taking a break?

You have 15 minutes left in a focus session. You spend 10 minutes reading documentation without touching the keyboard or mouse. To your computer, that looks just like stepping away to make coffee.

Nudgi asks **“Were you away?”** when you return before the timer runs out.

| Your answer | What happens |
| --- | --- |
| **I was working** | Reading counts toward your focus session. You have 5 minutes left. |
| **I was away** | The gap counts as a break. You start a fresh 25-minute session. |

The default threshold is 10 minutes. You can change it in Settings.

**Privacy.** Nudgi asks the operating system how long it has been since the last input. It doesn’t record what you type or track which apps you use. If idle timing is unavailable, the timer uses elapsed time.

## Run from source

The desktop app has been tested on 64-bit Windows (x64) with WebView2. The Rust backend has also been type-checked for Apple Silicon.

Install Node.js 22.12 or later, Rust and the [Tauri prerequisites for your OS](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/silentunicorn249/Nudgi.git
cd Nudgi
npm ci
npm run tauri dev
```

The countdown starts on launch. Close the window to keep the timer running in the background. Reopen it from the system tray or menu bar, or choose **Quit** there to stop it.

For the Windows installer and update commands, see [Install or update Nudgi on Windows](docs/install-windows.md). To create an app bundle on macOS, run `npm run tauri build` on a Mac. Packaged builds support launch at sign-in where OS policy permits it.

## Timer controls

<p align="center">
  <img src="docs/screenshots/timer-light.png" width="46%" alt="Light mode with a focus countdown and timer controls">
  <img src="docs/screenshots/timer-dark.png" width="46%" alt="Dark mode with a focus countdown and timer controls">
</p>

- **Adjust the time** by dragging the ring or clicking the countdown. Type minutes or a value like `2:30`. Press Enter to apply or Escape to cancel.
- **Pause, resume, reset or skip** with the controls beneath the dial. Reset preserves a pause. Skip starts the other session immediately.
- **Set your defaults** in **Settings → Timings**. Change work and break lengths, extensions and activity thresholds. Switch panels in the sidebar and save both together.
- **Switch themes** with the sun or moon at the top right of the timer. Shift-click it to follow your computer’s theme again.

<p align="center">
  <img src="docs/screenshots/break-reminder.png" width="360" alt="Break reminder offering Start break or In 5 minutes">
</p>

After 25 minutes by default, Nudgi chimes and offers a 5-minute break. You can start it or ask for more time. When the break ends, Nudgi chimes and waits for confirmation before starting work again. Choose **Resume work** if you return to read quietly.

**Already took a break?** If you step away without starting the timer, Nudgi offers **Start work session** alongside **Start break** and **In 5 minutes** once you’ve been inactive for a full break. Time away before work ends counts too, including time locked or asleep. If idle timing is unavailable, Nudgi uses the time the reminder has waited. The buttons change silently, and you choose when to start again.

## Keyboard shortcuts and mini timer

Use **Control + Shift** on Windows and macOS with these letters, even while another app has focus.

| Key | Action |
| --- | --- |
| T | Show or hide the floating timer |
| P | Pause or resume |
| S | Skip the current timer |
| R | Reset the active work, break or extension timer |
| H | Show or hide the main window |

Click the translucent dial to pause or resume immediately. Hover over the dial or Tab to it, then select the expand icon in the upper right to open the main window without affecting the timer. Drag it to move it. Nudgi remembers its position and visibility. The tray or menu bar can also show or hide it.

Reminders replace the dial. Use **B** to start a break, **E** to extend work, **C** to continue a break or **W** to start or resume work. Answer an inactivity question with **A** for away or **I** for working. Use **N** for No after a break, **P** to resume or **K** to stay paused. Use the same Control + Shift modifiers. Each reminder shows its available keys.

Hide an unanswered reminder with **Control + Shift + T**. It returns silently after one minute by default. Toggle again to see it sooner. If only the main window shows the question, an answer shortcut brings it forward and acts immediately.

**Settings → Keyboard mapping** lets you select modifiers and a letter or digit, or choose Disabled. Save changes to apply. Global keys can override other apps, including browser tab shortcuts. If the system rejects a combination, a warning appears beside it in Settings. Hide shortcut labels here or adjust the reminder delay in **Timings**.

## Contributing

A particularly useful first contribution is a [macOS smoke test](CONTRIBUTING.md#desktop-smoke-test). Bug reports and pull requests are welcome.

[Contributor guide](CONTRIBUTING.md) · [Requirements](REQUIREMENTS.md) · [Architecture](ARCHITECTURE.md) · [Verification notes](IMPLEMENTATION_PLAN.md) · [MIT License](LICENSE)
