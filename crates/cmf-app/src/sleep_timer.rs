//! Sleep timer: pause playback after N minutes. Deadline bookkeeping only; the
//! device manager's tick fires it.

#[derive(Debug, Default)]
pub struct SleepTimer {
    ends_at: Option<u64>,
}

impl SleepTimer {
    /// Starts or restarts the timer; only the latest deadline counts.
    pub fn start(&mut self, minutes: u32, now: u64) {
        self.ends_at = Some(now + u64::from(minutes) * 60);
    }

    pub fn cancel(&mut self) {
        self.ends_at = None;
    }

    pub fn ends_at(&self) -> Option<u64> {
        self.ends_at
    }

    /// True exactly once when the deadline has passed.
    pub fn take_expired(&mut self, now: u64) -> bool {
        match self.ends_at {
            Some(t) if now >= t => {
                self.ends_at = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_once() {
        let mut t = SleepTimer::default();
        t.start(1, 100);
        assert_eq!(t.ends_at(), Some(160));
        assert!(!t.take_expired(159));
        assert!(t.take_expired(160));
        assert!(!t.take_expired(161));
        assert_eq!(t.ends_at(), None);
    }

    #[test]
    fn cancel_prevents_fire() {
        let mut t = SleepTimer::default();
        t.start(1, 100);
        t.cancel();
        assert!(!t.take_expired(1000));
    }

    #[test]
    fn restart_replaces_deadline() {
        let mut t = SleepTimer::default();
        t.start(1, 100);
        t.start(10, 100);
        assert!(!t.take_expired(160));
        assert!(t.take_expired(700));
    }
}
