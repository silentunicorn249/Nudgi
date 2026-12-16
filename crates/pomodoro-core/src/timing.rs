pub(super) struct Countdown {
    pub duration_seconds: u64,
    elapsed_at_anchor: u64,
    running_since: Option<u64>,
    expires_at_elapsed: u64,
}

impl Countdown {
    pub fn new(seconds: u64, now: u64, paused: bool) -> Self {
        Self {
            duration_seconds: seconds,
            elapsed_at_anchor: 0,
            running_since: (!paused).then_some(now),
            expires_at_elapsed: seconds,
        }
    }

    pub fn elapsed(&self, now: u64) -> u64 {
        let running = self
            .running_since
            .map_or(0, |since| now.saturating_sub(since));
        self.elapsed_at_anchor
            .saturating_add(running)
            .min(self.expires_at_elapsed)
    }

    pub fn remaining(&self, now: u64) -> u64 {
        self.expires_at_elapsed - self.elapsed(now)
    }

    pub fn paused(&self) -> bool {
        self.running_since.is_none()
    }

    pub fn deadline(&self) -> Option<u64> {
        self.running_since
            .map(|since| since.saturating_add(self.expires_at_elapsed - self.elapsed_at_anchor))
    }

    pub fn pause(&mut self, now: u64) {
        self.elapsed_at_anchor = self.elapsed(now);
        self.running_since = None;
    }

    pub fn resume(&mut self, now: u64) {
        self.running_since = Some(now);
    }

    pub fn edit_remaining(&mut self, seconds: u64, now: u64) {
        self.duration_seconds = self.duration_seconds.max(seconds);
        self.set_deadline(self.elapsed(now).saturating_add(seconds), now);
    }

    pub fn update_duration(&mut self, duration: u64, now: u64) {
        self.duration_seconds = duration;
        self.set_deadline(duration, now);
    }

    fn set_deadline(&mut self, expires_at_elapsed: u64, now: u64) {
        self.elapsed_at_anchor = self.elapsed(now);
        self.running_since = self.running_since.map(|_| now);
        self.expires_at_elapsed = expires_at_elapsed;
    }
}

pub(super) struct ContinuousActivity {
    eligible_since: u64,
    started_at: Option<u64>,
    last_input_at: Option<u64>,
}

impl ContinuousActivity {
    pub fn new(now: u64) -> Self {
        Self {
            eligible_since: now,
            started_at: None,
            last_input_at: None,
        }
    }

    pub fn eligible_since(&self) -> u64 {
        self.eligible_since
    }

    pub fn reached_threshold(
        &mut self,
        now: u64,
        input_at: Option<u64>,
        threshold: u64,
        allowance: u64,
    ) -> bool {
        let Some(input) = input_at.filter(|&input| {
            input >= self.eligible_since && now.saturating_sub(input) <= allowance
        }) else {
            self.started_at = None;
            self.last_input_at = None;
            return false;
        };

        // At this clock's resolution, consecutive zero-idle samples count as continuous.
        let input_gap_limit = allowance.max(1);
        if self
            .last_input_at
            .is_some_and(|previous| input.saturating_sub(previous) > input_gap_limit)
        {
            self.started_at = None;
        }
        let started_at = *self.started_at.get_or_insert(input);
        self.last_input_at = Some(input);
        // Count short gaps between inputs. A single input followed by silence does not qualify.
        input.saturating_sub(started_at) >= threshold
    }
}
