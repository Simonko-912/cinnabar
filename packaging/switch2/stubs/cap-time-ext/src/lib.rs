//! The slice of `cap-time-ext` the clocks host uses, over the stub `cap-std`.
//!
//! The two extension traits are the whole public surface that matters here:
//! `now`/`resolution` on each clock. They forward to std.

use cap_std::time::{Duration, Instant, MonotonicClock, SystemClock, SystemTime};

/// `now`/`resolution` for the monotonic clock.
pub trait MonotonicClockExt {
    /// The current reading.
    fn now(&self) -> Instant;

    /// The clock's granularity.
    fn resolution(&self) -> Duration;
}

impl MonotonicClockExt for MonotonicClock {
    fn now(&self) -> Instant {
        Instant::from_std(std::time::Instant::now())
    }

    fn resolution(&self) -> Duration {
        // A coarse but honest floor for a hand-held console's clock.
        Duration::from_micros(1)
    }
}

/// `now`/`resolution` for the wall clock.
pub trait SystemClockExt {
    /// The current moment.
    fn now(&self) -> SystemTime;

    /// The clock's granularity.
    fn resolution(&self) -> Duration;
}

impl SystemClockExt for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::from_std(std::time::SystemTime::now())
    }

    fn resolution(&self) -> Duration {
        Duration::from_micros(1)
    }
}
