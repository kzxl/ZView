use std::time::{Duration, Instant};
use zero_ui::UiContext;

pub struct SlideshowTimer {
    active: bool,
    interval_secs: u32,
    next_tick_at: Option<Instant>,
}

impl Default for SlideshowTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl SlideshowTimer {
    pub fn new() -> Self {
        Self {
            active: false,
            interval_secs: 3,
            next_tick_at: None,
        }
    }

    pub fn set_active(&mut self, active: bool, interval_secs: u32, ctx: &mut UiContext) {
        self.active = active;
        self.interval_secs = interval_secs.clamp(1, 60);
        if active {
            let delay = Duration::from_secs(self.interval_secs as u64);
            self.next_tick_at = Some(Instant::now() + delay);
            ctx.request_redraw_after(delay);
        } else {
            self.next_tick_at = None;
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn poll_due(&mut self, ctx: &mut UiContext) -> bool {
        if !self.active {
            return false;
        }
        let delay = Duration::from_secs(self.interval_secs.clamp(1, 60) as u64);
        let now = Instant::now();
        match self.next_tick_at {
            Some(target) if now >= target => {
                self.next_tick_at = Some(now + delay);
                ctx.request_redraw_after(delay);
                true
            }
            Some(target) => {
                ctx.request_redraw_after(target.saturating_duration_since(now));
                false
            }
            None => {
                self.next_tick_at = Some(now + delay);
                ctx.request_redraw_after(delay);
                false
            }
        }
    }
}
