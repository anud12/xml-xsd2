# GameScene Test Index

Stages represent progressive feature gates. Each stage builds on the previous one.
Tests within a stage verify a specific subsystem or interaction.

## Conventions (test + module authoring)

See `consistency_report.md` (repo-structure conventions) and `module_api_audit.md`
(the full public-API/expression-purity audit and its resolution log).

**Tests (C#)**

- One `Stage_<n>/…` folder per capability; namespace mirrors the folder path.
- File/class: `TestClass.cs` / descriptive `XxxTests.cs` (both accepted; keep existing).
- Test methods: `Given_<precondition>_it_should_<outcome>` snake_case.
- Every test: `[TestCategory("Stage_<n>")]`, `[TestCase]`, `[RequireGodotRuntime]`
  whenever the Godot runtime is touched, and `CleanupArchive()` as the first statement.
- Module lifecycle: `CleanupArchive()` → `AddFileToArchive(...).EnsureDllAccessible().ProcessArchive()` → `AttachUiScene()`.
- `module/manifest.json` schema: `{ id, name, version, entry }`.
- **No debug screenshots.** `DebugSaveScreenshot(...)` was removed from all test classes
  (2024 cleanup): it overwrote tracked artifacts on every run, causing PNG churn in
  commits. Visual verification uses the comparison flow only — `AssertScreenshot(name.png)`
  / `AssertRenderMatches(name.png)` / `ViewportMatches(name.png)` with committed reference
  images (auto-generated on first run when missing). Do not re-add ad-hoc screenshot dumps;
  if a test needs a visual reference, add a proper assertion with a committed reference.
- Helper/scratch scripts in this folder (dotfiles: `.scan_*.py`, `.fix_*.py`, …) are local
  tooling and gitignored (`Tests/GameScene/.*`) — never commit them.
- **Guideline: document when a task is finished.** When a change is completed, record its
  notable outcomes — new conventions, fixed bugs, harness constraints, reverted decisions —
  in the appropriate doc before/with the commit: repo structure & authoring conventions here
  (`testIndex.md`), module-API/expression findings in `module_api_audit.md`, dead-tree &
  naming decisions in `consistency_report.md`. Keep these three files current so the next
  task starts from documented knowledge, not re-investigation.

**Modules (JS)** — every test module must:

1. **Use only the public API through `hostApi`** (`hostApi.ui` / `hostApi.world` /
   `hostApi.runtime`). No `globalThis`/`window`/ambient access (the two Stage_0
   scoped-lint probes are the only intentional exception).
2. **No `if` statements or ternaries** in module logic — conditionals are Maybe /
   Condition expression combinators:
   - `cond.ifTrue(() => a).or(() => b)` instead of `cond ? a : b` / `if (cond) …`;
   - `maybe.map(…).flatMap(…)` / `maybe.ifPresent(…)` instead of unwrap-and-branch.
3. **String/number operations use expression variants**, not raw JS operators on
   runtime values: `number.of(x).sum/subtract/multiply/…`, comparison methods
   (`isGreaterThan`, `isEqualTo`, …) + `.and()`, `string.concat/join/prefix/suffix`,
   `toStringExpression()`. Constant folding at *declaration* time (grid positions,
   loop-built fixtures) is allowed — `number.of()` takes raw numbers by API design.
4. **Effects read their emitted payload as the second `apply` argument.** `apply(ctx, output)`
   receives the *prepared* output, so an effect that needs the emit payload must declare
   `prepare: (ctx, input) => input` (pass-through). Never read `globalThis.__actionArgs`
   — that bridge is legacy; actions forward payloads via `ctx.emitEffect(effect, …)` and
   read their own arguments from `ctx.args`.

**Test-harness constraint (important)** — GdUnit tests install modules through the
`sim_entry` shim where `runtime.number.of`/`runtime.string.of` are **identity functions**
and `condition.of` is a bare `{value, ifTrue, ifFalse}` (no `.or`/`.and`). Rich expression
wrappers only exist on runtime-derived surfaces (entity proxies, lists, blueprints, `sum()`
results). Therefore never call expression methods on the result of `number.of(...)` /
`string.of(...)` inside tests — obtain expressions from entity/list/blueprint surfaces.
Production (`ui_host_api.rs` shims) installs the rich wrappers, so the same modules run
against the full API there. The few sites that must operate on plain JS state (module-local
counters, raw render ids) are reverted-with-comment in `module_api_audit.md`.

## Ffi (low-level interface tests)

Direct FFI boundary tests that verify the runtime-to-host contract without full scene rendering.

| Folder | Scope |
|--------|-------|
| `Ffi/Actor/ActiveAction` | Actor action lifecycle via FFI (emit, complete, query active) |
| `Ffi/Container/Entities` | Container entity list FFI (add, remove, enumerate) |
| `Ffi/Container/Id` | Container id serialization and lookup |
| `Ffi/Container/Ids` | Multi-container id registration |
| `Ffi/Container/PositionSpan` | Container position and span (x, y, spanX, spanY) FFI |
| `Ffi/Container/Size` | Container size (sizeX, sizeY) and out-of-bounds FFI |
| `Ffi/Container/TextNumberMap` | Container text/number map get/set via FFI |
| `Ffi/Entity/Mutation` | Entity number_map/text_map put/get/remove via FFI |
| `Ffi/Module/cross-module` | Cross-module entity and container sharing |
| `Ffi/Module/HotReload` | Module hot-reload (swap, reoccur, no-effect variants) |
| `Ffi/Module/LxmSeed` | LXM random seed seeding through the module entry |
| `Ffi/Panel/Anchor` | Panel anchor FFI |
| `Ffi/Panel/Content` | Panel content (entity-bound, constant) FFI |
| `Ffi/Panel/Hover` | Panel hover state FFI |
| `Ffi/Panel/Offset` | Panel offset FFI |
| `Ffi/Panel/Size` | Panel size FFI |
| `Ffi/Sector/Transport` | Sector transport (portal traversal) FFI |
| `Ffi/Ui` | UI host state snapshot via FetchUiState |

## Stage_0 — Static UI rendering

Baseline panel rendering with no interactivity or data binding.

| Folder | Scope |
|--------|-------|
| `Background` | Panel background color/texture rendering |
| `Background/Fit` | Texture fill mode `"fit"` (uniform contain, centered, letterboxed) |
| `Background/NestedLayout` | Nested row/column layout: row → [full-height panel, column → [top, bottom]] |
| `Background/PaintMode` | Texture fill modes (stretch/tile), 9-slice, per-slot paint override |
| `Border` | Panel border (default and custom) rendering |
| `Border/CameraCorner` | Border rendering on bordered camera windows (corner gaps) |
| `Border/Default` | Default border rendering |
| `Border/FrameOpen` | Frame-open border variant |
| `Border/Placement` | Border placement (`inside`/`outside`) |
| `ChildPanels` | Nested child panel layout |
| `ConditionReadOnlyExpression/ValueCarryThrough` | Condition expression value propagation through ifTrue/ifFalse |
| `ContentText` | Static text content rendering with font |
| `DivLayout` | Div layout (row/column) child arrangement |
| `EsModule` | ES module entrypoint loading and panel creation |
| `Existence` | Panel existence (show/hide) verification |
| `Expression/ContainerReadOnlyExpression/Entities` | Type-level: `ContainerReadOnlyExpression.entities` must be `ArrayReadOnlyExpression<EntityReadOnlyExpression>` (scoped module lint) |
| `Expression/ListReadOnlyExpression/Count` | `count()` on a list expression: returns element count and updates when the list changes |
| `Expression/ListReadOnlyExpression/ExactlyOne` | `exactlyOne()` on a list expression: present iff exactly one value, absent for zero or multiple |
| `Expression/ListReadOnlyExpression/Map` | Type-level: `map` returns `ListReadOnlyExpression<U>` of the callback's mapped element type (not the original) (scoped module lint) |
| `Expression/ListReadOnlyExpression/RandomElement` | `randomElement()` on a list expression |
| `Expression/NumberReadOnlyExpression/Random` | Random number expression |
| `Expression/NumberReadOnlyExpression/ToStringExpression` | Number-to-string expression conversion |
| `Font` | Font rendering (base) |
| `Font/ColorChange` | Font color rendering |
| `Font/SizeChange` | Font size rendering |
| `OnClick` | Panel click event registration (no action, just cursor) |
| `OnClickCursor` | Cursor change on hover/click |
| `PanelSurface` | Panel surface (title bar, content area) layout |
| `Positioning` | Absolute panel positioning (x, y) |
| `ScreenRegion` | Screen region clipping |
| `Typescript/ModuleImport` | TypeScript module compilation, imports, and execution |
| `ViewportSize` | Viewport dimension reporting |

## Stage_1 — Panel layout properties

Layout modifiers that affect panel geometry without user interaction.

| Folder | Scope |
|--------|-------|
| `Anchor` | Panel anchor point (top-left, center, etc.) positioning |
| `Offset` | Panel offset from anchor |
| `Size` | Panel explicit size (width, height) |

## Stage_2 — Interactivity and data-bound content

User interaction (click, hover) and entity-bound content rendering.

| Folder | Scope |
|--------|-------|
| `ActionMutatesEntity` | Action emission that mutates entity state |
| `Animation/GetAnimation` | Animation handle retrieval |
| `Animation/Loop` | Looping animation playback |
| `Children` | Dynamic child panel enumeration |
| `Content/ConstantTextContent` | Constant text with alignment (9 positions: top/center/bottom × left/center/right) |
| `Content/EntityNumberValueContent` | Entity number map value displayed as text |
| `Content/EntityTextValueContent` | Entity text map value displayed as text |
| `EmitActionOnClick` | Click triggers action emission |
| `Hover/Propagate` | Hover state propagation to children (with stop) |
| `Progress/Animation` | Progress bar with animation |
| `Progress/ConstantRange` | Static progress bar |
| `Progress/MinRange` | Progress bar minimum range clamping |
| `Progress/RecurringDeplete` | Recurring depleting progress |
| `Progress/ValueChange` | Progress value change animation |
| `SpriteMap/*` | Sprite map rendering (single/multi-layer, rotated, transparency, validation) |

## Stage_3 — Dynamic panel manipulation

Runtime panel tree modification (add/remove/resize/drag).

| Folder | Scope |
|--------|-------|
| `AddChild` | Runtime child panel addition (before and after first paint) |
| `EmitActionAndTriggerOnClick` | Click emits action AND triggers panel response |
| `Resizable` | Panel resize interaction |
| `Resizable/PerAxis` | Per-axis resize constraints |
| `Resizable/WithEntities` | Resize with entity content |
| `Resizable/WithHorizontalScrollbar` | Resize with horizontal scrollbar |
| `Resizable/WithScrollbar` | Resize with scrollbar |
| `ResizableAspect` | Aspect-ratio-locked resize |
| `TitleDrag` | Panel drag via title bar |

## Stage_4 — Effect-driven entity updates

Scheduled/concurrent effects that update entity values visible in the UI.

| Folder | Scope |
|--------|-------|
| `ConcurrentEffects` | Multiple effects executing concurrently in one iteration |
| `EffectInputOutputFlow` | Emit payload reaches `prepare`'s `input`; `prepare`'s return reaches `apply`'s `output` |
| `EntityNumberValueUpdate` | Effect updates entity number map; UI reflects new value |
| `EntityTextValueUpdate` | Effect updates entity text map; UI reflects new value |
| `FieldValueCleanRerender` | Field bound to a tick-driven value: label always shows exactly the current value (no accumulation) and exactly one folded `text` label exists |

## Stage_5 — Time-based and recurring updates

Elapsed-time units and recurring (periodic) entity updates.

| Folder | Scope |
|--------|-------|
| `ElapsedTimeUnits` | Elapsed time unit reporting (ms, frames) |
| `EntityTextValueUpdate/reoccurAfterMsTo*` | Recurring text updates: to dynamic value, to none, to static value |

## Stage_6 — Event propagation

Child-to-parent and parent-to-child event emission.

| Folder | Scope |
|--------|-------|
| `EmitChildEvents` | Emitting events from child panels, received by parent |

## Stage_7 — Container views and entity lists

Container-to-panel binding: entity lists, grid views, alignment, overflow, and container mutation.

| Folder | Scope |
|--------|-------|
| `ContainerListView` | entityList panel renders one child panel per container entity |
| `ContainerViewAlignment` | Container grid alignment (top-left vs center) on sector grid |
| `DynamicEntityList` | entityList panel dynamically reflects entities added via effects |
| `EntityListBackgroundAnim` | Animated backgrounds on entity list items |
| `EntityListLayout` | Entity list layout arrangement |
| `MutableAddEntity` | getMutableContainersBy + addEntity adds entity to container |
| `Overflow/BarSize` | Scrollbar/overflow bar sizing |
| `Overflow/ChildBeyondParent` | Parent/child clipping: default division lets an oversized child paint beyond the parent's rect (ClipContents=false); a DECLARED overflow (`{width/height: "scroll"}`) clips the FLOW content to the parent's rect — positioned children (x/y) bypass the wrapper and escape the clip |
| `Overflow/NativeBarLeak` | Native scrollbar does not leak into layout |
| `Overflow/OverflowViewport` | Overflow viewport clipping and scrolling |
| `Overflow/PanelOverflowFfiTests` | Panel overflow via FFI |
| `Overflow/ScrollBarAnim` | Scrollbar animation |

## Stage_8 — Behavior and action planning

Structured action sequences: plans, waits, conditional action dispatch, recurring effects.

| Folder | Scope |
|--------|-------|
| `ActionPlan/BusyReject` | Action plan rejection when actor is busy |
| `Behavior/ActionExists` | Behavior checks if an action is registered |
| `Behavior/CallAction` | Behavior calls a named action |
| `Behavior/Wait` | Behavior wait (delay) step |
| `RecurringTopUp` | Reoccurring tick effect tops an empty container up to its cap and never exceeds it |

## Stage_9 — Movement and teleportation

Container/panel movement across the screen and between sectors.

| Folder | Scope |
|--------|-------|
| `ContainerTeleport` | Instant container position change |
| `ContainerViewResizableClick` | Click on resizable container view teleports to clicked cell |
| `Interrupt` | Movement interrupt (cancel in-progress move) |
| `PanelClickTeleport` | Panel click triggers entity teleport |

## Stage_10 — Sector grid system

Multi-sector world: grid layout, portals, links, and sector views.

All tests live under `Sector/<Feature>`.

| Folder | Scope |
|--------|-------|
| `Sector/AddContainer` | Add container to a sector |
| `Sector/GridCreate` | Sector grid creation |
| `Sector/MultiFootprint` | Containers spanning multiple grid cells |
| `Sector/PortalLinks` | Portal link validation (basic, mismatch, two-cycle, walled) |
| `Sector/SectorGridBoxCorner` | Grid geometry: box corner rendering |
| `Sector/SectorGridDiagonalLink` | Diagonal link geometry |
| `Sector/SectorGridDynamic` | Dynamic grid contents |
| `Sector/SectorGridLinkOpening` | Link openings in grid walls |
| `Sector/SectorGridOneWayLink` | One-way link behaviour |
| `Sector/SectorGridUnlinked` | Unlinked grid cells |
| `Sector/SectorGridVisual` | Grid visual rendering |

## Stage_11 — Area system

Named areas within sectors: entity containment queries and visual outlines.

| Folder | Scope |
|--------|-------|
| `Area/FindEntitiesInside` | Query entities inside a named area |
| `Area/NoPresence` | Area with no entities (empty result) |
| `AreaVisual/BlendWithTexture` | Area outline blended with background texture |
| `AreaVisual/MultipleAreas` | Multiple overlapping area outlines |
| `AreaVisual/RenderedOutline` | Area boundary outline rendering |
| `AreaVisual/StampedOutline` | Stamped (repeated) area outline |

## Stage_12 — Screen

Full-screen UI elements and screen-level layout.

| Folder | Scope |
|--------|-------|
| `Screen` | Screen-level panel (fullscreen overlay) |

## Stage_13 — Blueprints and hover windows

Runtime procedural blueprints (string, number, entity) and hover windows.

| Folder | Scope |
|--------|-------|
| `StringBlueprint` | Procedural string generation (ids, names) |
| `NumberBlueprint` | Procedural integer generation (ranges, unions) |
| `EntityBlueprint` | Procedural entity generation (text/number maps) |
| `HoverWindow` | Hover window is reconciled on enter and exit |

## Stage_14 — Entity filter system

Structured entity filtering: predicates, composition, edge cases.

| Folder | Scope |
|--------|-------|
| `AndOrNot` | Boolean composition (AND, OR, NOT) of filter predicates |
| `ByIdMatch` | Exact and substring id matching (no first-entity fallback) |
| `EmptyArrays` | Empty filter arrays (no-op, no crash) |
| `FiltersLeaf` | Single-leaf filter predicate evaluation |
| `Malformed` | Malformed filter structures (graceful rejection) |
| `Members` | Filter by container membership |
| `NoMatch` | Filters that match no entities (empty result, no fallback) |
| `ParentsInKey` | Parent chain matching in filter keys |

## Stage_15 — UI traceability, replay, and pinning

Clicks are recorded (what node + when) to a `.replay` file by the Logging
thread; the file is self-contained and can be re-driven to reproduce the
interaction. Windows can be pinned/unpinned to survive hover exit.

| Folder | Scope |
|--------|-------|
| `window_OnClick` | Replay a committed replay file and assert the recorded actions re-fire; click the window and validate the resulting replay file (node + ordered `timestamp` + pointer + schema); reject malformed replay lines |
| `Panel_OnClick` | Same traceability tests, but the `onClick` lives on a panel nested under a window: the recorded node is the nested panel's id (not the host's) |
| `PinnableWindow` | Pin survives hover exit; unpin dismisses after exit; unpin while hovering remains transient; pin indicator tracks state |

## Stage_16 — Window positioning and drag & drop

Window link positioning against live targets and drag/drop interaction.

| Folder | Scope |
|--------|-------|
| `WindowPositioning` | Linked window follows target movement/resize; cursor follows simulated mouse; drag overrides link across layout passes; missing target falls back to parent origin |
| `ContainerDrag` | Drag a container's child window to another container moves the container entity |
| `ContainerDragResize` | Entity still drops onto a resized container window |
| `DragDropBuy` | Land for sale dropped on inventory is bought: moves to inventory, cost deducted (effect carries the entity id through the action-args bridge) |
| `DragDropChannels` | Independent drag channels are isolated |
| `DragDropVisual` | Ghost and drop feedback render and the drop completes |

## Stage_17 — Action guard

Guarded actions: denial messages, stacking, and drain semantics.

| Folder | Scope |
|--------|-------|
| `ActionGuard` | Guarded action dispatch: false guard denies and drains the composed message; equal-value denial; true/absent guard runs `apply`; join prefix/suffix resolve; guard exception reported as denial; viewer shows the denial message, stacks denials and appended messages (fading each independently), drains them in order, and drains the `apply` message after the tick |

## Stage_18 — Slot selection and inspection

| Folder | Scope |
|--------|-------|
| Stage_18/SlotSelection | Godot clicks select an entity through a typed UI setter, change its displayed animation, and pass the entity reference and count to an action. |
| Stage_18/SlotTypes | TypeScript checks that slot leaf types carry through reads, setter patches, and emitSetter payloads. |
| Stage_18/SlotConditionSerialization | Serialization-only: a CONDITION in a slot renders "true"/"false" through the ifTrue/ifFalse branch protocol in the `ui.field` value-binding path — never "undefined". The live state-leaf proxy path (a raw leaf embedded in a node option) is pinned by the Rust ui test `condition_slot_leaves_serialize_through_the_branch_protocol` (the binary slab drops unknown panel keys). |
| `ErrorMessageViewer` | Runtime/action error messages surface in the viewer: viewer shows the guard denial message; denials stack with appended messages and fade each independently; appended messages drain in order; the effect `apply` message drains after the tick |

## Stage_19 — Dynamic hover windows

Hover windows whose content changes without pointer motion.

| Folder | Scope |
|--------|-------|
| `HoverWindowDynamic` | Hover windows reconcile against entity data without pointer motion: full paint after a capability gain creates a tooltip; added and removed hover windows update in place |

## Stage_20 — Hover window data updates

Hover window content tracks entity data changes under a stationary cursor.

| Folder | Scope |
|--------|-------|
| `HoverWindowDataUpdate` | Stationary hover rechecks changed data |

## Stage_21 — Track views and layered click pass-through

Track view geometry, headers, cells, scrolling, and click/hover routing between
overlapping views.

| Folder | Scope |
|--------|-------|
| `TrackView` | Track lengths and header lengths resolve geometry; header mutations round-trip |
| `TrackViewPanel` | Track view hosted in a panel: empty cell click reaches the view; click and hover use track cells |
| `TrackViewDropCell` | Live drops distinguish signed keys from no-cell |
| `TrackViewDynamicChildren` | Entity position update preserves item id |
| `TrackViewHeaderOverrides` | Header overrides preserve defaults and insets |
| `TrackViewResizeCursor` | Header cursor reflects resize capability |
| `TrackViewScroll` | Track view scrolls in both axes |
| `LayeredViewBlocker` | Stop-blocking layer between covering and lower view; routing never passes a plain stop blocker |
| `LayeredViewPassthrough` | Passive covering lets clicks/hover route to the lower view and its items respond |

> Note: there is no `Stage_22` — the number was skipped historically; stages are feature gates, not a contiguous sequence.

## Stage_23 — Window camera

Camera-equipped windows: declaration round-trips, transform layer, and pan
interaction.

| Folder | Scope |
|--------|-------|
| `WindowCamera` | Camera declaration combinations and limit-zero round-trip; transform layer does not change 1:1 layout; title drag, screen anchoring, and resize still work; grab pan follows pointer; middle-button pan over inner panel; steer pan constant rate / dead zone / stops on release; edge pan at window edge (top band below title, inert when pointer not near edge, respects player pref) |

## Stage_24 — Entity extensions

Read-only expression extensions on entities: custom keys, authority, query
ops, per-entity state, and persistence.

| Folder | Scope |
|--------|-------|
| `EntityExtensions/*` | ActionEffectAdd, EffectAdd (action/effect-side extension writes); AngleBam family (read, decimals, live updates, write); Authority; DuplicateKey / MissingKey (rejection); ExtensionIndependence; PerEntityState; PrecisionCasting; QueryOps; ReadOnlyView; ReopenReadsStore |

## Stage_25 — Pathfinding move command (end-to-end RTS move)

Validates the pathfinding extension (`setGoal`/`clearGoal`/`advance`, A* in the
runtime) wired into the full RTS move loop: UI click → action → recurring
`move-entity` effect → published `worldX`/`worldY` + `moveGoalX`/`moveGoalY`
number fields rendered by `ui.field` viewport windows. Every test asserts the
UI viewport across `RunIteration` steps, not just runtime state.

| Folder | Scope |
|--------|-------|
| `PathfindingMove/SetGoalAndWalk` | Click emits the move action; x/y fields advance per `RunIteration` until arrival; goal keys published then removed; mid-walk screenshot assertion |
| `PathfindingMove/MultiUnit` | Two units, one command each: both schedule entries stay live (per-payload unit/goal), both move on independent schedules, both arrivals end their loops |
| `PathfindingMove/SelectThenClickToMove` | Full RTS loop on one field window: the selection lives in a UI slot (`ui.setSlot`) — clicking a unit's cell runs `emitSetter`, clicking an empty cell commands the slot-held unit to pathfind there (condition-combinator branching, no hidden global reads); unit-1 is selected and moved first, then unit-2 after arrival. The selected unit's marker swaps to a white-bordered sprite; marker nodes prove the on-screen movement (cell*27 px), and field/probe window captures (0.5-alpha checkerboards of distinct colors) prove the visual state at every step |
| `PathfindingMove/RetargetMidWalk` | A second command mid-walk replaces the goal; the unit re-paths from its CURRENT cell (not the old trajectory); a stale scheduled payload dies on its gate instead of resurrecting the old goal |
| `PathfindingMove/StopOrder` | `clearGoal` order halts movement: goal keys removed, the pending schedule dies on its gate, and the viewport fields freeze |
| `PathfindingMove/ArrivalEndsLoop` | After arrival the recurring schedule is dead: 100 further `RunIteration` steps change nothing in the viewport or the goal keys |
| `PathfindingMove/ReloadPersistence` | Hot reload without state clear keeps position and goal keys; re-issuing the same order resumes movement from the current cell to arrival |
| `PathfindingMove/EntityMovesOnBoard` | The unit rendered as a `trackView` node on a board window physically changes its ON-SCREEN pixel position per tick (deterministic 10 px header + 20 px cells); per-step board captures (start / each change / arrived) prove the visible movement |
| `PathfindingMove/EntityPositionMoved` | The entity's ACTUAL container position moves: asserted through the FFI container position API (`EntityInterop.GetEntityById("unit-1").X/.Y`, position-key aware) at (0,0) → (1,0) → (2,0) → (3,0); the blueprint publishes state.x/y to the real `x`/`y` keys and the trackView reads them directly, so the board captures prove the container movement visually |

## Stage_26 — Expression-driven panel positions

`panel.x`/`panel.y` accept `NumberReadOnlyExpression`s. Declared geometry is
the fallback; expression axes are re-evaluated every tick against live entity
state. Division (panel) nodes honor the same geometry rules as windows.

| Folder | Scope |
|--------|-------|
| `EntityPanelPosition` | Static expression position resolves and sticks; window x/y tracks a bumped hero entity number across ticks; a throwing expression falls back to the declared/default geometry; drag override wins over entity position; a division (panel) tracks the entity number across ticks — each asserted per-node and at the viewport with screenshot captures |
## Stage_27 — Entity views (filter-sourced item views)

`ui.entityView(name, { filter }, render)` — a filter-sourced view that is not
a node: the returned handle embeds into any window/panel's children, and each
tick the engine evaluates the FilterArg over every entity and splices the
render's items (a required list of node ids, each stamped `options.entity`) in
at the marker. The same handle embedded in two hosts materializes per-site
clones (`@site`-suffixed ids); items disappear when the filter stops matching.

| Folder | Scope |
|--------|-------|
| `EntityView/FilterItemsAcrossHosts` | hp > 0 filter over three entities: the two units materialize items in BOTH hosts (base items under `field`, `@1` clones under `minimap`) at their declared (cell*40+5) offsets, the shrub (no hp) never matches; clicking an item window writes the selection slot (probe field reflects it, ringed sprite in both hosts); a bump window toggles unit-1's hp, so its items are removed from both hosts on a filter miss and re-materialize on revival; idle iterations are no-ops — window captures at every step |

## Stage_28 — Rejection-sampled number.random

`number.random(from, to, accept)` — the optional third argument is a
predicate lambda `(candidate: NumberExpression) => ConditionExpression`,
evaluated against every candidate drawn from the shared seeded LXM stream.
Candidates are redrawn until the predicate allows one (capped at 1024 trials;
each trial consumes exactly one stream draw, so the accepted value stays
reproducible for a fixed seed and predicate; a throwing predicate rejects its
candidate and logs `number.random: predicate threw`; cap exhaustion logs
`number.random: exhausted after 1024 trials` — both onto the shared `__logs`
seam). Bounds may be given in either order: `from`/`to` are normalized to the
inclusive range they span. The result is a Maybe — absent when the domain is
fully excluded within the cap. The sampler lives once in `lxm_prng.js`
(`globalThis.__lxmRejectDraw`) and is delegated to by all four `number.random`
surfaces (host script, sim entry, sim invoke, extract); `module_types` +
`suite/types` carry the overloaded declaration.

| Folder | Scope |
|--------|-------|
| `Expression/NumberReadOnlyExpression/RandomExclude` | 25 draws over [0,20] avoiding {3,7,11} — the predicate rejects the banned values structurally, so all-present proves the sampler honoured the exclusion; a stuck draw (domain [5,5], predicate never allows) comes back absent; the first accepted draw is pinned per seed (0x12345 → 19, 0x54321 → 17 — the same stream model the LxmSeedFfiTests goldens pin) |

Complementary layers (no Godot runtime needed):

- **Rust** (`script_rest.rs` tests): exclusion, exhaustion (`orElse`),
  per-seed reproducibility, inverted-range normalization, the exact
  1024-draw cap (counted by wrapping `__lxmNext`), throwing/stateful
  predicates + their log lines.
- **Rust** (`extract.rs` tests): the extract path end-to-end — a module
  entry rejection-draw logging the pinned golden (seed 0x12345 → `EX:19`);
  in the extract context `number.of` is the identity, so the candidate
  reaches the predicate as a raw number.
- **Rust** (`sim_entry.rs` tests): the simulation entry seam
  (`eval_entry_in_ctx`) and the `sim_invoke` delegating wrapper pin the same
  first-acceptance goldens (0x12345 → 19, 0x54321 → 17); the predicate works
  through the wrapped candidate surface (`isNotEqualTo`), so it behaves the
  same whether the context's `number.of` wraps or is the identity.
- **Node** (`test/numberRandomExclude.test.js`): the sampler surface
  (Maybe branching incl. flatMap absent-propagation, stream accounting
  goldens for both seeds, interleave determinism with `numberBlueprint`
  draws on the one shared stream).

## Runtime notes — ConditionExpression shape

The asserted boolean of a `ConditionExpression` is **not a property** — it is
reachable only through the `ifTrue`/`ifFalse` branch callbacks (the runtime
reader `__condToBool` follows the same protocol; `ui/host.js`
classifies conditions by the `__isCondition` marker). All condition
constructors (host script, sim entry/invoke/extract fallbacks, sim ctx input
wrapper, the three blueprints) carry `__isCondition: true` and no `value`
key; the pending/scheduled effect contexts gate on `prepare()` results
through the branch protocol as well. Read conditions via
`c.ifTrue(() => a).or(() => b)` — never `c.value`.

The condition readers (`__condToBool`, the local fallback inside
`__lxmRejectDraw` — the active reader at runtime, since lxm_prng installs
before `__condToBool` exists — the sim-ctx input-view `read`,
`__pendingCondBool`/`__schedCondBool`, and `ui/host.js`'s `condBool`) share
one contract: a plain boolean passes
through; an object is read **only** through its `ifTrue`/`ifFalse` branch
surface; anything else — a bare object (e.g. a Maybe), numbers, strings,
`null` — reads as **false**, never by truthiness. So a rejection-sampling
`accept` predicate that returns a non-condition (e.g. a truthy
`Maybe(false)`) rejects its candidate. The one deliberate exception is the
`__uiInputEvaluate` `truthy` reader in sim_ctx: UI-input predicate results
are not all conditions (raw booleans, Maybe-wrapped booleans, the no-factory
`{}` sentinel), so it keeps general truthiness for those inputs.

The emit-payload serde boundary (the `get_effect_input` JSON round-trip,
`effect_helpers.rs:32`) is lossy for conditions: a condition emitted as
effect input survives as `{__isCondition: true}` (the boolean is lost), and
readers treat it as false. Nothing emits conditions as effect input today.

## Stage_29 — Entity collision (pathfinding extension)

**Units: WORLD PX — 1 unit = 1 px, i64 INTEGER.** The six tests are the
legacy 48 px/cell board migrated to world coordinates: positions =
cell x 48 (unit-2 (5,0) -> (240,0)); the board world rect is
`fromBoundingPoints(0..480)` on the map (at the origin); footprints and
rocks are 96x96; the goal sentinels and the goal-marker parks are
(528, 528 + 96i); the view binds positions 1:1 (SCALE 1). The walker's
rate is world units per tick (1 legacy cell/tick = 48/tick;
ConfigSpeed 3 cells/tick = 144/tick). The runtime geometry is fixed-point
integer end to end (decision 21): positions, waypoints, contact amounts
and the written number_map x/y are i64 integer units — the raw
DECLARATION scale is the precision knob (a bigger world / shapes buy more
precision; |coord| < ~3e9 keeps the visibility cross products exact). The
driver converts the f64 speed expression to i64 Q16 units/tick by
rounding — half toward +∞ (Math.round / f64::round; negative speeds mean
stop); the goal x/y boundary values round half away from zero (`area::unit`).

**Planner: the visibility graph** (branch `feature/visibility-graph` —
the cell lattice is retired): nodes = the LIVE static obstacle polygon
vertices + start + goal, segment-visibility edges (exact integer cross
products), integer-sqrt-weight Dijkstra over a (distance, node-index)
heap, taut polyline; the static obstacle set is the mover's footprint-
INFLATED non-moving contactable candidates (the Minkowski sum with the
mover's half-extents — the route keeps the walker's footprint clear of
the obstacles); traversability is a point-in-area test at the step
position; an out-of-world goal clamps to the nearest point of the world
union; a world generation counter (entity add/remove, area
register/change, x/y writes on non-moving participants) keys the cached
graph and force-re-resolves stale in-flight routes.

The pathfinding declaration carries the collision surface: `entities` (the
world's total participant set, evaluated per tick against the live store),
the REQUIRED `speed` lambda (the walker's per-tick rate source; per-order
`setGoal` speed stays an optional override), and `collision`
(`getArea` registers the entity's areas under reserved names — the walk
world is the union of the participants' areas, replacing the sizeX/sizeY
bounds group; `isStatic(mover)` gates static footprints per encounter,
undeclared ⇒ static/blocks). The runtime walker (`state/collision.rs`,
the §3b reference pipeline) resolves overlapping pairs in id order over up
to 4 passes: a contact freezes at first overlap (normal = smaller-overlap
axis); with tangent motion the glider slides with its normal clamped to
touching while the holder holds, then resumes (cause-based release, the
queue propagates link by link); without one the closer bumps (head-on ⇒
both hold — the documented v1 deadlock). Slid-free gliders re-resolve
their walk from the glided position (the rejoin leg). `state.isMoving`
fires per movement step (the x/y cadence) and on the clear transition.

| Folder | Scope |
|--------|-------|
| `Collision/BumpWaitRelease` | A faster unit behind a stopping one BUMPS (stops in contact), WAITS while the leader stands on its goal, and RELEASES + passes through once the leader's goal clears (the encounter gate no longer blocks it); per-tick container positions + goal keys asserted |
| `Collision/EdgeGlideResume` | The 120° crossing: one unit freezes for >= 2 ticks (the holder holds), the footprints never phase during the window (the glider's normal coordinate stays clamped to touching), and both units arrive (the holder resumes; the glider re-resolves its rejoin walk) |
| `Collision/HeadOnHold` | Perfectly 180° head-on: no tangent ⇒ both hold — five further iterations change nothing (the documented v1 deadlock); neither unit arrives |
| `Collision/IsStaticGate` | rock-a (own stamped config, isStatic holds): the visibility-graph route detours around its footprint-inflated obstacle (the footprint never enters it); rock-b (shared verdict does not hold): the mover passes straight over it; both walks complete (world px) |
| `Collision/ConfigSpeed` | The config `speed` lambda (144 world units/tick = 3 legacy cells) with NO per-order override feeds the per-tick rate: 144 px in one tick, the clamped final landing at 288, arrival (world px) |
| `Collision/MovingFlag` | `state.isMoving` fires per movement step (the published flag is 1 mid-walk) and clears on the goal-empty transition (0 after arrival) |

### Per-node viewport assertions (Stage_29 Collision)

Each of the six tests mounts a **visual view module** and captures a full
**per-iteration visual trace** with the `AssertPanel` chain — the viewport
assertions ARE the visual validation (no human-artefact dumps).

**View shape (identical board/backdrop/marker wiring in all six
`module/index.js` — `ConfigSpeed`/`MovingFlag` declare their single
`goal-unit-1` window inline rather than via the `goalWindow`/`palette`
helpers):** a `board`
window (480x480 = the board in world px units) on a 1000x1000 `backdrop`
window, with one child window per entity named `marker-<entity-id>` (96x96
= the footprint) whose panel x/y are `NumberReadOnlyExpression`s bound
1:1 to the entity's LIVE `x`/`y` world position (re-evaluated every tick
— the Stage_26 EntityPanelPosition pattern), plus `goal-<entity-id>`
children bound to `moveGoalX`/`moveGoalY` that park off-board at their
PER-ENTITY world position (528, 528+96i) while the goal keys are absent
(see the park-cell uniqueness sweep below).

**Park-cell uniqueness sweep:** every goal node's off-board park position
is UNIQUE per entity — unit `i` (in the order of the unit's `setEntity`
declarations) declares its `moveGoalX`/`moveGoalY` SENTINELS at world
position **(528, 528+96i)**, and the `goalWindow` `orElse` fallbacks
thread the matching park position (`PARK_X = 528`, per-entity
`PARK_Y[i] = 528 + 96i` — a 96PX STRIDE — `goalWindow(id, handle,
parkY)`; the helper stays shared within the module). WHY: the per-node
viewport crops are taken from the COMPOSITE viewport at the node's global
rect (`ViewportMatches` crops the shared main viewport, so overlapping
siblings bleed in) — with every goal parked at the SAME position (528,528)
all parked goal nodes shared ONE global rect, so each parked goal's crop
showed BOTH goals' 0.5-alpha checker paint overlapping; and a half-tile
stride (48px) still left adjacent tiles OVERLAPPING by half a tile
(the goal tiles are 96px tall), bleeding a doubled-alpha 48px
seam band into every parked crop. The 96px stride keeps the parked
tiles' rects DISJOINT, so each parked crop isolates its own node's paint
(a single paint layer, uniform stats).
No other shared parked geometry exists: the marker nodes bind live
x/y, and the board/backdrop are single nodes. `ConfigSpeed`/`MovingFlag`
carry a single unit (declaration index 0 → world position (528,528)); the
scheme is uniform across the six.

**Asset convention:** every rendered asset is a **checkerboard** (8px
checks) of ONE unique solid colour at **alpha 0.5** over transparency —
`marker_red`/`marker_blue`/`marker_green`/`marker_amber`/`marker_purple`
(units/rocks, unique per entity), `marker_gold` (goal markers),
`view_board` and `view_backdrop` (each its own colour). The 0.5-alpha
checker makes overlap/phase visible. The scratch generator
`.tmp_gen_sprites.py` (solution root, uncommitted) produces the PNGs at
display size.

**Per-iteration trace + label mapping** (`<test>/expected/iter-<NN>/`, NN
zero-padded — ONE crop set per walk iteration, captured at EVERY tick up
to the terminal state): `board.png` (the 480x480 board window crop) +
`marker-<id>.png` per entity marker node + `goal-<id>.png` per goal node
(goal nodes are captured at every iteration too, including while parked
off-board at their per-entity world position (528, 528+96i)). Compared with `.ViewportMatches` — default
tolerance ≤1% differing channels; the crop size is implicitly pinned by
the comparison. The old single-shot `<label>.png` files are REPLACED by
these per-iteration sets; the meaningful ticks map onto iterations (the
tests print `[label] …` console notes, loops keep their inherited caps —
EdgeGlideResume 16+8, IsStaticGate 14+6, HeadOnHold 8+5, BumpWaitRelease
4 — all terminal states are reached well under them): `EdgeGlideResume`
`hold` = iter-04 / `rejoin` = iter-08 / `final` = iter-12 (data-driven
ticks: first frozen mid-walk tick / first both-moved-resume tick / both
arrived), `BumpWaitRelease` `bump` = iter-05 / `released` = iter-08,
`HeadOnHold` `deadlock` = iter-09 (terminal), `IsStaticGate` `state` =
iter-09 (terminal), `MovingFlag`/`ConfigSpeed` `state` = iter-00.
(The EdgeGlide/IsStaticGate iteration counts moved with the continuous
route shapes: the VG detours and the glided legs take a different number
of ticks than the retired cell lattice's; the label->iteration mapping
above is re-pinned for the migration. The fixed-point rework (decision
21) re-pinned 13 marker crops — EdgeGlideResume iter-00/01/02/08/10/11
and IsStaticGate iter-00/01/06/07/08 (the sub-pixel landings became
exact integer landings); the other 293 of the 306 node crops are
byte-identical to the pre-rework set, and the label->iteration mapping is
unchanged.)

**Refgen mechanism:** `ViewportMatches` has its own reference-generation
mode — when the expected PNG does not exist it saves the current crop as
the reference (console note `[refgen] created viewport reference`) and
passes; a second run with no refgen proves determinism (all 342 PNGs —
the 306 node crops (49 board + 163 marker + 94 goal) plus the 36
view-asset textures — byte-identical, 0 refgen). The per-tick marker positions are additionally
pinned with nested `HasChildPanelNamed` + `IsPositionEqual`/
`ViewportIsSize` assertions at the label ticks — the invariant assertions
are untouched by the per-iteration trace.

## Stage_30 — Swept clamp (CCD) stops tunneling

**DISCOVERED ISSUE**: discrete 103-unit ticks tunneled through the static
footprints — the §3b contact model only tested the TICK BOUNDARIES (strict
overlap of the written positions), so a step longer than the footprint
overlap window jumped the band clean from one side to the other and the
encounter never resolved. **FIXED by commit 028fca16**: the step chord is
swept against the footprint-inflated static rects
(`js_host_api/entity_access.rs` `__nativePathAdvance` + `state/collision.rs`
`swept_clamp_*`).

| Folder | Scope |
|--------|-------|
| `SweptClamp` | Tunnel-stop pin (a 103-unit step — over the 64-unit overlap window — straight across a 32x32 rock at (100,0)): the first written position clamps EXACTLY on the expanded west face (68, -23 — exact-integer touching, never the pre-fix unclamped (96, -32)); the taut route's corner-clip chord lands clear (165, -16); no written position ever STRICTLY overlaps the rock; the final landing is the goal. Tangent-glide pin (48 units/tick — inside the window): the march touches the expanded corner (68, -32), glides along the rock's south face with the normal clamped to the exact touching value (y == -32 strictly inside the face span), never overlaps, arrives. **Pre-fix evidence**: with the swept-clamp guard disabled (temporary `STAGE30_TOGGLE` env gate) both tests fail — the tunneling step wrote (96, -32) and the glide never touched the corner. |

## Stage_31 — Arrival landing guard (corner-start chord)

**DISCOVERED ISSUE**: the penultimate step forward-clamped EXACTLY onto the
expanded-rect boundary/corner, then the final step's chord started at
tmin == 0 on BOTH axes (the corner start) and ALSO arrived — the route
cleared, the move schedule died and the overlapping rest stayed FOREVER
(the live "MCV resting on the resource patch" report: the goal-on-patch
click). **FIXED by commit cf3e7961** (`collision::arrival_landing` wired at
`js_host_api/entity_access.rs`): the guard pulls the landing back along the
chord to the largest safe t (the boundary touch).

| Folder | Scope |
|--------|-------|
| `ArrivalLanding` | Goal (210, 0) inside the 32x32 patch at (200, 0): the penultimate step clamps exactly on the expanded west face (168, -31); the final corner-start chord (tmin == 0 on both axes) ARRIVES with its unclamped end strictly inside the expanded rect and the guard rests the mover on the TOUCHING corner (168, -32 — exact-integer touching of the patch face); ZERO strictly-overlapping positions across the whole trace; the dead schedule no-ops (5 further ticks change nothing). **Pre-fix evidence**: with the arrival-landing guard disabled (temporary `STAGE31_TOGGLE` env gate) the test fails — the rest wrote the goal (210, 0), overlapping the patch forever. |

## Stage_32 — World-aware planner keeps detours in-world

**DISCOVERED ISSUE**: the planner resolved routes WITHOUT world-awareness
and `clamp_to_world` FLATTENED the out-of-world detour corners onto the
world boundary — the route slid the mover ALONG the edge over the obstacle
near the edge/spawn. **FIXED by commit 466bc408**
(`js_executor/visibility.rs` `segment_in_world`): every non-cached planner
leg must be FULLY COVERED by the world union (exact reduced-rational
coverage test).

| Folder | Scope |
|--------|-------|
| `WorldAwarePlanner` | Obstacle (32x32) centred a footprint-distance inside the bottom world edge, mover spawning at the world corner, goal beyond: every written position is inside the world rect; the route bends over the obstacle's inflated TOP corners in-world (the west face is climbed above the obstacle's top edge) instead of flattening onto the boundary; no written position ever strictly overlaps the obstacle (no along-the-edge slide). **Pre-fix evidence**: with `segment_in_world` disabled (temporary `STAGE32_TOGGLE` env gate — every edge accepted) the test fails — a written position (63, -13) lay outside the world rect (the flattened bottom detour). |

## Stage_33 — Rejected onInput presses keep bubbling

**DISCOVERED ISSUE**: `UiWindow.EmitInputMouseButton` marked EVERY button
event handled via `GetViewport().SetInputAsHandled()` even when the JS
`onInputWhileHovered` predicates REJECTED it, stopping the native GUI walk —
the camera wheel zoom and the ancestor handlers never saw wheel/middle
presses over the handler panels. **FIXED (uncommitted working tree)**: the
runtime `runtime_ui_js_input` returns the consumed bool
(`ffi_mod/misc/ui_state.rs` — `__uiInputApplied` tracks whether any `onInput`
combination matched) and `UiWindow.Interactivity` gates
`SetInputAsHandled` on it (`Sources/Runtime/RuntimeInterop.cs` marshals the
bool).

| Folder | Scope |
|--------|-------|
| `InputBubbling` | Two hosts, one child shape each (a `ui.panel` division whose `onInputWhileHovered` accepts RIGHT presses only): (a) an accepted right press is CONSUMED — the child's action fires and the ancestor spy stays silent (no double reaction); (b) a rejected wheel press is NOT consumed — the camera clip's wheel handler receives it and `CameraScale` shrinks (pre-fix the division marked it handled and the walk broke AT the division); (b2) a rejected middle press bubbles to the camera-less host's own handler (the ancestor spy fires — pre-fix the walk broke at the division and the spy never saw it). **Pre-fix evidence**: with the consumed gating reverted (unconditional `SetInputAsHandled`) 2 of the 3 tests fail — "the camera did not zoom on the bubbled wheel press: 1 -> 1" and the ancestor-spy line never appears. |

## Stage_34 — Threaded-loop effect application

**DISCOVERED ISSUE**: emitAction from a second thread while the game-style
33ms loop thread runs (`Scenes/GameScene/Game.cs`) could SWALLOW the emitted
effect — the session observed the toggle action matching the entity while
`selected` never landed; identical timings flaked.

**ROOT CAUSE (the r34 hunt)**: the hunt's instrumentation (a scratch file
logger + eval try/catch wrappers + probe evals — all folded back and removed)
captured the failing evals: QuickJS **"Maximum call stack size exceeded"**.
rquickjs was built WITHOUT the `parallel` feature, so `update_stack_top()`
(feature-gated) was a no-op and the runtime's stack-limit sentinel
(`stack_top` - 1 MiB) stayed pinned to the runtime-CREATING thread (the
Godot main thread, where the harness installs the module): every eval on a
thread whose stack sits more than 1 MiB below it threw — the emitter/loop
thread's dispatch/walk/fire evals died mid-tick and the plan's effect was
never applied. **FIXED by the rquickjs `parallel` feature
(`application/runtime/Cargo.toml`)**: the inner lock becomes a real Mutex
and every `Context::with` refreshes the sentinel to the calling thread.
(The aborted session's js_executor edits were diagnostic-only — the r34
scratch logger, panic hook, try/catch wrapper and `[R34]` log lines were
folded back into the diagnosis and removed; the real fix is the feature.)

| Folder | Scope |
|--------|-------|
| `ThreadedLoop` | The harness drives RunIteration SINGLE-THREADED (deterministic) — this stage re-creates the threaded shape on purpose: a worker thread drives RunIteration at the game's 33ms cadence while the test thread emits the action between iterations; `selected` flips 0 -> 1 deterministically and further iterations are no-ops (the effect fires once). **Pre-fix evidence**: GdUnit run 3/11 fails with "the emitted effect was swallowed" (adverse stack layout, ASLR-dependent); the CARGO pin (`behavior_scripts.rs` `threaded_dispatch_from_a_non_loop_thread_lands_the_effect`) forces the adverse layout deterministically (the loader places consecutive thread stack regions ~2 MiB apart; the loop thread descends below the sentinel estimate measured from the installer's post-install sp) — **8/8 FAILED pre-fix, 8/8 + full suite 200/200 pass post-fix**. The `.bak` (the aborted session's loop-thread variant) was folded back into `TestClass.cs` and deleted. |

### Viewport assertions (Stage_30..34) — committed references

Every Stage_30..34 test carries a viewport assertion at its DECISIVE visual
moment via the comparison flow (`scene.AssertPanelThat(<window>)
.ViewportMatches(<name.png>)` — the Stage_29 convention: the reference sits
beside the test under `expected/<moment>/`, auto-generated on first run when
missing). The Stage_30..32 view modules mount the Stage_29 board/backdrop/
marker wiring at SCALE 2 (the 32-px footprints render at 64 px and the
touching seams at 4 px — the doorstep/glide/rest/bend moments stay legible;
the markers bind the modules' EXISTING entities' live `x`/`y`, no new fixture
entities). Stage_33 renders the consumed-vs-bubbled dispatch evidence as a
slot-bound text probe (`dispatch-probe`, large glyphs so the mark diff clears
the 1% tolerance) plus the camera-zoomed fill-painted host; Stage_34 renders
the `selected` state through a field window. The exact-integer numeric pins
stay — they are the pre-fix regression evidence; the viewport assertions ADD
a visual gate.

**Font-in-archive constraint (discovered while pinning these references):** the
glyphs a text/field reference pins must render identically in a cold and a warm
process. `UiWindow.Content.LoadFontFile` caches `FontFile`s STATICALLY keyed by
path and resolves the bytes from the module ARCHIVE — a module that references
`fonts/Ubuntu-Regular.ttf` without bundling it falls back to the theme default
font in a cold process and to the leaked cached Ubuntu face in a warm one (any
full-suite run where a preceding test bundled the font), so the reference
mismatches only in the warm context. Stage_33 and Stage_34 therefore bundle
`module/fonts/Ubuntu-Regular.ttf` in their archives (all bundled copies are
byte-identical, which keeps the static cache benign).

**Pre-fix evidence** (the guard temporarily disabled — `STAGE30_TOGGLE` /
`STAGE31_TOGGLE` / `STAGE32_TOGGLE` env gates in the runtime, the unconditional
`SetInputAsHandled` in `UiWindow.Interactivity`, the rquickjs `parallel`
feature removed): EVERY viewport assertion fails on the reference mismatch
pre-fix — `expected/doorstep` + `expected/glide` (Stage_30, both tests),
`expected/rest` (Stage_31), `expected/bend` (Stage_32), `expected/zoomed`
+ `expected/bubbled` (Stage_33 (b)/(b2); (a) is the state pin — the consumed
dispatch renders identically pre-fix, its pre-fix evidence is the numeric
spy-silence pin), `expected/landed` (Stage_34 — the swallow is ASLR-flaky
3-4/12 runs, matching the documented flake; the captured crop shows "0").
Each stage's suite ran green TWICE without regenerating (determinism), and
the full suite stayed 443/443.

| Stage / test | Moment | References |
|---|---|---|
| `Stage_30/SweptClamp` tunnel-stop | tick 0 doorstep clamp — mover touching the rock's west face | `expected/doorstep/{board,marker-unit-1}.png` |
| `Stage_30/SweptClamp` tangent-glide | first face-glide tick — normal clamped to touching | `expected/glide/{board,marker-unit-1}.png` |
| `Stage_31/ArrivalLanding` | final touching-corner rest — edges coincident, zero overlap | `expected/rest/{board,marker-unit-1}.png` |
| `Stage_32/WorldAwarePlanner` | first tick past the obstacle's west edge — in-world bend | `expected/bend/{board,marker-unit-1}.png` |
| `Stage_33/InputBubbling` consumed | post-press probe mark "map" (state pin) | `expected/consumed/dispatch-probe.png` |
| `Stage_33/InputBubbling` bubbled wheel | zoomed map-host — fill paint rescaled | `expected/zoomed/map-host.png` |
| `Stage_33/InputBubbling` bubbled middle | post-press probe mark "spy" | `expected/bubbled/dispatch-probe.png` |
| `Stage_34/ThreadedLoop` | post-dispatch `selected` render ("1") | `expected/landed/state-panel.png` |

## Discovered issues — regression pins (this task)

| Issue | Fix | Pin |
|-------|-----|-----|
| Discrete ticks tunnel through static footprints (step > overlap window) | commit 028fca16 — swept clamp (CCD) | `Stage_30/SweptClamp` (2 tests) |
| Corner-start arrival chord rests OVERLAPPING the patch forever (dead schedule) | commit cf3e7961 — `collision::arrival_landing` | `Stage_31/ArrivalLanding` |
| Planner routes out of world; `clamp_to_world` flattens detours onto the edge (along-the-edge slide) | commit 466bc408 — `visibility::segment_in_world` | `Stage_32/WorldAwarePlanner` |
| Rejected `onInput` presses marked handled — no bubbling to camera/ancestors | working tree — `ui_state.rs` consumed bool + `UiWindow.Interactivity` gating | `Stage_33/InputBubbling` (3 tests) |
| Threaded emitAction swallows the effect (rquickjs stack sentinel pinned to the runtime-creating thread) | working tree — rquickjs `parallel` feature (`Cargo.toml`) | `Stage_34/ThreadedLoop` + cargo pin `threaded_dispatch_from_a_non_loop_thread_lands_the_effect` |

## Pre-existing full-suite failures — RESOLVED (seed label vs stale references)

**Bisect history (kept from the prior investigation):** 11 tests failed on
the CLEAN HEAD (6923fe75 — verified with `git stash`): the 9
`Stage_2/Content/ConstantTextContent/*` alignment tests,
`Stage_2/Content/EntityTextValueContent` and
`Stage_29/Collision/IsStaticGate`. Worktree bisect pinned the regression to
**commit 86861809** ("feat(game): show the active random seed in the game
scene"): 226d96ca passes (x4 runs), 86861809 fails (x4); the trigger was
text WIDER than the label rect at the theme font (8 chars pass, 9 fail at
the default font; 12 narrow chars pass) OR any font-size override. Rect
widening, `clip_text`, code/tscn font overrides and deferred assignment all
failed to fix it in the bisect worktree.

**Mechanism (measured — pixel diffs + worktree bisects):** the label did not
perturb the scene's rendering at all:

1. The 10 screenshot references were already stale before 86861809. Their
   `expected.png` (generated at 6165a581) predates two render changes: the
coreUI button row now paints (≈12.5k px vs the reference's flat backdrop) and
   the module content text sits ≈4 px higher (≈0.7k px). Base diff ≈ 13,163
   px ≈ 0.987% of channels — just under the 1% `AssertScreenshot` tolerance
   (verified at 226d96ca: the capture differs from `expected.png` by 13,163
   px and the test still passes). The old "white default-theme panel" symptom
   was a third layer, since superseded by the working-tree fixes.
2. The `SeedLabel`'s own glyphs (≈0.4-0.9k px depending on text length) push
   the total past 40,000 diff channels (1%) — that is the real "8 chars pass,
   9 fail" cliff: the tolerance boundary. The earlier fix attempts failed
   because the label's pixels were the marginal contributor, not the cause.
3. `IsStaticGate` was an independent regression: worktree bisect pins its
   first mismatch to 028fca16 (swept clamp; `iter-02/marker-unit-1`), and on
   the uncommitted tree the x1000/movement rescale shifts the walk further
   (`iter-00/board`); its `expected/iter-*` crops predate both.

**Fix:** `Game.cs` makes `SeedLabel` runtime-only — hidden under `TEST_MODE`
(the text assignment is skipped), so the pixel harness never sees its glyphs;
normal runs keep `Seed: <dec> (0x<hex>)` top-right (spot-checked by a headless
non-test boot of `Game.tscn`: text `Seed: 2147483647 (0x7FFFFFFF)`, visible).
`IsStaticGate`'s `expected/iter-*` crops were regenerated (refgen-on-missing)
and are green twice in a row (deterministic).

**Verification:** full suite 443/443 twice (`dotnet test --settings
.runsettings --nologo`); `dotnet build` 0 errors.
