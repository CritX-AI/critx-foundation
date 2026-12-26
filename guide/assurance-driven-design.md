# Assurance-driven design

Software and systems projects rarely fail because teams ran zero tests; they fail because design complexity outruns what the checks actually establish. Requirements and deployment constraints drop silently across incompatible toolchains, authors and coding agents grade their own changes, and passing host suites mask unmeasured hardware timing, resource limits, or physical operating bounds.

Assurance-driven design shapes the engineering process around one discipline: state a falsifiable claim, its operating boundaries, and a discriminating counter-observation before changing the system, scale design complexity only along what can be verified, and keep automated evidence strictly separate from human decisions.

## Shape the engineering lifecycle around falsifiable claims

Rather than treating assurance as an end-of-release audit dossier, assurance-driven design runs as a closed engineering loop across every consequential change. Each stage produces concrete inputs for the next and feeds unresolved field or target boundaries back into scope definition.

```regen-diagram
{
  "format": "regen.diagram/1",
  "id": "foundation-add-process",
  "title": "The assurance-driven engineering loop",
  "description": "Select any stage to see how claims, criticism, implementation, independent examination, and human judgment connect.",
  "root": "loop",
  "views": [
    {
      "id": "loop",
      "title": "Closed-loop engineering process",
      "description": "Design scope is bounded up front by what the team can challenge, trace, and independently verify.",
      "size": "fit",
      "layout": {"kind": "architecture", "direction": "right"},
      "nodes": [
        {"id": "frame", "label": "01 Frame claim & bounds", "description": "Name the system or software property that must hold, the operating environment it assumes, the required verification tier (V1–V5), and an observation that would prove it wrong."},
        {"id": "challenge", "label": "02 Challenge the plan", "description": "An independent critic examines whether the proposed architecture and checks expose plausible failure modes before implementation begins."},
        {"id": "build", "label": "03 Build & propagate", "description": "Implement the change, project specifications and deployments deterministically, and trace affected callers and design notes across the repository graph."},
        {"id": "examine", "label": "04 Verify & examine", "description": "Execute proportionate tests, static analyzers, model checkers, or proofs, then reconcile full populations and open obligations over unmodified original bytes."},
        {"id": "decide", "label": "05 Weigh & decide", "description": "Accountable domain engineers inspect verified software facts alongside open hardware or operational assumptions to decide acceptance or release."}
      ],
      "edges": [
        {"id": "e1", "from": "frame", "to": "challenge", "description": "Frozen claim & risk floor"},
        {"id": "e2", "from": "challenge", "to": "build", "description": "Approved plan & counter-checks"},
        {"id": "e3", "from": "build", "to": "examine", "description": "Original bytes & verification recipe"},
        {"id": "e4", "from": "examine", "to": "decide", "description": "Examined facts & visible open gaps"},
        {"id": "e5", "from": "decide", "to": "frame", "description": "New target bounds & residual risks"}
      ]
    }
  ]
}
```

## 01 Separate software verification from system and hardware bounds

In real systems — from embedded controllers and medical equipment to distributed infrastructure — a passing host test suite covers software behavior under simulated inputs, never the full physical or operational environment. Assurance-driven design decomposes system goals explicitly so verified software claims close cleanly while hardware timing, calibration, or operational obligations remain visible until measured on the target.

Open the branches in the argument diagram below to inspect how software verification routes and target-environment obligations stay distinct under one system claim, and how explicit challenges prevent skipped test suites or unmeasured hardware bounds from disappearing into aggregate pass counts.

```regen-diagram
{
  "format": "regen.diagram/1",
  "id": "foundation-add-system-split",
  "title": "System and software claim decomposition",
  "description": "Drill into the software verification branch, the target-environment branch, or the non-self-authorizing handoff.",
  "root": "system",
  "views": [
    {
      "id": "system",
      "title": "System delivery argument",
      "description": "A system claim requires both verified software behavior and substantiated target-environment bounds.",
      "size": "fit",
      "layout": {"kind": "assurance_case"},
      "nodes": [
        {"id": "Top", "label": "System change is safe to integrate", "focal": true, "data": {"kind": "goal", "statement": "The delivered change satisfies its functional and safety obligations within the declared operating envelope.", "status": "in_progress"}},
        {"id": "Env", "label": "Declared operating envelope", "data": {"kind": "context", "statement": "Target platform, timing budget, resource ceilings, and physical or operational preconditions are stated explicitly in the claim."}},
        {"id": "Split", "label": "Argue software and target bounds separately", "data": {"kind": "strategy", "statement": "Establish software correctness through proportionate V1–V5 checks while tracking hardware, timing, and operational measurements as distinct obligations.", "status": "in_progress"}},
        {"id": "Sw", "label": "Software logic meets specification", "child": "software", "data": {"kind": "goal", "statement": "Implementation satisfies functional invariants, resource bounds, and failure-handling rules across all affected entry points.", "status": "supported"}},
        {"id": "Hw", "label": "Target & operational bounds hold", "child": "target", "data": {"kind": "goal", "statement": "Installed execution timing, hardware interfaces, and site operating assumptions are measured on the target system.", "status": "in_progress"}},
        {"id": "Pkg", "label": "Handoff preserves independent auditability", "child": "handoff", "data": {"kind": "goal", "statement": "Every check, transformation, and review binds to unmodified original bytes without self-asserting human release authority.", "status": "supported"}}
      ],
      "edges": [
        {"id": "c1", "from": "Top", "to": "Env", "relation": "in_context_of"},
        {"id": "s1", "from": "Top", "to": "Split", "relation": "supported_by"},
        {"id": "g1", "from": "Split", "to": "Sw", "relation": "supported_by"},
        {"id": "g2", "from": "Split", "to": "Hw", "relation": "supported_by"},
        {"id": "g3", "from": "Split", "to": "Pkg", "relation": "supported_by"}
      ]
    },
    {
      "id": "software",
      "title": "Proportionate software verification",
      "description": "Combine complementary verification pillars and challenge silent skips or unexercised paths.",
      "size": "fit",
      "layout": {"kind": "assurance_case"},
      "nodes": [
        {"id": "Sw", "label": "Software logic meets specification", "focal": true, "data": {"kind": "goal", "statement": "Implementation satisfies functional invariants, resource bounds, and failure-handling rules across all affected entry points.", "status": "supported"}},
        {"id": "Tier", "label": "Verification tier matched to risk", "data": {"kind": "context", "statement": "Routine changes run targeted tests and static checks (V2–V3); high-consequence kernels add bounded model checking or mechanized proofs (V4–V5)."}},
        {"id": "Tests", "label": "Behavioral & boundary tests pass", "data": {"kind": "solution", "statement": "Discovered unit, integration, and negative control suites execute completely and match recorded outcomes.", "status": "supported"}},
        {"id": "Analysis", "label": "Static & formal checks hold", "data": {"kind": "solution", "statement": "Static analyzers, bounded model checkers, or theorem provers establish absence of targeted fault classes within stated bounds.", "status": "supported"}},
        {"id": "SkipDef", "label": "Missing toolchain skips a test binary", "data": {"kind": "goal", "statement": "If a runner lacks an optional compiler or exits early, unexecuted suites could hide behind passing checks.", "status": "challenged"}},
        {"id": "PopCheck", "label": "Independent population reconciliation", "data": {"kind": "solution", "statement": "Offline examination compares independently discovered test populations against executed runs and flags any omitted suite.", "status": "supported"}}
      ],
      "edges": [
        {"id": "sw-c", "from": "Sw", "to": "Tier", "relation": "in_context_of"},
        {"id": "sw-1", "from": "Sw", "to": "Tests", "relation": "supported_by"},
        {"id": "sw-2", "from": "Sw", "to": "Analysis", "relation": "supported_by"},
        {"id": "sw-d", "from": "SkipDef", "to": "Tests", "relation": "challenges"},
        {"id": "sw-r", "from": "SkipDef", "to": "PopCheck", "relation": "supported_by"}
      ]
    },
    {
      "id": "target",
      "title": "Target and operational bounds",
      "description": "Keep unmeasured physical, timing, and clinical or field obligations visibly open until target testing closes them.",
      "size": "fit",
      "layout": {"kind": "assurance_case"},
      "nodes": [
        {"id": "Hw", "label": "Target & operational bounds hold", "focal": true, "data": {"kind": "goal", "statement": "Installed execution timing, hardware interfaces, and site operating assumptions are measured on the target system.", "status": "in_progress"}},
        {"id": "HostTrap", "label": "Host simulation cannot measure physical drift", "data": {"kind": "assumption", "statement": "Host runners validate control logic but cannot observe target bus latency, sensor wear, or environmental friction."}},
        {"id": "Timing", "label": "Worst-case target timing measured", "data": {"kind": "goal", "statement": "Hardware-in-the-loop execution confirms deadline margins under peak load.", "status": "not_run", "undeveloped": true}},
        {"id": "Field", "label": "Operational preconditions confirmed", "data": {"kind": "goal", "statement": "Deployment environment, calibration state, and operator procedures match the frozen assumptions.", "status": "not_run", "undeveloped": true}}
      ],
      "edges": [
        {"id": "hw-a", "from": "Hw", "to": "HostTrap", "relation": "in_context_of"},
        {"id": "hw-1", "from": "Hw", "to": "Timing", "relation": "supported_by"},
        {"id": "hw-2", "from": "Hw", "to": "Field", "relation": "supported_by"}
      ]
    },
    {
      "id": "handoff",
      "title": "Non-self-authorizing handoff",
      "description": "Bind plans, transformations, graph freshness, and reviews to raw bytes while reserving sign-off for humans.",
      "size": "fit",
      "layout": {"kind": "assurance_case"},
      "nodes": [
        {"id": "Pkg", "label": "Handoff preserves independent auditability", "focal": true, "data": {"kind": "goal", "statement": "Every check, transformation, and review binds to unmodified original bytes without self-asserting human release authority.", "status": "supported"}},
        {"id": "Human", "label": "Accountable human sign-off", "data": {"kind": "context", "statement": "Domain Acceptance and release authorization are recorded by named human owners outside producer payloads."}},
        {"id": "Bundle", "label": "Sealed inventory & ADD bundle", "data": {"kind": "solution", "statement": "critx.inventory/1 and critx.add-bundle/1 reconcile trace counts, stale notes, open challenges, and SHA-256 bindings.", "status": "supported"}},
        {"id": "Offline", "label": "Producer-free examination & replay", "data": {"kind": "solution", "statement": "CritX CERT verifies recorded artifacts offline and optionally repeats pinned verification recipes in an isolated workspace.", "status": "supported"}}
      ],
      "edges": [
        {"id": "pk-c", "from": "Pkg", "to": "Human", "relation": "in_context_of"},
        {"id": "pk-1", "from": "Pkg", "to": "Bundle", "relation": "supported_by"},
        {"id": "pk-2", "from": "Pkg", "to": "Offline", "relation": "supported_by"}
      ]
    }
  ]
}
```

## 02 Keep specifications, transformations, and code aligned as systems evolve

Engineering drift accumulates at handoff seams: a requirement table moves into an issue tracker, a deployment manifest is rewritten for a new orchestrator, or a shared module changes while architecture notes and review approvals remain frozen on yesterday's code. Assurance-driven design closes those seams continuously during development rather than reconstructing traceability after the fact:

- **Deterministic artifact transformations:** When requirements, configuration policies, or deployment topologies move across formats in [ReGen](https://regen.critx.ai/), each hop records element provenance and explicit structural loss metrics, and derives matching verification policies from the same source specification.
- **Co-forged repository impact maps:** [CritX Workflow](https://critx.ai/workflow/) links modules, callers, requirements, verification recipes, and human- or agent-authored design notes into a digest-bound graph. Modifying an interface immediately surfaces affected callers and marks any note whose underlying source bytes changed as stale.
- **Independent criticism and byte-quoted review:** Consequential plans and patches are routed to read-only critics from an independent model family, and human technical reviews ([Check a review](review.md)) quote exact file revisions so any subsequent edit invalidates stale sign-off automatically.

## 03 Enforce non-self-authorizing handoffs across teams and suppliers

Whether a change stays inside one repository, attaches to an existing codebase through a zero-footprint external overlay, or crosses an organizational boundary as a supplier delivery, Foundation encodes the handoff in three verifiable contracts:

| Contract | Role in the engineering process | Boundary enforced |
| --- | --- | --- |
| [`critx.inventory/1`](wire.md) and [`critx-wire.packet/1`](wire.md) | Bind every delivered source file, specification, report, and selectively redacted supplier artifact by logical key, byte length, and SHA-256. | Any silent byte rewrite, whitespace reformat, or equal-length substitution fails digest verification before content credit is granted. |
| [`critx.verification-recipe/1`](proof.md) | Declare the pinned inputs, driver, pillar (`test`, `static_analysis`, `model_check`, `prover`), strength (`V1`–`V5`), and expected outputs for C, C++, and Rust checks. | Allows [CritX CERT](https://critx.ai/cert/) to examine recorded outputs offline with zero build tools or repeat steps independently in a clean workspace without letting the recipe pick executables. |
| [`critx.add-bundle/1`](file-add-bundle.md) | Reconcile requirement trace coverage, repository-graph freshness, resolved challenges, transformation receipts, and review status across six assurance gates. | Rejects passing gates when stale notes or open challenges remain, and refuses any payload that self-asserts `domain_acceptance` or `release_authorized`. |

Passing offline examination establishes one clear, auditable baseline: the delivered bytes satisfy the checked verification obligations under the stated assumptions, and any unmeasured target or operational goals stand in plain view. Accountable human engineers then weigh those verified facts and residual bounds to make [acceptance and release decisions](lifecycle.md).
