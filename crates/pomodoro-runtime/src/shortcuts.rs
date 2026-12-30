use pomodoro_core::{Action, Control, Phase, Prompt, Snapshot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Command {
    Toggle,
    Pause,
    Skip,
    Reset,
    Hide,
    Break,
    Extend,
    Continue,
    Work,
    Away,
    Working,
    No,
    Stay,
}
use Command::*;

pub type Bindings = BTreeMap<Command, String>;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub bindings: Bindings,
    pub show_hints: bool,
    pub delay_minutes: u16,
}

impl Default for Preferences {
    fn default() -> Self {
        let bindings = [
            (Toggle, 'T'),
            (Pause, 'P'),
            (Skip, 'S'),
            (Reset, 'R'),
            (Hide, 'H'),
            (Break, 'B'),
            (Extend, 'E'),
            (Continue, 'C'),
            (Work, 'W'),
            (Away, 'A'),
            (Working, 'I'),
            (No, 'N'),
            (Stay, 'K'),
        ]
        .into_iter()
        .map(|(cmd, key)| (cmd, format!("Ctrl+Shift+{key}")))
        .collect();
        Self {
            bindings,
            show_hints: true,
            delay_minutes: 1,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Patch {
    bindings: Option<Bindings>,
    show_hints: Option<bool>,
    delay_minutes: Option<u16>,
}

impl Preferences {
    pub(crate) fn apply(&mut self, patch: Patch) -> Result<(), &'static str> {
        if let Some(bindings) = patch.bindings {
            self.bindings.extend(bindings);
        }
        if let Some(show) = patch.show_hints {
            self.show_hints = show;
        }
        if let Some(delay) = patch.delay_minutes {
            self.delay_minutes = delay;
        }
        self.validate()
    }

    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        if !(1..=1440).contains(&self.delay_minutes) {
            return Err("Reminder delay must be 1 to 1440 minutes.");
        }
        let mut seen = BTreeSet::new();
        for binding in self.bindings.values().filter(|s| !s.is_empty()) {
            // Require a canonical order to catch duplicate combinations before saving.
            let (mods, key) = binding.rsplit_once('+').ok_or("Include a modifier key.")?;
            let mut allowed = ["Ctrl", "Alt", "Shift", "Super"].into_iter();
            if mods.split('+').any(|m| !allowed.any(|a| a == m))
                || !(key.len() == 1
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
            {
                return Err("Use a modifier with a letter or digit.");
            }
            if !seen.insert(binding) {
                return Err("Choose a different shortcut for each action.");
            }
        }
        Ok(())
    }
}

impl Command {
    pub fn global(self) -> bool {
        matches!(self, Toggle | Pause | Skip | Reset | Hide)
    }

    pub fn control(self, timer: &Snapshot) -> Option<Control> {
        if timer.locked {
            return None;
        }
        match self {
            Pause if !timer.awaiting_return && timer.seconds_remaining > 0 => {
                Some(if timer.paused {
                    Control::Resume
                } else {
                    Control::Pause
                })
            }
            Skip if !timer.awaiting_return => Some(Control::Skip),
            Reset => Some(Control::Reset),
            _ => None,
        }
    }

    pub fn answer(self, timer: &Snapshot) -> Option<Action> {
        if timer.locked {
            return None;
        }
        Some(match (timer.prompt?, self) {
            (Prompt::Away, Away) => Action::WasAway,
            (Prompt::Away, Working) => Action::WasWorking,
            (Prompt::TakeBreak | Prompt::BreakChoice, Break) => Action::TakeBreak,
            (Prompt::TakeBreak | Prompt::BreakChoice, Extend) => Action::Snooze,
            (Prompt::BreakActivity, Continue) => Action::ContinueBreak,
            (Prompt::BreakActivity | Prompt::BreakChoice, Work) => Action::StartWork,
            (Prompt::BreakActivity, Extend) => Action::ExtendWork,
            (Prompt::BreakComplete, Work) => Action::ResumeWork,
            (Prompt::BreakComplete, No) => Action::NotBack,
            (Prompt::ResumePaused, Pause) => Action::ResumeTimer,
            (Prompt::ResumePaused, Stay) => Action::StayPaused,
            (Prompt::ResumePaused, Work) if timer.phase == Phase::Break => Action::StartWork,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pomodoro_core::{Engine, Settings};
    #[test]
    fn routes_only_available_answers_and_controls() {
        let mut t = Engine::new(Settings::default(), 0).snapshot(0);
        assert_eq!(Pause.control(&t), Some(Control::Pause));
        t.prompt = Some(Prompt::TakeBreak);
        t.seconds_remaining = 0;
        assert_eq!(Pause.control(&t), None);
        assert_eq!(Skip.control(&t), Some(Control::Skip));
        assert_eq!(Extend.answer(&t), Some(Action::Snooze));
        assert_eq!(Work.answer(&t), None);
        t.prompt = Some(Prompt::BreakChoice);
        assert_eq!(Work.answer(&t), Some(Action::StartWork));
        assert_eq!(Break.answer(&t), Some(Action::TakeBreak));
        assert_eq!(Extend.answer(&t), Some(Action::Snooze));
        t.phase = Phase::Break;
        t.prompt = Some(Prompt::BreakActivity);
        assert_eq!(Extend.answer(&t), Some(Action::ExtendWork));
        t.prompt = Some(Prompt::BreakComplete);
        t.awaiting_return = true;
        assert_eq!(Extend.answer(&t), None);
        assert_eq!(Work.answer(&t), Some(Action::ResumeWork));
        assert_eq!(Skip.control(&t), None);
        assert_eq!(Reset.control(&t), Some(Control::Reset));
        t.locked = true;
        assert_eq!(Work.answer(&t), None);
        assert_eq!(Reset.control(&t), None);
    }
    #[test]
    fn paused_break_has_an_extra_choice() {
        let mut t = Engine::new(Settings::default(), 0).snapshot(0);
        t.paused = true;
        t.prompt = Some(Prompt::ResumePaused);
        assert_eq!(Pause.control(&t), Some(Control::Resume));
        assert_eq!(Work.answer(&t), None);
        t.phase = Phase::Break;
        assert_eq!(Work.answer(&t), Some(Action::StartWork));
    }
}
