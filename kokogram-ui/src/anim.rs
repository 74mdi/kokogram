//! Tween driver: cubic-bezier easing from the shared tokens, no dependencies.
//! The UI starts a tick subscription only while a tween runs, so nothing wakes at rest.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static REDUCED: AtomicBool = AtomicBool::new(false);

/// Reduce motion: every tween jumps straight to its target.
pub fn set_reduced(on: bool) {
    REDUCED.store(on, Ordering::Relaxed);
}

pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Solves a CSS-style cubic-bezier(x1, y1, x2, y2) at progress `x` in 0..=1.
pub fn bezier([x1, y1, x2, y2]: [f32; 4], x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let sx = |t: f32| ((ax * t + bx) * t + cx) * t;
    let sy = |t: f32| ((ay * t + by) * t + cy) * t;
    let dx = |t: f32| (3.0 * ax * t + 2.0 * bx) * t + cx;
    let mut t = x;
    for _ in 0..8 {
        let e = sx(t) - x;
        if e.abs() < 1e-5 {
            return sy(t);
        }
        let d = dx(t);
        if d.abs() < 1e-6 {
            break;
        }
        t -= e / d;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    t = x;
    for _ in 0..24 {
        let e = sx(t);
        if (e - x).abs() < 1e-5 {
            break;
        }
        if e < x { lo = t } else { hi = t }
        t = (lo + hi) / 2.0;
    }
    sy(t)
}

#[derive(Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Option<Instant>,
    dur: Duration,
    curve: [f32; 4],
}

impl Tween {
    pub fn new(value: f32, dur_ms: u64, curve: [f32; 4]) -> Self {
        Tween { from: value, to: value, start: None, dur: Duration::from_millis(dur_ms), curve }
    }

    pub fn value(&self) -> f32 {
        match self.start {
            Some(s) if !self.dur.is_zero() && !reduced() => {
                let p = (s.elapsed().as_secs_f32() / self.dur.as_secs_f32()).min(1.0);
                self.from + (self.to - self.from) * bezier(self.curve, p)
            }
            _ => self.to,
        }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn running(&self) -> bool {
        !reduced() && self.start.map(|s| s.elapsed() < self.dur).unwrap_or(false)
    }

    /// Moves toward `to` from wherever the tween is now. A no-op when already heading there.
    pub fn go(&mut self, to: f32) {
        if (to - self.to).abs() < f32::EPSILON {
            return;
        }
        self.from = self.value();
        self.to = to;
        self.start = Some(Instant::now());
    }

    /// Call from the tick handler: drops the finished animation so the tick subscription can stop.
    pub fn settle(&mut self) {
        if !self.running() {
            self.start = None;
            self.from = self.to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OUT: [f32; 4] = [0.16, 1.0, 0.3, 1.0];
    #[test]
    fn endpoints_and_monotonic() {
        assert!(bezier(OUT, 0.0).abs() < 1e-4 && (bezier(OUT, 1.0) - 1.0).abs() < 1e-4);
        let mut last = 0.0;
        for i in 0..=100 {
            let v = bezier(OUT, i as f32 / 100.0);
            assert!(v >= last - 1e-4);
            last = v;
        }
        assert!(bezier(OUT, 0.5) > 0.8, "ease-out is front loaded");
    }
    #[test]
    fn tween_reaches_target_and_stops() {
        let mut t = Tween::new(0.0, 0, OUT);
        t.go(10.0);
        assert_eq!(t.value(), 10.0);
        t.settle();
        assert!(!t.running());
    }
    #[test]
    fn reduced_motion_jumps() {
        let mut t = Tween::new(0.0, 500, OUT);
        set_reduced(true);
        t.go(4.0);
        assert_eq!(t.value(), 4.0);
        assert!(!t.running());
        set_reduced(false);
    }
}
