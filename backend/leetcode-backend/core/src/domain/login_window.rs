/// How long a login capture stays active once the capture tool has started it.
const TTL_MS: u64 = 5 * 60 * 1000;

/// When the one login capture that may run stops being active.
#[derive(Debug, Default)]
pub struct LoginWindow {
    until: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureStart {
    /// False when a capture was already running; it is never replaced.
    pub started: bool,
    pub expires_at: u64,
}

impl LoginWindow {
    pub fn active_until(&self, now: u64) -> Option<u64> {
        self.until.filter(|&until| now < until)
    }

    pub fn start(&mut self, now: u64) -> CaptureStart {
        if let Some(expires_at) = self.active_until(now) {
            return CaptureStart { started: false, expires_at };
        }
        let expires_at = now + TTL_MS;
        self.until = Some(expires_at);
        CaptureStart { started: true, expires_at }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_running_capture_when_another_is_started_then_the_first_keeps_its_end_until_it_has_passed() {
        let mut window = LoginWindow::default();
        assert_eq!(window.start(1_000), CaptureStart { started: true, expires_at: 1_000 + TTL_MS });
        assert_eq!(window.start(2_000), CaptureStart { started: false, expires_at: 1_000 + TTL_MS });
        assert_eq!(window.active_until(1_000 + TTL_MS), None);
        assert!(window.start(1_000 + TTL_MS).started);
    }
}
