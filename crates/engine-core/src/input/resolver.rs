//! Optional named-action resolution over portable snapshots.
//!
//! The resolver is initialized from a validated config, deduplicates action
//! bindings once, and reuses storage during `resolve` so host frame paths do
//! not allocate after warm-up. An action is down while any of its controls
//! is; a tap of one control shorter than a frame reads as a tap of the
//! action.

use std::collections::HashMap;

use super::{ButtonState, PortableControl, SampledInputs, ValidatedInputConfig};

#[derive(Debug, Clone)]
pub struct InputResolver {
    bindings: Vec<CompiledActionBinding>,
    action_names: Vec<&'static str>,
    previous_action_down: Vec<bool>,
    current_action_down: Vec<bool>,
    action_tapped: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CompiledActionBinding {
    action_index: usize,
    control: PortableControl,
}

impl InputResolver {
    pub fn new(config: &ValidatedInputConfig) -> Self {
        let mut action_indices = HashMap::with_capacity(config.action_count());
        let mut action_names = Vec::with_capacity(config.action_count());
        let mut bindings = Vec::with_capacity(config.action_bindings().len());

        for binding in config.action_bindings() {
            let action_index = match action_indices.get(binding.action).copied() {
                Some(index) => index,
                None => {
                    let index = action_names.len();
                    action_names.push(binding.action);
                    action_indices.insert(binding.action, index);
                    index
                }
            };
            let compiled = CompiledActionBinding {
                action_index,
                control: binding.control,
            };
            if !bindings.contains(&compiled) {
                bindings.push(compiled);
            }
        }

        Self {
            bindings,
            action_names,
            previous_action_down: vec![false; config.action_count()],
            current_action_down: vec![false; config.action_count()],
            action_tapped: vec![false; config.action_count()],
        }
    }

    /// Derive this frame's named actions from the controls already sampled
    /// into `inputs`.
    pub fn resolve(&mut self, inputs: &mut SampledInputs) {
        self.current_action_down.fill(false);
        self.action_tapped.fill(false);
        for binding in &self.bindings {
            let state = control_state(inputs, binding.control);
            self.current_action_down[binding.action_index] |= state.is_down();
            self.action_tapped[binding.action_index] |= state.pressed();
        }

        inputs.actions.states.clear();
        inputs.actions.states.reserve(self.action_names.len());
        for (action_index, &action) in self.action_names.iter().enumerate() {
            let previous = self.previous_action_down[action_index];
            let current = self.current_action_down[action_index];
            let state = if !previous && !current && self.action_tapped[action_index] {
                ButtonState::from_edges(false, true, true)
            } else {
                ButtonState::from_down_transition(previous, current)
            };
            inputs.actions.states.insert(action, state);
        }

        std::mem::swap(
            &mut self.previous_action_down,
            &mut self.current_action_down,
        );
    }
}

fn control_state(inputs: &SampledInputs, control: PortableControl) -> ButtonState {
    match control {
        PortableControl::System(button) => inputs.system().button(button),
        PortableControl::Player { player, button } => inputs
            .players()
            .player(player)
            .map(|snapshot| snapshot.button(button))
            .unwrap_or_default(),
        PortableControl::Pointer(button) => inputs.pointer().button(button),
    }
}
