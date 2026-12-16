# Smart Pomodoro implementation plan

The [approved requirements](REQUIREMENTS.md) define the user experience. Keep the [Rust and Tauri boundary](ARCHITECTURE.md) intact. Each group below includes its tests and documentation. A commit that introduces a new action should keep its callers compatible until the UI is ready.

## Commit sequence

1. **Replace both title bars.** Add draggable headers, platform-specific button placement, and narrowly scoped window permissions. Check keyboard access, resize, minimize, close to tray, reopen, and a reminder that stays above other apps without taking focus. This change can proceed independently of the timer.
2. **Unify session timing and the dial.** Give the running session its own duration and remaining time. Preserve elapsed work or rest when applying a longer total. Keep both values intact when the saved total is at or below elapsed time. Test 10 minutes into a 25-minute session with new totals of 2, 10 and 40 minutes. Verify that shortening a break from 5 to 3 minutes after 2 minutes leaves 1 minute and a third of the ring.
3. **Detect sustained activity and return.** Use the existing platform signals. Check typing from the start of a break, returning early, 30- and 31-second gaps, repeated questions, a pending question at expiry, missing signals, and lock or sleep transitions. Keep the existing work inactivity question separate.
4. **Connect timer controls and settings.** Expose the new actions through the runtime and Tauri command layer. Validate controls against the session and answers against the reminder. Cover old settings files, independent extensions, rejected writes, stale actions, reset while paused, both skip directions and repeat reminders after Stay paused.
5. **Render the controls, editor and prompts.** Wire the main window and reminder to the same state. Verify typed and dragged edits, cancellation, countdown updates, settings drafts, dynamic extension labels and three-button prompts in a compact window. Check that a one-time edit leaves saved settings unchanged.
6. **Deliver chimes once per event.** Verify both extension paths, an unanswered reminder, an activity question replaced at break expiry, a delayed return and a manual skip. Scheduled break completion can precede the return question. Two open windows must not duplicate the sound.

Keep tightly coupled changes together when splitting them would break the build. Verify each group against the approved behavior before removing its TBD entry.

## Verification record

On 16 December 2026, the two engine steps above landed together because work, breaks and extensions share a clock and activity state. A separate correction covered an input just before the unlock notification.

| Check | Result |
| --- | --- |
| Windows GNU Rust workspace | 47 tests passed, including 35 engine, 10 runtime and 2 platform tests |
| Frontend | Four tests passed and the TypeScript and Vite production build completed |
| Windows desktop | Verified a running WebView2 app with isolated settings, both skip directions, pause and reset, typed and dragged edits, settings changes, a new reminder after an extension, background break completion and manual return |
| Window behavior | Verified minimize, hide, topmost reminder and foreground focus preservation on Windows. Browser checks covered control placement and the compact three-button layout |
| Apple Silicon | Checked the three Rust backend crates for the macOS target. Native app execution requires a Mac |

The Windows development build embeds the frontend with the Tauri custom protocol. It leaves startup registration alone. This machine required the Rust GNU toolchain's bundled linker and a local MinGW helper directory for the resource compiler. The build used process-specific environment variables.

Real keyboard and mouse return signals, audible playback, sign-in registration, sleep and managed-device policies still need device checks. Automated tests exercise the timing and chime decisions using controlled observations.

## Repeatable integration checks

- At minimum, default and wide window sizes, check that both title bars span the window. Hover at the top-right pixel on Windows or top-left pixel on macOS. The Close button should highlight there, including after scrolling Settings. Check that timer and Settings cards retain their margins.
- With classic OS scrollbars enabled, open and close Settings at 400×540, 520×560 and 770×590. The dial center should stay at 200, 260 and 385 pixels respectively. Check for a hidden scrollbar with no reserved gutter, constant header and card widths, and unchanged reminder layout. Use the wheel and keyboard to reach **Save changes** and check that the header stays visible.
- Run the Rust workspace tests and the TypeScript production build. Check the Rust backend independently for Apple Silicon. Use the native app on each supported OS for window behavior and sound.
- Use isolated settings for a short work → extension → break → early activity → return cycle. Confirm that only an explicit response restarts work after a scheduled break.
- Check both signal availability and elapsed-time fallback. Repeat after suspend and unlock, and with the main window hidden. A real managed-device test is separate from simulating missing input signals.
- Keep active application tracking deferred. No app identity or input content is needed.
