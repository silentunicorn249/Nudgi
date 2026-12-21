import type { Appearance } from "./model";

export function effectiveTheme(appearance: Appearance, systemDark: boolean) {
  return appearance === "system" ? (systemDark ? "dark" : "light") : appearance;
}

export function nextTheme(appearance: Appearance, systemDark: boolean, followSystem: boolean): Appearance {
  if (followSystem) return "system";
  return effectiveTheme(appearance, systemDark) === "dark" ? "light" : "dark";
}

export function connectPanels(root: HTMLElement) {
  const buttons = root.querySelectorAll<HTMLButtonElement>("nav button");
  function select(id: string) {
    for (const button of buttons) {
      const panel = document.getElementById(button.getAttribute("aria-controls")!)!;
      panel.hidden = panel.id !== id;
      button.setAttribute("aria-current", String(!panel.hidden));
      if (!panel.hidden) panel.scrollTop = 0;
    }
  }
  for (const button of buttons) {
    button.addEventListener("click", () => select(button.getAttribute("aria-controls")!));
  }
  // Both panels share one save. Reveal a hidden invalid field before native validation focuses it.
  root.addEventListener("invalid", event => {
    const section = (event.target as HTMLElement).closest("section");
    if (section?.hidden) select(section.id);
  }, true);
}
