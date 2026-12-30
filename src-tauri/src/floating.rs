use crate::{
    desktop::{hide_reminder, prompt_monitor, show_without_activation},
    visibility::Visibility,
    State,
};
use pomodoro_core::Prompt;
use pomodoro_runtime::{Anchor, Floating, Status};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Clone, Debug, PartialEq)]
struct Display {
    name: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f64,
}
impl From<&tauri::Monitor> for Display {
    fn from(m: &tauri::Monitor) -> Self {
        let a = m.work_area();
        Self {
            name: m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("{:?}", m.position())),
            x: a.position.x,
            y: a.position.y,
            w: a.size.width as i32,
            h: a.size.height as i32,
            scale: m.scale_factor(),
        }
    }
}
impl Display {
    fn place(&self, anchor: Option<&Anchor>, size: PhysicalSize<u32>) -> PhysicalPosition<i32> {
        let (right, bottom) = anchor.map(|a| (a.right, a.bottom)).unwrap_or((20, 20));
        let axis = |length: i32, side: u32, gap: i32| {
            let max = (length - side as i32).max(0);
            max.saturating_sub((gap as f64 * self.scale).round() as i32)
                .clamp(0, max)
        };
        PhysicalPosition::new(
            self.x + axis(self.w, size.width, right),
            self.y + axis(self.h, size.height, bottom),
        )
    }
    fn anchor(&self, pos: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> Anchor {
        Anchor {
            display: self.name.clone(),
            right: ((self.x + self.w - pos.x - size.width as i32) as f64 / self.scale).round()
                as i32,
            bottom: ((self.y + self.h - pos.y - size.height as i32) as f64 / self.scale).round()
                as i32,
        }
    }
}

#[derive(Default)]
struct WindowState {
    visibility: Visibility,
    // None means hidden. Some(None) is the mini dial.
    shown: Option<Option<Prompt>>,
    anchor: Option<Anchor>,
    screens: Vec<Display>,
    placed: Option<PhysicalPosition<i32>>,
    moved: Option<PhysicalPosition<i32>>,
    last_check: Option<Instant>,
    hints: bool,
}
type Shared = Mutex<WindowState>;

pub fn install(app: &AppHandle) {
    let saved = app.state::<State>().lock().unwrap().floating();
    app.manage(Mutex::new(WindowState {
        visibility: Visibility::new(saved.visible),
        anchor: saved.anchor,
        ..Default::default()
    }));
}

pub fn visible(app: &AppHandle) -> bool {
    app.state::<Shared>().lock().unwrap().shown.is_some()
}

pub fn toggle(app: &AppHandle) {
    let status = app.state::<State>().lock().unwrap().status().clone();
    if status.timer.locked {
        return;
    }
    let now = pomodoro_platform::elapsed_seconds();
    {
        let state = app.state::<Shared>();
        let mut state = state.lock().unwrap();
        state
            .visibility
            .update(status.timer.prompt.map(|_| status.prompt_id), now);
        state.visibility.toggle(now, status.shortcuts.delay_minutes);
    }
    refresh(app, &status);
}

// The existing observer wakes even when a paused or expired clock emits no ticks.
pub fn needs_refresh(app: &AppHandle) -> bool {
    let state = app.state::<Shared>();
    let state = state.lock().unwrap();
    state.visibility.due(pomodoro_platform::elapsed_seconds())
        || (state.shown.is_some()
            && state
                .last_check
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1)))
}

pub fn refresh(app: &AppHandle, status: &Status) {
    let Some(window) = app.get_webview_window("reminder") else {
        return;
    };
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    let now = pomodoro_platform::elapsed_seconds();
    if !status.timer.locked {
        state
            .visibility
            .update(status.timer.prompt.map(|_| status.prompt_id), now);
    }
    let view = (!status.timer.locked && state.visibility.visible()).then_some(status.timer.prompt);
    if let Err(e) = state.render(&window, view, status.shortcuts.show_hints) {
        eprintln!("Cannot present floating timer: {e}");
    }
    let saved = Floating {
        visible: state.visibility.dial,
        anchor: state.anchor.clone(),
    };
    drop(state);
    if let Err(e) = app.state::<State>().lock().unwrap().save_floating(saved) {
        eprintln!("Cannot save floating timer: {e}");
    }
}

impl WindowState {
    fn render(
        &mut self,
        w: &WebviewWindow,
        view: Option<Option<Prompt>>,
        hints: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let changed = self.shown != view || (view.flatten().is_some() && self.hints != hints);
        if !changed
            && (view.is_none()
                || self
                    .last_check
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(1)))
        {
            return Ok(());
        }
        self.last_check = Some(Instant::now());
        let screens: Vec<_> = w.available_monitors()?.iter().map(Display::from).collect();
        let layout_changed = self.screens != screens;
        // Capture manual moves only on a stable desktop. Never save the OS relocation
        // caused by unplugging a monitor, or our own resize for a longer question.
        if self.shown.is_some() && !layout_changed {
            let pos = w.outer_position()?;
            if Some(pos) != self.placed {
                if changed || self.moved == Some(pos) {
                    if let Some(m) = w.current_monitor()? {
                        self.anchor = Some(Display::from(&m).anchor(pos, w.outer_size()?));
                        self.placed = Some(pos);
                    }
                } else {
                    self.moved = Some(pos);
                }
            }
        }
        if !changed && !layout_changed {
            return Ok(());
        }
        self.moved = None;
        let Some(prompt) = view else {
            hide_reminder(w)?;
            self.shown = None;
            return Ok(());
        };
        let preferred = self
            .anchor
            .as_ref()
            .and_then(|a| screens.iter().find(|s| s.name == a.display));
        let active = prompt_monitor(w).as_ref().map(Display::from);
        let Some(screen) = preferred.or(active.as_ref()).or(screens.first()) else {
            return Ok(());
        };
        let (width, height) = match prompt {
            None => (164., 164.),
            Some(Prompt::BreakComplete) => (400., 148.),
            Some(Prompt::Away) => (400., 192.),
            Some(Prompt::ResumePaused) => (400., 208.),
            Some(Prompt::BreakActivity) => (400., 236.),
            Some(Prompt::TakeBreak) => (400., 248.),
            Some(Prompt::BreakChoice) => (400., 296.),
        };
        let height = if hints && prompt.is_some() {
            height + 64.
        } else {
            height
        };
        let size = PhysicalSize::new(
            (width * screen.scale).round() as u32,
            (height * screen.scale).round() as u32,
        );
        let pos = screen.place(self.anchor.as_ref().filter(|_| preferred.is_some()), size);
        w.set_size(size)?;
        w.set_position(pos)?;
        if self.anchor.is_none() {
            self.anchor = Some(screen.anchor(pos, size));
        }
        if self.shown.is_none() {
            show_without_activation(w)?;
        }
        self.placed = Some(w.outer_position()?);
        self.shown = view;
        self.hints = hints;
        self.screens = screens;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_views_keeps_the_bottom_right_anchor_and_clamps_edges() {
        let d = Display {
            name: "external".into(),
            x: -1600,
            y: 0,
            w: 1600,
            h: 900,
            scale: 1.5,
        };
        let size = PhysicalSize::new(246, 246);
        let pos = d.place(None, size);
        assert_eq!(pos, PhysicalPosition::new(-276, 624));
        let a = d.anchor(pos, size);
        assert_eq!(
            d.place(Some(&a), PhysicalSize::new(600, 300)),
            PhysicalPosition::new(-630, 570)
        );
        let edge = d.anchor(PhysicalPosition::new(-1600, 0), size);
        assert_eq!(
            d.place(Some(&edge), PhysicalSize::new(600, 300)),
            PhysicalPosition::new(-1600, 0)
        );
    }
}
