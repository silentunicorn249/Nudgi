export function element<T extends HTMLElement>(id: string) {
  const match = document.getElementById(id);
  if (!match) throw new Error(`Missing UI element: ${id}`);
  return match as T;
}

export function message(target: HTMLElement, content: string | null, error = false) {
  target.textContent = content ?? "";
  target.classList.toggle("error", error);
  target.hidden = !content;
}

export function errorText(error: unknown) {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return "Please try again.";
}
