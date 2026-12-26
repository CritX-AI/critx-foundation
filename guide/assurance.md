# Foundation assurance case

Revision 9 of [assurance-case.json](file-assurance-case.md) binds 28 design, test and formal proof records (`Sn1` through `Sn28`). Inspect the [gap list](gaps.md) for missing or changed originals.

## Scope and authority boundaries

Workflow and CERT share readers, so the examiner selects the expected originals, policy, reader and tool independently of the supplier (`C1`, `A1`). The Wire proof records (`Sn21`, `Sn22`) cover the recorded inputs, which predate the reserved verification recipe identifier. The Linux `x86_64` Kani checks cover ASCII references through 257 bytes with the label `"field"`. The Rust-to-Lean comparison covers 1,982,450 vectors. Neither covers Protocol replay. Target-platform release execution, Domain Acceptance and publication remain outside this design case (`C3`).

## Defeating self-authorizing handoffs

Under `G9`, `G21` specifies the FND-06 `critx.add-bundle/1` [reader](file-add-rs.md) used in [assurance-driven design](assurance-driven-design.md), which enforces the caller's JSON limits within a 1 MiB ceiling while the [schema](file-add-bundle-schema.md) fixes both `authority_boundary` flags to `false`. The reader checks declared count totals, `J-DEFERRED:` deferral notes, trace-pass exclusions, and single-original role consistency per key.

Counter-goal `CG5` tests whether a producer could supply an otherwise valid [ADD bundle](file-add-bundle.md) JSON payload with `domain_acceptance` or `release_authorized` set to `true` (`Sn12`). `AddBundle` and `AddAuthorityBoundary` omit public `serde::Deserialize` (`Sn17`), and [add_bundle.rs](file-add-bundle-rs.md) (`Sn19`) defeats `CG5` by requiring `InvalidRelationship` at `/authority_boundary` across `decode`, `from_payload`, `validate`, `encode`, and `all_bindings`.

## Separate a recipe from a replay result

Under `G9`, `G22` covers the [verification recipe](proof.md). Counter-goal `CG6` asks whether a supplier can claim execution, certification or authorization by changing one flag in the [fixture](file-verification-recipe.md). The [reader](file-verification-rs.md) rejects true flags when reading a document or validating a constructed recipe. The [schema](file-verification-recipe-schema.md) requires all three fields to be false.

The [tests](file-verification-recipe-rs.md) specify each refusal and exercise all 32 combinations of the five replay observations. The caller must establish that those facts describe the same invocation. The case cites the test design and source code. It gives no proof credit for the adjacent Kani harnesses.

## Synchronized requirements and cross-view verification

`G10` and `G19` join Wire's formal and canonical-byte checks (`Sn7` through `Sn10`, `Sn21`, `Sn22`) with Protocol's cross-view lifecycle and route-witness suites (`Sn14`, `Sn23`, `Sn24`), ensuring missing bodies, unjudged units, unquoted file edits, missing baselines, and single-reviewer reruns withhold pass credit. `G20` keeps [requirements.md](file-requirements.md) synchronized with Rust implementation and verification tags through `ci/check_trace.py` (`Sn16`).

```regen-include
argument
```
