use std::time::Duration;

mod waits;
pub use waits::{
    RetryWaitError,
    RetryWaitRecord,
    RetryWaitSnapshot,
    RetryWaits,
    RetryWaitsBuilder,
    WaitCorrelation,
    WakeIntent,
};

/// Caller classification of an external operation's outcome.
///
/// Rejected local transitions are not external failures and must not be counted
/// or submitted for retry evaluation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryOutcome {
    /// The failed external operation may be attempted again.
    Retryable,
    /// The operation completed or failed permanently; never request a retry.
    Terminal,
}

/// Declarative retry decision evaluated using caller-supplied attempt data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetrySchedule {
    /// Request a wake after this delay; no timer is created by this crate.
    At(Duration),
    /// No retry is allowed by the outcome, attempt count, or elapsed-time
    /// bound.
    Exhausted,
}

/// Invalid retry configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum RetryPolicyBuildError {
    /// A retry delay must be positive.
    #[error("retry delay must be greater than zero")]
    ZeroDelay,
    /// Maximum attempts must include at least the initial operation.
    #[error("maximum attempts must be at least two")]
    TooFewAttempts,
    /// An exponential cap must be at least the initial delay.
    #[error("maximum delay must be at least the initial delay")]
    CapBelowInitial,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DelayRule {
    Fixed(Duration),
    Exponential {
        initial: Duration,
        maximum: Duration,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AttemptLimit {
    Finite(u32),
    Indefinite,
}

/// Fixed or capped exponential retry policy with explicit attempt limits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RetryPolicy {
    delay: DelayRule,
    max_attempts: AttemptLimit,
    max_elapsed: Option<Duration>,
}

impl RetryPolicy {
    /// Start constructing a retry policy.
    #[must_use]
    pub const fn builder() -> RetryPolicyBuilder {
        RetryPolicyBuilder {
            delay: None,
            max_attempts: None,
            max_elapsed: None,
        }
    }

    /// Evaluate an explicitly classified external outcome using caller-owned
    /// data.
    ///
    /// Terminal outcomes never request a wake. Counts include the initial
    /// attempt; zero means no failed operation and never requests a wake.
    /// No clock is read.
    #[must_use]
    pub fn schedule_outcome(
        self,
        outcome: RetryOutcome,
        failed_attempts: u32,
        elapsed: Duration,
    ) -> RetrySchedule {
        if outcome == RetryOutcome::Terminal {
            return RetrySchedule::Exhausted;
        }
        self.schedule(failed_attempts, elapsed)
    }

    /// Evaluate a retryable external failure from caller-owned counts and time.
    ///
    /// The caller has already classified this failure as retryable. Use
    /// [`Self::schedule_outcome`] when that classification is part of
    /// evaluation.
    #[must_use]
    pub fn schedule(self, failed_attempts: u32, elapsed: Duration) -> RetrySchedule {
        if failed_attempts == 0
            || matches!(self.max_attempts, AttemptLimit::Finite(limit) if failed_attempts >= limit)
        {
            return RetrySchedule::Exhausted;
        }
        let delay = match self.delay {
            DelayRule::Fixed(delay) => delay,
            DelayRule::Exponential { initial, maximum } => {
                let mut delay = initial;
                // bounded: a positive Duration reaches any representable cap
                // within 94 doublings, even from one nanosecond.
                for _ in 1..failed_attempts {
                    if delay == maximum {
                        break;
                    }
                    delay = delay.checked_mul(2).unwrap_or(maximum).min(maximum);
                }
                delay
            }
        };
        if self.max_elapsed.is_some_and(|limit| {
            elapsed
                .checked_add(delay)
                .is_none_or(|next_elapsed| next_elapsed > limit)
        }) {
            return RetrySchedule::Exhausted;
        }
        RetrySchedule::At(delay)
    }
}

/// Builder for validated retry limits and delay rules.
pub struct RetryPolicyBuilder {
    delay: Option<DelayRule>,
    max_attempts: Option<AttemptLimit>,
    max_elapsed: Option<Duration>,
}

impl RetryPolicyBuilder {
    /// Retry after a constant positive delay.
    #[must_use]
    pub const fn fixed_delay(mut self, delay: Duration) -> Self {
        self.delay = Some(DelayRule::Fixed(delay));
        self
    }

    /// Retry with doubling delay, capped at `maximum`.
    #[must_use]
    pub const fn exponential_backoff(mut self, initial: Duration, maximum: Duration) -> Self {
        self.delay = Some(DelayRule::Exponential { initial, maximum });
        self
    }

    /// Bound total operation attempts, including the initial attempt.
    #[must_use]
    pub const fn max_attempts(mut self, attempts: u32) -> Self {
        self.max_attempts = Some(AttemptLimit::Finite(attempts));
        self
    }

    /// Explicitly retry without an attempt-count bound.
    ///
    /// Delay caps and any configured elapsed-time window still apply. Counts
    /// remain caller-owned; this policy never increments or clamps them.
    #[must_use]
    pub const fn indefinite_attempts(mut self) -> Self {
        self.max_attempts = Some(AttemptLimit::Indefinite);
        self
    }

    /// Optionally bound elapsed time from the operation's first attempt.
    #[must_use]
    pub const fn max_elapsed(mut self, elapsed: Duration) -> Self {
        self.max_elapsed = Some(elapsed);
        self
    }

    /// Validate and build the policy.
    ///
    /// # Errors
    ///
    /// Returns an error when delay or attempt limits are absent or invalid.
    pub fn build(self) -> Result<RetryPolicy, RetryPolicyBuildError> {
        let delay = self.delay.ok_or(RetryPolicyBuildError::ZeroDelay)?;
        let (initial, maximum) = match delay {
            DelayRule::Fixed(value) => (value, value),
            DelayRule::Exponential { initial, maximum } => (initial, maximum),
        };
        if initial.is_zero() {
            return Err(RetryPolicyBuildError::ZeroDelay);
        }
        if maximum < initial {
            return Err(RetryPolicyBuildError::CapBelowInitial);
        }
        let max_attempts = self
            .max_attempts
            .ok_or(RetryPolicyBuildError::TooFewAttempts)?;
        if matches!(max_attempts, AttemptLimit::Finite(attempts) if attempts < 2) {
            return Err(RetryPolicyBuildError::TooFewAttempts);
        }
        Ok(RetryPolicy {
            delay,
            max_attempts,
            max_elapsed: self.max_elapsed,
        })
    }
}
