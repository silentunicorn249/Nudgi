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
const { dialClicks } = await vite.ssrLoadModule("/src/mini.ts");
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
  for (const prompt of ["takeBreak", "away", "resumePaused", "breakActivity", "breakComplete"]) {
    for (const choice of describePrompt({ prompt, settings: {}, phase: "break" }).choices)
      assert.ok(shortcutHint(choice.action, prefs, []), choice.action);
  }
});

test("mini dial uses the remaining system interval and treats late clicks separately", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const actions = [];
  const clicks = dialClicks(() => actions.push("toggle"), () => actions.push("open"));
  clicks.press();
  await clicks.click(1, true, async () => 500 - 80);
  t.mock.timers.tick(419);
  assert.deepEqual(actions, []);
  t.mock.timers.tick(1);
  assert.deepEqual(actions, ["toggle"]);
  clicks.press();
  await clicks.click(2, true, async () => 650);
  t.mock.timers.tick(650);
  assert.deepEqual(actions, ["toggle", "toggle"]);
  clicks.click(0, true);
  assert.equal(actions.length, 3);
});

test("second press reserves a double-click until release and drag cancels it", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const actions = [];
  const clicks = dialClicks(() => actions.push("toggle"), () => actions.push("open"));
  for (const enabled of [true, false]) {
    clicks.press();
    await clicks.click(1, enabled, async () => 500);
    t.mock.timers.tick(480);
    clicks.press();
    t.mock.timers.tick(100);
    clicks.click(2, enabled);
  }
  clicks.press();
  await clicks.click(1, true, async () => 500 - 80);
  clicks.press();
  clicks.cancel();
  t.mock.timers.tick(500);
  assert.deepEqual(actions, ["open", "open"]);
  assert.equal(names.hide, "Show or hide main window");
});

test("a late system preference response cannot toggle after cancellation", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const clicks = dialClicks(() => assert.fail("stale toggle"), () => assert.fail("unexpected open"));
  clicks.press();
  const reading = clicks.click(1, true, async () => 350);
  clicks.cancel();
  await reading;
  t.mock.timers.tick(500);
});

test("theme toggle follows the displayed color and supports returning to System", () => {
  assert.equal(nextTheme("system", true, false), "light");
  assert.equal(nextTheme("system", false, false), "dark");
  assert.equal(nextTheme("light", true, false), "dark");
  assert.equal(nextTheme("dark", false, true), "system");
  assert.equal(effectiveTheme("dark", false), "dark");
  assert.equal(effectiveTheme("system", false), "light");
});
