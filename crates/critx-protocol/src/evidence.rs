//! Shared declaration boundaries. Implements: FND-06, FND-07, FND-08, FND-09.

use crate::{
    Code, P, Refusal,
    codec::{record_shape_error, unsupported},
};
use critx_wire::{Bytes, INVENTORY_FORMAT, JsonLimits, Key, Limits, RecordRef, Sha256Hex};
use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, IntoDeserializer},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

// Only the private wrapper accepts input unless the type opts into direct Serde
// decoding. All forms require maps, even when nested in a sequence.
pub(super) struct Wire<T>(pub T);

macro_rules! closed_object {
    (plain $(#[$attr:meta])* pub struct $name:ident { $($fields:tt)* }) => {
        $crate::evidence::closed_object! {
            $(#[$attr])* pub struct $name { $($fields)* }
        }
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                $crate::evidence::nested(d)
            }
        }
    };
    ($(#[$attr:meta])* pub struct $name:ident { $($(#[$field_attr:meta])* pub $field:ident: $ty:ty,)+ }) => {
        $(#[$attr])*
        #[derive(Clone, Debug, PartialEq, serde::Serialize)]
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
pub(super) use closed_object;

// Absent options have no JSON member. Reject explicit nulls and externally tagged
// unit-variant objects, which Serde would otherwise accept in place of strings.
pub(crate) fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

pub(crate) fn token<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    T::deserialize(String::deserialize(d)?.into_deserializer())
}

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

pub(super) fn authority<const N: usize>(at: &'static str, flags: [bool; N]) -> P<()> {
    if crate::formal::admit_authority_flags(flags) {
        Ok(())
    } else {
        Err(conflict(at))
    }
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

pub(super) fn read<T>(
    bytes: &[u8],
    limits: &Limits,
    max: usize,
    cap: &str,
    format: &str,
    field: fn(&str, &str) -> bool,
) -> P<T>
where
    Wire<T>: DeserializeOwned,
{
    let json = JsonLimits {
        max_bytes: limits.json.max_bytes.min(max),
        ..limits.json
    };
    let value = critx_wire::parse_record_json(bytes, json, field).map_err(|err| {
        let mut r = Refusal::from(err);
        if r.pointer == "/limits/json/max_bytes" && json.max_bytes == max {
            r.pointer = cap.into();
        }
        r
    })?;
    payload(value, format, |name| field("", name))
}

pub(super) fn payload<T>(value: Value, format: &str, field: impl Fn(&str) -> bool) -> P<T>
where
    Wire<T>: DeserializeOwned,
{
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role<'a> {
    Lock,
    Record(&'a str),
}

// Borrow the originals during validation. Only inventory callers need owned copies.
#[derive(Default)]
pub(super) struct Bindings<'a> {
    inventory: Option<&'a Key>,
    entries: BTreeMap<&'a Key, (u64, &'a Sha256Hex, Option<Role<'a>>)>,
}

impl<'a> Bindings<'a> {
    pub(super) fn for_inventory(inventory: &'a RecordRef) -> Self {
        Self {
            inventory: Some(&inventory.key),
            ..Self::default()
        }
    }

    pub(super) fn originals(self) -> impl Iterator<Item = Bytes> {
        self.entries
            .into_iter()
            .map(|(key, (byte_len, sha256, _))| Bytes {
                key: key.clone(),
                byte_len,
                sha256: sha256.clone(),
            })
    }

    pub(super) fn by_key(self) -> BTreeMap<String, Bytes> {
        self.originals()
            .map(|b| (b.key.as_str().to_owned(), b))
            .collect()
    }

    fn insert(
        &mut self,
        key: &'a Key,
        len: u64,
        digest: &'a Sha256Hex,
        role: Option<Role<'a>>,
        at: &str,
    ) -> P<()> {
        if self.inventory == Some(key) {
            return Err(conflict(at));
        }
        if let Some((old_len, old_digest, old_role)) = self.entries.get_mut(key) {
            if *old_len != len || *old_digest != digest {
                return Err(conflict(at));
            }
            if let Some(next) = role
                && old_role.replace(next).is_some_and(|prev| prev != next)
            {
                return Err(conflict(at));
            }
        } else {
            self.entries.insert(key, (len, digest, role));
        }
        Ok(())
    }

    pub(super) fn lock(&mut self, bytes: &'a Bytes, at: &str) -> P<()> {
        self.insert(
            &bytes.key,
            bytes.byte_len,
            &bytes.sha256,
            Some(Role::Lock),
            at,
        )
    }

    pub(super) fn raw(&mut self, bytes: &'a Bytes, at: &str) -> P<()> {
        self.insert(&bytes.key, bytes.byte_len, &bytes.sha256, None, at)
    }

    pub(super) fn record(&mut self, r: &'a RecordRef, at: &str, formats: &[&str]) -> P<()> {
        // Transformations admit any Wire format. Reuse its serializer's grammar
        // for references constructed directly by producers.
        let valid = if formats.is_empty() {
            serde_json::to_writer(std::io::sink(), r).is_ok()
        } else {
            formats.contains(&r.format.as_str())
        };
        if !valid {
            return Err(malformed(format!("{at}/format")));
        }
        self.insert(
            &r.key,
            r.byte_len,
            &r.sha256,
            Some(Role::Record(r.format.as_str())),
            at,
        )
    }

    pub(super) fn records(&mut self, refs: &'a [RecordRef], at: &str, formats: &[&str]) -> P<()> {
        if !refs.iter().is_sorted_by(|a, b| a.key < b.key) {
            return Err(conflict(at));
        }
        for (i, r) in refs.iter().enumerate() {
            self.record(r, &format!("{at}/{i}"), formats)?;
        }
        Ok(())
    }
}

pub(super) fn bindings<'a>(
    inventory: &'a RecordRef,
    originals: impl IntoIterator<Item = (&'static str, &'a Bytes)>,
) -> P<Bindings<'a>> {
    let mut bindings = Bindings::for_inventory(inventory);
    for (site, bytes) in originals {
        bindings.raw(bytes, site)?;
    }
    Ok(bindings)
}
