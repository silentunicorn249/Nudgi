# Nudgi requirements

Nudgi is the product name for the Smart Pomodoro project. It automatically tracks the interval until the next break reminder.

## First release

### Appearance

- Use the Nudgi wordmark and apricot dot in both windows. Center the countdown inside the ring. Place the primary Pause or Resume button below it, with Reset and Skip on either side during a timed session.
- Use forest green on warm ivory in Light mode and peach on deep evergreen in Dark mode for primary buttons and the Focus ring. For extra work after choosing **In 5 minutes**, use soft mauve in Light and warm gold in Dark. Use blue for Break in Light and soft rose in Dark. Tint the track and label to match each phase, with a deeper mauve for legibility. Keep the countdown neutral.
- Use an apricot dial marker in Light mode and mint in Dark mode for all phases.
- Show a green cup in Light mode and a terracotta cup in Dark mode. Give the cup one brief wiggle when the break reminder appears, respecting the system’s reduced motion preference. Use a compact reminder window for short prompts and allow more height for illustrations or extra actions.
- Toggle Light and Dark from the top right of the main window. Shift-click the toggle to restore System. Default to System for new and existing settings files without a preference. Apply a saved choice to all three windows and keep it across launches. In System mode, follow appearance changes from the OS while the app is running.

### Startup and background operation

- Use the same reminder rules on Windows and macOS. Check which signals each computer permits independently.
- Enable silent launch at sign-in by default where permitted. Let the user disable it in settings.
- Begin the work countdown automatically when the app launches, whether at sign-in or when opened manually.
- Closing the main window hides it and keeps the timer and reminders running. Quit from the Windows system tray or macOS menu bar stops the app until its next launch.
- The main window and the floating window in reminder mode have draggable title bars that span the full window width, independent of the content padding. The resizable main window uses **Minimize** and **Close** as its window controls. The Close button reaches the top-right corner on Windows and the top-left corner on macOS. The reminder stays above ordinary windows with no window controls.
- Hide the main window’s scrollbar without reserving space for it. Omit the closing reminder note. Open Settings in a separate resizable window. Use a sidebar to switch between **Timings** and **Keyboard mapping**. Keep edits across panels and save both together.

### Work and break timing

- Offer a break after 25 minutes of computer use by default. Let the user adjust the work interval and the default 5-minute break separately.
- Start a full break when the user selects **Start break** on the reminder or **Skip work** on the timer.
- Keep one break deadline across app switches and permission changes. The first release does not identify or track the active application or window.
- Offer a configurable extension when a break is due. Play one soft chime at scheduled break completion. Wait for confirmation before starting work again.

### Returning after inactivity

- While counting work time on an unlocked computer, use the time since the last input where available. After at least 10 minutes without input, ask “Were you away?” once when input resumes or the work interval ends, whichever comes first. If the interval ends first, give the untimed break rule below priority. Otherwise leave the question visible quietly.
- If the user was away, count the gap as a break and start a fresh interval on return. If they were working, include the entire gap and offer a break immediately if due.
- If idle timing is unavailable, use elapsed time. Keep any available sign-in and unlock signals. Combine overlapping events for the same return into one prompt.

### Returning from an untimed break

- At the end of work or either extension, and while the break reminder is unanswered, offer **Already took a break?** once uninterrupted inactivity reaches the configured break duration. Count from the last keyboard or mouse input, including time before the deadline and time locked or asleep. Count overlaps once. With a five-minute break, leaving two minutes before work ends and returning three minutes later qualifies.
- Keep the choices available on return until answered. Show the measured inactivity in whole minutes. If idle timing is unavailable, use the time the reminder has waited unanswered and keep the wording neutral. Continue to count known lock and sleep intervals.
- Show **Start work session**, **Start break** and **In 5 minutes** together in both windows. Use the configured extension label and the existing work, break and extension shortcuts. Start a full work session or full break from the click, or grant the requested extension. Starting work directly is silent and skips the break timer and return question.
- If both inactivity rules apply at expiry, show only the three actions. Preserve a “Were you away?” question already on screen. **I was working** consumes that gap and shows the ordinary reminder if due. Only a new gap can change it.
- Chime once when either version of the reminder first appears, including after unlock if work ended while locked. Updating the reminder in place, showing another window or returning to an existing reminder is silent.

### Activity during and after breaks

- **Configurable timing.** Let users adjust all timer durations and activity thresholds. Defaults include 25 minutes of work, 5 minutes of rest, 10 minutes of inactivity during work, 1 minute of continuous activity for detection and repeat questions, and a 30-second allowance for pauses within that minute. Give each work extension its own setting and show its chosen duration in the corresponding button label and countdown.
  - **Before a break**, the extension on **Time for a break** defaults to 5 minutes.
  - **During a break**, the extension on **I see that you are currently working** defaults to 1 minute.
- **Return detection.** Monitor activity from the start of a break. After the configured period of continuous work, show “I see that you are currently working” whether the user continued working immediately or resumed after a short pause. With default settings, typing for 20 seconds, reading for 20 seconds and typing for 20 seconds counts as one minute. Pauses of up to 30 seconds between inputs count toward continuous activity. A longer pause resets the activity counter, which starts again on the next input. Apply this rule to repeat questions too. Offer three buttons together.
  - **Continue the break** keeps the original break deadline. Ask again after another period of continuous work.
  - **Start another working session** ends the break and starts a fresh work interval.
  - **Add 1 minute to working session** grants the configured extension. When it ends, show the break reminder again. Selecting **Start break** starts a fresh, full break from that moment, using the configured duration (five minutes by default).

  **When the scheduled break ends**, show one “Are you back?” prompt above ordinary windows, even if the main window is hidden. Use the first applicable rule below.
  1. If “I see that you are currently working” is unanswered, immediately replace it in the same window.
  2. If activity detection is unavailable, show “Are you back?” immediately when the break ends.
  3. Otherwise, show it on the first detected activity after the break.

  Leave the prompt visible quietly until answered unless temporarily hidden with the shortcut. Start a fresh work interval only after confirmation. If the user answers **No**, ask again after the configured period of continuous work (one minute by default). Time spent away does not trigger a repeat question. Keep **Resume work** available for silent reading or when activity detection is unavailable.

### Timer controls and duration edits

- **Work and break controls.** Support pause, resume, reset and skip for both phases.
  - **Reset** restores the full duration in Settings for the current phase, even after a one-time clock edit. With default settings, Reset restores 25 minutes during work and 5 minutes during a break. During either work extension, Reset restores the configured duration for that extension and keeps the timer in extra work. If the timer was paused, it stays paused at the restored duration until the user selects **Resume**.
  - **Skip work** ends the current work session and immediately starts a full break using the configured duration. Skip the “Time for a break” reminder. Start monitoring activity as soon as the break begins.
  - **Skip break** confirms the user is back. End the break and immediately start a full work session using the configured duration. Dismiss any pending break activity prompt and skip “Are you back?”
  - **Pause** freezes the remaining work or break time. Keep activity detection running where available. Count only activity since the pause began. After one minute of continuous activity by default, offer to resume the paused timer. Use the same configurable activity threshold and allowance for short gaps as break detection. Leave an unanswered reminder visible quietly. Activity alone never restarts the countdown.
  - **Resume** continues the same phase from the time left on the paused clock.
  - **Stay paused** dismisses the reminder and keeps the countdown frozen. Start counting activity again from that choice. Ask again after another full period of continuous activity (one minute by default), using the same rule for short gaps. Repeat this each time the user chooses **Stay paused**.
  - **Paused break shortcut.** Also offer **Start a new work session** with the same effect as **Skip break**.
- **Duration edits and dial.** During work or a break, click the displayed time to type a value or press and drag the ring. Both methods change only the time remaining in the current session. Keep the digits and dial in sync as the countdown continues. Saved defaults and future sessions stay unchanged.

  For example, entering 2:00 after 10 minutes of work gives two more minutes before the reminder. The next full work session still lasts 25 minutes with default settings. Setting a running break to 2:00 likewise gives two more minutes of rest, with the ring moving throughout.
  - **Settings changes (agreed).** Save the new default for future sessions of that type. If the new total exceeds elapsed time in the matching session, apply it immediately. Subtract time already counted, excluding pauses, and update the countdown and dial together. A paused timer stays paused. Changing one phase’s duration leaves the other phase alone.
  - **New duration at or below elapsed time.** If the new total is equal to or shorter than the time already counted, apply it to the next session of that type. Preserve the current session’s countdown, dial scale and running or paused state. Saving the setting alone triggers no reminder or chime. An explicit Reset still uses the saved default.
  - **Examples.** After 10 minutes of work, changing the work duration from 25 to 40 minutes leaves 30 minutes. After 2 minutes of rest, changing the break from 5 to 3 minutes leaves 1 minute and the ring shows one third remaining.
  - **Deferred change example.** After 10 minutes of a 25-minute work session, saving a 2-minute default leaves 15 minutes on the clock and 15/25 of the ring. The next work session starts at 2:00.
- **Chimes and reminders.** Play one chime each time a new “Time for a break” reminder appears, including after either work extension. Keep the existing soft chime at scheduled break completion, even when the return question waits for input. Showing the same reminder in both windows or leaving it unanswered must not repeat the chime. Manual skips, activity questions and pause reminders are silent. Leave keyboard focus in the current app.
- **Pending work prompt reminders.** Break offers and the “I see that you are currently working” prompt play one chime after each additional minute while unanswered. Return, away and paused-timer prompts stay quiet while waiting for input. Continue the work-prompt cadence while its window is hidden. Pause it while the computer is locked or asleep, resume after unlock and do not replay missed chimes. Stop immediately after an answer.
- **Extension summary.** After an extension, the next break prompt shows the number of accepted extensions and active continuous-work minutes in its description. Count extensions before and during breaks. Reset both values when a real break starts. Exclude paused time and break time, and round work minutes down.

## Desktop shortcuts and floating timer

- Enable the five global shortcuts on first launch on Windows and macOS. Use Control + Shift on both platforms. T toggles the floating window, P pauses or resumes, S skips, R resets, and H toggles the main window, restoring and focusing it when hidden or minimized. Keep the tray or menu bar available. Apply timer commands to work, either extension and breaks, including paused timers. Match the main controls at zero. Pause is unavailable, Skip can start a break after work or an extension, and only Reset among these three controls applies while waiting for the user to return after a break.
- Enable additional keys only for answers offered in a visible window. B starts a break, E grants the extension for the current question, C continues a break, W starts or resumes work, A answers “I was away”, I answers “I was working”, N answers “No” and K keeps the timer paused. P also resumes a paused timer. If only the main window shows the reminder, focus it and perform the selected answer in one press.
- Let users change or disable individual bindings. Warn about unavailable keys in Settings only. Keep other keys working. Show the current available keys beside reminder actions by default in both windows. A Settings switch hides the hints without disabling the keys.
- Share one always-on-top floating window between the mini timer and the existing reminder. Show the main dial with a 75% opaque face, solid text and ring, transparent surroundings and no header in timer mode. Click to pause or resume immediately. On hover or keyboard focus, show an expand button in the upper right that opens and focuses the main window without changing the timer. Drag to reposition. Start at the bottom right and remember position and visibility across launches. If the monitor disappears, temporarily use the active monitor and restore the saved position upon reconnection.
- A new reminder reveals the window and replaces the dial. Return to a visible dial after the answer. T temporarily hides the unanswered reminder. A second press reveals it early. Every hide restarts the configurable delay (1 minute by default). Return silently if still pending. An answer cancels the return and a replacement question appears immediately.

## TBD enhancements

None. The five enhancements approved on 16 December 2026 are implemented. See the [implementation and verification notes](IMPLEMENTATION_PLAN.md).

## Deferred beyond the first release

### Active application tracking

A future release could use a switch into a chosen work app as extra context for a reminder. Revisit this if users report missed reminders that idle timing, session events, the clock, and user confirmation cannot address.

Evaluate permissions and privacy on both platforms. Compare missed and unnecessary reminders against the elapsed-time fallback. Include both cases below.

- Someone leaves VS Code open throughout a break and returns to the same window.
- Someone works continuously while switching between a browser and VS Code.

An app switch alone cannot establish that a break occurred.

## Supporting documents

- [Architecture decisions](ARCHITECTURE.md)
