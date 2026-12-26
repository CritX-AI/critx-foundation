//! Shared input boundaries for measurement and instrumentation declarations.

use crate::{
    Code, P, Refusal,
    codec::{record_shape_error, token, unsupported},
};
use critx_wire::{Bytes, INVENTORY_FORMAT, JsonLimits, Limits, RecordRef};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

// Only this private wrapper implements Deserialize. Even the generated field
// decoder is local to visit_map, so a positional array cannot bypass the reader.
pub(super) struct Wire<T>(pub T);

macro_rules! explicit_object {
    ($(#[$attr:meta])* pub struct $name:ident { $($(#[$field_attr:meta])* pub $field:ident: $ty:ty,)+ }) => {
        $(#[$attr])*
        #[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
        pub struct $name {
            $($(#[$field_attr])* pub $field: $ty,)+
        }
        impl<'de> serde::Deserialize<'de> for $crate::evidence::Wire<$name> {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Object;
                impl<'de> serde::de::Visitor<'de> for Object {
                    type Value = $crate::evidence::Wire<$name>;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str(concat!(stringify!($name), " object"))
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                        #[derive(serde::Deserialize)]
                        #[serde(deny_unknown_fields)]
                        struct Fields { $($(#[$field_attr])* $field: $ty,)+ }
                        let Fields { $($field,)+ } =
                            Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                        Ok($crate::evidence::Wire($name { $($field,)+ }))
                    }
                }
                d.deserialize_map(Object)
            }
        }
    };
}
pub(super) use explicit_object;

pub(super) fn nested<'de, T, D: Deserializer<'de>>(d: D) -> Result<T, D::Error>
where
    Wire<T>: Deserialize<'de>,
{
    Wire::deserialize(d).map(|Wire(value)| value)
}

pub(super) fn optional_token<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    token(d).map(Some)
}

pub(super) fn malformed(at: impl Into<String>) -> Refusal {
    Refusal::new(Code::MalformedInput, None, at)
}
pub(super) fn conflict(at: impl Into<String>) -> Refusal {
    Refusal::new(Code::InvalidRelationship, None, at)
}

// Only protocol field names and array offsets can appear in diagnostics.
pub(super) fn field(name: &str) -> bool {
    matches!(
        name,
        "format"
            | "id"
            | "revision"
            | "environment"
            | "required_environment"
            | "inventory"
            | "key"
            | "byte_len"
            | "sha256"
            | "requirement_ids"
            | "authority"
            | "certified"
            | "authorized"
            | "target_qualified"
            | "provenance"
            | "target_id"
            | "artifact"
            | "stimulus"
            | "clock_domain"
            | "samples"
            | "source"
            | "stream_format"
            | "sequence_column"
            | "timestamp_column"
            | "channels"
            | "column"
            | "unit"
            | "scale"
            | "min_samples"
            | "min_value"
            | "max_value"
            | "instrumentation_kind"
            | "uninstrumented_artifact"
            | "instrumented_artifact"
            | "stimulus_corpus"
            | "uninstrumented_trace"
            | "instrumented_trace"
            | "isolation"
            | "shared_mutable_control_state"
            | "allocates_in_control_loop"
            | "probe_sink"
            | "timing_budget"
            | "deadline_us"
            | "max_overhead_us"
            | "require_instrumented_within_deadline"
            | "target_wcet_established"
    )
}

pub(super) fn read<T>(bytes: &[u8], limits: &Limits, max: usize, cap: &str, format: &str) -> P<T>
where
    Wire<T>: DeserializeOwned,
{
    let json = JsonLimits {
        max_bytes: limits.json.max_bytes.min(max),
        ..limits.json
    };
    let value =
        critx_wire::parse_record_json(bytes, json, |_, name| field(name)).map_err(|err| {
            let mut r = Refusal::from(err);
            if r.pointer == "/limits/json/max_bytes" && json.max_bytes == max {
                r.pointer = cap.into();
            }
            r
        })?;
    match value.get("format").and_then(Value::as_str) {
        None => return Err(malformed("/format")),
        Some(id) if id != format => return Err(unsupported()),
        Some(_) => (),
    }
    let Wire(record) = serde_path_to_error::deserialize(value)
        .map_err(|error| record_shape_error(&error, field))?;
    Ok(record)
}

pub(super) fn identifier(value: &str, at: &str) -> P<()> {
    if matches!(value, "." | "..") || critx_wire::validate_identifier(value, at).is_err() {
        return Err(malformed(at));
    }
    Ok(())
}

pub(super) fn text(value: &str, max: usize, at: &str) -> P<()> {
    if critx_wire::validate_bounded_text(value, max, at).is_err() || value.trim().is_empty() {
        return Err(malformed(at));
    }
    Ok(())
}

pub(super) fn requirements(ids: &[String], at: &str) -> P<()> {
    if ids.len() > 256 {
        return Err(Refusal::limit("evidence/max_requirement_ids", None, at));
    }
    let mut seen = BTreeSet::new();
    for (i, id) in ids.iter().enumerate() {
        let site = format!("{at}/{i}");
        identifier(id, &site)?;
        if !seen.insert(id) {
            return Err(conflict(site));
        }
    }
    Ok(())
}

pub(super) fn header(format: &str, expected: &str, id: &str, inventory: &RecordRef) -> P<()> {
    if format != expected {
        return Err(unsupported());
    }
    if inventory.format != INVENTORY_FORMAT {
        return Err(malformed("/inventory/format"));
    }
    identifier(id, "/id")
}

pub(super) fn bindings<'a>(
    inventory: &RecordRef,
    originals: impl IntoIterator<Item = (&'static str, &'a Bytes)>,
) -> P<BTreeMap<String, Bytes>> {
    let mut entries = BTreeMap::new();
    for (site, bytes) in originals {
        if inventory.key == bytes.key
            || entries
                .insert(bytes.key.as_str().to_owned(), bytes.clone())
                .is_some_and(|prior| prior != *bytes)
        {
            return Err(conflict(site));
        }
    }
    Ok(entries)
}
