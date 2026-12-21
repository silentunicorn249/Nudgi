import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { connectShortcutSettings } from "./shortcutSettings";
import { shortcutHint, displayKeys, type Command, type ShortcutPatch } from "./shortcuts";
import { connectPanels, effectiveTheme, nextTheme } from "./preferences";
import { connectMini } from "./mini";
import { connectClock } from "./clock";
import { element, errorText, message } from "./dom";
import { describePrompt, type PromptAction, type Settings, type Status, type TimerAction } from "./model";
import "./style.css";

type NumericSetting = Exclude<keyof Settings, "autostart">;
type SettingsPatch = Partial<Settings & { shortcuts: ShortcutPatch }>;

const app = element("app");
const activityError = element("activity-error");
const settingsForm = element<HTMLFormElement>("settings");
const settingsFields = element<HTMLFieldSetElement>("settings-fields");
const settingsInputs: Record<NumericSetting, HTMLInputElement> = {
  workMinutes: element("work-minutes"),
  breakMinutes: element("break-minutes"),
  workInactivityMinutes: element("work-inactivity-minutes"),
  continuousActivitySeconds: element("continuous-activity-seconds"),
  activityPauseSeconds: element("activity-pause-seconds"),
  beforeBreakExtensionMinutes: element("before-break-extension-minutes"),
  duringBreakExtensionMinutes: element("during-break-extension-minutes"),
};
const numericSettings = Object.keys(settingsInputs) as NumericSetting[];
const autostartInput = element<HTMLInputElement>("autostart");
const saveButton = element<HTMLButtonElement>("save");
const saveMessage = element("save-message");
const startupIssue = element("startup-issue");
const themeButton = element<HTMLButtonElement>("theme");
const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

const reminderWindow = element("reminder-window");
const desktopWindow = isTauri() ? getCurrentWindow() : null;
const isReminder = desktopWindow?.label === "reminder";
const isSettings = desktopWindow?.label === "settings";
const isMain = !isReminder && !isSettings;
const preferences = element("preferences");
preferences.hidden = !isSettings;
if (isSettings) connectPanels(preferences);
const shortcutSettings = isSettings ? connectShortcutSettings() : null;
let issues: Command[] = [];
const updateMini = isReminder ? connectMini(
  () => void desktopWindow.startDragging().catch(error => message(activityError, errorText(error), true)),
  () => { if (status && !status.prompt) void controlTimer(status.paused ? "resume" : "pause", status.timerId); },
  () => void invoke("show_main").catch(error => message(activityError, errorText(error), true)),
) : null;
const promptMount = element(isReminder ? "reminder-content" : "main-reminder");
const clock = !isMain ? null : connectClock((action, timerId, seconds) => {
  void controlTimer(action, timerId, seconds);
});

const promptTemplate = element<HTMLTemplateElement>("prompt-template");
const promptCard = promptTemplate.content.querySelector("section")!.cloneNode(true) as HTMLElement;
const promptTitle = promptCard.querySelector<HTMLElement>(".prompt-title")!;
const promptBody = promptCard.querySelector<HTMLElement>(".prompt-body")!;
const promptError = promptCard.querySelector<HTMLElement>(".prompt-error")!;
const promptActions = promptCard.querySelector<HTMLElement>(".prompt-actions")!;
promptTitle.id = "prompt-heading";
promptTitle.setAttribute("aria-live", "polite");
promptCard.setAttribute("aria-labelledby", promptTitle.id);
promptMount.append(promptCard);
promptMount.hidden = true;
app.hidden = !isMain;
reminderWindow.hidden = !isReminder;

let status: Status | null = null;
let saving = false;
let acting = false;
let renderedPromptId: number | null = null;

function applyAppearance() {
  const preference = status?.appearance ?? "system";
  const theme = effectiveTheme(preference, systemDark.matches);
  const label = theme === "dark" ? "Switch to light mode" : "Switch to dark mode";
  themeButton.title = label + " · Shift-click to follow the system";
  themeButton.setAttribute("aria-label", label);
  const root = document.documentElement;
  if (root.dataset.theme !== theme) root.dataset.theme = theme;
}

systemDark.addEventListener("change", applyAppearance);
applyAppearance();

function connectWindowControls() {
  const nativeWindow = desktopWindow;
  if (!nativeWindow || isSettings) return;

  const windowError = isReminder ? promptError : activityError;
  function run(action: () => Promise<void>) {
    void action().catch((error) => message(windowError, errorText(error), true));
  }

  const heading = (isReminder ? reminderWindow : app).querySelector<HTMLElement>(".window-heading");
  if (heading) {
    heading.addEventListener("mousedown", (event) => {
      if (event.buttons !== 1) return;
      event.preventDefault();
      run(() => nativeWindow.startDragging());
    });
  }

  if (isReminder) return;

  element("open-settings").addEventListener("click", () => run(() => invoke("show_settings")));
  themeButton.addEventListener("click", event => run(async () => {
    if (!status || themeButton.disabled) return;
    const appearance = nextTheme(status.appearance, systemDark.matches, event.shiftKey);
    if (appearance === status.appearance) return;
    themeButton.disabled = true;
    message(activityError, null);
    try {
      receiveStatus(await invoke<Status>("save_settings", { settings: { appearance } }));
    } finally {
      themeButton.disabled = false;
    }
  }));
  const controls = element("window-controls");
  const close = element("window-close");
  if (navigator.userAgent.includes("Macintosh")) {
    element("main-header").prepend(controls);
    controls.prepend(close);
  }
  element("window-minimize").addEventListener("click", () => run(() => nativeWindow.minimize()));
  close.addEventListener("click", () => run(() => nativeWindow.hide()));
  controls.hidden = false;
}

function applySettings({ settings, shortcuts }: Status, draft: SettingsPatch = {}) {
  shortcutSettings?.apply(shortcuts, draft.shortcuts);
  for (const key of numericSettings) {
    if (key in draft) continue;
    const input = settingsInputs[key];
    const value = String(settings[key]);
    if (input.value !== value) input.value = value;
  }
  if (!("autostart" in draft)) autostartInput.checked = settings.autostart;
}

function settingsChanges(): SettingsPatch {
  if (!status) return {};

  const { settings } = status;
  const changes: SettingsPatch = {};
  const shortcuts = shortcutSettings?.changes(status.shortcuts);
  if (shortcuts) changes.shortcuts = shortcuts;
  for (const key of numericSettings) {
    const value = settingsInputs[key].valueAsNumber;
    if (value !== settings[key]) changes[key] = value;
  }
  if (autostartInput.checked !== settings.autostart) changes.autostart = autostartInput.checked;
  return changes;
}

function refreshSaveButton() {
  const hasChanges = Object.keys(settingsChanges()).length > 0;
  saveButton.disabled = !status || saving || !hasChanges;
  saveButton.textContent = saving ? "Saving…" : "Save changes";
  settingsFields.disabled = saving || !status;
}

function renderPrompt(next: Status) {
  const copy = describePrompt(next);
  promptMount.hidden = !copy;
  if (!copy) {
    renderedPromptId = null;
    return;
  }

  if (next.promptId !== renderedPromptId) {
    renderedPromptId = next.promptId;
    promptCard.dataset.prompt = next.prompt ?? "";
    promptTitle.textContent = copy.title;
    message(promptError, null);
    const buttons = copy.choices.map((choice, index) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = index === 0 ? "button button-primary" : "button button-secondary";
      button.addEventListener("click", () => void act(choice.action, next.promptId));
      return button;
    });
    promptActions.replaceChildren(...buttons);
    promptActions.dataset.choices = String(buttons.length);
  }

  const description = copy.description ?? "";
  if (promptBody.textContent !== description) promptBody.textContent = description;
  promptBody.hidden = !description;
  for (const [index, button] of Array.from(promptActions.children).entries()) {
    const { label, action } = copy.choices[index];
    const hint = displayKeys(shortcutHint(action, next.shortcuts, issues), navigator.userAgent.includes("Macintosh"));
    if (button.firstChild?.textContent !== label || (button.lastElementChild?.textContent ?? "") !== hint) {
      button.replaceChildren(document.createTextNode(label));
      if (hint) {
        const keys = document.createElement("kbd");
        keys.textContent = hint;
        button.append(keys);
      }
    }
    button.setAttribute("aria-disabled", String(acting));
  }
  promptCard.hidden = false;
  promptActions.hidden = false;
}

function receiveStatus(next: Status) {
  if (status && status.revision > next.revision) return;

  const draft = isSettings ? settingsChanges() : {};
  if (!status && isMain) themeButton.disabled = false;
  status = next;
  applyAppearance();
  if (!isSettings) {
    renderPrompt(next);
    updateMini?.(next, acting);
    clock?.update(next, acting);
    return;
  }

  applySettings(next, draft);
  const previousStartupIssue = startupIssue.hidden ? null : startupIssue.textContent;
  if (next.startupIssue !== previousStartupIssue) message(startupIssue, next.startupIssue);
  refreshSaveButton();
}

async function act(action: PromptAction, promptId: number) {
  if (!status || acting || renderedPromptId !== promptId) return;

  acting = true;
  message(promptError, null);
  receiveStatus(status);
  try {
    receiveStatus(await invoke<Status>("act", { action, promptId }));
  } catch (error) {
    if (renderedPromptId === promptId) message(promptError, errorText(error), true);
  } finally {
    acting = false;
    receiveStatus(status);
  }
}

async function controlTimer(action: TimerAction, timerId: number, secondsRemaining?: number) {
  if (!status || acting || status.locked || status.timerId !== timerId) return;

  acting = true;
  clock?.setError(null);
  receiveStatus(status);
  try {
    receiveStatus(await invoke<Status>("control_timer", { action, timerId, secondsRemaining }));
  } catch (error) {
    clock?.setError(errorText(error));
  } finally {
    acting = false;
    receiveStatus(status);
  }
}

async function saveSettings(event: SubmitEvent) {
  event.preventDefault();
  if (saving || !settingsForm.reportValidity()) return;

  const settings = settingsChanges();
  if (Object.keys(settings).length === 0) return;

  saving = true;
  message(saveMessage, null);
  refreshSaveButton();
  try {
    receiveStatus(await invoke<Status>("save_settings", { settings }));
    if (status) applySettings(status);
    message(saveMessage, "Settings saved.");
  } catch (error) {
    message(saveMessage, errorText(error), true);
  } finally {
    saving = false;
    refreshSaveButton();
  }
}

settingsForm.addEventListener("submit", (event) => void saveSettings(event));
settingsForm.addEventListener("input", () => {
  message(saveMessage, null);
  refreshSaveButton();
});

async function connect() {
  if (!desktopWindow) {
    message(activityError, "Open Nudgi in the desktop app to connect the timer.", true);
    return;
  }

  let connectionIssue = false;
  try {
    const unsubscribe = await listen<Status>("timer-state", ({ payload }) => {
      receiveStatus(payload);
      if (connectionIssue) {
        connectionIssue = false;
        message(activityError, null);
      }
    });
    window.addEventListener("pagehide", () => void unsubscribe(), { once: true });
    receiveStatus(await invoke<Status>("status"));
    const showIssues = (next: Command[]) => {
      issues = next;
      shortcutSettings?.warnings(next);
      if (status && !isSettings) renderPrompt(status);
    };
    const stopIssues = await listen<Command[]>("shortcut-issues", ({ payload }) => showIssues(payload));
    window.addEventListener("pagehide", () => void stopIssues(), { once: true });
    const initialIssues = issues;
    const loadedIssues = await invoke<Command[]>("unavailable_shortcuts");
    if (issues === initialIssues) showIssues(loadedIssues);
  } catch (error) {
    if (status) return;
    connectionIssue = true;
    if (isSettings) {
      message(saveMessage, errorText(error), true);
    } else if (isReminder) {
      promptMount.hidden = false;
      promptCard.hidden = false;
      promptTitle.textContent = "Timer unavailable";
      promptBody.hidden = true;
      promptActions.hidden = true;
      message(promptError, errorText(error), true);
    } else {
      message(activityError, errorText(error), true);
    }
  }
}

connectWindowControls();
void connect();
