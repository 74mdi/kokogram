use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

/// Token buckets keyed by string ("login:1.2.3.4", "msg:42"). Refill is continuous.
#[derive(Default)]
pub struct Limiter {
    b: Mutex<HashMap<String, (f64, Instant)>>,
}

impl Limiter {
    /// `burst` tokens max, refilled at `per_sec`. Returns false when empty.
    pub fn allow(&self, key: &str, burst: f64, per_sec: f64) -> bool {
        let mut m = self.b.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if m.len() > 20_000 {
            m.retain(|_, (_, t)| now.duration_since(*t).as_secs() < 600);
        }
        let e = m.entry(key.to_string()).or_insert((burst, now));
        let el = now.duration_since(e.1).as_secs_f64();
        e.0 = (e.0 + el * per_sec).min(burst);
        e.1 = now;
        if e.0 >= 1.0 {
            e.0 -= 1.0;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn burst_then_block() {
        let l = Limiter::default();
        assert!(l.allow("k", 3.0, 0.0));
        assert!(l.allow("k", 3.0, 0.0));
        assert!(l.allow("k", 3.0, 0.0));
        assert!(!l.allow("k", 3.0, 0.0));
        assert!(l.allow("other", 3.0, 0.0));
    }
}
