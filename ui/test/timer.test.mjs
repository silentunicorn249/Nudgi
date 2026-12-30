import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false,
  root: fileURLToPath(new URL("../", import.meta.url)),
  server: { middlewareMode: true, hmr: false },
});
after(() => vite.close());

const { formatTime, moveAlongRing, parseTime, ringPosition, secondsAlongRing, startAlongRing } = await vite.ssrLoadModule("/src/duration.ts");
const { shortcutChanges, shortcutHint, displayKeys, names } = await vite.ssrLoadModule("/src/shortcuts.ts");
const { effectiveTheme, nextTheme } = await vite.ssrLoadModule("/src/preferences.ts");
const { bindMiniControls } = await vite.ssrLoadModule("/src/mini.ts");
const { describePrompt, timerLabel } = await vite.ssrLoadModule("/src/model.ts");

test("reads minutes, minutes and seconds, or hours without exceeding the timer limit", () => {
  assert.equal(parseTime("2"), 120);
  assert.equal(parseTime("2:00"), 120);
  assert.equal(parseTime(" 0:30 "), 30);
  assert.equal(parseTime("1:01:02"), 3662);
  assert.equal(parseTime("24:00:00"), 86_400);
  assert.equal(formatTime(3601), "1:00:01");
  assert.equal(formatTime(5), "00:05");
  for (const invalid of ["", "0", "00:00", ":30", "0:60", "-1", "2.5", "24:00:01"]) {
    assert.equal(parseTime(invalid), null, invalid);
  }
});

test("maps the drag to the countdown scale and handles crossing twelve o'clock", () => {
  assert.equal(ringPosition(0, -1), 0);
  assert.equal(ringPosition(1, 0), 0.25);
  assert.equal(ringPosition(0, 1), 0.5);
  assert.equal(ringPosition(-1, 0), 0.75);
  assert.equal(startAlongRing(0.01, 1), 1);
  assert.equal(startAlongRing(0.01, 0), 0.01);
  assert.equal(moveAlongRing(0.98, 0.98, 0.04), 1);
  assert.equal(moveAlongRing(0.02, 0.02, 0.96), 0);
  assert.equal(secondsAlongRing(0.4, 300), 120);
  assert.equal(secondsAlongRing(0, 300), 1);
});

test("shows the independent extension lengths and three break activity choices", () => {
  const settings = { breakMinutes: 5, beforeBreakExtensionMinutes: 9, duringBreakExtensionMinutes: 1 };
  const due = describePrompt({ prompt: "takeBreak", settings });
  assert.equal(due.description, "Your break lasts 5 minutes.");
  assert.deepEqual(due.choices[1], { action: "snooze", label: "In 9 minutes" });
  const activity = describePrompt({ prompt: "breakActivity", settings });
  assert.deepEqual(activity.choices, [
    { action: "continueBreak", label: "Continue the break" },
    { action: "startWork", label: "Start another working session" },
    { action: "extendWork", label: "Add 1 minute to working session" },
  ]);
  const longer = describePrompt({ prompt: "breakActivity", settings: { ...settings, duringBreakExtensionMinutes: 2 } });
  assert.equal(longer.choices[2].label, "Add 2 minutes to working session");
});

test("shows the extension summary using active whole minutes", () => {
  const status = {
    prompt: "takeBreak",
    settings: { breakMinutes: 5, beforeBreakExtensionMinutes: 5 },
    extensionCount: 2,
    activeWorkSeconds: 2 * 60 * 60 + 59,
  };
  assert.match(describePrompt(status).description, /extended this work session 2 times/);
  assert.match(describePrompt(status).description, /continuously for 120 minutes/);
});

test("offers fresh work after inactivity without assuming an absence in clock mode", () => {
  const settings = { beforeBreakExtensionMinutes: 1 };
  const status = { prompt: "breakChoice", settings, inactiveMinutes: 7 };
  const choice = describePrompt(status);
  assert.equal(choice.description, "You were inactive for 7 minutes.");
  assert.deepEqual(choice.choices, [
    { action: "startWork", label: "Start work session" },
    { action: "takeBreak", label: "Start break" },
    { action: "snooze", label: "In 1 minute" },
  ]);
  const fallback = describePrompt({ ...status, inactiveMinutes: null });
  assert.equal(fallback.title, "Already took a break?");
  assert.doesNotMatch(fallback.description, /inactive|away/i);
  assert.deepEqual(fallback.choices, choice.choices);
  assert.equal(describePrompt({ ...status, locked: true }), null);
});

test("distinguishes waiting for a return from a paused timer", () => {
  assert.equal(timerLabel({ phase: "break", paused: true }), "Break paused");
  assert.equal(timerLabel({ phase: "break", awaitingReturn: true }), "Break complete");
  assert.equal(describePrompt({ prompt: "breakComplete" }).title, "Are you back?");
  assert.equal(describePrompt({ prompt: "resumePaused", phase: "working" }).choices.length, 2);
  assert.equal(describePrompt({ prompt: "resumePaused", phase: "break" }).choices[2].action, "startWork");
  assert.equal(describePrompt({ prompt: "breakComplete", locked: true }), null);
});

const shortcuts = {
  showHints: true, delayMinutes: 1,
  bindings: { toggle: "Ctrl+Shift+T", extend: "Ctrl+Shift+E", work: "Alt+W", pause: "Alt+P", stay: "" },
};

test("shortcut drafts send only changed actions and keep disabled entries explicit", () => {
  assert.equal(shortcutChanges(shortcuts, structuredClone(shortcuts)), undefined);
  const draft = structuredClone(shortcuts);
  draft.bindings.toggle = "";
  draft.showHints = false;
  draft.delayMinutes = 4;
  assert.deepEqual(shortcutChanges(shortcuts, draft), { bindings: { toggle: "" }, showHints: false, delayMinutes: 4 });
  assert.equal(shortcuts.bindings.toggle, "Ctrl+Shift+T");
});

test("hints share extension and work bindings and respect visibility and conflicts", () => {
  for (const action of ["snooze", "extendWork"]) {
    assert.equal(shortcutHint(action, shortcuts, []), "Ctrl+Shift+E");
    assert.equal(shortcutHint(action, shortcuts, ["extend"]), "");
  }
  for (const action of ["resumeWork", "startWork"]) assert.equal(shortcutHint(action, shortcuts, []), "Alt+W");
  assert.equal(shortcutHint("stayPaused", shortcuts, []), "");
  assert.equal(shortcutHint("resumeTimer", { ...shortcuts, showHints: false }, []), "");
  assert.equal(displayKeys("Ctrl+Shift+T", true), "⌃⇧T");
  assert.equal(displayKeys("Super+5", false), "Win+5");
});

test("every visible reminder choice maps to a configurable action", () => {
  const prefs = { ...shortcuts, bindings: names };
  for (const prompt of ["takeBreak", "breakChoice", "away", "resumePaused", "breakActivity", "breakComplete"]) {
    for (const choice of describePrompt({ prompt, settings: {}, phase: "break" }).choices)
      assert.ok(shortcutHint(choice.action, prefs, []), choice.action);
  }
});

function miniControls() {
  const actions = [];
  const dial = Object.assign(new EventTarget(), {
    dataset: { canToggle: "true" },
    setPointerCapture() {},
    releasePointerCapture() {},
  });
  const expand = new EventTarget();
  bindMiniControls(dial, expand, () => actions.push("move"), () => actions.push("toggle"), () => actions.push("open"));
  return { dial, expand, actions };
}

test("mini dial toggles synchronously and only the expand button opens the window", () => {
  const { dial, expand, actions } = miniControls();
  dial.dispatchEvent(Object.assign(new Event("click"), { detail: 1 }));
  assert.deepEqual(actions, ["toggle"]);
  dial.dispatchEvent(Object.assign(new Event("click"), { detail: 2 }));
  dial.dispatchEvent(new Event("dblclick"));
  assert.deepEqual(actions, ["toggle", "toggle"]);
  dial.dataset.canToggle = "false";
  dial.dispatchEvent(new Event("click"));
  expand.dispatchEvent(new Event("click"));
  assert.deepEqual(actions, ["toggle", "toggle", "open"]);
  assert.equal(names.hide, "Show or hide main window");
});

test("dragging suppresses the release click and leaves keyboard activation available", () => {
  const { dial, actions } = miniControls();
  const pointer = { button: 0, buttons: 1, isPrimary: true, pointerId: 1, clientX: 0, clientY: 0 };
  dial.dispatchEvent(Object.assign(new Event("pointerdown"), pointer));
  dial.dispatchEvent(Object.assign(new Event("pointermove"), pointer, { clientX: 5 }));
  dial.dispatchEvent(Object.assign(new Event("click"), { detail: 1 }));
  assert.deepEqual(actions, ["move"]);
  dial.dispatchEvent(Object.assign(new Event("click"), { detail: 0 }));
  assert.deepEqual(actions, ["move", "toggle"]);
});

test("theme toggle follows the displayed color and supports returning to System", () => {
  assert.equal(nextTheme("system", true, false), "light");
  assert.equal(nextTheme("system", false, false), "dark");
  assert.equal(nextTheme("light", true, false), "dark");
  assert.equal(nextTheme("dark", false, true), "system");
  assert.equal(effectiveTheme("dark", false), "dark");
  assert.equal(effectiveTheme("system", false), "light");
});
