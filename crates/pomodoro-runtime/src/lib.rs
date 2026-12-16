use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use pomodoro_core::{Action, Engine, Prompt, Settings, Snapshot};
use pomodoro_platform::Event;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Saved {
    settings: Settings,
    startup_attempted: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    timer: Snapshot,
    prompt_id: u64,
    revision: u64,
    startup_issue: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    work_minutes: Option<u16>,
    break_minutes: Option<u16>,
    autostart: Option<bool>,
}

pub struct Changes {
    pub status: Status,
    pub prompt: Option<Prompt>,
    pub prompt_id: u64,
    pub ring: bool,
}

pub struct DesktopState {
    path: PathBuf,
    saved: Saved,
    engine: Engine,
    clock_started_at: u64,
    locked: bool,
    suspended: bool,
    status: Status,
    pending_prompt: Option<Prompt>,
    last_painted_revision: Option<u64>,
    last_chime_id: Option<u64>,
    startup_issue: Option<String>,
    startup_registration: bool,
}

impl DesktopState {
    pub fn load(directory: PathBuf, startup_registration: bool) -> io::Result<Self> {
        fs::create_dir_all(&directory)?;
        let path = directory.join("settings.json");
        let saved: Saved = match fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Saved::default(),
            Err(error) => return Err(error),
        };
        saved.settings.validate().map_err(io::Error::other)?;
        let engine = Engine::new(saved.settings, 0);
        let mut state = Self {
            path,
            saved,
            status: Status {
                timer: engine.snapshot(0),
                prompt_id: 0,
                revision: 0,
                startup_issue: None,
            },
            engine,
            clock_started_at: pomodoro_platform::elapsed_seconds(),
            locked: false,
            suspended: false,
            pending_prompt: None,
            last_painted_revision: None,
            last_chime_id: None,
            startup_issue: None,
            startup_registration,
        };
        state.check_startup();
        state.update_status();
        Ok(state)
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn startup_requested(&self) -> bool {
        self.saved.settings.autostart
    }

    fn now(&self) -> u64 {
        pomodoro_platform::elapsed_seconds().saturating_sub(self.clock_started_at)
    }

    pub fn on_event(&mut self, event: Event) {
        match event {
            Event::Locked => {
                self.locked = true;
                self.engine.forget_idle(self.now());
            }
            Event::Unlocked => {
                self.locked = false;
                self.engine.forget_idle(self.now());
            }
            Event::Suspended => {
                self.suspended = true;
                self.engine.forget_idle(self.now());
            }
            Event::Resumed => {
                self.suspended = false;
                self.engine.forget_idle(self.now());
            }
        }
    }

    pub fn tick(&mut self) -> bool {
        let idle = if self.locked || self.suspended {
            None
        } else {
            pomodoro_platform::idle_seconds()
        };
        self.engine
            .observe(self.now(), idle, self.locked || self.suspended);
        self.update_status()
    }

    pub fn act(&mut self, action: Action, prompt_id: u64) -> Result<Status, String> {
        self.tick();
        if self.status.timer.prompt.is_none() || self.status.prompt_id != prompt_id {
            return Err("This reminder has changed.".into());
        }
        if !self.engine.act(action, self.now()) {
            self.update_status();
            return Err("This action is unavailable right now.".into());
        }
        self.update_status();
        Ok(self.status.clone())
    }

    pub fn save_settings(&mut self, patch: SettingsPatch) -> Result<Status, String> {
        let previous = self.saved.settings;
        let settings = Settings {
            work_minutes: patch.work_minutes.unwrap_or(previous.work_minutes),
            break_minutes: patch.break_minutes.unwrap_or(previous.break_minutes),
            autostart: patch.autostart.unwrap_or(previous.autostart),
            ..previous
        }
        .validate()?;
        if settings == previous {
            return Ok(self.status.clone());
        }
        let mut next = self.saved.clone();
        next.settings = settings;
        let update_startup = previous.autostart != settings.autostart && self.startup_registration;
        next.startup_attempted |= update_startup;
        save(&self.path, &next).map_err(|error| format!("Could not save settings: {error}"))?;
        self.saved = next;
        self.engine.update_settings(settings, self.now())?;
        if update_startup {
            self.startup_issue = set_startup(settings.autostart);
        }
        self.update_status();
        Ok(self.status.clone())
    }

    pub fn take_changes(&mut self) -> Option<Changes> {
        if self.last_painted_revision == Some(self.status.revision) {
            return None;
        }
        self.last_painted_revision = Some(self.status.revision);
        let prompt = self.status.timer.prompt;
        let prompt_id = self.status.prompt_id;
        let ring = prompt == Some(Prompt::BreakComplete) && self.last_chime_id != Some(prompt_id);
        if ring {
            self.last_chime_id = Some(prompt_id);
        }
        Some(Changes {
            status: self.status.clone(),
            prompt,
            prompt_id,
            ring,
        })
    }

    fn update_status(&mut self) -> bool {
        let timer = self.engine.snapshot(self.now());
        let pending_prompt = self.engine.pending_prompt();
        let prompt_changed = pending_prompt != self.pending_prompt;
        if !prompt_changed
            && self.status.timer == timer
            && self.status.startup_issue == self.startup_issue
        {
            return false;
        }
        // Hiding a prompt while locked preserves its identity and the one-chime guarantee.
        if prompt_changed && pending_prompt.is_some() {
            self.status.prompt_id += 1;
        }
        self.pending_prompt = pending_prompt;
        self.status.timer = timer;
        self.status.startup_issue = self.startup_issue.clone();
        self.status.revision += 1;
        true
    }

    fn check_startup(&mut self) {
        if !self.startup_registration {
            self.startup_issue = Some("Sign-in launch is available in the installed app.".into());
            return;
        }
        if self.saved.settings.autostart && !self.saved.startup_attempted {
            self.startup_issue = set_startup(true);
            self.saved.startup_attempted = true;
            if let Err(error) = save(&self.path, &self.saved) {
                eprintln!("Cannot remember sign-in launch settings: {error}");
            }
        } else if self.saved.settings.autostart {
            self.startup_issue = match pomodoro_platform::autostart_enabled() {
                Ok(true) => None,
                Ok(false) => {
                    Some("Sign-in launch is disabled. You can open Smart Pomodoro manually.".into())
                }
                Err(error) => Some(format!("Could not check sign-in launch: {error}")),
            };
        }
    }
}

fn set_startup(enabled: bool) -> Option<String> {
    pomodoro_platform::set_autostart(enabled)
        .err()
        .map(|error| format!("Could not change sign-in launch: {error}"))
}

fn save(path: &Path, settings: &Saved) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("No settings directory"))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(file.as_file_mut(), settings)?;
    file.as_file_mut().flush()?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_settings_load_without_a_startup_prompt() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("settings.json"),
            r#"{"settings":{"workMinutes":35},"last_offer":"2026-12-14"}"#,
        )
        .unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.tick();
        assert_eq!(state.status().timer.settings.work_minutes, 35);
        assert_eq!(state.status().timer.prompt, None);
    }

    #[test]
    fn unlock_redisplays_same_break_prompt_without_a_second_chime() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        assert!(state.engine.act(Action::TakeBreak, 25 * 60));
        let completion = 30 * 60;
        state.engine.observe(completion, None, false);
        state.update_status();
        let first = state.take_changes().unwrap();
        assert_eq!(first.prompt, Some(Prompt::BreakComplete));
        assert!(first.ring);

        state.engine.observe(completion + 1, None, true);
        state.update_status();
        assert_eq!(state.take_changes().unwrap().prompt, None);
        state.engine.observe(completion + 2, None, false);
        state.update_status();
        let returned = state.take_changes().unwrap();
        assert_eq!(returned.prompt, Some(Prompt::BreakComplete));
        assert_eq!(first.prompt_id, returned.prompt_id);
        assert!(!returned.ring);
    }
}
