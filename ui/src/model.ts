import type { Preferences } from "./shortcuts";

export type PromptAction = "resumeWork" | "wasAway" | "wasWorking" | "takeBreak" | "snooze"
  | "continueBreak" | "startWork" | "extendWork" | "notBack" | "resumeTimer" | "stayPaused";
export type TimerAction = "pause" | "resume" | "reset" | "skip" | "editRemaining" | "resumeWork";
export type Prompt = "away" | "takeBreak" | "breakActivity" | "breakComplete" | "resumePaused";
export type Phase = "working" | "break" | "snoozed";
export type Appearance = "system" | "light" | "dark";

export interface Settings {
  workMinutes: number;
  breakMinutes: number;
  workInactivityMinutes: number;
  continuousActivitySeconds: number;
  activityPauseSeconds: number;
  beforeBreakExtensionMinutes: number;
  duringBreakExtensionMinutes: number;
  autostart: boolean;
}

export interface Status {
  shortcuts: Preferences;
  settings: Settings;
  appearance: Appearance;
  phase: Phase;
  prompt: Prompt | null;
  promptId: number;
  timerId: number;
  secondsRemaining: number;
  durationSeconds: number;
  paused: boolean;
  awaitingReturn: boolean;
  idleAvailable: boolean;
  locked: boolean;
  startupIssue: string | null;
  revision: number;
}

interface PromptChoice {
  action: PromptAction;
  label: string;
}

interface PromptCopy {
  title: string;
  description?: string;
  choices: PromptChoice[];
}

function minutes(value: number) {
  return `${value} ${value === 1 ? "minute" : "minutes"}`;
}

export function describePrompt(status: Status): PromptCopy | null {
  if (status.locked) return null;

  switch (status.prompt) {
    case "away":
      return {
        title: "Were you away?",
        description: "Count the quiet time as a break or keep it in your work interval.",
        choices: [
          { action: "wasAway", label: "I was away" },
          { action: "wasWorking", label: "I was working" },
        ],
      };
    case "takeBreak":
      return {
        title: "Time for a break",
        description: `Your break lasts ${minutes(status.settings.breakMinutes)}.`,
        choices: [
          { action: "takeBreak", label: "Start break" },
          { action: "snooze", label: `In ${minutes(status.settings.beforeBreakExtensionMinutes)}` },
        ],
      };
    case "breakActivity":
      return {
        title: "I see that you are currently working",
        choices: [
          { action: "continueBreak", label: "Continue the break" },
          { action: "startWork", label: "Start another working session" },
          { action: "extendWork", label: `Add ${minutes(status.settings.duringBreakExtensionMinutes)} to working session` },
        ],
      };
    case "breakComplete":
      return {
        title: "Are you back?",
        choices: [
          { action: "resumeWork", label: "Resume work" },
          { action: "notBack", label: "No" },
        ],
      };
    case "resumePaused": {
      const choices: PromptChoice[] = [
        { action: "resumeTimer", label: "Resume" },
        { action: "stayPaused", label: "Stay paused" },
      ];
      if (status.phase === "break") choices.push({ action: "startWork", label: "Start a new work session" });
      return { title: "Resume the paused timer?", choices };
    }
    case null:
      return null;
  }
}

export function timerLabel(status: Status) {
  if (status.awaitingReturn) return "Break complete";
  switch (status.phase) {
    case "working":
      return status.paused ? "Focus paused" : "Focus";
    case "break":
      return status.paused ? "Break paused" : "Break";
    case "snoozed":
      return status.paused ? "Extra work paused" : "Extra work time left";
  }
}
