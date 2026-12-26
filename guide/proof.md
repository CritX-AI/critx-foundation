# Check a verification recipe and proof receipt

To repeat a verification step, identify the exact inputs, the expected tool and the output you will compare. A verification recipe declares these choices. A proof receipt records what a proof tool reported for a particular statement and execution.

## Declare the work

Workflow can use `critx.verification-recipe/1` for three onboarding modes. In a greenfield project, define the steps alongside the requirements. For a migrated project, map existing commands and report formats to steps. For a zero-footprint external overlay, keep the recipe and inventory outside the project and direct all replay writes to an isolated workspace. The source checkout stays unchanged.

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
