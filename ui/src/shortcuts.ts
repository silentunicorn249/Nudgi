import type { PromptAction } from "./model";

export const names = {
  toggle: "Show or hide floating timer", pause: "Pause or resume", skip: "Skip timer",
  reset: "Reset timer", hide: "Show or hide main window", break: "Start break", extend: "Extend work",
  continue: "Continue break", work: "Start or resume work", away: "I was away",
  working: "I was working", no: "No, I’m not back", stay: "Stay paused",
};
export type Command = keyof typeof names;
export type Bindings = Record<Command, string>;
export interface Preferences {
  bindings: Bindings;
  delayMinutes: number;
  showHints: boolean;
}
export type ShortcutPatch = Partial<Omit<Preferences, "bindings">> & { bindings?: Partial<Bindings> };

const answers: Record<PromptAction, Command> = {
  wasAway: "away", wasWorking: "working", takeBreak: "break", snooze: "extend",
  continueBreak: "continue", startWork: "work", extendWork: "extend", resumeWork: "work",
  notBack: "no", resumeTimer: "pause", stayPaused: "stay",
};

export function shortcutHint(action: PromptAction, prefs: Preferences, issues: Command[]) {
  const key = answers[action];
  return prefs.showHints && !issues.includes(key) ? prefs.bindings[key] : "";
}

export function shortcutChanges(saved: Preferences, draft: Preferences): ShortcutPatch | undefined {
  const changes: ShortcutPatch = {};
  for (const key of Object.keys(names) as Command[]) {
    if (draft.bindings[key] !== saved.bindings[key]) (changes.bindings ??= {})[key] = draft.bindings[key];
  }
  if (draft.showHints !== saved.showHints) changes.showHints = draft.showHints;
  if (draft.delayMinutes !== saved.delayMinutes) changes.delayMinutes = draft.delayMinutes;
  return Object.keys(changes).length ? changes : undefined;
}

export function displayKeys(binding: string, mac: boolean) {
  return mac ? binding.replace("Ctrl", "⌃").replace("Alt", "⌥").replace("Shift", "⇧")
    .replace("Super", "⌘").replaceAll("+", "") : binding.replace("Super", "Win");
}
