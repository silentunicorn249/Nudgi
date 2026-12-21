/// The saved preference describes the dial. A hidden question only borrows the
/// window until its own deadline, even if the timer changes in the meantime.
#[derive(Default)]
pub struct Visibility {
    pub dial: bool,
    prompt: Option<u64>,
    return_at: Option<u64>,
}

impl Visibility {
    pub fn new(dial: bool) -> Self {
        Self {
            dial,
            ..Self::default()
        }
    }
    pub fn update(&mut self, prompt: Option<u64>, now: u64) {
        if self.prompt != prompt {
            self.dial = true;
            self.prompt = prompt;
            self.return_at = None;
        }
        if self.return_at.is_some_and(|deadline| now >= deadline) {
            self.return_at = None;
        }
    }
    pub fn toggle(&mut self, now: u64, delay: u16) {
        if self.prompt.is_some() {
            self.return_at = if self.return_at.is_some() {
                None
            } else {
                Some(now + u64::from(delay) * 60)
            };
        } else {
            self.dial = !self.dial;
        }
    }
    pub fn visible(&self) -> bool {
        self.dial && self.return_at.is_none()
    }
    pub fn due(&self, now: u64) -> bool {
        self.return_at.is_some_and(|deadline| now >= deadline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_hide_restarts_the_delay() {
        let mut v = Visibility::new(false);
        v.update(Some(1), 0);
        assert!(v.visible());
        v.toggle(10, 1);
        assert!(!v.visible());
        v.toggle(30, 1);
        assert!(v.visible());
        v.toggle(40, 1);
        v.update(Some(1), 70);
        assert!(!v.visible());
        assert!(v.due(100));
        v.update(Some(1), 100);
        assert!(v.visible());
    }
    #[test]
    fn replacing_or_answering_cancels_the_old_deadline() {
        let mut v = Visibility::default();
        v.update(Some(7), 1);
        v.toggle(2, 1);
        v.update(Some(8), 3);
        assert!(v.visible());
        v.toggle(4, 2);
        assert!(!v.due(62));
        v.update(None, 5);
        assert!(v.visible());
        v.toggle(6, 1);
        v.update(None, 125);
        assert!(!v.visible());
    }
}
