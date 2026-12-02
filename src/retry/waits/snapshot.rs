//! Typed caller-owned checkpoints; no encoding, I/O or scheduling.

use std::time::SystemTime;

use super::{
    RetryWaitError,
    RetryWaits,
    WaitCorrelation,
    WakeIntent,
};

/// One accepted wait and its local registration acknowledgement.
///
/// Construction grants no authority; [`RetryWaits::restore`] checks the
/// complete bounded set before exposing a usable owner.
#[derive(Clone, Debug)]
pub struct RetryWaitRecord<P, I: crate::MachineIds = crate::DefaultIds> {
    pub(super) intent: WakeIntent<P, I>,
    pub(super) registered: bool,
}

impl<P, I: crate::MachineIds> RetryWaitRecord<P, I> {
    /// Reconstruct caller-owned scheduling metadata without replaying effects.
    pub const fn new(
        correlation: WaitCorrelation<I>,
        deadline: SystemTime,
        payload: P,
        registered: bool,
    ) -> Self {
        Self {
            intent: WakeIntent {
                correlation,
                deadline,
                payload,
            },
            registered,
        }
    }

    /// The accepted intent, including its exact correlation and deadline.
    pub const fn intent(&self) -> &WakeIntent<P, I> {
        &self.intent
    }

    /// Whether the owner acknowledged external scheduler registration.
    ///
    /// This flag does not prove that an external scheduler survived a restart.
    /// The caller owns reconciliation with that scheduler.
    pub const fn registered(&self) -> bool {
        self.registered
    }

    /// Move the intent and acknowledgement without cloning its payload.
    pub fn into_parts(self) -> (WakeIntent<P, I>, bool) {
        (self.intent, self.registered)
    }
}

/// Bounded consuming export of one wait owner's complete local state.
///
/// Generation remains significant even with no entries. The caller owns the
/// encoding, storage and external-registration reconciliation. Restoring this
/// value runs no callbacks and releases no effects.
#[derive(Clone, Debug)]
pub struct RetryWaitSnapshot<P, I: crate::MachineIds = crate::DefaultIds> {
    instance: I::Instance,
    generation: u64,
    capacity: usize,
    // bounded: moved from an owner whose explicit capacity is at most4096.
    entries: Vec<RetryWaitRecord<P, I>>,
}

impl<P, I: crate::MachineIds> RetryWaitSnapshot<P, I> {
    /// Identity supplied by the caller when this owner was created.
    pub fn instance_id(&self) -> I::Instance {
        self.instance.clone()
    }
    /// Last assigned generation, including consumed or cancelled waits.
    pub const fn generation(&self) -> u64 {
        self.generation
    }
    /// Explicit maximum active-wait count, within1..=4096.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }
    /// Borrow the bounded records for caller-owned encoding.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = &RetryWaitRecord<P, I>> {
        self.entries.iter()
    }
    /// Move records without requiring payloads to implement `Clone`.
    pub fn into_entries(self) -> impl ExactSizeIterator<Item = RetryWaitRecord<P, I>> {
        self.entries.into_iter()
    }
}

impl<P, I: crate::MachineIds> RetryWaits<P, I> {
    /// Move the entire local owner state into a bounded caller-owned
    /// checkpoint.
    pub fn into_snapshot(self) -> RetryWaitSnapshot<P, I> {
        RetryWaitSnapshot {
            instance: self.instance,
            generation: self.generation,
            capacity: self.capacity,
            entries: self.entries,
        }
    }

    /// Validate and restore caller-owned wait state without running effects.
    ///
    /// Input is pulled incrementally and at most `capacity + 1` records are
    /// read. Instance identity, nonzero generations no greater than the
    /// supplied counter, and unique operations and generations are checked
    /// before an owner is returned. Empty owners retain the supplied
    /// generation.
    ///
    /// # Errors
    /// Returns an invalid capacity, excess entries, invalid correlation or
    /// duplicate-operation/generation error. No partial owner is exposed.
    pub fn restore(
        instance: I::Instance,
        generation: u64,
        capacity: usize,
        entries: impl IntoIterator<Item = RetryWaitRecord<P, I>>,
    ) -> Result<Self, RetryWaitError> {
        let mut owner = Self::builder(instance).capacity(capacity).build()?;
        owner.generation = generation;
        for entry in entries {
            if owner.entries.len() == capacity {
                return Err(RetryWaitError::CapacityReached);
            }
            let correlation = entry.intent.correlation();
            if correlation.instance_id() != owner.instance
                || correlation.generation() == 0
                || correlation.generation() > generation
            {
                return Err(RetryWaitError::InvalidCorrelation);
            }
            if owner
                .entries
                .iter()
                .any(|other| other.intent.correlation().operation() == correlation.operation())
            {
                return Err(RetryWaitError::DuplicateOperation);
            }
            if owner
                .entries
                .iter()
                .any(|other| other.intent.correlation().generation() == correlation.generation())
            {
                return Err(RetryWaitError::DuplicateGeneration);
            }
            owner.entries.push(entry);
        }
        Ok(owner)
    }
}
