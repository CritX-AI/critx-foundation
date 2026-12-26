# Examine verification and target evidence

To assess a reported result offline, match the supplied originals to an independently selected inventory. A recipe identifies the expected work. A measurement campaign ties observations to a target or simulation. Paired traces let you check whether probes changed the recorded behavior.

```regen-diagram
{
  "format": "regen.diagram/1",
  "id": "offline-evidence",
  "title": "Offline examination",
  "description": "Examine recorded evidence without executing a supplied binary.",
  "root": "evidence",
  "views": [{
    "id": "evidence",
    "title": "Evidence for one revision",
    "description": "The examiner chooses the inventory, readers and obligations independently of the records.",
    "layout": {"kind": "architecture", "direction": "right"},
    "size": "fit",
    "nodes": [
      {"id": "recipe", "label": "Verification recipe", "description": "Identify each step's inputs, tool pin, requested strength and recorded output."},
      {"id": "campaign", "label": "Device or simulation campaign", "description": "Bind the image or model, stimulus, clock domain and sample stream."},
      {"id": "pair", "label": "Builds with and without probes", "description": "Bind distinct artifacts and a trace for each build against a common stimulus corpus."},
      {"id": "reports", "label": "Reports and proof receipts", "description": "Match the recorded results to the intended steps, population and obligations."},
      {"id": "samples", "label": "Sample counts and channel limits", "description": "Check the environment floor, sample sequence, timestamps and scaled measurements."},
      {"id": "traces", "label": "Paired trace comparison", "description": "Compare the six functional fields per stimulus. Evaluate timing overhead separately."},
      {"id": "inventory", "label": "Selected inventory and policy", "description": "Verify the original bytes and require all independently selected obligations."},
      {"id": "bindings", "label": "Match original bindings", "description": "Resolve each key in the selected inventory and compare length and SHA-256."},
      {"id": "examine", "label": "Offline examination", "focal": true, "description": "Read the matched originals as data. Keep failed obligations and missing observations distinct."}
    ],
    "edges": [
      {"id": "outputs", "from": "recipe", "to": "reports", "description": "Resolve expected outputs by role."},
      {"id": "stream", "from": "campaign", "to": "samples", "description": "Apply the declared scale and limits to the bound stream."},
      {"id": "stimuli", "from": "pair", "to": "traces", "description": "Match each trace to the same stimulus IDs."},
      {"id": "result", "from": "reports", "to": "examine", "description": "Account for incomplete or missing results."},
      {"id": "observations", "from": "samples", "to": "examine", "description": "Limit the finding to the observed environment."},
      {"id": "equivalence", "from": "traces", "to": "examine", "description": "Separate behavioral changes from probe overhead."},
      {"id": "requirements", "from": "inventory", "to": "bindings", "description": "Check each original against the selected binding and policy."},
      {"id": "matched", "from": "bindings", "to": "examine", "description": "Credit evidence only for matching originals."}
    ]
  }]
}
```

## Declare the work

The `critx.verification-recipe/1` reader (FND-07) supports three onboarding modes. In a greenfield project, define the steps alongside the requirements. For a migrated project, map existing commands and report formats to steps. For a zero-footprint external overlay, keep the recipe and inventory outside the project and direct all replay writes to an isolated workspace. The source checkout stays unchanged.

Link each step to requirement or goal IDs. Specify the language, verification method, requested strength and expected outputs. Preserve the argument order and keep each argument in its own string. The environment list contains names only. Choose the executable, permitted arguments, environment values and readers from trusted configuration independently of the recipe.

| Method | Driver identifiers | Evidence to examine |
| --- | --- | --- |
| Tests | `cargo-nextest`, `cargo-test`, `ctest`, `gtest` | Compare the expected test population with discovered and completed tests. Check reports for failures and skips. |
| Static analysis | `clippy`, `clang-tidy`, `cppcheck` | Check the selected files, enabled rules and reported findings. |
| Model checking | `kani`, `cbmc` | Require formal obligations at V4 or V5. Check the bound, unwinding assertions and reachability results. |
| Theorem proving | `frama-c-wp`, `lean`, `z3` | Require formal obligations at V5. Check assumptions and axioms, then verify the mechanical tie to the implementation over the claimed domain. |

The [schema](file-verification-recipe-schema.md) also names `miri` for interpreter checks and `custom-pinned` for a custom adapter. The latter requires an executable SHA-256. A digest supplied in a recipe still needs comparison with a trusted pin.

## Examine the originals offline

Select `critx_protocol::verification::VerificationRecipe::decode` explicitly. It checks the [reader limits](limits.md), closed objects, tool declarations and step relationships. The fields `executed`, `certified` and `authorized` must all be false. The requested strength carries no proof credit.

For an offline CERT examination, bind the recipe and its `critx.inventory/1` reference to independently selected originals. Match each input and each optional `recorded` output by logical key, length and SHA-256. Read the matched reports under the expected contracts. This examination requires no producer execution.

## Check a measurement campaign

Use [`TargetMeasurement::decode`](file-measurement-rs.md) for [`critx.target-measurement/1`](file-target-measurement-schema.md) (FND-08). Compare the artifact, stimulus and sample stream from `all_bindings()` against the selected inventory. Confirm that the target ID and clock domain describe the run under examination.

Check `environment_satisfied()` before crediting a result. The declared minimum can be software-in-the-loop simulation, a hardware-in-the-loop bench or an embedded target, in ascending order. A weaker campaign still decodes, so the examiner can report the gap. If the declaration omits a minimum, apply the independently selected policy.

Read the raw CSV or JSONL using the declared sequence, timestamp and channel columns. Check sample order, clock continuity and the minimum sample count for each channel. Convert each decimal with `parse_scaled_i64` and compare it with the inclusive integer bounds. The helper rejects overflow and excess precision. Keep a conversion refusal distinct from an observed value outside the budget.

### Example of a response-time limit

The [bench campaign](file-target-measurement.md) specifies at least two samples and an upper limit of 1,250 at scale 100. In microseconds, `12.50` meets the limit and `12.51` exceeds it. The [conversion tests](file-target-measurement-rs.md) also cover both signed 64-bit endpoints.

## Compare two builds with the same stimuli

Use [`InstrumentationEquivalence::decode`](file-equivalence-rs.md) for [`critx.instrumentation-equivalence/1`](file-instrumentation-equivalence-schema.md) (FND-09). The builds need distinct keys and digests. The two traces need distinct keys even when their bytes agree. Check the declared probe sink and confirm that the implementation avoids mutable control state shared with probes and allocation in the control loop.

1. Match the builds, stimulus corpus and traces from `all_bindings()` against the inventory. Check the required environment.
2. Read the corpus with `decode_stimulus_jsonl` and each trace with `decode_trace_jsonl`. Require the same stimulus IDs in both traces and the corpus. Each reader rejects duplicates within its own stream.
3. Pair rows by stimulus ID. `functionally_equivalent` compares the ID, decision, outputs, final state, latched fault and exit code. A missing row leaves that comparison open.
4. Evaluate elapsed time against the deadline and overhead budget separately. If a required time is absent, leave the timing obligation open. Probe counts and elapsed time never change the functional result.

The [paired declaration](file-instrumentation-equivalence.md) binds both builds and traces. The [comparison tests](file-instrumentation-equivalence-rs.md) vary the observations independently. Agreement covers the recorded stimuli. It establishes neither worst-case execution time nor target qualification.

## Compare an independent replay

A trusted runner can repeat a selected step in an isolated workspace. Pass the approved argument vector directly to the pinned tool, enforce the timeout and collect each role at its `output_relpath`. Compare the result with the supplier's `recorded` original under the selected comparison policy. If a required original is missing, parity remains unestablished.

Call `admit_replay_step` with observations from that same run. It returns the first failure in order of input integrity, tool match, successful completion, formal obligations and output parity. Only five positive observations produce `Pass`. Treat a required check with no result as false. The examiner determines which checks apply and cannot waive them on the strength of the recipe.

### Example from the C, C++ and Rust fixture

The [external overlay](file-verification-recipe.md) pairs Cppcheck with CBMC on C and CTest with Clang-Tidy on C++. For the CTest step, compare the supplier's `supplier/ctest.xml` with `out/ctest.xml` from the replay. The [test](file-verification-recipe-rs.md) changes the test count from one to zero without changing the report length. The digest changes and the verdict is `ParityMismatch`.

The Rust steps describe Nextest, Kani and a Lean proof with a separate agreement output. The fixture supplies declarations and illustrative bindings. The [gap list](gaps.md) shows which originals the guide omits.

## Read the proof receipt

For a standalone `critx-proof-receipt/1`, use `ProofReceipt::decode`. For a native envelope, `ProofReceipt::decode_native` checks the expected kind and schema and compares `record_id` with the embedded receipt's `id`. `ReleaseBinding::Independent` expects no release binding. An empty capability list refuses a header that requires additional capabilities.

```regen-include
proof
```

Inspect `statement`, `tool`, `execution` and `disposition` in the [sample receipt](file-proof.md). Its disposition is `unknown`, so the theorem name establishes no proof. Resolve artifact IDs through their bindings before comparing originals. Decoding the receipt runs no checker.

[Compare the assurance goals](assurance.md) with the design evidence they cite.
