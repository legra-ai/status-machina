import assert from 'node:assert/strict';
import test from 'node:test';
import { Duration, FixedDelay, RetryPolicy, RetryWaits, WaitCorrelation, RetryWaitError } from '@legra-ai/status-machina';
const NOW = new Date('2026-11-29T00:00:00Z');
test('indefinite policy and classified external outcomes', () => {
  const policy = new RetryPolicy({ delay: new FixedDelay(Duration.ofHours(3)), maxAttempts: null, maxElapsed: null });
  assert.ok(policy.schedule(0xffffffff, Duration.ZERO).delay.equals(Duration.ofHours(3)));
  assert.equal(policy.scheduleOutcome('terminal', 1, Duration.ZERO).kind, 'exhausted');
  assert.equal(policy.scheduleOutcome('retryable', 1, Duration.ZERO).kind, 'at');
});
test('caller-owned checkpoints retain registrations and empty generation', () => {
  let waits = new RetryWaits({ instance: 'owner', capacity: 2 });
  const first = waits.schedule('first', NOW, { value: 7 }); waits.markRegistered(first);
  const second = waits.schedule('second', NOW, { value: 8 });
  const checkpoint = waits.snapshot();
  waits = undefined;
  let restored = RetryWaits.restore(checkpoint);
  assert.ok(restored.pending()[0].correlation.equals(second));
  assert.deepEqual(restored.consume(first, NOW).payload, { value: 7 });
  assert.equal(restored.consume(first, NOW), undefined);
  restored.cancel('second');
  restored = RetryWaits.restore(restored.snapshot());
  assert.equal(restored.schedule('first', NOW, null).generation, 3n);
  assert.equal(restored.markRegistered(first), false);
});
test('checked restore rejects duplicates and foreign correlations atomically', () => {
  const waits = new RetryWaits({ instance: 'owner', capacity: 2 }); waits.schedule('first', NOW, { value: 1 });
  const checkpoint = waits.snapshot(), record = checkpoint.entries[0];
  assert.throws(() => RetryWaits.restore({ ...checkpoint, entries: [record, record] }), RetryWaitError);
  const intent = { ...record.intent, correlation: new WaitCorrelation({ instance: 'other', operation: 'first', generation: 1n }) };
  assert.throws(() => RetryWaits.restore({ ...checkpoint, entries: [{ ...record, intent }] }), RetryWaitError);
  assert.ok(waits.get('first'));
});
test('restore checks generation bounds, duplicate generations and exhaustion', () => {
  const waits = new RetryWaits({ instance: 'owner', capacity: 2 }); waits.schedule('first', NOW, 7);
  const checkpoint = waits.snapshot(), record = checkpoint.entries[0];
  for (const generation of [0n, 2n]) {
    const correlation = new WaitCorrelation({ instance: 'owner', operation: 'first', generation });
    assert.throws(() => RetryWaits.restore({ ...checkpoint, entries: [{ ...record, intent: { ...record.intent, correlation } }] }), RetryWaitError);
  }
  const correlation = new WaitCorrelation({ instance: 'owner', operation: 'second', generation: 1n });
  assert.throws(() => RetryWaits.restore({ ...checkpoint, entries: [record, { ...record, intent: { ...record.intent, correlation } }] }), RetryWaitError);
  assert.throws(() => RetryWaits.restore({ ...checkpoint, capacity: 4097 }), RetryWaitError);
  const exhausted = RetryWaits.restore({ ...checkpoint, generation: 0xffffffffffffffffn, entries: [] });
  assert.throws(() => exhausted.schedule('first', NOW, 7), RetryWaitError);
  assert.equal(exhausted.snapshot().generation, 0xffffffffffffffffn);
});
