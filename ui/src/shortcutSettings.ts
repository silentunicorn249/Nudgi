import { element } from "./dom";
import { displayKeys, names, shortcutChanges, type Command, type Preferences, type ShortcutPatch } from "./shortcuts";

const mac = navigator.userAgent.includes("Macintosh");
const modifiers = ["Ctrl", "Alt", "Shift", "Super"];
const combinations = Array.from({ length: 15 }, (_, i) =>
  modifiers.filter((_, bit) => (i + 1) & (1 << bit)).join("+"));

export function connectShortcutSettings() {
  const delay = element<HTMLInputElement>("reminder-delay");
  const hints = element<HTMLInputElement>("show-hints");
  const list = element("bindings");
  const rows = (Object.keys(names) as Command[]).map(command => {
    if (command === "break") {
      const heading = document.createElement("h3");
      heading.textContent = "Reminder actions";
      list.append(heading);
    }
    const row = document.createElement("div");
    row.className = "binding";
    const name = document.createElement("span");
    name.textContent = names[command];
    const mods = document.createElement("select");
    mods.setAttribute("aria-label", names[command] + " modifiers");
    mods.add(new Option("Disabled", ""));
    combinations.forEach(value => mods.add(new Option(displayKeys(value, mac), value)));
    const key = document.createElement("select");
    key.setAttribute("aria-label", names[command] + " key");
    for (const letter of "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789") key.add(new Option(letter, letter));
    mods.addEventListener("input", () => { key.disabled = !mods.value; });
    const issue = document.createElement("small");
    issue.className = "message warning";
    issue.hidden = true;
    issue.textContent = "Shortcut unavailable. Choose another combination.";
    row.append(name, mods, key, issue);
    list.append(row);
    return { command, mods, key, issue };
  });

  function apply(prefs: Preferences, draft?: ShortcutPatch) {
    if (draft?.delayMinutes === undefined && delay.valueAsNumber !== prefs.delayMinutes)
      delay.value = String(prefs.delayMinutes);
    if (draft?.showHints === undefined) hints.checked = prefs.showHints;
    for (const { command, mods, key } of rows) {
      if (draft?.bindings?.[command] !== undefined) continue;
      const binding = prefs.bindings[command];
      const letters = binding.split("+");
      const selected = letters.pop();
      if (selected && key.value !== selected) key.value = selected;
      const prefix = letters.join("+");
      if (mods.value !== prefix) mods.value = prefix;
      if (key.disabled !== !binding) key.disabled = !binding;
    }
  }

  function changes(saved: Preferences) {
    const bindings = { ...saved.bindings };
    for (const { command, mods, key } of rows) {
      bindings[command] = mods.value ? mods.value + "+" + key.value : "";
    }
    return shortcutChanges(saved, { bindings, delayMinutes: delay.valueAsNumber, showHints: hints.checked });
  }

  function warnings(issues: Command[]) {
    for (const { command, issue } of rows) issue.hidden = !issues.includes(command);
  }
  return { apply, changes, warnings };
}
