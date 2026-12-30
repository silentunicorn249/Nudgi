pub mod shortcuts;
use shortcuts::Preferences;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use pomodoro_core::{Action, Control, Engine, Prompt, Settings, Snapshot};
use pomodoro_platform::Event;
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Saved {
    floating: Floating,
    settings: Settings,
    appearance: Appearance,
    startup_attempted: bool,
    shortcuts: Preferences,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    pub timer: Snapshot,
    pub shortcuts: Preferences,
    appearance: Appearance,
    pub prompt_id: u64,
    revision: u64,
    startup_issue: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsPatch {
    work_minutes: Option<u16>,
    break_minutes: Option<u16>,
    work_inactivity_minutes: Option<u16>,
    continuous_activity_seconds: Option<u16>,
    activity_pause_seconds: Option<u16>,
    before_break_extension_minutes: Option<u16>,
    during_break_extension_minutes: Option<u16>,
    autostart: Option<bool>,
    appearance: Option<Appearance>,
    shortcuts: Option<shortcuts::Patch>,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Floating {
    pub visible: bool,
    pub anchor: Option<Anchor>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Anchor {
    pub display: String,
    pub right: i32,
    pub bottom: i32,
}

pub struct Changes {
    pub status: Status,
    pub prompt: Option<Prompt>,
    pub chimes: u64,
}

pub struct DesktopState {
    path: PathBuf,
    saved: Saved,
    engine: Engine,
    clock_started_at: u64,
    locked: bool,
    suspended: bool,
    status: Status,
    last_painted_revision: Option<u64>,
    last_announced_break_offer: Option<u64>,
    announced_break_completions: u64,
    next_prompt_chime_at: Option<u64>,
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
        saved.shortcuts.validate().map_err(io::Error::other)?;
        let engine = Engine::new(saved.settings, 0);
        let mut state = Self {
            path,
            status: Status {
                timer: engine.snapshot(0),
                appearance: saved.appearance,
                shortcuts: saved.shortcuts.clone(),
                prompt_id: 0,
                revision: 0,
                startup_issue: None,
            },
            saved,
            engine,
            clock_started_at: pomodoro_platform::elapsed_seconds(),
            locked: false,
            suspended: false,
            last_painted_revision: None,
            last_announced_break_offer: None,
            announced_break_completions: 0,
            next_prompt_chime_at: None,
            startup_issue: None,
            startup_registration,
        };
        state.check_startup();
        state.update_status(state.now());
        Ok(state)
    }

    pub fn floating(&self) -> Floating {
        self.saved.floating.clone()
    }

    pub fn save_floating(&mut self, floating: Floating) -> io::Result<()> {
        if self.saved.floating == floating {
            return Ok(());
        }
        let mut next = self.saved.clone();
        next.floating = floating;
        save(&self.path, &next)?;
        self.saved = next;
        Ok(())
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
            Event::Locked => self.locked = true,
            Event::Unlocked => self.locked = false,
            Event::Suspended => self.suspended = true,
            Event::Resumed => self.suspended = false,
        }
        // A suspend and resume may both be queued before the next idle sample.
        if self.locked || self.suspended {
            self.engine.observe(self.now(), None, true);
        }
    }

    pub fn tick(&mut self) -> bool {
        self.tick_at(self.now())
    }

    fn tick_at(&mut self, now: u64) -> bool {
        let idle = if self.locked || self.suspended {
            None
        } else {
            pomodoro_platform::idle_seconds()
        };
        self.engine
            .observe(now, idle, self.locked || self.suspended);
        self.update_status(now)
    }

    pub fn act(&mut self, action: Action, prompt_id: u64) -> Result<Status, String> {
        let now = self.now();
        self.tick_at(now);
        self.apply_action(action, prompt_id, now)
    }

    fn apply_action(&mut self, action: Action, prompt_id: u64, now: u64) -> Result<Status, String> {
        if self.status.timer.prompt.is_none() || self.status.prompt_id != prompt_id {
            return Err("This reminder has changed.".into());
        }
        if !self.engine.act(action, now) {
            self.update_status(now);
            return Err("This action is unavailable right now.".into());
        }
        self.update_status(now);
        Ok(self.status.clone())
    }

    pub fn control(
        &mut self,
        action: Control,
        timer_id: u64,
        seconds_remaining: Option<u64>,
    ) -> Result<Status, String> {
        let now = self.now();
        self.tick_at(now);
        if self.status.timer.timer_id != timer_id {
            return Err("The timer has changed.".into());
        }
        self.engine.control(action, seconds_remaining, now)?;
        self.update_status(now);
        Ok(self.status.clone())
    }

    pub fn save_settings(&mut self, patch: SettingsPatch) -> Result<Status, String> {
        let previous = self.saved.settings;
        let settings = Settings {
            work_minutes: patch.work_minutes.unwrap_or(previous.work_minutes),
            break_minutes: patch.break_minutes.unwrap_or(previous.break_minutes),
            work_inactivity_minutes: patch
                .work_inactivity_minutes
                .unwrap_or(previous.work_inactivity_minutes),
            continuous_activity_seconds: patch
                .continuous_activity_seconds
                .unwrap_or(previous.continuous_activity_seconds),
            activity_pause_seconds: patch
                .activity_pause_seconds
                .unwrap_or(previous.activity_pause_seconds),
            before_break_extension_minutes: patch
                .before_break_extension_minutes
                .unwrap_or(previous.before_break_extension_minutes),
            during_break_extension_minutes: patch
                .during_break_extension_minutes
                .unwrap_or(previous.during_break_extension_minutes),
            autostart: patch.autostart.unwrap_or(previous.autostart),
        }
        .validate()?;
        let appearance = patch.appearance.unwrap_or(self.saved.appearance);
        let mut next = self.saved.clone();
        if let Some(patch) = patch.shortcuts {
            next.shortcuts.apply(patch)?;
        }
        if settings == previous
            && appearance == self.saved.appearance
            && next.shortcuts == self.saved.shortcuts
        {
            return Ok(self.status.clone());
        }
        next.settings = settings;
        next.appearance = appearance;
        let update_startup = previous.autostart != settings.autostart && self.startup_registration;
        next.startup_attempted |= update_startup;
        save(&self.path, &next).map_err(|error| format!("Could not save settings: {error}"))?;
        self.saved = next;
        let now = self.now();
        if settings != previous {
            self.tick_at(now);
            self.engine.update_settings(settings, now)?;
        }
        if update_startup {
            self.startup_issue = set_startup(settings.autostart);
        }
        self.update_status(now);
        Ok(self.status.clone())
    }

    pub fn take_changes(&mut self) -> Option<Changes> {
        let now = self.now();
        let same_revision = self.last_painted_revision == Some(self.status.revision);
        self.last_painted_revision = Some(self.status.revision);
        let prompt = self.status.timer.prompt;
        // A completed break can chime while its return question is waiting for input.
        let mut chimes = 0;
        if !self.status.timer.locked {
            let completed = self.engine.completed_breaks();
            chimes = completed - self.announced_break_completions;
            self.announced_break_completions = completed;
        }
        if self.status.timer.locked {
            self.next_prompt_chime_at = None;
        } else if prompt.is_some_and(Prompt::chimes_while_working)
            && self.status.timer.actively_working
        {
            let next = self.next_prompt_chime_at.get_or_insert(now + 60);
            if now >= *next {
                let repeats = (now - *next) / 60 + 1;
                chimes += repeats;
                *next += repeats * 60;
            }
        } else {
            self.next_prompt_chime_at = None;
        }
        let offer = self.engine.offer_started_at();
        if prompt.is_some() && offer.is_some() && self.last_announced_break_offer != offer {
            self.last_announced_break_offer = offer;
            chimes += 1;
        }
        if same_revision && chimes == 0 {
            return None;
        }
        Some(Changes {
            status: self.status.clone(),
            prompt,
            chimes,
        })
    }

    fn update_status(&mut self, now: u64) -> bool {
        let timer = self.engine.snapshot(now);
        let prompt_id = self.engine.prompt_id();
        let previous_prompt_id = self.status.prompt_id;
        if self.status.prompt_id == prompt_id
            && self.status.timer == timer
            && self.status.shortcuts == self.saved.shortcuts
            && self.status.appearance == self.saved.appearance
            && self.status.startup_issue == self.startup_issue
        {
            return false;
        }
        self.status.prompt_id = prompt_id;
        self.status.timer = timer;
        self.status.shortcuts.clone_from(&self.saved.shortcuts);
        self.status.appearance = self.saved.appearance;
        self.status.startup_issue = self.startup_issue.clone();
        self.status.revision += 1;
        if self.status.timer.locked
            || !self.status.timer.prompt.is_some_and(Prompt::chimes_while_working)
            || !self.status.timer.actively_working
        {
            self.next_prompt_chime_at = None;
        } else if self.next_prompt_chime_at.is_none() || previous_prompt_id != prompt_id {
            self.next_prompt_chime_at = Some(now + 60);
        }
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
                    Some("Sign-in launch is disabled. You can open Nudgi manually.".into())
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
    fn floating_state_survives_restart_and_settings_edits() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        let floating = Floating {
            visible: true,
            anchor: Some(Anchor {
                display: "screen".into(),
                right: 8,
                bottom: 25,
            }),
        };
        state.save_floating(floating.clone()).unwrap();
        state
            .save_settings(serde_json::from_str(r#"{"workMinutes":30}"#).unwrap())
            .unwrap();
        assert_eq!(
            DesktopState::load(directory.path().into(), false)
                .unwrap()
                .floating(),
            floating
        );
    }

    #[test]
    fn shortcut_patches_are_atomic_and_persist() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        assert_eq!(state.status().shortcuts.bindings.len(), 13);
        let patch = |json| serde_json::from_str(json).unwrap();
        let changes = patch(
            r#"{"shortcuts":{
            "delayMinutes":3,"showHints":false,"bindings":{"pause":"Alt+Q","hide":""}
        }}"#,
        );
        let saved = state.save_settings(changes).unwrap();
        assert_eq!(
            saved.shortcuts.bindings[&shortcuts::Command::Pause],
            "Alt+Q"
        );
        for invalid in [
            r#"{"shortcuts":{"bindings":{"skip":"Alt+Q"}}}"#,
            r#"{"shortcuts":{"delayMinutes":0}}"#,
            r#"{"shortcuts":{"bindings":{"skip":"A"}}}"#,
        ] {
            assert!(state.save_settings(patch(invalid)).is_err());
        }
        assert_eq!(
            DesktopState::load(directory.path().into(), false)
                .unwrap()
                .status()
                .shortcuts,
            saved.shortcuts
        );
    }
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
        let settings = state.status().timer.settings;
        assert_eq!(
            settings,
            Settings {
                work_minutes: 35,
                ..Settings::default()
            }
        );
        assert_eq!(state.status().timer.prompt, None);
        assert_eq!(state.status().appearance, Appearance::System);
        assert_eq!(state.status().shortcuts, Preferences::default());
    }

    #[test]
    fn appearance_persists_and_is_broadcast_without_changing_the_paused_timer() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        let paused = state.control(Control::Pause, 0, None).unwrap();
        state.take_changes().unwrap();

        let patch = serde_json::from_str(r#"{"appearance":"dark"}"#).unwrap();
        let committed = state.save_settings(patch).unwrap();
        assert_eq!(committed.timer, paused.timer);
        assert_eq!(committed.appearance, Appearance::Dark);
        let changes = state.take_changes().unwrap();
        assert_eq!(changes.chimes, 0);
        let payload = serde_json::to_value(changes.status).unwrap();
        assert_eq!(payload["appearance"], "dark");

        let mut reloaded = DesktopState::load(directory.path().into(), false).unwrap();
        assert_eq!(reloaded.status().appearance, Appearance::Dark);
        let patch = serde_json::from_str(r#"{"appearance":"system"}"#).unwrap();
        assert_eq!(
            reloaded.save_settings(patch).unwrap().appearance,
            Appearance::System
        );
        assert_eq!(
            DesktopState::load(directory.path().into(), false)
                .unwrap()
                .status()
                .appearance,
            Appearance::System
        );
    }

    #[test]
    fn valid_patches_persist_and_keep_other_settings() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        let patch = serde_json::from_str(
            r#"{"workInactivityMinutes":7,"continuousActivitySeconds":20,"activityPauseSeconds":4,"beforeBreakExtensionMinutes":3,"duringBreakExtensionMinutes":2}"#,
        )
        .unwrap();
        let committed = state.save_settings(patch).unwrap();
        let wanted = Settings {
            work_inactivity_minutes: 7,
            continuous_activity_seconds: 20,
            activity_pause_seconds: 4,
            before_break_extension_minutes: 3,
            during_break_extension_minutes: 2,
            ..Settings::default()
        };
        assert_eq!(committed.timer.settings, wanted);
        let loaded = DesktopState::load(directory.path().into(), false).unwrap();
        assert_eq!(loaded.status().timer.settings, wanted);
        let encoded = serde_json::to_value(committed).unwrap();
        assert_eq!(encoded["settings"]["activityPauseSeconds"], 4);
        assert_eq!(encoded["durationSeconds"], 1500);
        assert_eq!(encoded["awaitingReturn"], false);
        assert_eq!(encoded["paused"], false);
        assert_eq!(encoded["timerId"], 0);
    }

    #[test]
    fn failed_valid_or_invalid_writes_preserve_committed_settings() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        let valid = serde_json::from_str(r#"{"workMinutes":35}"#).unwrap();
        let committed = state.save_settings(valid).unwrap();
        let contents = fs::read(&state.path).unwrap();

        let invalid = serde_json::from_str(r#"{"activityPauseSeconds":3601}"#).unwrap();
        assert!(state.save_settings(invalid).is_err());
        assert_eq!(fs::read(&state.path).unwrap(), contents);

        let expected = state.path.clone();
        state.path = directory.path().join("occupied");
        fs::create_dir(&state.path).unwrap();
        fs::write(state.path.join("content"), "existing").unwrap();
        let valid = serde_json::from_str(r#"{"workMinutes":45,"appearance":"dark"}"#).unwrap();
        assert!(state.save_settings(valid).is_err());
        assert_eq!(fs::read(&expected).unwrap(), contents);
        assert_eq!(state.saved.settings, committed.timer.settings);
        assert_eq!(state.status().timer.settings, committed.timer.settings);
        assert_eq!(state.status().appearance, committed.appearance);
    }

    #[test]
    fn timer_controls_reject_actions_using_a_previous_timer_identity() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        let working = state.status().timer.timer_id;
        let started_break = state.control(Control::Skip, working, None).unwrap();
        assert_eq!(started_break.timer.phase, pomodoro_core::Phase::Break);
        assert!(state.control(Control::Skip, working, None).is_err());
        assert!(state
            .control(Control::EditRemaining, working, Some(60))
            .is_err());
        assert_eq!(state.status().timer.duration_seconds, 300);
        let paused = state
            .control(Control::Pause, started_break.timer.timer_id, None)
            .unwrap();
        assert!(paused.timer.paused);
        assert!(state
            .control(Control::Resume, started_break.timer.timer_id, None)
            .is_err());
    }

    #[test]
    fn stale_reminder_cannot_answer_a_replacement_from_another_window() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.control(Control::Skip, None, 0).unwrap();
        for now in [0, 20, 40, 60] {
            state.engine.observe(now, Some(0), false);
        }
        state.update_status(60);
        let working = state.status.prompt_id;
        assert_eq!(state.status.timer.prompt, Some(Prompt::BreakActivity));
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        state.engine.observe(300, Some(240), false);
        state.update_status(300);
        assert_eq!(state.status.timer.prompt, Some(Prompt::BreakComplete));
        assert_eq!(state.take_changes().unwrap().chimes, 1);
        assert!(state.apply_action(Action::StartWork, working, 300).is_err());
        state
            .apply_action(Action::ResumeWork, state.status.prompt_id, 300)
            .unwrap();
        assert_eq!(state.status.timer.phase, pomodoro_core::Phase::Working);
    }

    #[test]
    fn unlock_redisplays_same_break_prompt_without_a_second_chime() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        assert!(state.engine.act(Action::TakeBreak, 25 * 60));
        let completion = 30 * 60;
        state.engine.observe(completion, None, false);
        state.update_status(completion);
        let first = state.take_changes().unwrap();
        assert_eq!(first.prompt, Some(Prompt::BreakComplete));
        assert_eq!(first.chimes, 1);

        state.engine.observe(completion + 1, None, true);
        state.update_status(completion + 1);
        assert_eq!(state.take_changes().unwrap().prompt, None);
        state.engine.observe(completion + 2, None, false);
        state.update_status(completion + 2);
        let returned = state.take_changes().unwrap();
        assert_eq!(returned.prompt, Some(Prompt::BreakComplete));
        assert_eq!(first.status.prompt_id, returned.status.prompt_id);
        assert_eq!(returned.chimes, 0);
    }

    #[test]
    fn upgraded_offer_rejects_old_clicks_and_does_not_chime_twice() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.observe(1500, Some(0), false);
        state.update_status(1500);
        let original = state.take_changes().unwrap();
        assert_eq!(original.chimes, 1);
        state.engine.observe(1800, Some(300), false);
        state.update_status(1800);
        let upgraded = state.take_changes().unwrap();
        assert_eq!(upgraded.prompt, Some(Prompt::BreakChoice));
        assert_eq!(upgraded.chimes, 0);
        let id = upgraded.status.prompt_id;
        assert_ne!(id, original.status.prompt_id);
        assert!(state
            .apply_action(Action::TakeBreak, original.status.prompt_id, 1800)
            .is_err());
        state.apply_action(Action::StartWork, id, 1801).unwrap();
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        assert!(state.apply_action(Action::StartWork, id, 1802).is_err());

        state.engine.observe(3301, Some(420), false);
        state.update_status(3301);
        let direct = state.take_changes().unwrap();
        assert_eq!(direct.prompt, Some(Prompt::BreakChoice));
        assert_eq!(direct.chimes, 1);
        let payload = serde_json::to_value(direct.status).unwrap();
        assert_eq!(payload["prompt"], "breakChoice");
        assert_eq!(payload["inactiveMinutes"], 7);
    }

    #[test]
    fn overlapping_lock_and_sleep_delay_the_first_chime_until_return() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.on_event(Event::Locked);
        state.on_event(Event::Suspended);
        state.on_event(Event::Resumed);
        state.tick_at(1500);
        let hidden = state.take_changes().unwrap();
        assert_eq!(hidden.prompt, None);
        assert_eq!(hidden.chimes, 0);
        state.on_event(Event::Unlocked);
        state.tick_at(1510);
        let returned = state.take_changes().unwrap();
        assert_eq!(returned.prompt, Some(Prompt::BreakChoice));
        assert_eq!(returned.chimes, 1);
        state.engine.observe(1520, None, true);
        state.update_status(1520);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        state.engine.observe(1530, Some(0), false);
        state.update_status(1530);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
    }

    #[test]
    fn new_work_offers_chime_once_including_after_both_extensions() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.observe(1500, None, false);
        state.update_status(1500);
        assert_eq!(state.take_changes().unwrap().chimes, 1);
        assert!(state.take_changes().is_none());
        state.engine.observe(1501, Some(0), false);
        state.update_status(1501);
        assert_eq!(state.take_changes().unwrap().chimes, 0);

        assert!(state.engine.act(Action::Snooze, 1501));
        state.engine.observe(1801, None, false);
        state.update_status(1801);
        assert_eq!(state.take_changes().unwrap().chimes, 1);
        assert!(state.engine.act(Action::TakeBreak, 1801));
        for now in [1801, 1821, 1841, 1861] {
            state.engine.observe(now, Some(0), false);
        }
        state.update_status(1861);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        assert!(state.engine.act(Action::ExtendWork, 1861));
        state.engine.observe(1921, None, false);
        state.update_status(1921);
        assert_eq!(state.take_changes().unwrap().chimes, 1);
    }

    #[test]
    fn a_scheduled_break_chimes_before_return_input_and_never_repeats_when_asked() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.control(Control::Skip, None, 0).unwrap();
        state.update_status(0);
        assert_eq!(state.take_changes().unwrap().chimes, 0);

        state.engine.observe(300, Some(300), false);
        state.update_status(300);
        let finished = state.take_changes().unwrap();
        assert_eq!(finished.chimes, 1);
        assert_eq!(finished.prompt, None);

        state.engine.observe(310, Some(0), false);
        state.update_status(310);
        let returned = state.take_changes().unwrap();
        assert_eq!(returned.chimes, 0);
        assert_eq!(returned.prompt, Some(Prompt::BreakComplete));
        state.next_prompt_chime_at = Some(state.now());
        assert!(state.take_changes().is_none());
        assert!(state.engine.act(Action::NotBack, 310));
        for now in [330, 350, 370] {
            state.engine.observe(now, Some(0), false);
        }
        state.update_status(370);
        let repeated = state.take_changes().unwrap();
        assert_eq!(repeated.chimes, 0);
        assert_eq!(repeated.prompt, Some(Prompt::BreakComplete));
    }

    #[test]
    fn locked_break_completion_is_announced_once_when_the_session_unlocks() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.control(Control::Skip, None, 0).unwrap();
        state.engine.observe(300, None, true);
        state.update_status(300);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        state.engine.observe(400, Some(200), false);
        state.update_status(400);
        let finished = state.take_changes().unwrap();
        assert_eq!(finished.chimes, 1);
        assert_eq!(finished.prompt, None);
    }

    #[test]
    fn pauses_manual_skips_and_deferred_defaults_do_not_chime() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        let settings = Settings {
            work_minutes: 2,
            ..Settings::default()
        };
        state.engine.update_settings(settings, 600).unwrap();
        state.update_status(600);
        let saved = state.take_changes().unwrap();
        assert_eq!(saved.prompt, None);
        assert_eq!(saved.chimes, 0);
        assert_eq!(saved.status.timer.seconds_remaining, 900);

        state.engine.control(Control::Pause, None, 610).unwrap();
        for now in [610, 630, 650, 670] {
            state.engine.observe(now, Some(0), false);
        }
        state.update_status(670);
        let paused = state.take_changes().unwrap();
        assert_eq!(paused.prompt, Some(Prompt::ResumePaused));
        assert_eq!(paused.chimes, 0);

        state.engine.control(Control::Skip, None, 670).unwrap();
        state.update_status(670);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        state.engine.control(Control::Skip, None, 700).unwrap();
        state.update_status(700);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
    }

    #[test]
    fn unanswered_prompts_chime_each_minute_and_pause_while_locked() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.observe(1500, Some(0), false);
        state.update_status(1500);
        assert_eq!(state.take_changes().unwrap().chimes, 1);

        state.next_prompt_chime_at = Some(state.now());
        assert_eq!(state.take_changes().unwrap().chimes, 1);

        state.engine.observe(1561, Some(4800), false);
        state.update_status(1561);
        assert_eq!(state.status.timer.actively_working, false);
        assert_eq!(state.take_changes().unwrap().chimes, 0);

        state.engine.observe(1561, None, true);
        state.update_status(1561);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
        state.engine.observe(1621, None, false);
        state.update_status(1621);
        assert_eq!(state.take_changes().unwrap().chimes, 0);
    }

    #[test]
    fn extension_summary_reports_count_and_active_work_time() {
        let directory = tempfile::tempdir().unwrap();
        let mut state = DesktopState::load(directory.path().into(), false).unwrap();
        state.engine.observe(1500, None, false);
        state.update_status(1500);
        let first = state.take_changes().unwrap();
        assert!(state.engine.act(Action::Snooze, 1500));
        state.engine.observe(1800, None, false);
        state.update_status(1800);
        let next = state.take_changes().unwrap();
        let payload = serde_json::to_value(next.status).unwrap();
        assert_eq!(payload["extensionCount"], 1);
        assert_eq!(payload["activeWorkSeconds"], 1800);
        assert_eq!(first.status.timer.prompt, Some(Prompt::TakeBreak));
    }
}
