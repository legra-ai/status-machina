# Retry policy and caller-owned wait checkpoints

Status Machina computes retry decisions and holds accepted wake intents. The
caller owns the clock, external effects, scheduler, encoding and storage.

## Explicit attempt and outcome decisions

`RetryPolicy::builder().max_attempts(n)` counts the initial operation and requires
at least two attempts. `.indefinite_attempts()` explicitly removes the attempt
limit; neither choice supplies a default. Fixed delays, capped exponential delays
and an optional elapsed window still apply. An indefinite policy accepts the
caller's full `u32` failure count without clamping it to a fictitious finite
limit. Saturating delay growth remains bounded even for `u32::MAX`.

`schedule_outcome(RetryOutcome::Retryable, failures, elapsed)` requests a delay
when the limits allow it. `RetryOutcome::Terminal` requests no retry and returns
`RetrySchedule::Exhausted`. `schedule(failures, elapsed)` evaluates an external
failure the caller has already classified as retryable. Zero failures never
request a wake. A rejected local transition is not an external failure: do not
increment a business attempt or implicitly schedule a retry for it. A duplicate
reminder is likewise not another attempt.

Python requires `max_attempts=None` for indefinite attempts; Node requires
`maxAttempts: null`. Their `schedule_outcome("terminal", failures, elapsed)` and
`scheduleOutcome('terminal', failures, elapsed)` methods mirror the Rust outcome
classification. Both still require an explicit elapsed window (`None`/`null` for
indefinite elapsed time). All time and counts are supplied by the caller.

## Move complete local wait state

A wait belongs to a typed caller-supplied instance identity. Each accepted wait
has an operation identity, monotonic generation, civil deadline, payload and
local registration acknowledgement. Machine revision is not part of the wake
correlation; unrelated transitions do not invalidate an accepted wait.

Rust `RetryWaits::into_snapshot()` consumes the owner and moves its payloads;
`RetryWaitSnapshot` exposes `instance_id()`, `generation()`, `capacity()` and
`entries()`/`into_entries()`. Each `RetryWaitRecord` exposes `intent()` and
`registered()`. `into_parts()` on the record and then its `WakeIntent` lets a
caller move payloads into its own encoder without requiring `Clone`.

Restore decoded records through:

```rust,ignore
let waits = RetryWaits::restore(instance_id, generation, capacity, records)?;
```

A decoded record is constructed with
`RetryWaitRecord::new(correlation, deadline, payload, registered)`; a returned
scheduler correlation is reconstructed with `WaitCorrelation::new`. Construction
grants no authority. The checked restore validates the entire set before
returning an owner:

- Capacity is explicit and in `1..=4096`; only `capacity + 1` input records can be
  consumed, and at most `capacity` retained.
- Every correlation belongs to the supplied instance and has a nonzero
  generation no greater than the supplied counter.
- Operations and generations are unique within the active set.
- The counter survives even when every wait has been cancelled or consumed.
  Reusing zero after an empty checkpoint could let an old reminder match a new
  wait. An exhausted `u64` counter cannot wrap or replace accepted work.

The caller must retain the complete counter and active set for that identity.
If the state is lost or a fresh ephemeral incarnation is desired, supply a fresh
instance identity. Do not run two independently authoritative owners for the
same restored identity. Validation cannot authenticate caller-owned storage or
prove that the caller supplied its latest checkpoint.

`MachineDefinition::restore` separately restores an explicitly selected state,
caller-owned data and caller-supplied instance identity. It checks the state and
invariant without replaying entry actions or effects. Combine it with checked
wait restoration when the waits live in that data. Its new revision starts at
zero; accepted wake correlations still use instance/operation/generation.

## Native checkpoints and external registrations

Python `waits.snapshot()` returns frozen `RetryWaitSnapshot` and
`RetryWaitRecord` dataclasses. `RetryWaits.restore(checkpoint)` checks their full
state in the kernel. The snapshot contains no native handle and can be encoded
with a caller-selected format, including pickle when its identities and
payloads permit that format. The live native wait owner itself remains
unpickleable.

Node `waits.snapshot()` returns the readonly `RetryWaitSnapshot` shape, with
`RetryWaitRecord` entries; `RetryWaits.restore(checkpoint)` validates it through
the same kernel. Generations are BigInts, instants are Dates and identities keep
Map equality. The caller chooses an encoding that preserves those types and
rebuilds `WaitCorrelation` values after decoding. Plain JSON does not encode a
BigInt or preserve object-token identity.

Native snapshots share payload references without cloning them. Candidate-data
snapshots (`deepcopy` or `clone(copyPayload)`) remain independent operations;
the caller must choose payload copying appropriate to its transaction boundary.
All checkpoint collections remain capped at4096 entries. Payload byte sizes and
identity/encoding costs remain the caller's responsibility.

The registered flag records the owner's local acknowledgement, not the state of
an external scheduler after a restart. Restoring it never schedules a timer,
re-registers a wake, invokes a callback or replays an effect. The caller
reconciles registrations and forwards reminders. Lost acknowledgements may
cause duplicate external registration, but exact correlation matching and
once-only consumption prevent another business attempt. The core has no
scheduler, resolver, driver, runtime, serializer or storage dependency.

Invalid restored correlations, duplicate operations and duplicate generations
have distinct `RetryWaitError` variants. Native languages expose those as
`RetryWaitError` with `reason` values `invalid_correlation`,
`duplicate_operation`, or `duplicate_generation`. Existing capacity, exhaustion
and range errors retain their typed contexts.
