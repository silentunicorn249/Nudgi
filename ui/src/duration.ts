export const maxRemainingSeconds = 86_400;

export function formatTime(seconds: number) {
  const time = Math.max(0, seconds);
  const hours = Math.floor(time / 3600);
  const minutes = Math.floor(time / 60);
  const remainder = String(time % 60).padStart(2, "0");
  return hours > 0
    ? `${hours}:${String(minutes % 60).padStart(2, "0")}:${remainder}`
    : `${String(minutes).padStart(2, "0")}:${remainder}`;
}

export function parseTime(value: string) {
  const parts = value.trim().split(":");
  if (parts.length > 3 || !parts.every((part) => /^\d+$/.test(part))) return null;

  const [first, ...rest] = parts.map(Number);
  if (rest.some((part) => part > 59)) return null;

  const seconds = rest.length === 0
    ? first * 60
    : rest.reduce((seconds, part) => seconds * 60 + part, first);
  return seconds > 0 && seconds <= maxRemainingSeconds ? seconds : null;
}

export function ringPosition(x: number, y: number) {
  return (Math.atan2(x, -y) / (2 * Math.PI) + 1) % 1;
}

export function startAlongRing(position: number, currentFraction: number) {
  // At twelve o'clock, a full ring and an empty ring share the same handle position.
  return position < 0.025 && currentFraction > 0.975 ? 1 : position;
}

export function moveAlongRing(fraction: number, previousPosition: number, nextPosition: number) {
  // Use the short arc across twelve o'clock and clamp at each end of the dial.
  const displacement = (nextPosition - previousPosition + 1.5) % 1 - 0.5;
  return Math.max(0, Math.min(1, fraction + displacement));
}

export function secondsAlongRing(fraction: number, durationSeconds: number) {
  return Math.max(1, Math.round(fraction * durationSeconds));
}
