//! Construction rule: a state that no transition leaves must be terminal.
use super::{
    DefinitionBuildError,
    DefinitionBuilder,
    StateDefinition,
};

impl<D, E, F, X, O, I: crate::MachineIds> DefinitionBuilder<D, E, F, X, O, I> {
    /// Refuse every nonterminal state that no transition leaves.
    ///
    /// A transition to any state, itself included, is an exit. Dispositions
    /// never move the machine, so they do not count as leaving.
    pub(super) fn validate_dead_ends(&self) -> Result<(), DefinitionBuildError<I>> {
        // bounded: at most the configured state limit.
        let states: Vec<I::State> = self
            .states
            .iter()
            .filter(|state| self.is_unmarked_dead_end(state))
            .map(|state| state.id.clone())
            .collect();
        if states.is_empty() {
            return Ok(());
        }
        Err(DefinitionBuildError::DeadEndNotTerminal { states })
    }

    fn is_unmarked_dead_end(&self, state: &StateDefinition<D, E, F, X, I>) -> bool {
        !state.terminal()
            && !self
                .transitions
                .iter()
                .any(|transition| transition.from == state.id)
    }
}
