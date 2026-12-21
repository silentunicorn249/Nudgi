import { paintDial } from "./clock";
import { element } from "./dom";
import { formatTime } from "./duration";
import { timerLabel, type Status } from "./model";

export function dialClicks(toggle: () => void, open: () => void, delay = 500) {
  let pending: ReturnType<typeof setTimeout> | undefined;
  function cancel() {
    clearTimeout(pending);
    pending = undefined;
  }
  function click(detail: number, enabled: boolean) {
    cancel();
    if (detail === 2) open();
    else if (enabled && detail === 0) toggle();
    else if (enabled && detail === 1) pending = setTimeout(toggle, delay);
  }
  return { click, cancel };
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

  dial.addEventListener("pointerdown", event => {
    if (event.button !== 0 || !event.isPrimary) return;
    clicks.cancel();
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
    if (!dragged || event.detail === 0) clicks.click(event.detail, dial.dataset.canToggle === "true");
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
