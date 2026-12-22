# Contributing to Nudgi

Follow the [source setup](README.md#run-from-source) to run the desktop app. The timer needs the Tauri host. Opening the Vite page alone leaves it disconnected.

## Report a problem

[Open an issue](https://github.com/silentunicorn249/Nudgi/issues) with your OS version, app version or commit, steps to reproduce, expected behavior and actual behavior. For timing issues, include the configured intervals, whether activity detection was on, and any lock or sleep events. Remove personal details from screenshots.

## Desktop smoke test

A report from a Mac is especially welcome. Include the macOS version and whether you used Apple Silicon or Intel.

1. Launch Nudgi and check that the focus timer starts. Close the window and reopen it from the tray or menu bar. The timer should keep counting.
2. Click the countdown, enter `0:05` and press Enter. Switch to another app. Check that the reminder appears without taking keyboard focus.
3. Choose **Start break**. Set the break countdown to `0:05`. Listen for one chime at expiry and confirm that the timer waits for your return.
4. Choose **Resume work**, check that a fresh interval starts, then quit from the tray or menu bar.

## Floating timer checks

Use the tray toggle to show the dial. Click to pause and resume, drag without pausing, then restart and check visibility and position. Disconnect and reconnect a second display while the timer is visible. Check both themes against a busy background. Trigger a reminder, hide and restore it, then hide again. Only the last delay should count. Expect a silent return and a visible dial after answering.

## Keyboard checks

With another application focused, use Control + Shift with T, P, S, R and H. Try held keys and verify one action per press. Exercise E before and during a break. Confirm other applications regain reminder keys after answering or hiding both views. Leave the main window open behind another app and hide the floating reminder. The corresponding answer key should bring the main window forward and act once.

Use H with the modifiers to hide, show and restore a minimized main window. Click the floating dial and verify immediate pause and resume. Drag without toggling playback. Hover or Tab to reveal the expand button, then activate it. Verify the main window gains focus without changing playback.

Open Settings, edit Timings and switch to Keyboard mapping. Toggle the theme on the main window, confirm all windows update and verify the draft survives. Save and restart. Shift-click the theme button to follow the OS again.

Change a binding and disable another. Check that the saved values survive a restart. Try a duplicate and verify that the draft survives while the saved keys remain active. Test an unavailable combination and check for a warning in Settings only. Turn off hints and verify both windows still accept the shortcuts.

## Change the code

| Area | Start here |
| --- | --- |
| Timer rules and tests | [pomodoro-core](crates/pomodoro-core) |
| OS activity and session events | [pomodoro-platform](crates/pomodoro-platform) |
| Settings and state updates | [pomodoro-runtime](crates/pomodoro-runtime) |
| Windows, tray and commands | [Tauri host](src-tauri/src) |
| Interface and frontend tests | [ui](ui) |

Keep changes focused. Include a regression test for a bug fix, update relevant docs and describe any manual checks in the pull request. For interface changes, include light and dark screenshots when useful.

Run these checks from the repository root after `npm ci`.

```sh
npm test
npm run build
cargo test --workspace --locked
```

See the [requirements](REQUIREMENTS.md) for expected behavior and the [architecture](ARCHITECTURE.md) for implementation decisions.
