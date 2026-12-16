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

## Integration checks

- Run the Rust workspace tests and the TypeScript production build. Check the Rust backend independently for Apple Silicon. Use the native app on each supported OS for window behavior and sound.
- Use isolated settings for a short work → extension → break → early activity → return cycle. Confirm that only an explicit response restarts work after a scheduled break.
- Check both signal availability and elapsed-time fallback. Repeat after suspend and unlock, and with the main window hidden. A real managed-device test is separate from simulating missing input signals.
- Keep active application tracking deferred. No app identity or input content is needed.
