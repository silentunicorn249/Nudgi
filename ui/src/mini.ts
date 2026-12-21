import { paintDial } from "./clock";
import { element } from "./dom";
import { formatTime } from "./duration";
import { timerLabel, type Status } from "./model";

export function connectMini(move: () => void, toggle: () => void) {
  const dial = element<HTMLButtonElement>("mini");
  const label = element("mini-label");
  const value = element("mini-time");
  const reminder = element("reminder-window");
  let origin: PointerEvent | null = null;
  let dragged = false;

  dial.addEventListener("pointerdown", event => {
    if (event.button !== 0 || !event.isPrimary) return;
    origin = event;
    dragged = false;
    dial.setPointerCapture(event.pointerId);
  });
  dial.addEventListener("pointermove", event => {
    if (!origin || event.pointerId !== origin.pointerId || !(event.buttons & 1)) return;
    if (Math.hypot(event.clientX - origin.clientX, event.clientY - origin.clientY) < 5) return;
    dragged = true;
    origin = null;
    dial.releasePointerCapture(event.pointerId);
    move();
  });
  dial.addEventListener("lostpointercapture", () => { origin = null; });
  dial.addEventListener("click", event => {
    if ((!dragged || event.detail === 0) && dial.getAttribute("aria-disabled") === "false") toggle();
  });

  return (status: Status, busy: boolean) => {
    const show = !status.prompt && !status.locked;
    document.documentElement.classList.toggle("mini-mode", show);
    reminder.hidden = show;
    dial.hidden = !show;
    if (!show) return;
    paintDial(dial, status, status.secondsRemaining);
    const time = formatTime(status.secondsRemaining);
    label.textContent = timerLabel(status);
    value.textContent = time;
    value.toggleAttribute("data-hours", time.length > 5);
    const available = !status.awaitingReturn && status.secondsRemaining > 0;
    dial.setAttribute("aria-disabled", String(!available || busy));
    const action = status.paused ? "Resume" : "Pause";
    dial.title = available ? action + " · Drag to move" : "Drag to move";
    dial.setAttribute("aria-label", [label.textContent, time, dial.title].join(", "));
  };
}
