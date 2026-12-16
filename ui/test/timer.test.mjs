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
