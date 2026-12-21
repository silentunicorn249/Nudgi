use crate::{desktop, floating, schedule_update, State};
use pomodoro_runtime::{
    shortcuts::{Bindings, Command},
    Status,
};
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

// Native focus callbacks may run inside a show/hide operation. Defer reconciliation
// to the next observer wake so it never re-enters window presentation.
pub static WINDOWS_CHANGED: AtomicBool = AtomicBool::new(true);
pub fn changed() -> bool {
    WINDOWS_CHANGED.swap(false, Ordering::Relaxed)
}
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Default)]
pub struct Registry {
    requested: Bindings,
    unavailable: BTreeSet<Command>,
    configured: Bindings,
}

#[tauri::command]
pub fn unavailable_shortcuts(registry: tauri::State<'_, Mutex<Registry>>) -> BTreeSet<Command> {
    registry.lock().unwrap().unavailable.clone()
}

fn main_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true))
}

fn desired(status: &Status, visible: bool) -> Bindings {
    status
        .shortcuts
        .bindings
        .iter()
        .filter(|(cmd, key)| {
            !key.is_empty() && (cmd.global() || (visible && cmd.answer(&status.timer).is_some()))
        })
        .map(|(&cmd, key)| (cmd, key.clone()))
        .collect()
}

impl Registry {
    fn reconcile(
        &mut self,
        next: Bindings,
        configured: &Bindings,
        mut change: impl FnMut(Command, &str, bool) -> bool,
    ) -> bool {
        if self.requested == next && self.configured == *configured {
            return false;
        }
        let before = self.unavailable.clone();
        // Release old combinations first, including when two bindings swap.
        for (&cmd, key) in &self.requested {
            if next.get(&cmd) != Some(key) && !self.unavailable.contains(&cmd) {
                change(cmd, key, false);
            }
        }
        self.unavailable
            .retain(|cmd| configured.get(cmd) == self.configured.get(cmd));
        self.configured.clone_from(configured);
        for (&cmd, key) in &next {
            if self.requested.get(&cmd) == Some(key) {
                continue;
            }
            if change(cmd, key, true) {
                self.unavailable.remove(&cmd);
            } else {
                self.unavailable.insert(cmd);
            }
        }
        self.requested = next;
        before != self.unavailable
    }
}

pub fn sync(app: &AppHandle, status: &Status) {
    let visible = status.timer.prompt.is_some() && (floating::visible(app) || main_visible(app));
    let next = desired(status, visible);
    let registry = app.state::<Mutex<Registry>>();
    let mut registry = registry.lock().unwrap();
    if registry.reconcile(next, &status.shortcuts.bindings, |cmd, key, add| {
        if add {
            let binding = key.to_owned();
            app.global_shortcut()
                .on_shortcut(key, move |app, _, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }
                    let status = app.state::<State>().lock().unwrap().status().clone();
                    if status.shortcuts.bindings.get(&cmd) != Some(&binding) {
                        return;
                    }
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || dispatch(&handle, cmd, status));
                })
                .is_ok()
        } else {
            app.global_shortcut().unregister(key).is_ok()
        }
    }) {
        let _ = app.emit("shortcut-issues", registry.unavailable.clone());
    }
}

fn dispatch(app: &AppHandle, cmd: Command, status: Status) {
    if status.timer.locked {
        return;
    }
    match cmd {
        Command::Toggle => floating::toggle(app),
        Command::Hide => {
            // Keep the saved "hide" binding when upgrading to toggle behavior.
            if main_visible(app) {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.hide();
                }
            } else {
                desktop::open_main(app);
            }
        }
        _ => {
            let floating = floating::visible(app);
            let answer = cmd
                .answer(&status.timer)
                .filter(|_| floating || main_visible(app));
            let state = app.state::<State>();
            if let Some(action) = answer {
                let result = state.lock().unwrap().act(action, status.prompt_id);
                if result.is_ok() && !floating {
                    desktop::open_main(app);
                }
            } else if let Some(control) = cmd.control(&status.timer) {
                let _ = state
                    .lock()
                    .unwrap()
                    .control(control, status.timer.timer_id, None);
            }
        }
    }
    schedule_update(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pomodoro_core::Prompt;
    use pomodoro_runtime::DesktopState;
    #[test]
    fn hidden_questions_release_only_context_keys() {
        let dir = std::env::temp_dir().join(format!("nudgi-bindings-{}", std::process::id()));
        let mut status = DesktopState::load(dir, false).unwrap().status().clone();
        status.timer.prompt = Some(Prompt::TakeBreak);
        assert_eq!(desired(&status, false).len(), 5);
        let visible = desired(&status, true);
        assert_eq!(visible.len(), 7);
        assert_eq!(visible[&Command::Extend], "Ctrl+Shift+E");
        status.timer.prompt = Some(Prompt::BreakActivity);
        assert!(!desired(&status, true).contains_key(&Command::Break));
    }
    #[test]
    fn conflict_is_isolated_and_rebinding_does_not_touch_other_keys() {
        use Command::*;
        let mut registry = Registry::default();
        let mut keys = Bindings::from([
            (Skip, "Ctrl+Shift+S".into()),
            (Pause, "Ctrl+Shift+P".into()),
        ]);
        assert!(registry.reconcile(keys.clone(), &keys, |cmd, _, _| cmd != Pause));
        assert_eq!(registry.unavailable, BTreeSet::from([Pause]));
        registry.reconcile(keys.clone(), &keys, |_, _, _| panic!("unnecessary retry"));
        keys.insert(Pause, "Alt+Q".into());
        registry.reconcile(keys.clone(), &keys, |cmd, key, add| {
            assert_eq!((cmd, key, add), (Pause, "Alt+Q", true));
            true
        });
        assert!(registry.unavailable.is_empty());
    }
}
