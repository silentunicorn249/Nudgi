import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./style.css";

type Action = "resumeWork" | "wasAway" | "wasWorking" | "takeBreak" | "snooze";
type Prompt = "away" | "takeBreak" | "breakComplete";
type Phase = "working" | "break" | "snoozed";

interface Settings {
  workMinutes: number;
  breakMinutes: number;
  autostart: boolean;
}

interface Status {
  settings: Settings;
  phase: Phase;
  prompt: Prompt | null;
  promptId: number;
  secondsRemaining: number;
  idleAvailable: boolean;
  locked: boolean;
  startupIssue: string | null;
  revision: number;
}

interface PromptText {
  title: string;
  description: string;
  primary: [Action, string];
  secondary?: [Action, string];
}

const promptText: Record<Prompt, PromptText> = {
  away: {
    title: "Were you away?",
    description: "Count this quiet time as a break or keep it in your work interval.",
    primary: ["wasAway", "I was away"],
    secondary: ["wasWorking", "I was working"],
  },
  takeBreak: {
    title: "Time for a break",
    description: "Take a few minutes to stand up and move around.",
    primary: ["takeBreak", "Start break"],
    secondary: ["snooze", "In 5 minutes"],
  },
  breakComplete: {
    title: "Break complete",
    description: "Resume work when you’re ready.",
    primary: ["resumeWork", "Resume work"],
  },
};

const phaseLabels: Record<Phase, string> = {
  working: "Next break reminder in",
  break: "Break time left",
  snoozed: "Snooze time left",
};

function element<T extends HTMLElement>(id: string): T {
  const match = document.getElementById(id);
  if (!match) throw new Error(`Missing UI element: ${id}`);
  return match as T;
}

const app = element("app");
const timerDial = element("timer-dial");
const timerLabel = element("timer-label");
const countdown = element("countdown");
const activity = element("activity");
const activityText = element("activity-text");
const activityError = element("activity-error");
const settingsForm = element<HTMLFormElement>("settings");
const settingsFields = element<HTMLFieldSetElement>("settings-fields");
const workInput = element<HTMLInputElement>("work-minutes");
const breakInput = element<HTMLInputElement>("break-minutes");
const autostartInput = element<HTMLInputElement>("autostart");
const saveButton = element<HTMLButtonElement>("save");
const saveMessage = element("save-message");
const startupIssue = element("startup-issue");
const reminderWindow = element("reminder-window");
const desktopWindow = isTauri() ? getCurrentWindow() : null;
const isReminder = desktopWindow?.label === "reminder";
const promptMount = element(isReminder ? "reminder-content" : "main-reminder");

const promptTemplate = element<HTMLTemplateElement>("prompt-template");
const promptCard = promptTemplate.content.querySelector("section")!.cloneNode(true) as HTMLElement;
const promptTitle = promptCard.querySelector<HTMLElement>(".prompt-title")!;
const promptBody = promptCard.querySelector<HTMLElement>(".prompt-body")!;
const promptError = promptCard.querySelector<HTMLElement>(".prompt-error")!;
const promptActions = promptCard.querySelector<HTMLElement>(".prompt-actions")!;
const primaryPromptButton = promptCard.querySelector<HTMLButtonElement>(".prompt-primary")!;
const secondaryPromptButton = promptCard.querySelector<HTMLButtonElement>(".prompt-secondary")!;
promptTitle.id = "prompt-heading";
promptCard.setAttribute("aria-labelledby", promptTitle.id);
promptMount.append(promptCard);
promptMount.hidden = true;
app.hidden = isReminder;
reminderWindow.hidden = !isReminder;

let status: Status | null = null;
let confirmedSettings: Settings | null = null;
let saving = false;
let acting = false;
let renderedPromptId: number | null = null;

function formatTime(seconds: number) {
  const time = Math.max(0, seconds);
  const hours = Math.floor(time / 3600);
  const minutes = Math.floor(time / 60);
  const remainder = String(time % 60).padStart(2, "0");
  return hours > 0
    ? `${hours}:${String(minutes % 60).padStart(2, "0")}:${remainder}`
    : `${String(minutes).padStart(2, "0")}:${remainder}`;
}

function message(target: HTMLElement, content: string | null, error = false) {
  target.textContent = content ?? "";
  target.classList.toggle("error", error);
  target.hidden = !content;
}

function errorText(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return "Please try again.";
}

function connectWindowControls() {
  const nativeWindow = desktopWindow;
  if (!nativeWindow) return;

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

function applySettings(settings: Settings) {
  workInput.value = String(settings.workMinutes);
  breakInput.value = String(settings.breakMinutes);
  autostartInput.checked = settings.autostart;
}

function settingsChanges(): Partial<Settings> {
  if (!confirmedSettings) return {};

  const changes: Partial<Settings> = {};
  if (workInput.valueAsNumber !== confirmedSettings.workMinutes) {
    changes.workMinutes = workInput.valueAsNumber;
  }
  if (breakInput.valueAsNumber !== confirmedSettings.breakMinutes) {
    changes.breakMinutes = breakInput.valueAsNumber;
  }
  if (autostartInput.checked !== confirmedSettings.autostart) {
    changes.autostart = autostartInput.checked;
  }
  return changes;
}

function refreshSaveButton() {
  const hasChanges = Object.keys(settingsChanges()).length > 0;
  saveButton.disabled = !confirmedSettings || saving || !hasChanges;
  saveButton.textContent = saving ? "Saving…" : "Save changes";
  settingsFields.disabled = saving || !confirmedSettings;
}

function renderPrompt(next: Status) {
  const prompt = next.locked ? null : next.prompt;
  promptMount.hidden = !prompt;
  if (!prompt) {
    renderedPromptId = null;
    return;
  }

  if (next.promptId !== renderedPromptId) {
    const copy = promptText[prompt];
    renderedPromptId = next.promptId;
    promptTitle.textContent = copy.title;
    promptBody.textContent = copy.description;
    primaryPromptButton.textContent = copy.primary[1];
    secondaryPromptButton.hidden = !copy.secondary;
    secondaryPromptButton.textContent = copy.secondary?.[1] ?? "";
    message(promptError, null);
  }

  promptCard.hidden = false;
  promptActions.hidden = false;
  primaryPromptButton.disabled = acting;
  secondaryPromptButton.disabled = acting;
}

function renderTimer(next: Status) {
  const totalSeconds = next.phase === "break"
    ? next.settings.breakMinutes * 60
    : next.phase === "snoozed" ? 300 : next.settings.workMinutes * 60;
  const degrees = Math.min(360, Math.max(0, next.secondsRemaining / totalSeconds * 360));
  timerDial.style.setProperty("--remaining", `${degrees}deg`);
  timerDial.dataset.phase = next.phase;
  timerLabel.textContent = phaseLabels[next.phase];
  countdown.textContent = formatTime(next.secondsRemaining);
  activity.dataset.mode = next.locked ? "locked" : next.idleAvailable ? "idle" : "clock";
  activityText.textContent = next.locked
    ? "Session locked"
    : next.idleAvailable ? "Idle detection on" : "Elapsed-time reminders";
}

function receiveStatus(next: Status) {
  if (status && status.revision > next.revision) return;

  status = next;
  renderPrompt(next);
  if (isReminder) return;

  const hadDraft = Object.keys(settingsChanges()).length > 0;
  confirmedSettings = next.settings;
  if (!hadDraft) applySettings(next.settings);
  const previousStartupIssue = startupIssue.hidden ? null : startupIssue.textContent;
  if (next.startupIssue !== previousStartupIssue) message(startupIssue, next.startupIssue);
  renderTimer(next);
  refreshSaveButton();
}

async function act(action: Action, promptId: number) {
  if (!status || acting) return;

  acting = true;
  message(promptError, null);
  receiveStatus(status);
  try {
    receiveStatus(await invoke<Status>("act", { action, promptId }));
  } catch (error) {
    message(promptError, errorText(error), true);
  } finally {
    acting = false;
    receiveStatus(status);
  }
}

function choosePromptAction(button: "primary" | "secondary") {
  if (status?.prompt && renderedPromptId === status.promptId) {
    const action = promptText[status.prompt][button];
    if (action) void act(action[0], status.promptId);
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
    if (confirmedSettings) applySettings(confirmedSettings);
    message(saveMessage, "Settings saved.");
  } catch (error) {
    message(saveMessage, errorText(error), true);
  } finally {
    saving = false;
    refreshSaveButton();
  }
}

primaryPromptButton.addEventListener("click", () => choosePromptAction("primary"));
secondaryPromptButton.addEventListener("click", () => choosePromptAction("secondary"));
settingsForm.addEventListener("submit", (event) => void saveSettings(event));
settingsForm.addEventListener("input", () => {
  message(saveMessage, null);
  refreshSaveButton();
});

async function connect() {
  if (!isTauri()) {
    message(activityError, "Open Smart Pomodoro in the desktop app to connect the timer.", true);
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
  } catch (error) {
    if (status) return;
    connectionIssue = true;
    if (isReminder) {
      promptMount.hidden = false;
      promptCard.hidden = false;
      promptTitle.textContent = "Smart Pomodoro";
      promptActions.hidden = true;
      message(promptError, errorText(error), true);
    } else {
      message(activityError, errorText(error), true);
    }
  }
}

connectWindowControls();
void connect();
