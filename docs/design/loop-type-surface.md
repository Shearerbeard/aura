# The single-agent decision-loop type surface

P78's design record. The input revision is `82846788` (the accepted journal
foundation), branch `impl/p78-loop-types`. Behavior comes from the P76
cutover contract and P75's journal audit; this note maps every added type,
field and variant to the matrix row and contract rule that required it, and
records what the surface deliberately does not declare.

**Status:** skeleton, declarations only, plus the Gate A repair round's
validation bodies (the sanctioned repairs below). No emitter, dispatcher,
fold or config wiring reads this surface yet; P79 owns the first tests
against it and P82 fills the loop behind the mode flag.

## The surface

- `crates/aura-events/src/run.rs` — `AttemptId`, `DecisionId`,
  `ToolCallAuthority`, the `ModelCallSelected` payload struct, and the two
  `LifecycleEvent` facts `ModelCallSelected` and `ToolCallAuthorized`.
- `crates/aura-config/src/agent_loop.rs` — `AgentLoopMode`, the runtime-mode
  flag type, default off.

Both facts ride the existing envelope: `SessionEvent` carries them through
`SessionEventPayload::Lifecycle`, beside `Started` and the endings. They are
not endings — `LifecycleEvent::ending()` returns `None` for both, and
`RunEnding`/`RunStatus` are untouched. Every name below is derived from the
contract's own wording rather than from W20's event names; the derivation
table gives the source phrase for each.

## Type-to-rule map

| Type / field / variant | P75 matrix row | Contract rule it satisfies |
|---|---|---|
| `LifecycleEvent::ModelCallSelected(ModelCallSelected)` | "Select inference attempt before provider invocation" — emission/commit gap | P76 fact table: "Which model call consumed which context … on a pre-call selection fact"; a streamed delta is not proof the selection committed. The fact in the journal is the
commit: store commits are awaited before the selected work runs. The payload is the constrained struct below, built only through its validating constructor. |
| `… .attempt: AttemptId` | same row | The attempt identity P76 names. A selection with no outcome is the crash window; a later selection never resolves it. |
| `… .model` and `… .config: serde_json::Value` | same row | "The exact model/config … it commits against". The field carries no credentials (P76: deferral of authentication work "does not require storing authentication headers or credentials") — the exclusion is a property of the value, so the fill serializes the provider settings without secrets. |
| `… .inputs: Vec<SequenceNumber>` | same row | "Consumed input IDs" — the session positions of the facts the call consumes. Durable input admission is a separate undecided fact (P75 "Submit input after run start"); positions identify today's journaled facts without waiting for it. |
| `… .context_cut: SequenceNumber` | same row | P76: "All decisions based on one session's facts compare its exact observed head at commit." The cut is that observed head, stated on the fact. |
| `ModelCallSelected::new`'s refusal (`InputPastCut`) | same row | P76's observed-head clause made internal: a consumed input beyond the cut is refused by the constructor and by the fact's decode alike. The unknown-fact rule quoted in the Gate A repairs below then covers any violating row a broken writer left behind; the dispatch-time head comparison belongs to the later seam, not this type. |
| `LifecycleEvent::ToolCallAuthorized` | "Tool selection/authorization before external effect" — emission/commit gap | P76 fact table: "Authorized tool invocation — existing call ID plus committed gate/selection facts, bound to verified approval authority." Selected-without-result stays uncertain, never safely inferred as not-run. |
| `… .tool_call_id: ToolCallId` | "Tool start/progress/result"; fact table "Terminal effect result" | The existing call ID. `ToolComplete.tool_call_id` already names the terminal result, so the result resolves this fact through the shared ID — the tool side of result correlation needs no new field. |
| `… .authority: ToolCallAuthority` | "Tool intercept / allow, deny, park" (no general durable gate fact) | The binding to approval authority. P75: an event fact records the decision; the HITL store verifies it. "A replayed `Approved` payload alone must not authorize a tool effect" — this fact records a binding, it never becomes the verifier. |
| `ToolCallAuthority::Approval { decision_id: DecisionId }` | same row | The HITL decision identity, as the approval wire payloads already name it. `DecisionId` is a non-empty-string newtype in `AttemptId`'s shape, so a blank decision can no longer pose as an authorization binding — not by construction, conversion or decode. The domain `DecisionId` converts at the boundary like every other approval wire type. |
| `DecisionId` (non-empty string newtype) | same "Tool intercept / allow, deny, park" row | The approval-decision identity P75 says to keep ("Keep `DecisionId`/request identity"). Blank ids name nothing, refused like `SessionId`/`ObserverId`; the minting stays the domain type's, at the boundary. |
| `ToolCallAuthority::Ungated` | same row | AURA's gate runs only `[hitl]`-patterned tools; a call matching no gate is authorized by exactly that. The commit-before-effect fact exists for every call, gated or not, so the crash-window rule covers both. |
| `ToolCallAuthority::Unknown` (`#[serde(other, skip_serializing)]`) | — | The crate's forward-compatibility rule (run.rs module doc): an unknown tag reads as `Unknown` while the event's `seq` still counts; an `Unknown` cannot be written back. P76: unknown facts stay visible and cannot silently authorize new work. |
| `AttemptId` (non-empty string newtype) | same "Select inference attempt" row | Blank ids name nothing, refused like `SessionId`/`ObserverId`. The minting scheme is P82's emission decision; the type constrains only the value. |
| `AgentLoopMode` (`aura-config`) | — | P78's second allowed edit: the runtime-mode flag selecting the decision-driven single-agent path. `#[default] Rig` is "flag off": the existing path, unchanged (P79's flag-off parity, P82's "default behavior unchanged"). `FromStr`/`Display` mirror `SessionStoreBackend`, parsing `"rig"` / `"decision_loop"`, unknown values refused with `ConfigError::Validation`. |

## Naming derivation (the prototype-vocabulary ban)

| Name | Derived from | Not imported |
|---|---|---|
| `ModelCallSelected` | P76: "Which **model call** consumed which context"; "a pre-call **selection** fact" | W20 `InferenceAttemptSelected` |
| `ToolCallAuthorized` | P76: "**Authorized** tool invocation" | W20 `ToolCallSelected` |
| `AttemptId` | P76: "**Attempt** identity" | W20 `InferenceAttemptId`, `TurnId` |
| `DecisionId` | P75: "Keep `DecisionId`/request identity"; the approval wire payloads' own `decision_id` field | — |
| `AgentLoopMode::Rig` / `DecisionLoop` | The cards' "the existing single-agent path" (rig's streaming loop drives it, per the documented Rig sequential-execution assumption) vs "the **decision-driven** single-agent path" | — |

## Serde shape precedents

Every construct mirrors a shape an existing roundtrip test already proves:

- `ModelCallSelected` is a newtype variant carrying its payload struct
  under the internal `type` tag, exactly
  `AgentEventPayload::ApprovalCompleted(ApprovalCompleted)`: the
  payload's fields flatten beside the tag, keeping the plain variant's
  wire shape (`type`, then `attempt`, `model`, `config`, `inputs`,
  `context_cut`), with buffered `serde_json::Value` content already
  proven by `ApprovalPending.arguments`.
- The payload's decode runs through
  `#[serde(try_from = "UncheckedModelCallSelected")]` — the
  validating-decode shape of `RunId` and the non-empty newtypes, so a
  violating fact fails the event's decode, the same refusal by
  which an attach naming an empty observer does not parse; the store's
  undecodable-entry machinery keeps the raw row visible in place.
- `ToolCallAuthorized` flattens an internally tagged enum beside a plain
  field, exactly `Cancelled { cause: CancelCause, … }`; the
  tag (`authority`) collides with neither the outer `type` nor
  `tool_call_id`.
- `ToolCallAuthority`'s `Unknown` with `#[serde(other, skip_serializing)]`
  is `CancelCause`'s shape.
- `Approval { decision_id: DecisionId }` rides the wire as the bare
  string every `nonempty_string_newtype!` type is; a blank decision id
  fails the decode, as an empty observer id does.

The crate's `every_lifecycle_variant_survives_a_roundtrip` does not yet
enumerate the two new variants — see the deferred coverage below.

## Gate A repairs (2026-12-01)

Gate A's review of the committed surface raised two product findings. The
constructor and validation bodies below are the sanctioned repair
direction from that review and Mike's dispatch approval, not a breach of
the declarations-only boundary.

1. **An impossible selection could be stated.** The fact's `inputs` and
   `context_cut` were independent public fields, so a fact could name
   consumed positions past the observed head it commits against —
   publicly constructible and deserializable. `ModelCallSelected` is now
   a payload struct with private fields and one fallible constructor,
   `ModelCallSelected::new`, refusing any consumed position beyond the
   cut (`InputPastCut`); the variant carries the struct, so the
   five-field wire shape is unchanged. The fact's decode runs the same
   refusal, so a violating row does not parse, and the store's
   undecodable-entry machinery keeps it visible in place. An undecodable
   fact has no path back into a stream as a selection. No work is ever
   authorized from it — the contract's rule for unknown facts. The cut's
   agreement with the session's actual head at dispatch time stays the
   later dispatcher seam's comparison.
2. **An empty approval decision could pose as a binding.**
   `ToolCallAuthority::Approval.decision_id` was a plain `String`, so a
   blank decision id named an authorization. It is now `DecisionId`, a
   non-empty-string newtype in `AttemptId`'s shape, refusing blank values
   at construction, conversion and decode. The domain
   `aura::hitl::DecisionId` converts at the boundary, as every approval
   wire type does; `aura-events` takes no dependency on the core crate.

## What the surface does not declare

**Result correlation on the inference side.** The attempt identity has no
field on the response payloads yet. P76's fact table also requires
"terminal effect result — existing call/attempt identity linked to the
complete result/failure". Tool calls are already covered through the shared
`tool_call_id`. For an attempt's outcome the missing link is an
`attempt: Option<AttemptId>` field on `AgentEventPayload::Completed` — and,
as the per-turn reading, on `ToolUsage`. Declaring either field forces
constructor/pattern updates at production emission sites outside P78's
allowed files. Each edit is a byte-neutral `None`, since the field
serializes only when present, yet it lands in code the card fences with "no
emission changes":

- `crates/aura/src/streaming.rs:348` (construction), `:894` (pattern)
- `crates/aura/src/orchestration/emitter.rs:92`, `:419` (constructions)
- `crates/aura-web-server/src/streaming/projection.rs:184` (pattern)
- `crates/aura-web-server/src/streaming/body.rs:1228` (construction)

Plus test entries in `aura-events`, `journal.rs`, the projection suite and
`sse_parity.rs`. Ruled (Mike, 2026-12-01): the field lands with P82, which
owns the emission sites and reworks them for emission ordering anyway;
the site list above is that card's work list. The skeleton ships without
it; `ModelCallSelected.attempt` is the identity P82 will place on
outcomes.

**The flag's ingress.** `AgentLoopMode` declares the mode, its default and
its parse; it names no environment variable and no reader, because P82 owns
the wiring ("no config plumbing beyond the flag type"). The stable parse
values (`"rig"`, `"decision_loop"`) are the contract for that wiring.

**No new outcome kind for the indeterminate result.** P76's recovery rule
keeps an unresolved call as selection-without-outcome and derives the
indeterminate answer for the model from that history; it is not a recorded
failure, so `ToolOutcome` gains no variant and `ToolComplete` is not
restated.

## Deferred coverage (P79's formal ownership)

No compile-forced test arms were required. `LifecycleEvent` is
`#[non_exhaustive]`, so every downstream match already carries a wildcard;
within the defining crate, `ending()` and the runtime test helper's
`kind()` both use `_` arms. The exhaustive enumerations are value lists,
which compile without the new variants. What P79 owns:

1. Roundtrip entries for `ModelCallSelected` and `ToolCallAuthorized` in
   `every_lifecycle_variant_survives_a_roundtrip`, and non-ending entries
   beside them ("no other event has an ending").
2. `AgentLoopMode` parse/display/default tests, mirroring
   `SessionStoreBackend`'s.
3. The contract goldens, as the P79 card names them:
   - selection commits before effects
   - the indeterminate tool outcome after executor inactivity, with no
     auto-replay and history preserved
   - lane admission
   - unchanged endings
   - flag-off default parity

Todo bodies: none. Every body that exists is a complete declaration, not
a seam:

- the `FromStr`/`Display` bodies on `AgentLoopMode` — Mike authorized
  these, 2026-12-01, as an explicit exception to the typed-holes holing
  rule for this surface;
- the newtype surface;
- the Gate A repairs' validation bodies above.

## Re-derived estimate

P77 estimated +150-350 (low confidence). Actual surface:

| File | Added | Removed |
|---|---:|---:|
| `crates/aura-events/src/run.rs` | 44 | 1 |
| `crates/aura-config/src/agent_loop.rs` (new) | 44 | 0 |
| `crates/aura-config/src/lib.rs` | 2 | 0 |
| Rust total | 90 | 1 |
| This record | ~150 | 0 |

The Rust surface lands at the estimate's floor, which is what a
declarations-only slice over two crates should cost. The remaining gap is
the deferred result-correlation field above: ~6 production and ~7 test
entries wherever it lands.

The Gate A repair round adds +126/−11 in `run.rs` over the skeleton
commit: the `DecisionId` newtype beside the `InputPastCut` refusal, and
the constrained `ModelCallSelected` payload with its unchecked decode
shape and accessors. The record's own rows above grow with the rulings
and the precedent notes the redesign changed.
