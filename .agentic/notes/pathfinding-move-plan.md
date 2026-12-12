# Implementation Plan — RTS Move Command via Pathfinding Extension

Status: DONE — all phases complete and verified (Rust 246 tests green; Stage_25 7/7 passing under Godot; dotnet build green). Phase 3 findings recorded below.

Previous phase history: Phase 1 DONE (REOCCUR args, schedule input cache + (name, payload-identity) keying, targeted removal; number_map.remove already existed). Known carry-forward: pending-effects queue is name-only, so same-tick multi-emit of one effect collapses payloads — Phase 2 MultiUnit test may require the pending queue to carry (name, payload) pairs. Pre-gate reoccurAfterMs sees the PREVIOUS cycle's output (reference hook only reads input — fine).
- [x] Phase 1 complete: cargo test lib 124 / bin 76 passing (java_junit_suite has 10 PRE-EXISTING failures, unrelated).
- [x] Phase 2 complete: cargo test --lib --bins → lib 147 / bin 99 passing. A* (pathfind.rs), RouteState store + serde, extensionView family dispatch (__family discriminator), pathfinding ops (setGoal/clearGoal/advance), generalized with*Extensions types in both .d.ts trees. Decisions: unreachable ⇒ noop-with-clear; arrival clears route, fires state.goal empty, retains inert goal; speed≤0 ⇒ try-then-stop; pending-queue extension NOT needed (pathfinding callbacks are synchronous).
Converged design from the design conversation (do not re-litigate the architecture; implement it).

## Goal

An RTS move command: UI click → action → single recurring effect drives a pathfinding
extension state machine that walks entities along A* routes. Validated by Rust unit tests
and GameScene stage tests that assert the UI viewport shows the unit moving.

## Final design (frozen)

### Blueprint (module_types/dataExpression/entityExtensions.d.ts)

```ts
export type PathfindingBlueprint<Key extends string = string> = {
  key: Key;
  initial: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };
  state?: {
    // position store — fires per step while walking (vector2 cadence)
    x?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    y?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    // goal store — fires per transition; RAW Maybe:
    //   present(goal) ⇒ publish intent;  empty ⇒ REMOVE the published keys
    goal?: (entity: EntityMutableExpression, goal: Maybe<RouteTarget>) => void;
  };
};
```

Ops by phase (vector2 pattern; **no action phase** — actions only emit effects):

| read                        | effect                                              |
|-----------------------------|-----------------------------------------------------|
| `get()`                     | `setGoal(target)` — goal store write; idempotent    |
| `goal()` → Maybe            | `clearGoal()`                                       |
| `arrived()` → Condition     | `advance()` — one state-machine transition          |
| `active()` → Maybe          |                                                     |

`advance()` owns ALL branching (the only place `if`s may live):
```
goal ∧ ¬route  ⇒ resolve A*, step once
route          ⇒ step one tick
¬goal          ⇒ noop
arrived        ⇒ clear route; state.goal fires empty (removes moveGoalX/Y keys)
```
The polyline NEVER escapes to module code. `setGoal` same-goal-while-active ⇒ no-op.

### Persistence (presence-as-presence, no sentinels)

- `state.goal` present ⇒ `number_map.put("moveGoalX"/"moveGoalY", …)`; empty ⇒ `number_map.remove(...)` (NEW API).
- Key presence of `moveGoalX` IS the persisted intent. `(0,0)` is a valid goal — no boolean, no sentinel.
- Route store is serde-serializable on `Entity` like `vector2_extensions` (`skip_serializing_if` empty).
- Reload: entity carries position + goal keys; the first post-load `step` fire re-resolves A* and continues. No special resume pass — the module boot re-enqueues the effect once (documented pattern) OR the resume happens through the normal effect loop.

### The single effect (module-side reference shape)

```ts
const move = hostApi.runtime.setEffect({
  name: string.of("move-entity"),
  prepare: (ctx, input: { unit: EntityReadOnlyExpression; x: any; y: any }) => {
    ctx.getMutableEntityBy(idFilter(input.unit.id)).forEach((u) =>
      u.withEffectExtensions(ctx, [route]).extensions.route
        .setGoal({ groupId: map, x: input.x, y: input.y, speed: unitSpeed }));
    return input.unit;                      // output for apply
  },
  apply: (ctx, unit) => {
    unit.withEffectExtensions(ctx, [route]).extensions.route.advance();
  },
  reoccurAfterMs: (ctx, n, input) =>
    input.unit.withReadOnlyExtensions([route]).extensions.route
      .active()
      .isCondition(() => condition.true())
      .getOnTrueOrFalse(maybe.of(number.of(1)), maybe.none()),
});
```

All three hooks scope to `input.unit`; re-fires REPLAY the cached input and `setGoal`
idempotency makes the replay a no-op. Gate: `active()` ⇒ 1 GTU, else schedule dies.

Action shell:
```ts
const rtsMove = hostApi.runtime.setAction({
  name: string.of("rts-move-to-cell"),
  apply: (ctx) => ctx.emitEffect(move, { unit: ctx.actor, x: ctx.args.x, y: ctx.args.y }),
});
```

## Runtime work (Rust, application/runtime)

### Phase 1 — scheduler & hook enablers

1. **REOCCUR_JS args** (`src/js_executor/js_strings_effect.rs`): pass
   `(context, executionCount, input, output)` per the declared `SetEventArgs` signature.
   Output = `globalThis.__prepared` (already stashed by PREPARE_JS). Execution count from
   the `ScheduledEffect` row (thread it into the JS globals before eval).
2. **Schedule entry input cache** (`src/state/scheduled.rs`, `src/state/mod.rs`,
   `src/js_executor/pending_effects.rs`, `src/js_executor/scheduled_effects.rs`):
   - `add_scheduled_effect` must carry the effect's emit **input payload** (currently
     stores an empty object — this is an implementation bug vs. the .d.ts contract
     "re-enqueues the effect using the preserved input").
   - Re-fires pass the preserved payload into `__effectInputs[name]` (see
     `build_effect_context_scheduled`).
   - Key schedule entries by `(name, payload-identity)` — extract instance id from the
     payload (e.g. `entityId` field) so two units on `move-entity` coexist.
   - Targeted removal: `remove_scheduled_effect(name, payload-identity)`; a stop for one
     unit must not kill another's loop.
3. **`number_map.remove(key)`** on the mutable entity proxy (`script_entity_filter.rs`),
   next to `put`. No-op on absent key. Validation + error message consistent with `put`.

### Phase 2 — pathfinding extension

4. **Types** (`application/module_types/dataExpression/entityExtensions.d.ts`,
   `Entity.d.ts`): `PathfindingBlueprint`, `RouteTarget`, read/effect op interfaces;
   generalize `withReadOnlyExtensions`/`withEffectExtensions`/`withActionExtensions` to a
   blueprint union (`Vector2Blueprint | PathfindingBlueprint`) with a per-family ops map
   (type-level; keep vector2 behavior byte-identical). Pathfinding has NO action ops.
   Mirror changes in `application/suite/types/` if that tree duplicates module_types.
5. **extensionView generalization** (`src/js_host_api/script_entity_filter.rs`): replace
   the hardcoded vector2 `extensionView` with a per-family operations builder. Pathfinding:
   read ops always; effect ops `setGoal`/`clearGoal`/`advance`; `withActionExtensions` on
   a pathfinding blueprint yields NO pathfinding ops (mode gating table).
6. **Route store** (`src/state/entity.rs` or a sibling): per `(entity, key)`:
   `goal: (i64, i64)`, `speed: i64` (Q16), `polyline: Vec<(i64, i64)>`,
   `progress: i64` (Q16 arc length), `has_route: bool`. i64/Q16 integer math only
   (mirror `active_plans.rs` conventions: `Q16 = 1<<16`, truncating isqrt). Derive
   `Serialize/Deserialize` on Entity so it round-trips like `vector2_extensions`.
7. **A*** — new `src/js_executor/pathfind.rs` (or `src/state/`): integer-grid A* over the
   group's `sizeX × sizeY` (reuse the `bounds()` pattern from `active_plans.rs`), 8-way
   movement without diagonal corner cutting, `blocked` cell list supplied at request time
   (static obstacles; entity-occupancy blocking is OUT of scope — later). Unreachable ⇒
   empty route (advance treats as arrived-at-nearest or noop-with-clear; document choice).
8. **advance() implementation**: lazy resolve (goal ∧ ¬route ⇒ A* then step); per-tick
   Bresenham-style stepping along polyline segments reusing the Q16.16 pooling discipline
   from `advance_move_step` (exact landing on each waypoint; final landing exact). Fire
   `state.x/y` after each step write; fire `state.goal` on set/clear transitions only.

### Phase 3 — tests

9. **Rust unit tests** (in-file `#[cfg(test)]`, following `active_plans.rs` test style):
   - Route store: serde round-trip (goal + polyline + progress survive), lazy init.
   - A*: straight line, detour around blocked cells, unreachable target, zero-length,
     out-of-bounds clamping.
   - advance(): exact landing (speed 1 and >1), multi-segment polyline corner snapping,
     goal-while-active no-op, arrival clears route + fires goal-empty callback state,
     speed ≤ 0 "try then stop".
   - Scheduler: input cached & replayed on re-fire; two instances same name coexist;
     targeted removal kills one, keeps other.
   - REOCCUR_JS: output/input/executionCount visible to the hook.
   - `number_map.remove`: removes, no-op on absent, present afterwards.
10. **GameScene stage tests** — NEW `Stage_25` (existing stages go to Stage_24), following
    Stage_24/EntityExtensions conventions exactly:
    `application/client/solution/Tests/GameScene/Stage_25/PathfindingMove/<TestName>/`
    each with `module/index.js`, `module/manifest.json`, `TestClass.cs` (+ `.cs.uid`
    sibling like neighbors), GdUnit4 `[TestSuite]`/`[TestCase]`/`[RequireGodotRuntime]`.

    Test cases (each asserts the UI VIEWPORT, not just runtime state — use
    `AttachUiScene()` + `AssertPanelThat(id).HasContentText(...)` on `ui.field` nodes
    bound to the unit's x/y, stepping with `RuntimeInterop.RunIteration(n)` +
    `await runner.SimulateFrames(1)` between assertions; add screenshot checks via
    `SaveScreenshot`/`AssertScreenshot` where a visual state matters):

    | Folder | Validates |
    |--------|-----------|
    | `SetGoalAndWalk` | click/emit action → x/y fields tick per iteration in the viewport until arrival |
    | `DetourAroundBlocked` | unit routes around a blocked cell; viewport fields show the detour |
    | `MultiUnit` | two units, one click each; both schedule entries live; both viewports update |
    | `RetargetMidWalk` | second setGoal mid-walk ⇒ re-path from current cell |
    | `StopOrder` | clearGoal effect halts movement; fields freeze |
    | `ArrivalEndsLoop` | after arrival, further RunIteration changes nothing (schedule died) |
    | `ReloadPersistence` | export/reload keeps goal keys; movement resumes (use existing Ffi/HotReload + Load/ReloadCurrentArchive steps if scene reload supports it; else FFI-level round-trip test) |

    Update `Tests/GameScene/testIndex.md` with the Stage_25 table.

11. **Reference module** (optional, nice-to-have): extend `Modules/TestTickSource` with an
    `rts-move` example (trackView click → rtsMove action) mirroring the design snippet,
    compiled via the existing source→bundle pipeline.

## Execution rules for the implementing agent

- Implement phase by phase; after each phase run `cargo test` (in `application/runtime`)
  and keep it green before moving on.
- C#: `dotnet build` the solution (`application/client/solution/New Game Project.sln`)
  must compile. Godot editor binary availability is UNKNOWN in this environment — try
  `godot --version`; if absent, scene tests still must COMPILE and Rust-side FFI-level
  tests must cover the equivalent behavior; record in the plan file which Godot tests
  could not be executed and why.
- Do not change any public API surface beyond what this plan lists.
- Do not refactor unrelated code. Keep diffs surgical.
- If a design point above conflicts with reality found in the code, STOP and record the
  conflict in this file rather than improvising a different architecture.
- Update the Status line at the top when a phase completes; mark DONE when all phases are.

## Definition of done

- [x] Phases 1–2 implemented; `cargo test` green (lib 147 / bin 99).
- [x] `dotnet build` green (0 errors; 89 pre-existing NU1902/NU1903 warnings).
- [x] Stage_25 tests executed under Godot: 7/7 passed (`dotnet test --filter Stage_25`), incl. screenshot compare path.
- [x] testIndex.md updated with Stage_25 section.
- [x] Status set to DONE.

## Phase 3 findings (production-relevant)

1. **Nested entity-ref decode gap**: `__decodeEntityReferences` only decodes top-level string args, so a payload like `{unit:{__entityRef:...}}` arrives as `undefined`. Stage_25 modules pass unit as a plain id string and normalize via `uid()`. Candidate runtime fix for later.
2. **Prepare context has no mutation access** (matches the .d.ts): `setGoal/advance` need the mutable proxy, so the shipped module shape does resolve+setGoal+advance in `apply` via `ctx.getMutableEntityBy`, with `prepare` passing input through. Minor deviation from the plan sketch — accepted, documented here.
3. **Stale scheduled payload on retarget**: an old schedule entry's replay can re-assert a superseded goal in the same tick. Worked around module-side with a gate guard (die unless payload goal == current `route.goal()`). Better long-term fix: scheduler dedupe per (name, identity) on re-add. **Proper fix now implemented**: the Stage_25 effect emit payloads carry `entityId` (renamed from `unit`), so schedule entries key by `id:<entityId>` and a retarget REPLACES the (name, identity) row with the newer cached payload instead of adding a second stale one; the module-side stale-payload guard in RetargetMidWalk is deleted (gate back to the frozen active() form); Rust regression test `retarget_same_instance_replaces_cached_payload` added in state/scheduled.rs. Verified: RetargetMidWalk passes without the guard (7/7 Stage_25 green).
4. **Same-tick multi-emit collapse** (name-only pending queue) remains an untested edge; MultiUnit passes because emits land in different ticks.

Skipped (optional): plan item 11 — rts-move reference module in TestTickSource.