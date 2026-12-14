use std::time::{Duration, Instant};

pub struct SprintTimer {
    duration: Duration,
    started_at: Option<Instant>,
}

impl Default for SprintTimer {
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(5 * 60),
            started_at: None,
        }
    }
}

impl SprintTimer {
    pub fn start(&mut self) {
        self.started_at = Some(Instant::now());
    }

    pub fn stop(&mut self) {
        self.started_at = None;
    }

    pub fn is_active(&mut self) -> bool {
        if let Some(start) = self.started_at {
            if start.elapsed() >= self.duration {
                self.started_at = None;
                false
            } else {
                true
            }
        } else {
            false
        }
    }

    pub fn remaining_mm_ss(&self) -> (u64, u64) {
        let Some(start) = self.started_at else {
            return (5, 0);
        };
        let left = self.duration.saturating_sub(start.elapsed()).as_secs();
        (left / 60, left % 60)
    }
}
