use serde::{Deserialize, Serialize};

const IDLE_THRESHOLD: u64 = 10 * 60;
const SNOOZE_DURATION: u64 = 5 * 60;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub work_minutes: u16,
    pub break_minutes: u16,
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            work_minutes: 25,
            break_minutes: 5,
            autostart: true,
        }
    }
}

impl Settings {
    pub fn validate(self) -> Result<Self, &'static str> {
        if !(1..=240).contains(&self.work_minutes) {
            return Err("Work duration must be between 1 and 240 minutes.");
        }
        if !(1..=120).contains(&self.break_minutes) {
            return Err("Break duration must be between 1 and 120 minutes.");
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Working,
    Break,
    Snoozed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Prompt {
    Away,
    TakeBreak,
    BreakComplete,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    ResumeWork,
    WasAway,
    WasWorking,
    TakeBreak,
    Snooze,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub settings: Settings,
    pub phase: Phase,
    pub prompt: Option<Prompt>,
    pub seconds_remaining: u64,
    pub idle_available: bool,
    pub locked: bool,
}

struct IdleObservation {
    last_input_at: u64,
    idle_seconds: u64,
    qualified: bool,
    asked: bool,
}

pub struct Engine {
    settings: Settings,
    phase: Phase,
    work_started_at: u64,
    phase_deadline: u64,
    prompt: Option<Prompt>,
    locked: bool,
    idle_available: bool,
    idle_eligible_since: u64,
    idle: Option<IdleObservation>,
    returned_at: Option<u64>,
}

impl Engine {
    /// Times are monotonic seconds on the same clock for the life of an engine.
    pub fn new(settings: Settings, now: u64) -> Self {
        Self {
            settings: if settings.validate().is_ok() {
                settings
            } else {
                Settings::default()
            },
            phase: Phase::Working,
            work_started_at: now,
            phase_deadline: 0,
            prompt: None,
            locked: false,
            idle_available: false,
            idle_eligible_since: now,
            idle: None,
            returned_at: None,
        }
    }

    pub fn observe(&mut self, now: u64, idle_seconds: Option<u64>, locked: bool) {
        if self.locked != locked {
            self.forget_idle(now);
        }
        self.locked = locked;
        self.idle_available = idle_seconds.is_some();
        if !locked && self.phase == Phase::Working {
            if let Some(seconds) = idle_seconds {
                self.observe_idle(now, seconds);
            }
        }
        self.advance(now);
    }

    /// Rebase idle evidence after a known gap in observation, such as system sleep.
    /// Keep the work deadline and an unanswered prompt.
    pub fn forget_idle(&mut self, now: u64) {
        self.idle_available = false;
        self.idle_eligible_since = now;
        self.idle = None;
    }

    pub fn act(&mut self, action: Action, now: u64) -> bool {
        self.advance(now);
        if self.locked {
            return false;
        }

        use Action::*;

        match (self.phase, self.prompt, action) {
            (Phase::Working, Some(Prompt::Away), WasAway) => {
                self.begin_work(self.returned_at.unwrap_or(now).min(now), now);
            }
            (Phase::Working, Some(Prompt::Away), WasWorking) => {
                self.prompt = None;
                self.returned_at = None;
            }
            (_, Some(Prompt::TakeBreak), TakeBreak) => {
                self.begin_break(now);
            }
            (_, Some(Prompt::TakeBreak), Snooze) => {
                self.phase = Phase::Snoozed;
                self.phase_deadline = now.saturating_add(SNOOZE_DURATION);
                self.prompt = None;
            }
            (Phase::Break, Some(Prompt::BreakComplete), ResumeWork) => {
                self.begin_work(now, now);
            }
            _ => return false,
        }
        self.advance(now);
        true
    }

    pub fn update_settings(&mut self, settings: Settings, now: u64) -> Result<(), &'static str> {
        settings.validate()?;
        let old_deadline = self.deadline();
        self.settings = settings;
        if self.phase == Phase::Working
            && self.prompt == Some(Prompt::TakeBreak)
            && old_deadline <= now
            && self.deadline() > now
        {
            self.prompt = None;
        }
        self.advance(now);
        Ok(())
    }

    pub fn snapshot(&self, now: u64) -> Snapshot {
        Snapshot {
            settings: self.settings,
            phase: self.phase,
            prompt: if self.locked { None } else { self.prompt },
            seconds_remaining: self.deadline().saturating_sub(now),
            idle_available: self.idle_available,
            locked: self.locked,
        }
    }

    pub fn pending_prompt(&self) -> Option<Prompt> {
        self.prompt
    }

    fn observe_idle(&mut self, now: u64, seconds: u64) {
        let last_input_at = now.saturating_sub(seconds).max(self.idle_eligible_since);
        let qualified = now.saturating_sub(last_input_at) >= IDLE_THRESHOLD;
        let prior = self.idle.take();
        let resumed = prior.as_ref().is_some_and(|previous| {
            seconds < previous.idle_seconds
                || last_input_at > previous.last_input_at.saturating_add(1)
        });
        let mut asked = false;

        if let Some(previous) = prior {
            if resumed {
                if self.prompt == Some(Prompt::Away) {
                    self.returned_at.get_or_insert(last_input_at);
                } else if previous.qualified && !previous.asked {
                    self.ask_away(Some(last_input_at));
                }
            } else {
                asked = previous.asked;
            }
        }
        self.idle = Some(IdleObservation {
            last_input_at,
            idle_seconds: seconds,
            qualified,
            asked,
        });
    }

    fn ask_away(&mut self, returned_at: Option<u64>) {
        self.prompt = Some(Prompt::Away);
        self.returned_at = returned_at;
        if let Some(idle) = &mut self.idle {
            idle.asked = true;
        }
    }

    fn deadline(&self) -> u64 {
        match self.phase {
            Phase::Working => self
                .work_started_at
                .saturating_add(u64::from(self.settings.work_minutes) * 60),
            Phase::Break | Phase::Snoozed => self.phase_deadline,
        }
    }

    fn begin_work(&mut self, work_started_at: u64, now: u64) {
        self.phase = Phase::Working;
        self.work_started_at = work_started_at;
        self.prompt = None;
        self.returned_at = None;
        self.reset_idle(now);
    }

    fn begin_break(&mut self, start: u64) {
        self.phase = Phase::Break;
        self.phase_deadline = start.saturating_add(u64::from(self.settings.break_minutes) * 60);
        self.prompt = None;
        self.reset_idle(start);
    }

    fn reset_idle(&mut self, now: u64) {
        self.idle = None;
        self.idle_eligible_since = now;
    }

    fn advance(&mut self, now: u64) {
        if self.locked || self.prompt == Some(Prompt::Away) || now < self.deadline() {
            return;
        }
        match self.phase {
            Phase::Break => self.prompt = Some(Prompt::BreakComplete),
            Phase::Snoozed => self.prompt = Some(Prompt::TakeBreak),
            Phase::Working => {
                if self.idle_available
                    && self
                        .idle
                        .as_ref()
                        .is_some_and(|gap| gap.qualified && !gap.asked)
                {
                    self.ask_away(None);
                } else {
                    self.prompt = Some(Prompt::TakeBreak);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::new(Settings::default(), 0)
    }

    #[test]
    fn break_requires_acceptance_and_gets_its_full_duration() {
        let mut timer = engine();
        assert!(!timer.act(Action::TakeBreak, 20 * 60));
        timer.observe(25 * 60, Some(0), false);
        assert_eq!(timer.snapshot(25 * 60).prompt, Some(Prompt::TakeBreak));
        timer.observe(27 * 60, Some(0), false);
        assert_eq!(timer.snapshot(27 * 60).phase, Phase::Working);
        assert_eq!(timer.snapshot(27 * 60).prompt, Some(Prompt::TakeBreak));
        assert!(timer.act(Action::TakeBreak, 27 * 60));
        assert_eq!(timer.snapshot(27 * 60).phase, Phase::Break);
        assert_eq!(timer.snapshot(27 * 60).seconds_remaining, 5 * 60);
        timer.observe(32 * 60, Some(0), false);
        assert_eq!(timer.snapshot(32 * 60).prompt, Some(Prompt::BreakComplete));
        assert!(timer.act(Action::ResumeWork, 33 * 60));
        assert_eq!(timer.snapshot(33 * 60).phase, Phase::Working);
        assert_eq!(timer.snapshot(33 * 60).seconds_remaining, 25 * 60);
    }

    #[test]
    fn clock_mode_reminds_at_the_deadline_and_respects_snooze() {
        let mut timer = engine();
        timer.observe(1499, None, false);
        assert_eq!(timer.snapshot(1499).seconds_remaining, 1);
        assert_eq!(timer.snapshot(1499).prompt, None);
        timer.observe(1500, None, false);
        assert_eq!(timer.snapshot(1500).prompt, Some(Prompt::TakeBreak));
        assert!(timer.act(Action::Snooze, 1501));
        timer.observe(1800, None, false);
        assert_eq!(timer.snapshot(1800).prompt, None);
        timer.observe(1801, None, false);
        assert_eq!(timer.snapshot(1801).prompt, Some(Prompt::TakeBreak));
    }

    #[test]
    fn returning_before_ten_minutes_does_not_prompt() {
        let mut timer = engine();
        timer.observe(599, Some(599), false);
        timer.observe(601, Some(1), false);
        assert_eq!(timer.snapshot(601).prompt, None);
    }

    #[test]
    fn quiet_work_counts_and_the_same_gap_is_only_asked_about_once() {
        let mut timer = engine();
        timer.observe(10 * 60, Some(600), false);
        assert_eq!(timer.snapshot(600).prompt, None);
        timer.observe(601, Some(0), false);
        assert_eq!(timer.snapshot(601).prompt, Some(Prompt::Away));
        assert!(timer.act(Action::WasWorking, 620));
        assert_eq!(timer.snapshot(620).seconds_remaining, 880);
        timer.observe(621, Some(0), false);
        assert_eq!(timer.snapshot(621).prompt, None);
    }

    #[test]
    fn asking_at_the_deadline_then_confirming_work_offers_a_break() {
        let mut timer = engine();
        timer.observe(1500, Some(900), false);
        assert_eq!(timer.snapshot(1500).prompt, Some(Prompt::Away));
        assert!(timer.act(Action::WasWorking, 1510));
        timer.observe(1510, Some(910), false);
        assert_eq!(timer.snapshot(1510).prompt, Some(Prompt::TakeBreak));
    }

    #[test]
    fn an_away_confirmation_starts_a_fresh_interval_from_the_return() {
        let mut timer = engine();
        timer.observe(1500, Some(900), false);
        timer.observe(1540, Some(1), false);
        assert_eq!(timer.snapshot(1540).prompt, Some(Prompt::Away));
        assert!(timer.act(Action::WasAway, 1560));
        assert_eq!(timer.snapshot(1560).seconds_remaining, 1479);
    }

    #[test]
    fn idle_query_failure_cannot_look_like_a_return() {
        let mut timer = engine();
        timer.observe(600, Some(600), false);
        timer.observe(610, None, false);
        assert_eq!(timer.snapshot(610).prompt, None);
        assert!(!timer.snapshot(610).idle_available);
        timer.observe(1500, None, false);
        assert_eq!(timer.snapshot(1500).prompt, Some(Prompt::TakeBreak));
    }

    #[test]
    fn a_valid_return_after_a_failed_sample_can_use_the_confirmed_gap() {
        let mut timer = engine();
        timer.observe(600, Some(600), false);
        timer.observe(610, None, false);
        timer.observe(620, Some(0), false);
        assert_eq!(timer.snapshot(620).prompt, Some(Prompt::Away));

        timer.observe(621, Some(1), true);
        assert_eq!(timer.snapshot(621).prompt, None);
        assert_eq!(timer.pending_prompt(), Some(Prompt::Away));
        timer.observe(630, Some(0), false);
        assert_eq!(timer.snapshot(630).prompt, Some(Prompt::Away));
    }

    #[test]
    fn lock_and_resume_preserve_the_deadline_without_inferring_an_idle_gap() {
        let mut timer = engine();
        timer.observe(710, Some(700), false);
        timer.observe(800, Some(790), true);
        timer.observe(1500, Some(1490), true);
        assert_eq!(timer.snapshot(1500).prompt, None);
        timer.observe(1520, Some(1510), false);
        assert_eq!(timer.snapshot(1520).prompt, Some(Prompt::TakeBreak));
        timer.observe(1521, Some(1), false);
        assert_eq!(timer.snapshot(1521).prompt, Some(Prompt::TakeBreak));
    }

    #[test]
    fn ignores_idle_time_from_before_app_start() {
        let mut timer = Engine::new(Settings::default(), 1000);
        timer.observe(1010, Some(950), false);
        timer.observe(1020, Some(0), false);
        assert_eq!(timer.snapshot(1020).prompt, None);
    }

    #[test]
    fn updating_work_duration_preserves_the_work_already_counted() {
        let mut timer = engine();
        let settings = Settings {
            work_minutes: 30,
            ..Settings::default()
        };
        timer.update_settings(settings, 20 * 60).unwrap();
        assert_eq!(timer.snapshot(20 * 60).seconds_remaining, 10 * 60);
        let invalid = Settings {
            work_minutes: 0,
            ..settings
        };
        assert!(timer.update_settings(invalid, 20 * 60).is_err());
        assert_eq!(timer.snapshot(20 * 60).settings, settings);
    }
}
