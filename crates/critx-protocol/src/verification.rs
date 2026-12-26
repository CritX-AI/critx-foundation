//! Explicit verification recipe reader and replay decisions. Implements: FND-07.
//!
//! The caller selects the policy, tools and output readers independently of the recipe.
//! No declaration in this module starts a process or establishes an observation.

/// Result of comparing one replay with the independently selected requirements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayVerdict {
    Pass,
    ParityMismatch,
    FormalObligationUnmet,
    IncompleteExecution,
    BlockedTool,
    IntegrityFailed,
}

/// Report the first failed check for a single step, in argument order.
///
/// All observations must describe the same inputs, tool and run. Completion requires
/// a successful invocation and all required outputs. Formal checks include every
/// applicable unwinding, reachability, axiom and mechanical agreement obligation.
/// A missing required comparison or unknown observation counts as false.
#[must_use]
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "J-INTERFACE: each argument is an independent replay observation"
)]
pub const fn admit_replay_step(
    inputs_intact: bool,
    tool_pin_matched: bool,
    invocation_completed: bool,
    formal_obligations_met: bool,
    claimed_output_matched: bool,
) -> ReplayVerdict {
    if !inputs_intact {
        ReplayVerdict::IntegrityFailed
    } else if !tool_pin_matched {
        ReplayVerdict::BlockedTool
    } else if !invocation_completed {
        ReplayVerdict::IncompleteExecution
    } else if !formal_obligations_met {
        ReplayVerdict::FormalObligationUnmet
    } else if !claimed_output_matched {
        ReplayVerdict::ParityMismatch
    } else {
        ReplayVerdict::Pass
    }
}

#[test]
fn first_failed_observation_determines_the_verdict() {
    use ReplayVerdict::{
        BlockedTool, FormalObligationUnmet, IncompleteExecution, IntegrityFailed, ParityMismatch,
        Pass,
    };
    for (facts, expected) in [
        ([false, false, false, false, false], IntegrityFailed),
        ([true, false, false, false, false], BlockedTool),
        ([true, true, false, false, false], IncompleteExecution),
        ([true, true, true, false, false], FormalObligationUnmet),
        ([true, true, true, true, false], ParityMismatch),
        ([true; 5], Pass),
    ] {
        let [inputs, tool, complete, formal, parity] = facts;
        assert_eq!(
            admit_replay_step(inputs, tool, complete, formal, parity),
            expected
        );
    }
}

// FND-07: only the decision on supplied booleans. Both harnesses are loop-free
// and use all assignments, without assumptions or stubs. They exclude parsing,
// process execution, proof checking and the provenance of the observations.
#[cfg(kani)]
mod proofs {
    use super::{ReplayVerdict, admit_replay_step};

    /// A pass needs all five observations, including completion and parity.
    #[kani::proof]
    #[kani::unwind(1)]
    fn pass_requires_every_observation() {
        let [inputs, tool, complete, formal, parity]: [bool; 5] = kani::any();
        let verdict = admit_replay_step(inputs, tool, complete, formal, parity);
        kani::cover!(verdict == ReplayVerdict::Pass);
        kani::cover!(verdict == ReplayVerdict::IncompleteExecution);
        kani::cover!(verdict == ReplayVerdict::ParityMismatch);
        assert_eq!(
            verdict == ReplayVerdict::Pass,
            inputs && tool && complete && formal && parity
        );
    }

    /// When both checks are required, failure of either rules out a pass
    /// even if the replay completes and exactly matches the claimed output.
    #[kani::proof]
    #[kani::unwind(1)]
    fn missing_unwinding_or_axiom_check_blocks_pass() {
        let [unwinding, axioms]: [bool; 2] = kani::any();
        let verdict = admit_replay_step(true, true, true, unwinding && axioms, true);
        kani::cover!(!unwinding && axioms);
        kani::cover!(unwinding && !axioms);
        if !unwinding || !axioms {
            assert_eq!(verdict, ReplayVerdict::FormalObligationUnmet);
        }
    }
}
