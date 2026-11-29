//! Caller-owned wait checkpoints preserve authority without replaying work.

use std::time::SystemTime;

use status_machina::{
    MachineInstanceId,
    OperationId,
    RetryWaitError,
    RetryWaitRecord,
    RetryWaits,
    WaitCorrelation,
};
use uuid::Uuid;

fn instance(seed: u128) -> MachineInstanceId {
    MachineInstanceId::try_new(Uuid::from_u128(
        0x018f_0000_0000_7000_8000_0000_0000_0000 + seed,
    ))
    .unwrap()
}
fn operation(name: &str) -> OperationId {
    OperationId::try_new(name).unwrap()
}
fn record(owner: u128, name: &str, generation: u64) -> RetryWaitRecord<()> {
    RetryWaitRecord::new(
        WaitCorrelation::new(instance(owner), operation(name), generation),
        SystemTime::UNIX_EPOCH,
        (),
        false,
    )
}

#[test]
fn moving_a_checkpoint_preserves_non_clone_payloads_and_registration() {
    #[derive(Debug)]
    struct Owned(u32);
    let mut waits = RetryWaits::<Owned>::builder(instance(1))
        .capacity(2)
        .build()
        .unwrap();
    let registered = waits
        .schedule(operation("first"), SystemTime::UNIX_EPOCH, Owned(7))
        .unwrap();
    waits.mark_registered(&registered);
    let pending = waits
        .schedule(operation("second"), SystemTime::UNIX_EPOCH, Owned(8))
        .unwrap();
    let snapshot = waits.into_snapshot();
    let owner = snapshot.instance_id();
    let generation = snapshot.generation();
    let capacity = snapshot.capacity();
    let mut restored =
        RetryWaits::restore(owner, generation, capacity, snapshot.into_entries()).unwrap();
    assert_eq!(restored.pending().count(), 1);
    assert_eq!(restored.pending().next().unwrap().correlation(), &pending);
    assert_eq!(
        restored
            .consume(&registered, SystemTime::UNIX_EPOCH)
            .unwrap()
            .payload()
            .0,
        7
    );
    assert!(
        restored
            .consume(&registered, SystemTime::UNIX_EPOCH)
            .is_none()
    );
    assert_eq!(
        restored
            .consume(&pending, SystemTime::UNIX_EPOCH)
            .unwrap()
            .payload()
            .0,
        8
    );
}

#[test]
fn an_empty_checkpoint_never_recycles_a_cancelled_correlation() {
    let mut waits = RetryWaits::<()>::builder(instance(1))
        .capacity(1)
        .build()
        .unwrap();
    let stale = waits
        .schedule(operation("first"), SystemTime::UNIX_EPOCH, ())
        .unwrap();
    waits.cancel(&operation("first"));
    let snapshot = waits.into_snapshot();
    assert_eq!(snapshot.generation(), 1);
    let mut restored = RetryWaits::restore(
        snapshot.instance_id(),
        snapshot.generation(),
        snapshot.capacity(),
        snapshot.into_entries(),
    )
    .unwrap();
    let current = restored
        .schedule(operation("first"), SystemTime::UNIX_EPOCH, ())
        .unwrap();
    assert_eq!(current.generation(), 2);
    assert!(!restored.mark_registered(&stale));
    assert!(!restored.is_due(&stale, SystemTime::UNIX_EPOCH));
}

#[test]
fn malformed_checkpoints_fail_before_exposing_an_owner() {
    // bounded: three malformed fixtures, each containing one record.
    for entries in [
        vec![record(2, "first", 1)],
        vec![record(1, "first", 0)],
        vec![record(1, "first", 3)],
    ] {
        assert!(matches!(
            RetryWaits::restore(instance(1), 2, 2, entries),
            Err(RetryWaitError::InvalidCorrelation)
        ));
    }
    assert!(matches!(
        RetryWaits::restore(
            instance(1),
            2,
            2,
            [record(1, "first", 1), record(1, "first", 2)]
        ),
        Err(RetryWaitError::DuplicateOperation)
    ));
    assert!(matches!(
        RetryWaits::restore(
            instance(1),
            2,
            2,
            [record(1, "first", 1), record(1, "second", 1)]
        ),
        Err(RetryWaitError::DuplicateGeneration)
    ));
    assert!(matches!(
        RetryWaits::restore(
            instance(1),
            2,
            1,
            [record(1, "first", 1), record(1, "second", 2)]
        ),
        Err(RetryWaitError::CapacityReached)
    ));
    for capacity in [0, 4097, usize::MAX] {
        assert!(matches!(
            RetryWaits::restore(
                instance(1),
                0,
                capacity,
                std::iter::empty::<RetryWaitRecord<()>>()
            ),
            Err(RetryWaitError::InvalidCapacity)
        ));
    }
}

#[test]
fn hostile_input_is_only_consumed_up_to_the_capacity_plus_one() {
    let mut consumed = 0;
    let entries = std::iter::from_fn(|| {
        consumed += 1;
        Some(record(1, "first", 1))
    });
    assert!(matches!(
        RetryWaits::restore(instance(1), 1, 1, entries),
        Err(RetryWaitError::CapacityReached)
    ));
    assert_eq!(consumed, 2);
}

#[test]
fn restored_exhausted_generation_never_wraps_or_replaces_current_work() {
    let mut restored =
        RetryWaits::restore(instance(1), u64::MAX, 1, [record(1, "first", u64::MAX)]).unwrap();
    assert_eq!(
        restored.schedule(operation("first"), SystemTime::UNIX_EPOCH, ()),
        Err(RetryWaitError::GenerationExhausted)
    );
    assert_eq!(
        restored
            .get(&operation("first"))
            .unwrap()
            .correlation()
            .generation(),
        u64::MAX
    );
}

#[test]
fn the_maximum_bounded_checkpoint_roundtrips_without_losing_entries() {
    let mut waits = RetryWaits::<usize>::builder(instance(1))
        .capacity(4096)
        .build()
        .unwrap();
    for index in 0..4096 {
        waits
            .schedule(
                operation(&format!("operation-{index}")),
                SystemTime::UNIX_EPOCH,
                index,
            )
            .unwrap();
    }
    let snapshot = waits.into_snapshot();
    assert_eq!(snapshot.entries().len(), 4096);
    let restored = RetryWaits::restore(
        snapshot.instance_id(),
        snapshot.generation(),
        snapshot.capacity(),
        snapshot.into_entries(),
    )
    .unwrap();
    assert_eq!(restored.pending().count(), 4096);
    assert_eq!(
        *restored
            .get(&operation("operation-4095"))
            .unwrap()
            .payload(),
        4095
    );
}
