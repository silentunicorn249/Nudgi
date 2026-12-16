# Smart Pomodoro requirements

Smart Pomodoro automatically tracks the interval until the next break reminder.

## First release

This section describes the baseline. The approved enhancements below change when the return prompt appears and add ways to control the timer.

### Startup and background operation

- Use the same reminder rules on Windows and macOS. Check which signals each computer permits independently.
- Enable silent launch at sign-in by default where permitted. Let the user disable it in settings.
- Begin the work countdown automatically when the app launches, whether at sign-in or when opened manually.
- Closing the main window hides it and keeps the timer and reminders running. Quit from the Windows system tray or macOS menu bar stops the app until its next launch.

### Work and break timing

- Offer a break after 25 minutes of computer use by default. Let the user adjust the work interval and the default 5-minute break separately.
- Start the break countdown when the user selects **Start break** on the reminder. Count the full break from that moment.
- Keep one break deadline across app switches and permission changes. The first release does not identify or track the active application or window.
- Offer a 5-minute snooze when a break is due.
- At the end of the break, play one soft chime and show one small prompt above ordinary windows. Leave keyboard focus in the current app. Wait quietly until the user selects **Resume work**, then begin a fresh work interval.

### Returning after inactivity

- While counting work time on an unlocked computer, use the time since the last input where available. After at least 10 minutes without input, ask “Were you away?” once when input resumes or the work interval ends, whichever comes first. If the interval ends first, leave the question visible quietly.
- If the user was away, count the gap as a break and start a fresh interval on return. If they were working, include the entire gap and offer a break immediately if due.
- If idle timing is unavailable, use elapsed time. Keep any available sign-in and unlock signals. Combine overlapping events for the same return into one prompt.

## TBD enhancements

**Requirements approved on 16 December 2026.** All five enhancements await implementation and verification. Configurable timing applies across them. See the [enhancement brief](https://chatgpt.com/space/page_c76f060a81f08191b13bbcbcdf161e44) and [proposed commit sequence](IMPLEMENTATION_PLAN.md). Move each completed behavior into the first release section once verified.

- **Configurable timing (agreed for the enhancements).** Let users adjust all timer durations and activity thresholds. Defaults include 25 minutes of work, 5 minutes of rest, 10 minutes of inactivity during work, 1 minute of continuous activity for detection and repeat questions, and a 30-second allowance for pauses within that minute. Give each work extension its own setting and show its chosen duration in the corresponding button label and countdown.
  - **Before a break**, the extension on **Time for a break** defaults to 5 minutes.
  - **During a break**, the extension on **I see that you are currently working** defaults to 1 minute.
- **Return detection during and after breaks (behavior agreed).** Monitor activity from the start of a break. After the configured period of continuous work, show “I see that you are currently working” whether the user continued working immediately or resumed after a short pause. With default settings, typing for 20 seconds, reading for 20 seconds and typing for 20 seconds counts as one minute. Pauses of up to 30 seconds count toward continuous activity. A longer pause resets the activity counter, which starts again on the next input. Apply this rule to repeat questions too. Offer three buttons together.
  - **Continue the break** keeps the original break deadline. Ask again after another period of continuous work.
  - **Start another working session** ends the break and starts a fresh work interval.
  - **Add 1 minute to working session** grants the configured extension. When it ends, show the break reminder again. Selecting **Start break** starts a fresh, full break from that moment, using the configured duration (five minutes by default).

  **When the scheduled break ends**, show one “Are you back?” prompt above ordinary windows, even if the main window is hidden. Use the first applicable rule below.
  1. If “I see that you are currently working” is unanswered, immediately replace it in the same window.
  2. If activity detection is unavailable, show “Are you back?” immediately when the break ends.
  3. Otherwise, show it on the first detected activity after the break.

  Leave the prompt visible quietly until answered. Start a fresh work interval only after confirmation. If the user answers **No**, ask again after the configured period of continuous work (one minute by default). Time spent away does not trigger a repeat question. Keep **Resume work** available for silent reading or when activity detection is unavailable.

- **Work and break controls.** Support pause, resume, reset and skip for both phases.
  - **Reset** restores the full duration in Settings for the current phase, even after a one-time clock edit. With default settings, Reset restores 25 minutes during work and 5 minutes during a break. If the timer was paused, it stays paused at the restored duration until the user selects **Resume**.
  - **Skip work** ends the current work session and immediately starts a full break using the configured duration. Skip the “Time for a break” reminder. Start monitoring activity as soon as the break begins.
  - **Skip break** confirms the user is back. End the break and immediately start a full work session using the configured duration. Dismiss any pending break activity prompt and skip “Are you back?”
  - **Pause** freezes the remaining work or break time. Keep activity detection running where available. Count only activity since the pause began. After one minute of continuous activity by default, offer to resume the paused timer. Use the same configurable activity threshold and allowance for short gaps as break detection. Leave an unanswered reminder visible quietly. Activity alone never restarts the countdown.
  - **Resume** continues the same phase from the time left on the paused clock.
  - **Stay paused** dismisses the reminder and keeps the countdown frozen. Start counting activity again from that choice. Ask again after another full period of continuous activity (one minute by default), using the same rule for short gaps. Repeat this each time the user chooses **Stay paused**.
  - **Paused break shortcut.** Also offer **Start a new work session** with the same effect as **Skip break**.
- **Duration edits and dial (behavior agreed).** During work or a break, click the displayed time to type a value or press and drag the ring. Both methods change only the time remaining in the current session. Keep the digits and dial in sync as the countdown continues. Saved defaults and future sessions stay unchanged.

  For example, entering 2:00 after 10 minutes of work gives two more minutes before the reminder. The next full work session still lasts 25 minutes with default settings. Setting a running break to 2:00 likewise gives two more minutes of rest, with the ring moving throughout.
  - **Settings changes (agreed).** Save the new default for future sessions of that type. If the new total exceeds elapsed time in the matching session, apply it immediately. Subtract time already counted, excluding pauses, and update the countdown and dial together. A paused timer stays paused. Changing one phase’s duration leaves the other phase alone.
  - **New duration at or below elapsed time.** If the new total is equal to or shorter than the time already counted, apply it to the next session of that type. Preserve the current session’s countdown, dial scale and running or paused state. Saving the setting alone triggers no reminder or chime. An explicit Reset still uses the saved default.
  - **Examples.** After 10 minutes of work, changing the work duration from 25 to 40 minutes leaves 30 minutes. After 2 minutes of rest, changing the break from 5 to 3 minutes leaves 1 minute and the ring shows one third remaining.
  - **Deferred change example.** After 10 minutes of a 25-minute work session, saving a 2-minute default leaves 15 minutes on the clock and 15/25 of the ring. The next work session starts at 2:00.
- **Chimes and reminders.** Play one chime each time a new “Time for a break” reminder appears, including after either work extension. Keep the existing soft chime at scheduled break completion, even when the return question waits for input. Showing the same reminder in both windows or leaving it unanswered must not repeat the chime. Manual skips, activity questions and pause reminders are silent. Leave keyboard focus in the current app.
- **Window design (scope and controls agreed).** Replace the OS title bar with a custom header on both the main window and the reminder on Windows and macOS.
  - **Main window.** Show only **Minimize** and **Close** as window controls. Closing hides the app and keeps the timer running. Quit remains available from the system tray or menu bar.
  - **Layout.** Keep the main window resizable and place the two buttons on the right on Windows and the left on macOS. Let users drag either window by its heading. Keep the reminder above ordinary windows with no window controls.

## Deferred beyond the first release

### Active application tracking

A future release could use a switch into a chosen work app as extra context for a reminder. Revisit this if users report missed reminders that idle timing, session events, the clock, and user confirmation cannot address.

Evaluate permissions and privacy on both platforms. Compare missed and unnecessary reminders against the elapsed-time fallback. Include both cases below.

- Someone leaves VS Code open throughout a break and returns to the same window.
- Someone works continuously while switching between a browser and VS Code.

An app switch alone cannot establish that a break occurred.

## Supporting documents

- [Architecture decisions](ARCHITECTURE.md)
- [Original behavior plan](https://chatgpt.com/space/page_0c2f9d3c34648191961a9cff0e314f92) documents the earlier flow. Use this file for the current work and break rules.
- [Desktop stack comparison and native API research](https://chatgpt.com/space/page_f00c4d11cc4081918fea8ba59929069a)
