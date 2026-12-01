# The single-agent decision-loop type surface

P78's design record. The input revision is `82846788` (the accepted journal
foundation), branch `impl/p78-loop-types`. Behavior comes from the P76
cutover contract and P75's journal audit; this note maps every added type,
field and variant to the matrix row and contract rule that required it, and
records what the surface deliberately does not declare.

**Status:** skeleton, declarations only. No emitter, dispatcher, fold or
config wiring reads this surface yet; P79 owns the first tests against it
and P82 fills the loop behind the mode flag.

## The surface

- `crates/aura-events/src/run.rs` — `AttemptId`, `ToolCallAuthority`, and
  the two `LifecycleEvent` facts `ModelCallSelected` and
  `ToolCallAuthorized`.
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
| `LifecycleEvent::ModelCallSelected` | "Select inference attempt before provider invocation" — emission/commit gap | P76 fact table: "Which model call consumed which context … on a pre-call selection fact"; a streamed delta is not proof the selection committed. The fact in the journal is the
commit: store commits are awaited before the selected work runs. |
| `… .attempt: AttemptId` | same row | The attempt identity P76 names. A selection with no outcome is the crash window; a later selection never resolves it. |
| `… .model` and `… .config: serde_json::Value` | same row | "The exact model/config … it commits against". The field carries no credentials (P76: deferral of authentication work "does not require storing authentication headers or credentials") — the exclusion is a property of the value, so the fill serializes the provider settings without secrets. |
| `… .inputs: Vec<SequenceNumber>` | same row | "Consumed input IDs" — the session positions of the facts the call consumes. Durable input admission is a separate undecided fact (P75 "Submit input after run start"); positions identify today's journaled facts without waiting for it. |
| `… .context_cut: SequenceNumber` | same row | P76: "All decisions based on one session's facts compare its exact observed head at commit." The cut is that observed head, stated on the fact. |
| `LifecycleEvent::ToolCallAuthorized` | "Tool selection/authorization before external effect" — emission/commit gap | P76 fact table: "Authorized tool invocation — existing call ID plus committed gate/selection facts, bound to verified approval authority." Selected-without-result stays uncertain, never safely inferred as not-run. |
| `… .tool_call_id: ToolCallId` | "Tool start/progress/result"; fact table "Terminal effect result" | The existing call ID. `ToolComplete.tool_call_id` already names the terminal result, so the result resolves this fact through the shared ID — the tool side of result correlation needs no new field. |
| `… .authority: ToolCallAuthority` | "Tool intercept / allow, deny, park" (no general durable gate fact) | The binding to approval authority. P75: an event fact records the decision; the HITL store verifies it. "A replayed `Approved` payload alone must not authorize a tool effect" — this fact records a binding, it never becomes the verifier. |
| `ToolCallAuthority::Approval { decision_id }` | same row | The HITL decision identity, as the approval wire payloads already carry it (plain `decision_id` string; the domain `DecisionId` converts at the boundary like every other approval wire type). |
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
| `AgentLoopMode::Rig` / `DecisionLoop` | The cards' "the existing single-agent path" (rig's streaming loop drives it, per the documented Rig sequential-execution assumption) vs "the **decision-driven** single-agent path" | — |

## Serde shape precedents

Every construct is one an existing roundtrip test already proves:

- `ModelCallSelected` is a plain struct variant under the internal `type`
  tag, like `Started`; a `serde_json::Value` field rides an internal tag in
  `ToolRequested.arguments`.
- `ToolCallAuthorized` flattens an internally tagged enum beside a plain
  field, exactly `Cancelled { cause: CancelCause, … }`; the
  tag (`authority`) collides with neither the outer `type` nor
  `tool_call_id`.
- `ToolCallAuthority`'s `Unknown` with `#[serde(other, skip_serializing)]`
  is `CancelCause`'s shape.

The crate's `every_lifecycle_variant_survives_a_roundtrip` does not yet
enumerate the two new variants — see the deferred coverage below.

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
`sse_parity.rs`. Two dispositions are open to the owner: amend P78's file
scope to cover those sites, or land the field with P82 — the later card owns
emission ordering and reworks them regardless. The skeleton ships without
it; `ModelCallSelected.attempt` is the identity P82 will place on outcomes
when that ruling lands.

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

Todo bodies: none. The skeleton declares types only; every body that exists
(`FromStr`, `Display`, the newtype surface) is a complete declaration, not a
seam.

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
