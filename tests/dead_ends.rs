//! A state that no transition leaves must be marked terminal: construction
//! refuses an unmarked dead end through native builders and record binding
//! alike.
use status_machina::{
    BehaviorRef,
    BehaviorRegistry,
    BehaviorUse,
    Condition,
    ConditionRecord,
    DefinitionBuildError,
    DefinitionBuilder,
    DefinitionRecord,
    DispositionRecord,
    EventDisposition,
    MachineDefinition,
    MachineIds,
    RecordBuildError,
    StateDefinition,
    StateRecord,
    Transition,
    TransitionDefinitionRecord,
};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Ids;
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Job {
    Queued,
    Running,
    Done,
    Failed,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Signal {
    Start,
    Finish,
    Fail,
    Retry,
    Poll,
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Edge {
    Start,
    Finish,
    Fail,
    Retry,
    Poll,
    Touch,
}
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum Story {
    Always,
}
impl MachineIds for Ids {
    type Definition = u8;
    type Instance = u8;
    type State = Job;
    type Event = Signal;
    type Transition = Edge;
    type Action = u8;
    type Condition = u8;
    type Effect = u8;
    type Disposition = u8;
    type Capability = u8;
    type Operation = u8;
    type Scenario = u8;
    type Assertion = u8;
    type Scope = u8;
    type Behavior = Story;
    type Implementation = u8;
}

type Definition = MachineDefinition<(), (), (), (), (), Ids>;
type Builder = DefinitionBuilder<(), (), (), (), (), Ids>;
type Error = DefinitionBuildError<Ids>;

fn edge(id: Edge, from: Job, on: Signal, to: Job) -> Transition<(), (), (), (), (), Ids> {
    Transition::builder_with_effects_and_output_events(id)
        .from(from)
        .on(on)
        .to(to)
        .build()
        .unwrap()
}

fn state(id: Job, terminal: bool) -> StateDefinition<(), (), (), (), Ids> {
    let builder = StateDefinition::builder(id);
    if terminal {
        builder.terminal().build()
    } else {
        builder.build()
    }
}

/// `Queued -> Running -> Done | Failed`, with `Done` and `Failed` marked as
/// requested.
fn job(done_terminal: bool, failed_terminal: bool) -> Builder {
    MachineDefinition::builder_with_effects_and_output_events(1)
        .initial(Job::Queued)
        .state(state(Job::Queued, false))
        .unwrap()
        .state(state(Job::Running, false))
        .unwrap()
        .state(state(Job::Done, done_terminal))
        .unwrap()
        .state(state(Job::Failed, failed_terminal))
        .unwrap()
        .transition(edge(Edge::Start, Job::Queued, Signal::Start, Job::Running))
        .unwrap()
        .transition(edge(Edge::Finish, Job::Running, Signal::Finish, Job::Done))
        .unwrap()
        .transition(edge(Edge::Fail, Job::Running, Signal::Fail, Job::Failed))
        .unwrap()
}

fn poll_disposition(from: Job) -> EventDisposition<(), (), (), Ids> {
    EventDisposition::builder(0)
        .from(from)
        .on(Signal::Poll)
        .when(
            Condition::builder(0)
                .evaluate(|_: &(), _: &(), _: &()| true)
                .build()
                .unwrap(),
        )
        .reason("a late poll is harmless")
        .build()
        .unwrap()
}

#[test]
fn an_unmarked_dead_end_is_refused() {
    let result = job(true, false).build();
    assert!(matches!(
        result,
        Err(DefinitionBuildError::DeadEndNotTerminal { states }) if states == [Job::Failed]
    ));
}

#[test]
fn every_unmarked_dead_end_is_named_in_declaration_order() {
    let result = job(false, false).build();
    assert!(matches!(
        result,
        Err(DefinitionBuildError::DeadEndNotTerminal { states })
            if states == [Job::Done, Job::Failed]
    ));
}

#[test]
fn the_error_message_names_the_dead_ends() {
    let Err(error) = job(false, false).build() else {
        panic!("unmarked dead ends must be refused");
    };
    assert_eq!(
        error.to_string(),
        "states [Done, Failed] have no outgoing transition and are not marked terminal"
    );
}

#[test]
fn marked_dead_ends_are_accepted() {
    assert!(job(true, true).build().is_ok());
}

#[test]
fn dispositions_do_not_count_as_leaving() {
    let result = job(true, false)
        .disposition(poll_disposition(Job::Failed))
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(DefinitionBuildError::DeadEndNotTerminal { states }) if states == [Job::Failed]
    ));
}

#[test]
fn a_terminal_state_may_keep_dispositions() {
    let definition = job(true, true)
        .disposition(poll_disposition(Job::Failed))
        .unwrap()
        .build()
        .unwrap();
    let mut instance = definition.instantiate(1, ()).unwrap();
    instance
        .dispatch(status_machina::Event::new(Signal::Start, ()), &())
        .unwrap();
    instance
        .dispatch(status_machina::Event::new(Signal::Fail, ()), &())
        .unwrap();
    let outcome = instance
        .dispatch(status_machina::Event::new(Signal::Poll, ()), &())
        .unwrap();
    assert!(!outcome.is_transitioned());
    assert_eq!(instance.state(), &Job::Failed);
}

#[test]
fn self_transitions_are_an_exit() {
    for internal in [false, true] {
        let touch = Transition::builder_with_effects_and_output_events(Edge::Touch)
            .from(Job::Failed)
            .on(Signal::Poll)
            .to(Job::Failed);
        let touch = if internal { touch.internal() } else { touch };
        let result = job(true, false)
            .transition(touch.build().unwrap())
            .unwrap()
            .build();
        assert!(result.is_ok(), "internal = {internal}");
    }
}

#[test]
fn a_machine_without_terminal_states_is_accepted_when_every_state_has_an_exit() {
    let cycle: Result<_, Error> = job(false, false)
        .transition(edge(Edge::Retry, Job::Failed, Signal::Retry, Job::Queued))
        .unwrap()
        .transition(edge(Edge::Poll, Job::Done, Signal::Retry, Job::Queued))
        .unwrap()
        .build();
    assert!(cycle.is_ok());
}

#[test]
fn unreachable_states_keep_their_earlier_rejection() {
    // An isolated state is both unreachable and a dead end; reachability is
    // reported first, as before.
    let result = MachineDefinition::<(), (), (), (), (), Ids>::builder(1)
        .initial(Job::Queued)
        .state(state(Job::Queued, true))
        .unwrap()
        .state(state(Job::Running, false))
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(DefinitionBuildError::UnreachableState { state }) if state == Job::Running
    ));
}

type Registry = BehaviorRegistry<(), (), (), (), (), Ids>;

fn registry() -> Registry {
    BehaviorRegistry::builder()
        .condition(BehaviorRef::new(Story::Always, 0), |_, _, _| true)
        .unwrap()
        .build()
}

fn bind(
    failed_terminal: bool,
    dispositions: &[DispositionRecord<'_, Ids>],
) -> Result<Definition, RecordBuildError<Ids>> {
    let failed = StateRecord::new(Job::Failed);
    let states = [
        StateRecord::new(Job::Queued),
        StateRecord::new(Job::Running),
        StateRecord::new(Job::Done).terminal(),
        if failed_terminal {
            failed.terminal()
        } else {
            failed
        },
    ];
    let transitions = [
        TransitionDefinitionRecord::new(Edge::Start, Job::Queued, Signal::Start, Job::Running),
        TransitionDefinitionRecord::new(Edge::Finish, Job::Running, Signal::Finish, Job::Done),
        TransitionDefinitionRecord::new(Edge::Fail, Job::Running, Signal::Fail, Job::Failed),
    ];
    let mut record = DefinitionRecord::new(1, Job::Queued, &states, &transitions);
    record.dispositions = dispositions;
    record.bind(&registry())
}

#[test]
fn record_binding_refuses_an_unmarked_dead_end() {
    let always =
        ConditionRecord::Predicate(BehaviorUse::new(0, BehaviorRef::new(Story::Always, 0)));
    let dispositions = [DispositionRecord {
        id: 0,
        from: Job::Failed,
        event: Signal::Poll,
        condition: &always,
        reason: "a late poll is harmless",
    }];
    for dispositions in [&[][..], &dispositions[..]] {
        let result = bind(false, dispositions);
        assert!(matches!(
            result,
            Err(RecordBuildError::Definition(DefinitionBuildError::DeadEndNotTerminal { states }))
                if states == [Job::Failed]
        ));
        assert!(bind(true, dispositions).is_ok());
    }
}
