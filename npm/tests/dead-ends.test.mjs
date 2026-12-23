import assert from 'node:assert/strict';
import test from 'node:test';
import {
  BehaviorRef, BehaviorRegistry, BehaviorRole, BehaviorUse, DeadEndStateError, Definition, DefinitionError,
  DefinitionRecord, DispositionRecord, PredicateRecord, RecordError, StateRecord, TransitionDefinitionRecord,
  UnreachableStateError,
} from '@legra-ai/status-machina';

const Job = Object.freeze({ Queued: Symbol('queued'), Running: Symbol('running'), Done: Symbol('done'),
  Failed: Symbol('failed') });
const Signal = Object.freeze({ Start: Symbol('start'), Finish: Symbol('finish'), Fail: Symbol('fail'),
  Retry: Symbol('retry'), Poll: Symbol('poll') });
const ALWAYS = new BehaviorRef(Symbol('always'), 1);
const REGISTRY = new BehaviorRegistry({ implementations: [{ reference: ALWAYS, role: BehaviorRole.Condition, callback: () => true }] });
const EDGES = [
  { id: 'start', source: Job.Queued, event: Signal.Start, target: Job.Running },
  { id: 'finish', source: Job.Running, event: Signal.Finish, target: Job.Done },
  { id: 'fail', source: Job.Running, event: Signal.Fail, target: Job.Failed },
];
const POLL = { id: 'poll', source: Job.Failed, event: Signal.Poll, condition: { id: 'late', predicate: () => true },
  reason: 'a late poll is harmless' };
function job({ terminal = [Job.Done], extra = [], dispositions = [] } = {}) {
  return new Definition({ id: 'job', initial: Job.Queued,
    states: Object.values(Job).map(id => ({ id, terminal: terminal.includes(id) })),
    transitions: [...EDGES, ...extra], dispositions });
}
function record({ terminal = [Job.Done], dispositions = [] } = {}) {
  return new DefinitionRecord({ id: 'job', initial: Job.Queued,
    states: Object.values(Job).map(id => new StateRecord({ id, terminal: terminal.includes(id) })),
    transitions: EDGES.map(edge => new TransitionDefinitionRecord(edge)), dispositions });
}
function failure(build) {
  try { build(); } catch (error) { if (error instanceof DefinitionError) return error; throw error; }
  assert.fail('the definition was accepted');
}

test('an unmarked dead end is refused with its native state', () => {
  const error = failure(() => job());
  assert.ok(error instanceof DeadEndStateError);
  assert.deepEqual({ ...error.context }, { reason: 'dead_end_not_terminal', states: [Job.Failed] });
  assert.ok(Object.isFrozen(error.context.states));
});

test('every dead end is named in declaration order', () => {
  assert.deepEqual(failure(() => job({ terminal: [] })).context.states, [Job.Done, Job.Failed]);
});

test('dispositions do not count as leaving', () => {
  const error = failure(() => job({ dispositions: [POLL] }));
  assert.ok(error instanceof DeadEndStateError);
  assert.deepEqual(error.context.states, [Job.Failed]);
});

test('marked dead ends are accepted and may keep dispositions', () => {
  const machine = job({ terminal: [Job.Done, Job.Failed], dispositions: [POLL] }).instantiate({ id: 'j', data: null });
  machine.dispatch({ kind: Signal.Start, payload: undefined });
  machine.dispatch({ kind: Signal.Fail, payload: undefined });
  assert.equal(machine.dispatch({ kind: Signal.Poll, payload: undefined }).kind, 'ignored');
  assert.equal(machine.state, Job.Failed);
  machine.dispose();
});

test('self-transitions are an exit', () => {
  for (const internal of [false, true]) {
    job({ extra: [{ id: 'touch', source: Job.Failed, event: Signal.Poll, target: Job.Failed, internal }] });
  }
});

test('a cycle without terminal states is accepted', () => {
  job({ terminal: [], extra: [{ id: 'retry', source: Job.Failed, event: Signal.Retry, target: Job.Queued },
    { id: 'again', source: Job.Done, event: Signal.Retry, target: Job.Queued }] });
});

test('unreachable states are reported first', () => {
  assert.ok(failure(() => new Definition({ id: 'job', initial: Job.Queued,
    states: [{ id: Job.Queued, terminal: true }, { id: Job.Running }], transitions: [] })) instanceof UnreachableStateError);
});

test('records refuse the same dead end with identical context', () => {
  const poll = new DispositionRecord({ id: 'poll', source: Job.Failed, event: Signal.Poll,
    condition: new PredicateRecord(new BehaviorUse('late', ALWAYS)), reason: 'a late poll is harmless' });
  for (const dispositions of [[], [poll]]) {
    const error = failure(() => record({ dispositions }).bind(REGISTRY));
    assert.equal(error.constructor, RecordError);
    assert.deepEqual({ ...error.context }, { reason: 'dead_end_not_terminal', states: [Job.Failed] });
    record({ terminal: [Job.Done, Job.Failed], dispositions }).bind(REGISTRY);
  }
});
