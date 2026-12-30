use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub work_minutes: u16,
    pub break_minutes: u16,
    pub work_inactivity_minutes: u16,
    pub continuous_activity_seconds: u16,
    pub activity_pause_seconds: u16,
    pub before_break_extension_minutes: u16,
    pub during_break_extension_minutes: u16,
    pub autostart: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            work_minutes: 25,
            break_minutes: 5,
            work_inactivity_minutes: 10,
            continuous_activity_seconds: 60,
            activity_pause_seconds: 30,
            before_break_extension_minutes: 5,
            during_break_extension_minutes: 1,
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
        if !(1..=240).contains(&self.work_inactivity_minutes) {
            return Err("Work inactivity must be between 1 and 240 minutes.");
        }
        if !(1..=3600).contains(&self.continuous_activity_seconds) {
            return Err("Continuous activity must be between 1 and 3600 seconds.");
        }
        if self.activity_pause_seconds > 3600 {
            return Err("Activity pause allowance must be between 0 and 3600 seconds.");
        }
        if !(1..=240).contains(&self.before_break_extension_minutes) {
            return Err("The extension before a break must be between 1 and 240 minutes.");
        }
        if !(1..=240).contains(&self.during_break_extension_minutes) {
            return Err("The extension during a break must be between 1 and 240 minutes.");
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
    BreakChoice,
    BreakActivity,
    BreakComplete,
    ResumePaused,
}

impl Prompt {
    pub fn chimes_while_working(self) -> bool {
        matches!(self, Self::TakeBreak | Self::BreakChoice | Self::BreakActivity)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    ResumeWork,
    WasAway,
    WasWorking,
    TakeBreak,
    Snooze,
    ContinueBreak,
    StartWork,
    ExtendWork,
    NotBack,
    ResumeTimer,
    StayPaused,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Control {
    Pause,
    Resume,
    Reset,
    Skip,
    EditRemaining,
    ResumeWork,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub settings: Settings,
    pub phase: Phase,
    pub prompt: Option<Prompt>,
    pub seconds_remaining: u64,
    pub duration_seconds: u64,
    pub paused: bool,
    pub awaiting_return: bool,
    pub timer_id: u64,
    pub idle_available: bool,
    pub inactive_minutes: Option<u64>,
    pub locked: bool,
    pub extension_count: u32,
    pub active_work_seconds: u64,
    pub actively_working: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Session {
    Work,
    Break,
    BeforeBreakExtension,
    DuringBreakExtension,
}

impl Session {
    fn is_work(self) -> bool {
        matches!(self, Self::Work | Self::BeforeBreakExtension | Self::DuringBreakExtension)
    }

    fn phase(self) -> Phase {
        match self {
            Self::Work => Phase::Working,
            Self::Break => Phase::Break,
            Self::BeforeBreakExtension | Self::DuringBreakExtension => Phase::Snoozed,
        }
    }

    fn configured_seconds(self, settings: Settings) -> u64 {
        let minutes = match self {
            Self::Work => settings.work_minutes,
            Self::Break => settings.break_minutes,
            Self::BeforeBreakExtension => settings.before_break_extension_minutes,
            Self::DuringBreakExtension => settings.during_break_extension_minutes,
        };
        u64::from(minutes) * 60
    }
}

mod timing;
use timing::{ContinuousActivity, Countdown};

struct IdleObservation {
    last_input_at: u64,
    idle_seconds: u64,
    asked: bool,
}

enum BreakReturn {
    FirstActivity { deadline: u64 },
    AfterNo,
}

pub struct Engine {
    settings: Settings,
    session: Session,
    clock: Countdown,
    expired: bool,
    timer_id: u64,
    prompt: Option<Prompt>,
    prompt_id: u64,
    offer_started_at: Option<u64>,
    offer_idle_since: Option<u64>,
    inactive_minutes: Option<u64>,
    break_return: Option<BreakReturn>,
    completed_breaks: u64,
    locked: bool,
    idle_available: bool,
    input_at: Option<u64>,
    activity: ContinuousActivity,
    idle_eligible_since: u64,
    idle: Option<IdleObservation>,
    returned_at: Option<u64>,
    extension_count: u32,
    active_work_seconds: u64,
}

impl Engine {
    /// Times are monotonic seconds on the same clock for the life of an engine.
    pub fn new(settings: Settings, now: u64) -> Self {
        let settings = settings.validate().unwrap_or_default();
        let session = Session::Work;
        Self {
            settings,
            session,
            clock: Countdown::new(session.configured_seconds(settings), now, false),
            expired: false,
            timer_id: 0,
            prompt: None,
            prompt_id: 0,
            offer_started_at: None,
            offer_idle_since: None,
            inactive_minutes: None,
            break_return: None,
            completed_breaks: 0,
            locked: false,
            idle_available: false,
            input_at: None,
            activity: ContinuousActivity::new(now),
            idle_eligible_since: now,
            idle: None,
            returned_at: None,
            extension_count: 0,
            active_work_seconds: 0,
        }
    }

    pub fn observe(&mut self, now: u64, idle_seconds: Option<u64>, locked: bool) {
        let unlocking = self.locked && !locked;
        if self.locked != locked {
            if locked && self.prompt != Some(Prompt::BreakChoice) {
                self.offer_idle_since.get_or_insert(now);
            }
            self.forget_idle(now);
            self.timer_id += 1;
        }
        self.locked = locked;
        if !locked {
            self.idle_available = idle_seconds.is_some();
            self.input_at = idle_seconds.and_then(|seconds| now.checked_sub(seconds));

            if self.session != Session::Break && !self.clock.paused() {
                self.observe_break_gap(now, idle_seconds, unlocking);
            }

            if let Some(seconds) = idle_seconds {
                if self.session == Session::Work
                    && !self.clock.paused()
                    && matches!(self.prompt, None | Some(Prompt::Away))
                {
                    self.observe_idle(now, seconds);
                }
            } else {
                self.activity = ContinuousActivity::new(now);
            }
        }
        self.advance(now);
    }

    // Lock and sleep interrupt sustained work, but still count toward an untimed break.
    fn forget_idle(&mut self, now: u64) {
        self.idle_available = false;
        self.input_at = None;
        self.activity = ContinuousActivity::new(now);
        self.reset_work_idle(now);
    }

    pub fn act(&mut self, action: Action, now: u64) -> bool {
        self.advance(now);
        if self.locked {
            return false;
        }

        use Action::*;

        match (self.prompt, action) {
            (Some(Prompt::Away), WasAway) => {
                let start = self.returned_at.unwrap_or(now).min(now);
                self.begin(Session::Work, start, now, false);
            }
            (Some(Prompt::Away), WasWorking) => {
                self.set_prompt(None);
                self.reset_work_idle(now);
                self.offer_idle_since = None;
            }
            (Some(Prompt::TakeBreak | Prompt::BreakChoice), TakeBreak) => {
                self.begin(Session::Break, now, now, false)
            }
            (Some(Prompt::TakeBreak | Prompt::BreakChoice), Snooze) => {
                self.begin(Session::BeforeBreakExtension, now, now, false);
            }
            (Some(Prompt::BreakActivity), ExtendWork) => {
                self.begin(Session::DuringBreakExtension, now, now, false);
            }
            (Some(Prompt::BreakActivity), ContinueBreak)
            | (Some(Prompt::ResumePaused), StayPaused) => {
                self.restart_activity(now);
            }
            (Some(Prompt::BreakActivity | Prompt::BreakChoice), StartWork)
            | (Some(Prompt::BreakComplete), ResumeWork) => {
                self.begin(Session::Work, now, now, false);
            }
            (Some(Prompt::BreakComplete), NotBack) => {
                self.break_return = Some(BreakReturn::AfterNo);
                self.restart_activity(now);
            }
            (Some(Prompt::ResumePaused), ResumeTimer) => self.resume(now),
            (Some(Prompt::ResumePaused), StartWork) if self.session == Session::Break => {
                self.begin(Session::Work, now, now, false);
            }
            _ => return false,
        }
        self.advance(now);
        true
    }

    pub fn control(
        &mut self,
        action: Control,
        seconds_remaining: Option<u64>,
        now: u64,
    ) -> Result<(), &'static str> {
        self.advance(now);
        if self.locked {
            return Err("Timer controls are unavailable while the computer is locked.");
        }

        match action {
            Control::Pause if !self.clock.paused() && !self.expired => {
                self.clock.pause(now);
                self.reset_work_idle(now);
                self.restart_activity(now);
            }
            Control::Resume if self.clock.paused() => {
                self.resume(now);
                return Ok(());
            }
            Control::Reset => {
                self.begin(self.session, now, now, self.clock.paused());
                return Ok(());
            }
            Control::Skip => {
                let next = if self.session == Session::Break {
                    Session::Work
                } else {
                    Session::Break
                };
                self.begin(next, now, now, false);
                return Ok(());
            }
            Control::ResumeWork if self.break_return.is_some() => {
                self.begin(Session::Work, now, now, false);
                return Ok(());
            }
            Control::EditRemaining if self.break_return.is_none() => {
                let seconds = seconds_remaining
                    .filter(|seconds| (1..=86_400).contains(seconds))
                    .ok_or("Remaining time must be between 1 second and 24 hours.")?;
                if seconds == self.clock.remaining(now) {
                    return Ok(());
                }
                self.clock.edit_remaining(seconds, now);
                self.reopen_work_clock();
            }
            _ => return Err("This action is unavailable right now."),
        }
        self.timer_id += 1;
        Ok(())
    }

    pub fn update_settings(&mut self, settings: Settings, now: u64) -> Result<(), &'static str> {
        settings.validate()?;
        let previous_duration = self.session.configured_seconds(self.settings);
        let duration = self.session.configured_seconds(settings);
        if settings.continuous_activity_seconds != self.settings.continuous_activity_seconds
            || settings.activity_pause_seconds != self.settings.activity_pause_seconds
        {
            self.activity = ContinuousActivity::new(now);
        }
        self.settings = settings;
        let elapsed = self.clock.elapsed(now);
        if self.break_return.is_none() && duration != previous_duration && duration > elapsed {
            self.clock.update_duration(duration, now);
            self.reopen_work_clock();
            self.timer_id += 1;
        }
        Ok(())
    }

    pub fn snapshot(&self, now: u64) -> Snapshot {
        Snapshot {
            settings: self.settings,
            phase: self.session.phase(),
            prompt: if self.locked { None } else { self.prompt },
            seconds_remaining: self.clock.remaining(now),
            duration_seconds: self.clock.duration_seconds,
            paused: self.clock.paused(),
            awaiting_return: self.break_return.is_some(),
            timer_id: self.timer_id,
            idle_available: self.idle_available,
            inactive_minutes: self.inactive_minutes,
            locked: self.locked,
            extension_count: self.extension_count,
            active_work_seconds: self.active_work_seconds
                + self.session.is_work().then(|| self.clock.elapsed(now)).unwrap_or(0),
            actively_working: !self.locked
                && self.idle_available
                && self.input_at.is_some_and(|input| {
                    now.saturating_sub(input)
                        <= u64::from(self.settings.activity_pause_seconds.max(1))
                })
                && (self.session.is_work() || self.prompt == Some(Prompt::BreakActivity)),
        }
    }

    pub fn pending_prompt(&self) -> Option<Prompt> {
        self.prompt
    }

    pub fn prompt_id(&self) -> u64 {
        self.prompt_id
    }

    pub fn completed_breaks(&self) -> u64 {
        self.completed_breaks
    }

    /// Both versions of the same break reminder share a single announcement.
    pub fn offer_started_at(&self) -> Option<u64> {
        self.offer_started_at
    }

    fn observe_break_gap(&mut self, now: u64, idle_seconds: Option<u64>, unlocking: bool) {
        let previous = self.offer_idle_since;
        // A wake without input can leave the same gap running. The normal work
        // inactivity rule restarts at unlock, but this interval can span it.
        let floor = previous.map_or(self.idle_eligible_since, |t| {
            t.min(self.idle_eligible_since)
        });
        let input = idle_seconds.map(|s| now.saturating_sub(s).max(floor));
        let end = if unlocking { Some(now) } else { input };
        if self.prompt == Some(Prompt::BreakChoice) {
            // Freeze the displayed duration on return, even if the user keeps typing.
            if let (Some(start), Some(minutes)) = (previous, self.inactive_minutes) {
                let returned = input.is_none_or(|t| t > start.saturating_add(1));
                let until = if returned { end.unwrap_or(now) } else { now };
                self.inactive_minutes = Some(minutes.max(until.saturating_sub(start) / 60));
                if returned {
                    self.offer_idle_since = None;
                }
            }
            return;
        }
        self.offer_idle_since = input;
        let deadline = self.clock.deadline().expect("running work timer");
        if now < deadline || self.prompt == Some(Prompt::Away) {
            return;
        }
        // Capture a completed gap before the first input clears the OS idle counter.
        // The OS can report the unlock keystroke just before the unlock event.
        let threshold = Session::Break.configured_seconds(self.settings);
        let completed = previous
            .zip(end)
            .filter(|(start, end)| *end >= deadline && end.saturating_sub(*start) >= threshold);
        let current = input.filter(|&t| now.saturating_sub(t) >= threshold);
        let fallback = input.is_none()
            && self
                .offer_started_at
                .is_some_and(|t| now.saturating_sub(t) >= threshold);
        if current.is_some() || completed.is_some() || fallback {
            self.inactive_minutes = current
                .map(|t| (now - t) / 60)
                .or_else(|| completed.map(|(start, end)| (end - start) / 60));
            self.offer_idle_since = current;
            self.offer_started_at.get_or_insert(now);
            self.set_prompt(Some(Prompt::BreakChoice));
        }
    }

    fn observe_idle(&mut self, now: u64, seconds: u64) {
        let last_input_at = now.saturating_sub(seconds).max(self.idle_eligible_since);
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
                } else if !previous.asked
                    && last_input_at.saturating_sub(previous.last_input_at)
                        >= self.inactivity_seconds()
                {
                    self.ask_away(Some(last_input_at));
                }
            } else {
                asked = previous.asked;
            }
        }
        self.idle = Some(IdleObservation {
            last_input_at,
            idle_seconds: seconds,
            asked,
        });
    }

    fn inactivity_seconds(&self) -> u64 {
        u64::from(self.settings.work_inactivity_minutes) * 60
    }

    fn ask_away(&mut self, returned_at: Option<u64>) {
        self.set_prompt(Some(Prompt::Away));
        self.returned_at = returned_at;
        if let Some(idle) = &mut self.idle {
            idle.asked = true;
        }
    }

    fn begin(&mut self, session: Session, start: u64, now: u64, paused: bool) {
        if self.session.is_work() {
            self.active_work_seconds += self.clock.elapsed(now);
        }
        if session == Session::Break || (session == Session::Work && self.session == Session::Break) {
            self.extension_count = 0;
            self.active_work_seconds = 0;
        }
        if matches!(session, Session::BeforeBreakExtension | Session::DuringBreakExtension)
            && self.session.is_work()
        {
            self.extension_count += 1;
        }
        self.session = session;
        self.clock = Countdown::new(session.configured_seconds(self.settings), start, paused);
        self.expired = false;
        self.timer_id += 1;
        self.break_return = None;
        self.restart_activity(now);
        self.reset_work_idle(now);
        self.offer_idle_since = None;
        self.returned_at = None;
    }

    fn resume(&mut self, now: u64) {
        self.clock.resume(now);
        self.timer_id += 1;
        self.restart_activity(now);
        self.reset_work_idle(now);
        self.offer_idle_since = None;
    }

    fn reopen_work_clock(&mut self) {
        self.expired = false;
        if matches!(self.prompt, Some(Prompt::TakeBreak | Prompt::BreakChoice)) {
            self.set_prompt(None);
            self.offer_idle_since = None;
        }
    }

    fn reset_work_idle(&mut self, now: u64) {
        self.idle = None;
        self.idle_eligible_since = now;
    }

    fn restart_activity(&mut self, now: u64) {
        self.set_prompt(None);
        self.activity = ContinuousActivity::new(now);
    }

    fn set_prompt(&mut self, prompt: Option<Prompt>) {
        if self.prompt != prompt {
            if prompt.is_none() {
                self.offer_started_at = None;
                self.inactive_minutes = None;
            }
            if prompt.is_some() {
                self.prompt_id += 1;
            }
            self.prompt = prompt;
        }
    }

    fn advance(&mut self, now: u64) {
        if self.locked {
            return;
        }

        if self.clock.paused() {
            self.ask_after_activity(now, Prompt::ResumePaused);
            return;
        }

        if self.clock.remaining(now) == 0 && !self.expired {
            self.expired = true;
            self.timer_id += 1;
            if self.session == Session::Break {
                self.completed_breaks += 1;
                self.break_return = Some(BreakReturn::FirstActivity {
                    deadline: self.clock.deadline().expect("running break"),
                });
                if self.prompt == Some(Prompt::BreakActivity) {
                    self.set_prompt(Some(Prompt::BreakComplete));
                }
            }
        }

        match self.break_return {
            Some(BreakReturn::FirstActivity { deadline }) => {
                if !self.idle_available || self.input_at.is_some_and(|input| input >= deadline) {
                    self.set_prompt(Some(Prompt::BreakComplete));
                }
            }
            Some(BreakReturn::AfterNo) => self.ask_after_activity(now, Prompt::BreakComplete),
            None if self.session == Session::Break => {
                self.ask_after_activity(now, Prompt::BreakActivity);
            }
            None if self.expired && self.prompt.is_none() => {
                if self.session == Session::Work
                    && self.idle_available
                    && self.idle.as_ref().is_some_and(|gap| {
                        !gap.asked
                            && now.saturating_sub(gap.last_input_at) >= self.inactivity_seconds()
                    })
                {
                    self.ask_away(None);
                } else {
                    self.offer_started_at = Some(now);
                    self.set_prompt(Some(Prompt::TakeBreak));
                }
            }
            None => {}
        }
    }

    fn ask_after_activity(&mut self, now: u64, prompt: Prompt) {
        if self.prompt.is_none()
            && self.activity.reached_threshold(
                now,
                self.input_at,
                u64::from(self.settings.continuous_activity_seconds),
                u64::from(self.settings.activity_pause_seconds),
            )
        {
            self.set_prompt(Some(prompt));
        }
    }
}
