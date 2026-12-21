# Nudgi shortcuts and mini timer

Each phase is a separate commit with tests and documentation. The extension reset fix is already separate in `fe50d87`.

1. **Preferences and timer commands.** Define defaults, validate incremental settings changes, map reminder choices and enforce control availability. Test migration, rejected saves, both extensions, paused and expired phases, and stale questions. Document shortcut rules and settings.

2. **Shared floating window.** Reuse the reminder webview and timer events. Add the translucent dial, click and drag handling, saved placement, display recovery and silent returns. Test visibility changes, expired delays, replacement questions and monitor fallback. Document the lifecycle.

3. **Desktop keyboard integration.** Register global keys and synchronize reminder keys with visible choices. Route one press to one action, focus the main window when required and isolate registration failures. Test routing, hidden prompts, conflicts and rebinding. Document the native integration.

4. **Settings and hints.** Add modifier and key selectors, disabling, warning messages, the reminder delay and hint preference. Show current shortcuts on both sets of reminder buttons. Test editing, drafts, labels and disabled keys. Update the user guide and desktop smoke tests.

## Verification on Windows

- The locked workspace suite passed 58 Rust tests with the GNU toolchain. The frontend passed seven tests and the production build. Rust formatting passed.
- In an isolated Windows app, synthetic hotkey messages toggled the dial, hid the main window, extended work, paused, skipped and reset. Hiding a reminder a second time restarted the one-minute return. The app used a temporary profile and a separate identifier.
- Edge rendering checks with simulated timer events covered light and dark themes, all five reminder layouts, long custom hints, click versus drag, and a rejected shortcut edit. The face measured 75% opacity with transparent corners.
- Still to check on real hardware are physical keyboard conflicts, monitor disconnection and reconnection, and macOS behavior. See the [desktop checks](CONTRIBUTING.md#floating-timer-checks).
