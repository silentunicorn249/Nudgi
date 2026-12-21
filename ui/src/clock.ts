import { element, message } from "./dom";
import { formatTime, moveAlongRing, parseTime, ringPosition, secondsAlongRing, startAlongRing } from "./duration";
import { timerLabel, type Status, type TimerAction } from "./model";

export function paintDial(dial: HTMLElement, status: Status, remaining: number) {
  const fraction = Math.min(1, Math.max(0, remaining / status.durationSeconds));
  dial.style.setProperty("--remaining", `${fraction * 360}deg`);
  dial.dataset.phase = status.phase;
  dial.toggleAttribute("data-paused", status.paused);
}

interface Drag {
  timerId: number;
  pointerId: number;
  duration: number;
  fraction: number;
  angle: number;
}

export function connectClock(control: (action: TimerAction, timerId: number, seconds?: number) => void) {
  const dial = element("timer-dial");
  const label = element("timer-label");
  const timerValue = element("timer-value");
  const countdown = element<HTMLButtonElement>("countdown");
  const editForm = element<HTMLFormElement>("timer-edit");
  const input = element<HTMLInputElement>("remaining-input");
  const hint = element("timer-hint");
  const controls = element("timer-actions");
  const pauseResume = element<HTMLButtonElement>("pause-resume");
  const reset = element<HTMLButtonElement>("reset");
  const skip = element<HTMLButtonElement>("skip");
  const resumeWork = element<HTMLButtonElement>("resume-work");
  const activity = element("activity");
  const activityText = element("activity-text");
  const timerError = element("timer-error");

  let status: Status | null = null;
  let busy = false;
  let edit: { timerId: number; initialValue: string } | null = null;
  let drag: Drag | null = null;

  function setError(error: string | null) {
    message(timerError, error, true);
  }

  function canEdit() {
    return Boolean(status && !status.locked && !status.awaitingReturn && !busy);
  }

  function renderTime() {
    if (!status) return;

    const remaining = drag ? secondsAlongRing(drag.fraction, drag.duration) : status.secondsRemaining;
    paintDial(dial, status, remaining);
    dial.toggleAttribute("data-dragging", Boolean(drag));
    dial.toggleAttribute("data-editable", canEdit());
    countdown.disabled = status.locked || status.awaitingReturn;
    countdown.setAttribute("aria-disabled", String(!canEdit()));
    const time = formatTime(remaining);
    countdown.toggleAttribute("data-hours", time.length > 5);
    if (countdown.textContent !== time) {
      countdown.textContent = time;
      countdown.setAttribute("aria-label", `Edit time remaining (${time})`);
    }
  }

  function clearTextEdit(restoreFocus: boolean) {
    edit = null;
    input.removeAttribute("aria-invalid");
    editForm.hidden = true;
    hint.hidden = true;
    timerValue.hidden = false;
    if (restoreFocus) countdown.focus();
  }

  function commitTextEdit(restoreFocus: boolean) {
    if (!edit || !status) return;

    const { timerId, initialValue } = edit;
    if (input.value.trim() === initialValue) {
      clearTextEdit(restoreFocus);
      return;
    }

    const selected = parseTime(input.value);
    if (selected === null) {
      input.setAttribute("aria-invalid", "true");
      setError("Enter minutes or a time like 2:30, up to 24 hours.");
      return;
    }

    clearTextEdit(restoreFocus);
    if (selected !== status.secondsRemaining) control("editRemaining", timerId, selected);
  }

  function relativePoint(event: PointerEvent) {
    const rect = dial.getBoundingClientRect();
    const radius = rect.width / 2;
    return { x: event.clientX - rect.left - radius, y: event.clientY - rect.top - radius, radius };
  }

  function nearRing(event: PointerEvent) {
    const { x, y, radius } = relativePoint(event);
    const distance = Math.hypot(x, y);
    return distance >= radius - 18 && distance <= radius + 4;
  }

  function clearDrag() {
    const activeDrag = drag;
    drag = null;
    if (activeDrag && dial.hasPointerCapture(activeDrag.pointerId)) {
      dial.releasePointerCapture(activeDrag.pointerId);
    }
    renderTime();
  }

  countdown.addEventListener("click", () => {
    if (!status || !canEdit() || drag) return;

    setError(null);
    const initialValue = formatTime(status.secondsRemaining);
    edit = { timerId: status.timerId, initialValue };
    input.value = initialValue;
    timerValue.hidden = true;
    editForm.hidden = false;
    hint.hidden = false;
    input.focus();
    input.select();
  });

  editForm.addEventListener("submit", (event) => {
    event.preventDefault();
    commitTextEdit(true);
  });
  input.addEventListener("blur", () => commitTextEdit(false));
  input.addEventListener("input", () => {
    input.removeAttribute("aria-invalid");
    setError(null);
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    clearTextEdit(true);
    setError(null);
  });

  dial.addEventListener("pointerdown", (event) => {
    if (!status || !canEdit() || drag || edit || !event.isPrimary || event.button !== 0 || !nearRing(event)) return;

    event.preventDefault();
    setError(null);
    const { x, y } = relativePoint(event);
    const angle = ringPosition(x, y);
    drag = {
      timerId: status.timerId,
      pointerId: event.pointerId,
      duration: status.durationSeconds,
      fraction: startAlongRing(angle, status.secondsRemaining / status.durationSeconds),
      angle,
    };
    dial.setPointerCapture(event.pointerId);
    renderTime();
  });

  dial.addEventListener("pointermove", (event) => {
    dial.toggleAttribute("data-hover-ring", nearRing(event));
    if (drag?.pointerId !== event.pointerId) return;

    const { x, y, radius } = relativePoint(event);
    if (Math.hypot(x, y) < radius / 3) return;

    const angle = ringPosition(x, y);
    drag.fraction = moveAlongRing(drag.fraction, drag.angle, angle);
    drag.angle = angle;
    renderTime();
  });

  dial.addEventListener("pointerup", (event) => {
    if (drag?.pointerId !== event.pointerId) return;

    const { timerId, fraction, duration } = drag;
    const selected = secondsAlongRing(fraction, duration);
    clearDrag();
    if (selected !== status?.secondsRemaining) control("editRemaining", timerId, selected);
  });

  dial.addEventListener("pointerleave", () => dial.removeAttribute("data-hover-ring"));
  dial.addEventListener("lostpointercapture", () => {
    if (drag) clearDrag();
  });
  dial.addEventListener("pointercancel", () => clearDrag());

  pauseResume.addEventListener("click", () => {
    if (status) control(status.paused ? "resume" : "pause", status.timerId);
  });
  reset.addEventListener("click", () => {
    if (status) control("reset", status.timerId);
  });
  skip.addEventListener("click", () => {
    if (status) control("skip", status.timerId);
  });
  resumeWork.addEventListener("click", () => {
    if (status) control("resumeWork", status.timerId);
  });

  function update(next: Status, acting: boolean) {
    status = next;
    busy = acting;
    if (edit && (edit.timerId !== next.timerId || next.locked || next.awaitingReturn)) {
      clearTextEdit(false);
      setError(null);
    }
    if (drag && (drag.timerId !== next.timerId || !canEdit())) clearDrag();

    label.textContent = timerLabel(next);
    controls.hidden = false;
    pauseResume.hidden = next.awaitingReturn;
    pauseResume.disabled = next.locked || next.secondsRemaining === 0;
    pauseResume.textContent = next.paused ? "Resume" : "Pause";
    pauseResume.toggleAttribute("data-paused", next.paused);
    reset.disabled = next.locked;
    skip.disabled = next.locked;
    skip.hidden = next.awaitingReturn;
    skip.textContent = next.phase === "break" ? "Skip break" : "Skip work";
    resumeWork.hidden = !next.awaitingReturn || next.prompt === "breakComplete";
    resumeWork.disabled = next.locked;
    for (const button of [pauseResume, reset, skip, resumeWork]) {
      button.setAttribute("aria-disabled", String(acting || button.disabled));
    }

    activity.dataset.mode = next.locked ? "locked" : next.idleAvailable ? "idle" : "clock";
    activityText.textContent = next.locked
      ? "Session locked"
      : next.idleAvailable ? "Activity detection on" : "Elapsed-time reminders";
    renderTime();
  }

  return { update, setError };
}
