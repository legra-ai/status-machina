"""Cold caller-owned wait state and explicit retry outcomes."""
import pickle
import unittest
from dataclasses import replace
from datetime import datetime, timedelta, timezone

from status_machina import (
    FixedDelay,
    RetryAt,
    RetryExhausted,
    RetryPolicy,
    RetryWaitError,
    RetryWaits,
    WaitCorrelation,
)

NOW = datetime(2026, 11, 29, tzinfo=timezone.utc)

class RetryRestoreTests(unittest.TestCase):
    def test_explicit_indefinite_and_terminal_outcomes(self):
        policy = RetryPolicy(delay=FixedDelay(timedelta(hours=3)), max_attempts=None, max_elapsed=None)
        self.assertEqual(policy.schedule(2**32-1, timedelta()), RetryAt(timedelta(hours=3)))
        self.assertIsInstance(policy.schedule_outcome("terminal", 1, timedelta()), RetryExhausted)
        self.assertEqual(policy.schedule_outcome("retryable", 1, timedelta()), RetryAt(timedelta(hours=3)))

    def test_cold_checkpoint_keeps_payload_registration_and_counter(self):
        waits = RetryWaits(instance="owner", capacity=2)
        first = waits.schedule("first", NOW, {"value": 7})
        waits.mark_registered(first)
        second = waits.schedule("second", NOW, {"value": 8})
        checkpoint = pickle.loads(pickle.dumps(waits.snapshot()))
        del waits
        restored = RetryWaits.restore(checkpoint)
        self.assertEqual(tuple(item.correlation for item in restored.pending()), (second,))
        self.assertEqual(restored.consume(first, NOW).payload, {"value": 7})
        self.assertIsNone(restored.consume(first, NOW))
        restored.cancel("second")
        empty = pickle.loads(pickle.dumps(restored.snapshot()))
        restored = RetryWaits.restore(empty)
        current = restored.schedule("first", NOW, None)
        self.assertEqual(current.generation, 3)
        self.assertFalse(restored.mark_registered(first))

    def test_checked_restore_refuses_foreign_and_duplicate_records(self):
        waits = RetryWaits(instance="owner", capacity=2)
        waits.schedule("first", NOW, object())
        checkpoint = waits.snapshot()
        record = checkpoint.entries[0]
        with self.assertRaises(RetryWaitError):
            RetryWaits.restore(replace(checkpoint, entries=(record, record)))
        foreign = replace(record, intent=replace(record.intent, correlation=WaitCorrelation("other", "first", 1)))
        with self.assertRaises(RetryWaitError):
            RetryWaits.restore(replace(checkpoint, entries=(foreign,)))
        self.assertIsNotNone(waits.get("first"))

    def test_restore_checks_generations_bounds_and_exhaustion(self):
        waits = RetryWaits(instance="owner", capacity=2)
        waits.schedule("first", NOW, 7)
        checkpoint = waits.snapshot()
        record = checkpoint.entries[0]
        for generation in (0, 2):
            invalid = replace(record, intent=replace(record.intent, correlation=WaitCorrelation("owner", "first", generation)))
            with self.assertRaises(RetryWaitError):
                RetryWaits.restore(replace(checkpoint, entries=(invalid,)))
        duplicate = replace(record, intent=replace(record.intent, correlation=WaitCorrelation("owner", "second", 1)))
        with self.assertRaises(RetryWaitError):
            RetryWaits.restore(replace(checkpoint, entries=(record, duplicate)))
        with self.assertRaises(RetryWaitError):
            RetryWaits.restore(replace(checkpoint, capacity=4097))
        exhausted = RetryWaits.restore(replace(checkpoint, generation=2**64-1, entries=()))
        with self.assertRaises(RetryWaitError):
            exhausted.schedule("first", NOW, 7)
        self.assertEqual(exhausted.snapshot().generation, 2**64-1)
