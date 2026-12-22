import { invoke } from "@tauri-apps/api/core";
import { paintDial } from "./clock";
import { element } from "./dom";
import { formatTime } from "./duration";
import { timerLabel, type Status } from "./model";

export function dialClicks(toggle: () => void, open: () => void) {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  let secondPress = false;
  let pending = false;
  let generation = 0;

  function cancel() {
    generation++;
    clearTimeout(timeout);
    pending = false;
    secondPress = false;
  }

  function press() {
    // A second press can start in time even if its release comes later.
    const waiting = pending;
    cancel();
    secondPress = waiting;
  }

  async function click(detail: number, enabled: boolean, remaining: () => Promise<number>) {
    const doubleClick = detail >= 2 && secondPress;
    cancel();
    if (doubleClick) open();
    else if (detail === 0) {
      if (enabled) toggle();
    } else {
      pending = true;
      const current = generation;
      const delay = await remaining();
      if (generation !== current) return;
      timeout = setTimeout(() => {
        pending = false;
        if (enabled) toggle();
      }, Math.max(0, delay));
    }
  }
  return { press, click, cancel };
}

export function connectMini(move: () => void, toggle: () => void, open: () => void) {
  const clicks = dialClicks(toggle, open);
  let timerId: number | undefined;
  const dial = element<HTMLButtonElement>("mini");
  const label = element("mini-label");
  const value = element("mini-time");
  const reminder = element("reminder-window");
  let origin: PointerEvent | null = null;
  let dragged = false;
  let pressedAt = 0;

  dial.addEventListener("pointerdown", event => {
    if (event.button !== 0 || !event.isPrimary) return;
    pressedAt = event.timeStamp;
    clicks.press();
    origin = event;
    dragged = false;
    dial.setPointerCapture(event.pointerId);
  });
  dial.addEventListener("pointermove", event => {
    if (!origin || event.pointerId !== origin.pointerId || !(event.buttons & 1)) return;
    if (Math.hypot(event.clientX - origin.clientX, event.clientY - origin.clientY) < 5) return;
    clicks.cancel();
    dragged = true;
    origin = null;
    dial.releasePointerCapture(event.pointerId);
    move();
  });
  dial.addEventListener("lostpointercapture", () => { origin = null; });
  dial.addEventListener("click", event => {
    if (dragged && event.detail !== 0) return;
    const start = pressedAt;
    void clicks.click(event.detail, dial.dataset.canToggle === "true", async () => {
      const interval = await invoke<number>("double_click_ms").catch(error => {
        console.error(error);
        return 0;
      });
      return interval - (performance.now() - start);
    });
  });

  return (status: Status, busy: boolean) => {
    const show = !status.prompt && !status.locked;
    document.documentElement.classList.toggle("mini-mode", show);
    reminder.hidden = show;
    dial.hidden = !show;
    if (!show || timerId !== status.timerId) clicks.cancel();
    timerId = status.timerId;
    if (!show) return;
    paintDial(dial, status, status.secondsRemaining);
    const time = formatTime(status.secondsRemaining);
    label.textContent = timerLabel(status);
    value.textContent = time;
    value.toggleAttribute("data-hours", time.length > 5);
    const available = !status.awaitingReturn && status.secondsRemaining > 0;
    dial.dataset.canToggle = String(available && !busy);
    const action = status.paused ? "Resume" : "Pause";
    dial.title = (available ? action + " · " : "") + "Double-click to open Nudgi · Drag to move";
    dial.setAttribute("aria-label", [label.textContent, time, dial.title].join(", "));
  };
}
