# Reader limits

When a reader refuses an input, use `code` to classify the problem and `next` to choose a correction. For a `limit` refusal, `pointer` names the budget and `node_pointer` locates the input when known. Reduce the selection or choose a larger caller budget within the format ceiling.

## Wire defaults

```regen-include
limits
```

`Limits::default()` counts depth from zero and includes keys in the node count. String limits count decoded UTF-8 bytes. The [JSON reader](file-bounded-rs.md) rejects duplicate decoded keys and trailing values.

## Packet ceilings

Packets allow at most 1 MiB, depth 16, 1,048,576 nodes, 65,536 entries per container and 65,536 bytes per string. A caller can lower these ceilings. Numeric values must be signed 64-bit integers; a floating-point spelling is invalid even for a whole number.

## Verification recipe ceilings

The [recipe reader](file-verification-rs.md) applies the caller's JSON limits within 1 MiB and 1,024 entries per container. The canonical encoding must also fit in 1 MiB. All ceilings are inclusive.

| Scope | Limit |
| --- | --- |
| Recipe | 1–256 steps with distinct IDs |
| Step | 128 arguments, 64 environment names, 1,024 requirement references, 1–1,024 outputs |
| Original bindings per step | 1,024 inputs and recorded outputs combined |
| Recipe ID, step ID, role, executable or environment name | 128 ASCII bytes each |
| Reader or requirement reference | 256 ASCII bytes each |
| Title, version or argument | 4,096 UTF-8 bytes each, without control characters |

Omit absent options. The [schema](file-verification-recipe-schema.md) counts characters, while the reader checks UTF-8 bytes, strict order, repeated bindings and portable output names.

## Measurement and equivalence limits

Both [target evidence readers](proof.md) apply the caller's JSON limits and a 1 MiB ceiling to each declaration. The canonical encoding must also fit in 1 MiB. Omit absent fields and keep all authority flags false.

| Scope | Inclusive limit |
| --- | --- |
| Measurement campaign | 1–128 channels with distinct IDs |
| Channel | 64 UTF-8 bytes per unit, 0–9 fractional digits, 256 distinct requirement IDs |
| Equivalence declaration | 256 distinct requirement IDs |
| Stimulus corpus or trace | 4 MiB per stream, 1–4,096 distinct stimulus IDs |
| Trace row | 256 UTF-8 bytes per decision, 64 signed 64-bit outputs |

## Choose the next action

Check `key` for the affected original and `inventory_key` for the inventory that cites it. An empty pointer means the root. A missing key means the reader has no key to report.

When the parser reports a location, `position` gives the line and byte column. A valid JSON document can still have the wrong structure. If the reader reports `malformed_input` at the root of a [native envelope](proof.md) without a position, check the required header fields and their types.

The libraries return these fields to the caller without logging them. Display text escapes control characters and can shorten long locations. Serialize the refusal to retain exact keys and pointers; avoid logging a record or error dump to recover them.

A [binding mismatch](file-refusal.md) calls for the named original. An [unsupported format](file-refusal-unlocated.md) calls for a reader that supports the declared format. Trying another reader on the same bytes can hide the actual failure.
