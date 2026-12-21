# Nudgi shortcuts and mini timer

Each phase is a separate commit with tests and documentation. The extension reset fix is already separate in `fe50d87`.

1. **Preferences and timer commands.** Define defaults, validate incremental settings changes, map reminder choices and enforce control availability. Test migration, rejected saves, both extensions, paused and expired phases, and stale questions. Document shortcut rules and settings.

2. **Shared floating window.** Reuse the reminder webview and timer events. Add the translucent dial, click and drag handling, saved placement, display recovery and silent returns. Test visibility changes, expired delays, replacement questions and monitor fallback. Document the lifecycle.

3. **Desktop keyboard integration.** Register global keys and synchronize reminder keys with visible choices. Route one press to one action, focus the main window when required and isolate registration failures. Test routing, hidden prompts, conflicts and rebinding. Document the native integration.

4. **Settings and hints.** Add key capture and disabling, warning messages, the reminder delay and hint preference. Show current shortcuts on both sets of reminder buttons. Test editing, drafts, labels and disabled keys. Update the user guide and desktop smoke tests.

Run the frontend tests, production build, Rust formatting and locked workspace tests. Verify native behavior where available. Record any remaining Windows or macOS checks explicitly.
