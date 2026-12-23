#![doc = concat!(
    include_str!("../docs/tutorials/introduction.md"),
    "\n\n",
    include_str!("../docs/tutorials/order.svg"),
    "\n\n",
    include_str!("../docs/tutorials/order.md"),
    "\n\n",
    include_str!("../docs/tutorials/invoice.svg"),
    "\n\n",
    include_str!("../docs/tutorials/composition.md"),
)]

/// Compiles every Rust example in the crate README as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

mod action;
mod behavior;
mod candidate_data;
mod capability;
mod composition;
mod condition;
mod decision;
mod definition;
mod diagram_labels;
mod disposition;
mod evaluation_error;
mod event_on_drop;
mod identifier;
mod identity_map;
mod instance;
mod machine_ids;
mod output_event;
mod record;
mod retry;
mod scenario;
mod transition;

pub use action::{
    ActionBuildError,
    LocalAction,
    LocalActionBuilder,
};
pub use behavior::{
    BehaviorId,
    BehaviorRef,
    BehaviorRegistry,
    BehaviorRegistryBuilder,
    BehaviorRole,
    BindingError,
    BoundInvariant,
    ImplementationId,
};
pub use candidate_data::{
    CandidateData,
    FallibleCandidateData,
};
pub use capability::{
    Capability,
    CapabilityBuildError,
    CapabilityBuilder,
    CapabilityReport,
    CapabilityStatus,
};
pub use composition::{
    AddressedEffect,
    BindingError as CompositionBindingError,
    BoundComposition,
    BoundCompositionBuilder,
    CapabilitySnapshot,
    CapabilitySnapshotBuildError,
    CapabilitySnapshotBuilder,
    Composition,
    CompositionBuildError,
    CompositionBuilder,
    Delivery,
    InstanceAddress,
    InstanceRegistry,
    InstanceRegistryBuildError,
    InstanceRegistryBuilder,
    PropagationLimits,
    PropagationLimitsBuilder,
    PropagationLimitsError,
    PropagationReport,
    PropagationStatus,
    PropagationStep,
    Route,
    RouteBatchError,
    RouteBatchErrorKind,
    RouteBuildError,
    RouteBuilder,
    RoutedBatch,
    RoutedItem,
};
pub use condition::{
    Condition,
    ConditionBuildError,
    ConditionBuilder,
    ConditionGroupBuilder,
    ConditionKind,
    ConditionNotBuilder,
};
pub use decision::{
    MachineDecision,
    ValidatedDecision,
};
pub use definition::{
    DefinitionBuildError,
    DefinitionBuilder,
    DefinitionResult,
    ForbiddenEdge,
    InspectionError,
    InspectionLimits,
    InspectionLimitsBuilder,
    MachineDefinition,
    RestoreError,
    RestoreResult,
    StateCoverage,
    StateDefinition,
    StateDefinitionBuilder,
    StructuralCoverage,
};
pub use diagram_labels::DiagramLabels;
pub use disposition::{
    DispositionBuildError,
    EventDisposition,
    EventDispositionBuilder,
};
pub use evaluation_error::{
    EvaluationError,
    EvaluationPhase,
};
pub use event_on_drop::EventOnDrop;
pub use identifier::{
    ActionId,
    AssertionId,
    CapabilityId,
    ConditionId,
    DispositionId,
    EffectId,
    EventId,
    IdentifierError,
    MachineId,
    MachineInstanceId,
    OperationId,
    RoutingScope,
    ScenarioId,
    StateId,
    TransitionId,
};
pub use identity_map::{
    IdentityMap,
    IdentityMapError,
};
pub(crate) use instance::MachineInstanceDefinition;
pub use instance::{
    DispatchError,
    DispatchOutcome,
    EffectIntent,
    MachineInstance,
    TransitionRecord,
};
pub use machine_ids::{
    DefaultIds,
    Identity,
    MachineIds,
};
pub use output_event::{
    OutputEvent,
    OutputEventBuildError,
    OutputEventBuilder,
    OutputEventIntent,
};
pub use record::{
    BehaviorUse,
    ConditionRecord,
    DefinitionRecord,
    DispositionRecord,
    RecordBuildError,
    RecordBuildResult,
    StateRecord,
    TransitionDefinitionRecord,
};
pub use retry::{
    RetryOutcome,
    RetryPolicy,
    RetryPolicyBuildError,
    RetryPolicyBuilder,
    RetrySchedule,
    RetryWaitError,
    RetryWaitRecord,
    RetryWaitSnapshot,
    RetryWaits,
    RetryWaitsBuilder,
    WaitCorrelation,
    WakeIntent,
};
pub use scenario::{
    BoundedScenarioReport,
    CounterexampleTrace,
    ScenarioAssertion,
    ScenarioAssertionBuildError,
    ScenarioFailure,
    ScenarioLimit,
    ScenarioLimits,
    ScenarioLimitsBuildError,
    ScenarioLimitsBuilder,
    ScenarioObservation,
    ScenarioReplay,
    ScenarioReplayBuildError,
    ScenarioResult,
    ScenarioSet,
    ScenarioSetBuildError,
    ScenarioSetBuilder,
    ScenarioStepKind,
};
pub use transition::{
    Effect,
    EffectBuildError,
    EffectBuilder,
    Event,
    Transition,
    TransitionBuildError,
    TransitionBuilder,
    TransitionKind,
};
