"""A state that no transition leaves must be terminal, natively and in portable records."""
import unittest
from enum import Enum, auto

from status_machina import (
    Behavior,
    BehaviorRef,
    BehaviorRegistry,
    BehaviorRole,
    BehaviorUse,
    Condition,
    DeadEndStateError,
    Definition,
    DefinitionError,
    DefinitionRecord,
    Disposition,
    DispositionRecord,
    Event,
    Ignored,
    PredicateRecord,
    RecordError,
    State,
    StateRecord,
    Transition,
    TransitionDefinitionRecord,
    UnreachableStateError,
)


class Job(Enum):
    QUEUED = auto()
    RUNNING = auto()
    DONE = auto()
    FAILED = auto()

class Signal(Enum):
    START = auto()
    FINISH = auto()
    FAIL = auto()
    RETRY = auto()
    POLL = auto()

class Story(Enum):
    ALWAYS = auto()

ALWAYS = BehaviorRef(Story.ALWAYS, 1)
REGISTRY = BehaviorRegistry((Behavior(ALWAYS, BehaviorRole.CONDITION, lambda *_: True),))
EDGES = (("start", Job.QUEUED, Signal.START, Job.RUNNING),
    ("finish", Job.RUNNING, Signal.FINISH, Job.DONE),
    ("fail", Job.RUNNING, Signal.FAIL, Job.FAILED))
POLL = Disposition("poll", Job.FAILED, Signal.POLL, Condition("late", lambda *_: True), "a late poll is harmless")

def job(terminal=(Job.DONE,), extra=(), dispositions=()):
    return Definition(id="job", initial=Job.QUEUED,
        states=tuple(State(state, terminal=state in terminal) for state in Job),
        transitions=(*(Transition(*edge) for edge in EDGES), *extra), dispositions=dispositions)

def record(terminal=(Job.DONE,), dispositions=()):
    return DefinitionRecord(id="job", initial=Job.QUEUED,
        states=tuple(StateRecord(state, terminal=state in terminal) for state in Job),
        transitions=tuple(TransitionDefinitionRecord(*edge) for edge in EDGES), dispositions=dispositions)

class DeadEndTests(unittest.TestCase):
    def test_an_unmarked_dead_end_is_refused_with_its_native_state(self):
        with self.assertRaises(DeadEndStateError) as caught:
            job()
        self.assertIsInstance(caught.exception, DefinitionError)
        self.assertEqual(dict(caught.exception.context),
            {"reason": "dead_end_not_terminal", "states": (Job.FAILED,)})

    def test_every_dead_end_is_named_in_declaration_order(self):
        with self.assertRaises(DeadEndStateError) as caught:
            job(terminal=())
        self.assertEqual(caught.exception.context["states"], (Job.DONE, Job.FAILED))

    def test_dispositions_do_not_count_as_leaving(self):
        with self.assertRaises(DeadEndStateError) as caught:
            job(dispositions=(POLL,))
        self.assertEqual(caught.exception.context["states"], (Job.FAILED,))

    def test_marked_dead_ends_are_accepted_and_may_keep_dispositions(self):
        machine = job(terminal=(Job.DONE, Job.FAILED), dispositions=(POLL,)).instantiate(id="j", data=None)
        machine.dispatch(Event(Signal.START, None))
        machine.dispatch(Event(Signal.FAIL, None))
        self.assertIsInstance(machine.dispatch(Event(Signal.POLL, None)), Ignored)
        self.assertEqual(machine.state, Job.FAILED)

    def test_self_transitions_are_an_exit(self):
        for internal in (False, True):
            with self.subTest(internal=internal):
                job(extra=(Transition("touch", Job.FAILED, Signal.POLL, Job.FAILED, internal=internal),))

    def test_a_cycle_without_terminal_states_is_accepted(self):
        job(terminal=(), extra=(Transition("retry", Job.FAILED, Signal.RETRY, Job.QUEUED),
            Transition("again", Job.DONE, Signal.RETRY, Job.QUEUED)))

    def test_unreachable_states_are_reported_first(self):
        with self.assertRaises(UnreachableStateError):
            Definition(id="job", initial=Job.QUEUED, states=(State(Job.QUEUED, terminal=True), State(Job.RUNNING)),
                transitions=())

    def test_records_refuse_the_same_dead_end_with_identical_context(self):
        poll = DispositionRecord("poll", Job.FAILED, Signal.POLL, PredicateRecord(BehaviorUse("late", ALWAYS)),
            "a late poll is harmless")
        for dispositions in ((), (poll,)):
            with self.subTest(dispositions=len(dispositions)):
                with self.assertRaises(RecordError) as caught:
                    record(dispositions=dispositions).bind(REGISTRY)
                self.assertEqual(dict(caught.exception.context),
                    {"reason": "dead_end_not_terminal", "states": (Job.FAILED,)})
                record(terminal=(Job.DONE, Job.FAILED), dispositions=dispositions).bind(REGISTRY)

if __name__ == "__main__":
    unittest.main()
