//! Explicit verification recipe reader and replay decisions. Implements: FND-07.
//!
//! The caller selects the policy, tools and output readers independently of the recipe.
//! No declaration in this module starts a process or establishes an observation.

use crate::{
    Code, P, Refusal,
    codec::{record_shape_error, unsupported},
};
use critx_wire::{
    Bytes, INVENTORY_FORMAT, JsonLimits, Key, Limits, RecordRef, Sha256Hex, validate_bounded_text,
    validate_identifier, validate_reference,
};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, IntoDeserializer},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

pub const VERIFICATION_RECIPE_FORMAT: &str = critx_wire::VERIFICATION_RECIPE_FORMAT;
pub const VERIFICATION_RECIPE_SCHEMA: &[u8] =
    include_bytes!("../schemas/verification-recipe.schema.json");
/// Inclusive limit on both the original and the canonical representation.
pub const MAX_VERIFICATION_RECIPE_BYTES: usize = 1024 * 1024;
pub const MAX_STEPS: usize = 256;
pub const MAX_ARGV: usize = 128;
pub const MAX_ENV: usize = 64;
/// Inputs and recorded outputs combined. Also caps each list of roles or requirement IDs.
pub const MAX_BINDINGS_PER_STEP: usize = 1024;

const MAX_TEXT_BYTES: usize = 4096;
const BYTE_LIMIT: &str = "/limits/verification/max_recipe_bytes";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectOnboardingMode {
    Greenfield,
    Migrated,
    ExternalOverlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationLanguage {
    C,
    Cpp,
    Rust,
    Polyglot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationPillar {
    Test,
    StaticAnalysis,
    ModelCheck,
    Prover,
}

/// Requested verification strength. Evidence determines the strength actually achieved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VerificationStrength {
    V1,
    V2,
    V3,
    V4,
    V5,
}

/// Expected adapter name. The host chooses the executable independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VerifierDriver {
    CargoNextest,
    CargoTest,
    #[serde(rename = "ctest")]
    CTest,
    #[serde(rename = "gtest")]
    GTest,
    Clippy,
    Miri,
    ClangTidy,
    Cppcheck,
    Kani,
    Cbmc,
    FramaCWp,
    Lean,
    Z3,
    CustomPinned,
}

// Absent options have no JSON member. Reject explicit nulls and externally tagged
// unit-variant objects, which Serde would otherwise accept in place of strings.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

fn token<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    T::deserialize(String::deserialize(d)?.into_deserializer())
}

// Keep the derived field decoder private: even Type::deserialize must go through
// deserialize_map. A public remote derive also exposes an array-accepting method.
macro_rules! recipe_object {
    ($(#[$attr:meta])* pub struct $name:ident { $($(#[$field_attr:meta])* pub $field:ident: $ty:ty,)+ }) => {
        $(#[$attr])*
        #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
        pub struct $name {
            $($(#[$field_attr])* pub $field: $ty,)+
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Object;
                impl<'de> de::Visitor<'de> for Object {
                    type Value = $name;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str(concat!(stringify!($name), " object"))
                    }
                    fn visit_map<M: de::MapAccess<'de>>(self, map: M) -> Result<$name, M::Error> {
                        #[derive(Deserialize)]
                        #[serde(deny_unknown_fields)]
                        struct Fields { $($(#[$field_attr])* $field: $ty,)+ }
                        let Fields { $($field,)+ } =
                            Fields::deserialize(de::value::MapAccessDeserializer::new(map))?;
                        Ok($name { $($field,)+ })
                    }
                }
                d.deserialize_map(Object)
            }
        }
    };
}

recipe_object! {
    /// Literal arguments exclude argv[0]. A custom driver always needs an executable digest.
    pub struct VerificationToolPin {
        #[serde(deserialize_with = "token")]
        pub driver: VerifierDriver,
        pub executable: String,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        pub version: Option<String>,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        pub executable_sha256: Option<Sha256Hex>,
        pub args: Vec<String>,
        pub env_allowlist: Vec<String>,
        pub timeout_seconds: NonZeroU64,
    }
}

recipe_object! {
    /// Requested obligations cannot weaken the examiner's policy.
    pub struct FormalObligations {
        pub require_unwinding_assertions: bool,
        pub require_reachability_cover: bool,
        pub forbid_sorry_axioms: bool,
        pub require_mechanical_tie: bool,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        pub unwind_bound: Option<NonZeroU64>,
    }
}

recipe_object! {
    /// Distinguish the supplier's original artifact from the replay destination.
    pub struct ExpectedVerificationOutput {
        pub role: String,
        pub reader: String,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        pub recorded: Option<Bytes>,
        pub output_relpath: Key,
    }
}

recipe_object! {
    pub struct VerificationStep {
        pub id: String,
        pub title: String,
        #[serde(deserialize_with = "token")]
        pub pillar: VerificationPillar,
        #[serde(deserialize_with = "token")]
        pub language: VerificationLanguage,
        #[serde(deserialize_with = "token")]
        pub strength: VerificationStrength,
        pub requirements: Vec<String>,
        pub tool: VerificationToolPin,
        pub inputs: Vec<Bytes>,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        pub formal: Option<FormalObligations>,
        pub outputs: Vec<ExpectedVerificationOutput>,
    }
}

recipe_object! {
    /// Each member is required. Even standalone deserialization refuses a true flag.
    pub struct RecipeAuthorityBoundary {
        #[serde(deserialize_with = "no_claim")]
        pub executed: bool,
        #[serde(deserialize_with = "no_claim")]
        pub certified: bool,
        #[serde(deserialize_with = "no_claim")]
        pub authorized: bool,
    }
}

fn no_claim<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    if bool::deserialize(d)? {
        return Err(de::Error::custom("recipe authority must be false"));
    }
    Ok(false)
}

recipe_object! {
    /// Ordered step declarations for a single inventory. Use [`Self::decode`] for
    /// untrusted bytes. Serde alone checks object shape without applying reader budgets.
    pub struct VerificationRecipe {
        pub format: String,
        pub id: String,
        pub revision: NonZeroU64,
        #[serde(deserialize_with = "token")]
        pub onboarding_mode: ProjectOnboardingMode,
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        pub guidelines_policy_sha256: Option<Sha256Hex>,
        pub inventory: RecordRef,
        pub steps: Vec<VerificationStep>,
        pub authority: RecipeAuthorityBoundary,
    }
}

// Only known field names and array offsets can occur in a refusal pointer.
fn field(name: &str) -> bool {
    matches!(
        name,
        "format"
            | "id"
            | "revision"
            | "onboarding_mode"
            | "guidelines_policy_sha256"
            | "inventory"
            | "steps"
            | "authority"
            | "executed"
            | "certified"
            | "authorized"
            | "title"
            | "pillar"
            | "language"
            | "strength"
            | "requirements"
            | "tool"
            | "inputs"
            | "formal"
            | "outputs"
            | "driver"
            | "executable"
            | "version"
            | "executable_sha256"
            | "args"
            | "env_allowlist"
            | "timeout_seconds"
            | "require_unwinding_assertions"
            | "require_reachability_cover"
            | "forbid_sorry_axioms"
            | "require_mechanical_tie"
            | "unwind_bound"
            | "role"
            | "reader"
            | "recorded"
            | "output_relpath"
            | "byte_len"
            | "key"
            | "sha256"
    )
}

fn malformed(at: impl Into<String>) -> Refusal {
    Refusal::new(Code::MalformedInput, None, at)
}
fn conflict(at: impl Into<String>) -> Refusal {
    Refusal::new(Code::InvalidRelationship, None, at)
}

fn identifier(value: &str, at: &str) -> P<()> {
    if matches!(value, "." | "..") || validate_identifier(value, at).is_err() {
        return Err(malformed(at));
    }
    Ok(())
}

fn text(value: &str, at: &str) -> P<()> {
    if validate_bounded_text(value, MAX_TEXT_BYTES, at).is_err() || value.trim().is_empty() {
        return Err(malformed(at));
    }
    Ok(())
}

// For caller-constructed recipes, charge the compact JSON size (including escapes)
// before indexing bindings or building Wire's canonical tree. Sorting keys has no
// effect on the byte count. This sink stores no bytes and performs no external I/O.
struct Remaining(usize);

impl std::io::Write for Remaining {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(data.len())
            .ok_or(std::io::ErrorKind::FileTooLarge)?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl VerificationRecipe {
    pub const FORMAT: &'static str = VERIFICATION_RECIPE_FORMAT;

    /// Read one unique-key document under the caller's JSON limits and the recipe cap.
    ///
    /// # Errors
    /// The input exceeds a budget or violates the recipe contract.
    pub fn decode(bytes: &[u8], limits: &Limits) -> P<Self> {
        let json = JsonLimits {
            max_bytes: limits.json.max_bytes.min(MAX_VERIFICATION_RECIPE_BYTES),
            max_container_entries: limits.json.max_container_entries.min(MAX_BINDINGS_PER_STEP),
            ..limits.json
        };
        let value =
            critx_wire::parse_record_json(bytes, json, |_, name| field(name)).map_err(|e| {
                let mut r = Refusal::from(e);
                if r.pointer == "/limits/json/max_bytes"
                    && json.max_bytes == MAX_VERIFICATION_RECIPE_BYTES
                {
                    r.pointer = BYTE_LIMIT.into();
                }
                r
            })?;
        let format = value
            .get("format")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| malformed("/format"))?;
        if format != Self::FORMAT {
            return Err(unsupported());
        }
        let recipe: Self = serde_path_to_error::deserialize(value)
            .map_err(|error| record_shape_error(&error, field))?;
        recipe.validate()?;
        Ok(recipe)
    }

    /// Check a declaration without resolving or executing any of its references.
    ///
    /// # Errors
    /// A field, bound or relationship is invalid.
    pub fn validate(&self) -> P<()> {
        if self.format != Self::FORMAT {
            return Err(unsupported());
        }
        if self.authority.executed || self.authority.certified || self.authority.authorized {
            return Err(conflict("/authority"));
        }
        if self.inventory.format != INVENTORY_FORMAT {
            return Err(malformed("/inventory/format"));
        }
        identifier(&self.id, "/id")?;
        if self.steps.is_empty() {
            return Err(malformed("/steps"));
        }
        if self.steps.len() > MAX_STEPS {
            return Err(Refusal::limit("verification/max_steps", None, "/steps"));
        }
        serde_json::to_writer(Remaining(MAX_VERIFICATION_RECIPE_BYTES), self)
            .map_err(|_full| Refusal::new(Code::Limit, None, BYTE_LIMIT))?;

        let mut ids = BTreeSet::new();
        let mut bindings = Bindings {
            inventory: &self.inventory.key,
            originals: BTreeMap::new(),
        };
        for (i, step) in self.steps.iter().enumerate() {
            let at = format!("/steps/{i}");
            identifier(&step.id, &format!("{at}/id"))?;
            if !ids.insert(&step.id) {
                return Err(conflict(format!("{at}/id")));
            }
            step.check(&at, &mut bindings)?;
        }
        Ok(())
    }

    /// Emit compact JSON with recursively sorted keys and the declared step and argv order.
    ///
    /// # Errors
    /// The recipe fails validation or cannot be encoded within the recipe cap.
    pub fn encode(&self) -> P<Vec<u8>> {
        self.validate()?;
        Ok(critx_wire::canonical_json_bytes(self)?)
    }
}

// An inventory cannot list itself. The same original can support several steps.
struct Bindings<'a> {
    inventory: &'a Key,
    originals: BTreeMap<&'a Key, &'a Bytes>,
}

impl<'a> Bindings<'a> {
    fn check(&mut self, bytes: &'a Bytes, at: &str) -> P<()> {
        if &bytes.key == self.inventory
            || self
                .originals
                .insert(&bytes.key, bytes)
                .is_some_and(|prior| prior != bytes)
        {
            return Err(conflict(at));
        }
        Ok(())
    }
}

impl VerificationToolPin {
    fn check(&self, at: &str) -> P<()> {
        if self.driver == VerifierDriver::CustomPinned && self.executable_sha256.is_none() {
            return Err(conflict(format!("{at}/executable_sha256")));
        }
        let name = &self.executable;
        if name.len() > critx_wire::MAX_IDENTIFIER_BYTES
            || !name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            || name.contains("..")
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
        {
            return Err(malformed(format!("{at}/executable")));
        }
        if let Some(version) = &self.version {
            text(version, &format!("{at}/version"))?;
        }
        if self.args.len() > MAX_ARGV {
            return Err(Refusal::limit(
                "verification/max_argv",
                None,
                format!("{at}/args"),
            ));
        }
        for (i, arg) in self.args.iter().enumerate() {
            let site = format!("{at}/args/{i}");
            if validate_bounded_text(arg, MAX_TEXT_BYTES, &site).is_err() {
                return Err(malformed(site));
            }
        }
        let env = &self.env_allowlist;
        if env.len() > MAX_ENV {
            return Err(Refusal::limit(
                "verification/max_env",
                None,
                format!("{at}/env_allowlist"),
            ));
        }
        for (i, var) in env.iter().enumerate() {
            if var.len() > critx_wire::MAX_IDENTIFIER_BYTES
                || !var.starts_with(|c: char| c == '_' || c.is_ascii_uppercase())
                || !var
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
            {
                return Err(malformed(format!("{at}/env_allowlist/{i}")));
            }
        }
        if !env.iter().is_sorted_by(|a, b| a < b) {
            return Err(conflict(format!("{at}/env_allowlist")));
        }
        Ok(())
    }
}

impl VerificationStep {
    fn check<'a>(&'a self, at: &str, bindings: &mut Bindings<'a>) -> P<()> {
        text(&self.title, &format!("{at}/title"))?;
        let formal = match self.pillar {
            VerificationPillar::ModelCheck => {
                if self.strength < VerificationStrength::V4 {
                    return Err(conflict(format!("{at}/strength")));
                }
                true
            }
            VerificationPillar::Prover => {
                if self.strength != VerificationStrength::V5 {
                    return Err(conflict(format!("{at}/strength")));
                }
                true
            }
            VerificationPillar::Test | VerificationPillar::StaticAnalysis => false,
        };
        if formal != self.formal.is_some() {
            return Err(conflict(format!("{at}/formal")));
        }
        self.tool.check(&format!("{at}/tool"))?;
        for (name, count) in [
            ("requirements", self.requirements.len()),
            ("inputs", self.inputs.len()),
            ("outputs", self.outputs.len()),
        ] {
            if count > MAX_BINDINGS_PER_STEP {
                return Err(Refusal::limit(
                    "verification/max_bindings_per_step",
                    None,
                    format!("{at}/{name}"),
                ));
            }
        }
        for (i, requirement) in self.requirements.iter().enumerate() {
            let site = format!("{at}/requirements/{i}");
            if validate_reference(requirement, &site).is_err() {
                return Err(malformed(site));
            }
        }
        if !self.inputs.iter().is_sorted_by(|a, b| a.key < b.key) {
            return Err(conflict(format!("{at}/inputs")));
        }
        for (i, bytes) in self.inputs.iter().enumerate() {
            bindings.check(bytes, &format!("{at}/inputs/{i}"))?;
        }
        self.check_outputs(at, bindings)
    }

    fn check_outputs<'a>(&'a self, at: &str, bindings: &mut Bindings<'a>) -> P<()> {
        if self.outputs.is_empty() {
            return Err(malformed(format!("{at}/outputs")));
        }
        let recorded = self.outputs.iter().filter(|o| o.recorded.is_some()).count();
        if self
            .inputs
            .len()
            .checked_add(recorded)
            .is_none_or(|n| n > MAX_BINDINGS_PER_STEP)
        {
            return Err(Refusal::limit(
                "verification/max_bindings_per_step",
                None,
                format!("{at}/outputs"),
            ));
        }
        let mut roles = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for (i, output) in self.outputs.iter().enumerate() {
            let site = format!("{at}/outputs/{i}");
            identifier(&output.role, &format!("{site}/role"))?;
            if !roles.insert(&output.role) {
                return Err(conflict(format!("{site}/role")));
            }
            if validate_reference(&output.reader, &format!("{site}/reader")).is_err() {
                return Err(malformed(format!("{site}/reader")));
            }
            if output.output_relpath.check_destination().is_err() {
                return Err(malformed(format!("{site}/output_relpath")));
            }
            if !paths.insert(&output.output_relpath) {
                return Err(conflict(format!("{site}/output_relpath")));
            }
            if let Some(bytes) = &output.recorded {
                bindings.check(bytes, &format!("{site}/recorded"))?;
            }
        }
        Ok(())
    }
}

#[test]
fn packaged_recipe_uses_the_explicit_schema() -> Result<(), Box<dyn std::error::Error>> {
    let schema: serde_json::Value = serde_json::from_slice(VERIFICATION_RECIPE_SCHEMA)?;
    let bytes = include_bytes!("../tests/golden/verification-recipe.json");
    let recipe = VerificationRecipe::decode(bytes, &Limits::default())?;
    assert_eq!(
        schema.get("$id").and_then(serde_json::Value::as_str),
        Some(recipe.format.as_str())
    );
    assert_eq!(recipe.encode()?, bytes);
    Ok(())
}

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
