//! Target measurement declarations and exact sample conversion. Implements: FND-08.
//!
//! The examiner separately checks the original stream, sample population and
//! budgets. A declaration can describe an environment below the required level.

use crate::{
    P, Refusal,
    codec::{check_size, object_codec, present, token},
    evidence::{self, conflict, explicit_object, identifier, malformed, nested, optional_token},
};
use critx_wire::{Bytes, Limits, RecordRef};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

pub const TARGET_MEASUREMENT_FORMAT: &str = "critx.target-measurement/1";
pub const TARGET_MEASUREMENT_SCHEMA: &[u8] =
    include_bytes!("../schemas/target-measurement.schema.json");
pub const MAX_TARGET_MEASUREMENT_BYTES: usize = 1024 * 1024;
pub const MAX_CHANNELS: usize = 128;
const BYTE_LIMIT: &str = "/limits/measurement/max_bytes";

/// Declaration order defines the minimum environment check for both readers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[serde(rename_all = "snake_case")]
pub enum MeasurementEnvironment {
    SilSimulation,
    HilBench,
    EmbeddedTarget,
}

impl MeasurementEnvironment {
    #[must_use]
    pub const fn satisfies(self, required: Self) -> bool {
        self as u8 >= required as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleStreamFormat {
    TelemetryCsv,
    Jsonl,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct MeasurementProvenance {
    pub target_id: String,
    pub artifact: Bytes,
    pub stimulus: Bytes,
    pub clock_domain: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct SampleStreamBinding {
    pub source: Bytes,
    #[serde(deserialize_with = "token")]
    pub stream_format: SampleStreamFormat,
    pub sequence_column: String,
    pub timestamp_column: String,
}

/// Inclusive bounds in units of 1/scale. At least one bound must be present.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct ChannelBudget {
    pub id: String,
    pub column: String,
    pub unit: String,
    pub scale: NonZeroU64,
    pub min_samples: NonZeroU64,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub min_value: Option<i64>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_value: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirement_ids: Vec<String>,
}

object_codec!(MeasurementProvenance, "a measurement provenance object");
object_codec!(SampleStreamBinding, "a sample stream object");
object_codec!(ChannelBudget, "a channel budget object");

explicit_object! {
    /// All three fields must be present and false.
    ///
    /// ```compile_fail
    /// fn bypass<'de, T: serde::Deserialize<'de>>() {}
    /// bypass::<critx_protocol::measurement::MeasurementAuthorityBoundary>();
    /// ```
    pub struct MeasurementAuthorityBoundary {
        pub target_qualified: bool,
        pub certified: bool,
        pub authorized: bool,
    }
}

explicit_object! {
    /// Use [`Self::decode`] to check the bounded declaration and its relationships.
    ///
    /// ```compile_fail
    /// fn bypass<'de, T: serde::Deserialize<'de>>() {}
    /// bypass::<critx_protocol::measurement::TargetMeasurement>();
    /// ```
    pub struct TargetMeasurement {
        pub format: String,
        pub id: String,
        pub revision: NonZeroU64,
        #[serde(deserialize_with = "token")]
        pub environment: MeasurementEnvironment,
        #[serde(default, deserialize_with = "optional_token", skip_serializing_if = "Option::is_none")]
        pub required_environment: Option<MeasurementEnvironment>,
        pub inventory: RecordRef,
        pub provenance: MeasurementProvenance,
        pub samples: SampleStreamBinding,
        pub channels: Vec<ChannelBudget>,
        #[serde(deserialize_with = "nested")]
        pub authority: MeasurementAuthorityBoundary,
    }
}

impl TargetMeasurement {
    /// Read one declaration using the default Wire limits.
    ///
    /// # Errors
    /// The input exceeds a budget or violates the measurement contract.
    pub fn decode(bytes: &[u8]) -> P<Self> {
        Self::decode_with_limits(bytes, &Limits::default())
    }

    /// # Errors
    /// The input exceeds 1 MiB or a caller limit, or violates the measurement contract.
    pub fn decode_with_limits(bytes: &[u8], limits: &Limits) -> P<Self> {
        let record: Self = evidence::read(
            bytes,
            limits,
            MAX_TARGET_MEASUREMENT_BYTES,
            BYTE_LIMIT,
            TARGET_MEASUREMENT_FORMAT,
        )?;
        record.validate()?;
        Ok(record)
    }

    /// # Errors
    /// A declaration violates a field, size or binding constraint.
    pub fn validate(&self) -> P<()> {
        self.all_bindings().map(|_| ())
    }

    /// # Errors
    /// The declaration is invalid or cannot be encoded as canonical JSON.
    pub fn encode(&self) -> P<Vec<u8>> {
        self.validate()?;
        Ok(critx_wire::canonical_json_bytes(self)?)
    }

    /// Validate and collect the originals for the examiner's inventory comparison.
    ///
    /// # Errors
    /// Invalid declarations include conflicting originals and inventory self-references.
    pub fn all_bindings(&self) -> P<BTreeMap<String, Bytes>> {
        evidence::header(
            &self.format,
            TARGET_MEASUREMENT_FORMAT,
            &self.id,
            &self.inventory,
        )?;
        if self.authority.target_qualified || self.authority.certified || self.authority.authorized
        {
            return Err(conflict("/authority"));
        }
        let p = &self.provenance;
        identifier(&p.target_id, "/provenance/target_id")?;
        identifier(&p.clock_domain, "/provenance/clock_domain")?;
        let s = &self.samples;
        identifier(&s.sequence_column, "/samples/sequence_column")?;
        identifier(&s.timestamp_column, "/samples/timestamp_column")?;
        if s.sequence_column == s.timestamp_column {
            return Err(conflict("/samples/timestamp_column"));
        }
        if self.channels.is_empty() {
            return Err(malformed("/channels"));
        }
        if self.channels.len() > MAX_CHANNELS {
            return Err(Refusal::limit(
                "measurement/max_channels",
                None,
                "/channels",
            ));
        }
        let mut ids = BTreeSet::new();
        for (i, channel) in self.channels.iter().enumerate() {
            let at = format!("/channels/{i}");
            channel.check(&at, s)?;
            if !ids.insert(&channel.id) {
                return Err(conflict(format!("{at}/id")));
            }
        }
        check_size(self, MAX_TARGET_MEASUREMENT_BYTES, BYTE_LIMIT)?;
        evidence::bindings(
            &self.inventory,
            [
                ("/provenance/artifact", &p.artifact),
                ("/provenance/stimulus", &p.stimulus),
                ("/samples/source", &s.source),
            ],
        )
    }

    #[must_use]
    pub const fn environment_satisfied(&self) -> bool {
        match self.required_environment {
            Some(required) => self.environment.satisfies(required),
            None => true,
        }
    }
}

impl ChannelBudget {
    fn check(&self, at: &str, samples: &SampleStreamBinding) -> P<()> {
        identifier(&self.id, &format!("{at}/id"))?;
        identifier(&self.column, &format!("{at}/column"))?;
        if self.column == samples.sequence_column || self.column == samples.timestamp_column {
            return Err(conflict(format!("{at}/column")));
        }
        evidence::text(&self.unit, 64, &format!("{at}/unit"))?;
        if !is_valid_decimal_scale(self.scale.get()) {
            return Err(malformed(format!("{at}/scale")));
        }
        match (self.min_value, self.max_value) {
            (None, None) => return Err(malformed(at)),
            (Some(min), Some(max)) if min > max => return Err(conflict(format!("{at}/max_value"))),
            _ => (),
        }
        evidence::requirements(&self.requirement_ids, &format!("{at}/requirement_ids"))
    }
}

/// Decimal scales for zero through nine fractional digits.
#[must_use]
pub const fn is_valid_decimal_scale(scale: u64) -> bool {
    matches!(
        scale,
        1 | 10
            | 100
            | 1_000
            | 10_000
            | 100_000
            | 1_000_000
            | 10_000_000
            | 100_000_000
            | 1_000_000_000
    )
}

/// Convert `[+-]?[0-9]+(\.[0-9]+)?` exactly. Trim surrounding whitespace at the
/// call site if the stream permits it. Excess precision and overflow return `None`.
#[must_use]
pub fn parse_scaled_i64(raw: &str, scale: NonZeroU64) -> Option<i64> {
    if !is_valid_decimal_scale(scale.get()) {
        return None;
    }
    let precision = scale.ilog10() as usize;
    let negative = raw.starts_with('-');
    let unsigned = raw.strip_prefix(['-', '+']).unwrap_or(raw);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((_, "")) => return None,
        Some(parts) => parts,
        None => (unsigned, ""),
    };
    if whole.is_empty() || fraction.len() > precision {
        return None;
    }
    // Accumulate with the final sign so i64::MIN has a representable magnitude
    // at every step. Pad the fraction without allocating a new string.
    let zeros = std::iter::repeat_n(b'0', precision - fraction.len());
    whole
        .bytes()
        .chain(fraction.bytes())
        .chain(zeros)
        .try_fold(0_i64, |value, byte| {
            if !byte.is_ascii_digit() {
                return None;
            }
            let digit = i64::from(byte - b'0');
            value
                .checked_mul(10)?
                .checked_add(if negative { -digit } else { digit })
        })
}

#[test]
fn packaged_campaign_uses_scaled_bounds() -> Result<(), Box<dyn std::error::Error>> {
    let schema: serde_json::Value = serde_json::from_slice(TARGET_MEASUREMENT_SCHEMA)?;
    let bytes = include_bytes!("../tests/golden/target-measurement.json");
    let campaign = TargetMeasurement::decode(bytes)?;
    assert_eq!(
        schema.get("$id").and_then(serde_json::Value::as_str),
        Some(campaign.format.as_str())
    );
    assert_eq!(campaign.encode()?, bytes);
    assert!(campaign.environment_satisfied());
    let channel = campaign.channels.first().ok_or("missing channel")?;
    assert_eq!(parse_scaled_i64("12.5", channel.scale), channel.max_value);
    Ok(())
}

// Only the scale set and the environment ordering, independent of input parsing.
#[cfg(kani)]
mod proofs {
    use super::{MeasurementEnvironment, is_valid_decimal_scale};

    #[kani::proof]
    #[kani::unwind(11)]
    fn decimal_scales_and_environment_floors() {
        use MeasurementEnvironment::{EmbeddedTarget, HilBench, SilSimulation};
        let scale: u64 = kani::any();
        let mut power = 1_u64;
        let mut allowed = false;
        for _ in 0..10 {
            allowed |= scale == power;
            power *= 10;
        }
        kani::cover!(scale == 1_000_000_000);
        kani::cover!(scale == 1_000_000_001);
        assert_eq!(is_valid_decimal_scale(scale), allowed);

        let observed: MeasurementEnvironment = kani::any();
        let required: MeasurementEnvironment = kani::any();
        kani::cover!(observed == SilSimulation && required == HilBench);
        kani::cover!(observed == EmbeddedTarget && required == HilBench);
        assert_eq!(
            observed.satisfies(required),
            match required {
                SilSimulation => true,
                HilBench => matches!(observed, HilBench | EmbeddedTarget),
                EmbeddedTarget => observed == EmbeddedTarget,
            }
        );
    }
}
