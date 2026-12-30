/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS: 1 unit = 1 px; the legacy 48 px/cell board maps 1:1
  // (cell c -> 48c px). Positions, goals and the view bind 1:1 (SCALE 1);
  // the board world rect is fromBoundingPoints(0..480) on the map (at the
  // origin); footprints/rocks are 96x96; the goal sentinels and the park
  // positions are (528, 528 + 96i). The planner is the visibility graph.

  // 96x96-footprint units on a 480x480 board in world px units. unit-2 crosses the
  // y=0 lane (its route resolves while the lane is clear — unit-1 stands at
  // (5,2), off-lane). unit-1 then walks SOUTH into the lane and stops at
  // (5,0) (arrived, inert goal): unit-2's stored polyline leads into it, so
  // unit-2 BUMPS into the stopped unit-1 — it stops in contact and waits
  // (the queue) — then releases when unit-1's goal clears (unit-1 is no
  // longer contactable, the cause contact prunes).
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(240), y: number.of(96), moveGoalX: number.of(528), moveGoalY: number.of(528), },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(0), y: number.of(0), moveGoalX: number.of(528), moveGoalY: number.of(624), },
  })
  const mapEntity = runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, unit2] },
    // The walk world's centre: the declared board area is anchored here, so
    // the rectangle covers exactly cells 0..9.
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const board = area.fromBoundingPoints([[0, 0], [480, 0], [480, 480], [0, 480]])
  const footprint = area.fromRectangle(96, 96)

  // The COLLISION world (feature/collision-extension): the walk
  // surface (participants, getArea, isStatic) lives on its own
  // extension declaration; the pathfinding config below consumes
  // it by reference (the required family reference).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("unit-2")] },
    // The board is the map's declared area; the units carry 2x2 footprints.
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    // The board IS the walk world: it never blocks.
    isStatic: () => condition.of(false),
  })
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    // The per-entity rate source: both units walk at 48 world units/tick (the config
    // speed lambda is the rate source; the per-step override path is pinned
    // by the ConfigSpeed test).
    speed: (entity) => number.of(48),
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("x", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("y", () => maybe.of(next)),
      goal: (entity, goal) => {
        goal.ifPresent((t) => {
          entity.number_map.put("moveGoalX", () => maybe.of(t.x))
          entity.number_map.put("moveGoalY", () => maybe.of(t.y))
        })
        goal.isEmpty().ifTrue(() => {
          entity.number_map.remove("moveGoalX")
          entity.number_map.remove("moveGoalY")
          return number.of(0) // inert branch value; ifTrue's result is unused
        })
      },
    },
  })

  // The recurring move effect (no per-order speed override: the config speed
  // lambda is the rate source). Gate: active() present => 1 GTU.
  const move = runtime.setEffect({
    name: string.of("move-entity"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: output.x, y: output.y })
        r.advance()
      })
    },
    reoccurAfterMs: (ctx, executionCount, input) => {
      let target = input.entityId
      ctx.getEntityBy(idFilter(input.entityId)).forEach((u) => {
        target = u
      })
      const active = target.withReadOnlyExtensions([route]).extensions.route.active()
      return active
        .isPresent()
        .ifTrue(() => maybe.of(number.of(1)))
        .or(() => maybe.none())
    },
  })

  // The stop effect: clearGoal on the unit — unit-1 is no longer contactable,
  // the cause contact prunes and the bumping unit-2 releases (and walks
  // through the inert unit-1's cell).
  const stopEntity = runtime.setEffect({
    name: string.of("stop-entity"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.clearGoal()
      })
    },
  })

  // Action shells: the move command (x/y args) and the stop order.
  const move1 = runtime.setAction({
    name: string.of("move-1"),
    apply: (ctx) => {
      ctx.emitEffect(move, { entityId: "unit-1", x: ctx.args.x, y: ctx.args.y })
    },
  })
  const move2 = runtime.setAction({
    name: string.of("move-2"),
    apply: (ctx) => {
      ctx.emitEffect(move, { entityId: "unit-2", x: ctx.args.x, y: ctx.args.y })
    },
  })
  const stop1 = runtime.setAction({
    name: string.of("stop-1"),
    apply: (ctx) => {
      ctx.emitEffect(stopEntity, { entityId: "unit-1" })
    },
  })

  // ---- per-node visual view ------------------------------------------
  // The 480x480 board drawn as a "board" window (480x480 board in world px units) with one marker window per entity ("marker-<entity-id>", a
  // 96x96 tile) positioned at the entity's LIVE x/y: panel.x/y
  // are NumberReadOnlyExpressions re-evaluated every tick against the
  // live entity state (the Stage_26 EntityPanelPosition pattern), so the
  // markers track the bump/wait/release simulation without any test-side
  // repaint. Each entity gets a distinct solid colour by declaration index
  // (unit-1 red, unit-2 blue, map green); the goal markers ("goal-<id>",
  // gold) bind moveGoalX/moveGoalY and park off-board at their PER-ENTITY
  // cell (528, 528+96i) — unit i (declaration order) parks on row 528+96i; the
  // 96px stride keeps the 96px tiles' rects DISJOINT — on the
  // 1000x1000 backdrop while the goal keys are absent, so a board
  // crop shows a goal only while it is live, and the per-node goal crops
  // (composite-viewport crops at the node's global rect) isolate ONE
  // node's paint: a 1-cell stride would overlap adjacent tiles by half a
  // tile (a doubled-alpha 48px seam band bled into the crops).
  const SCALE = number.of(1)
  // The goal markers park off-board at cell (528, 528+96i) — a 96px stride
  // keeps the 96px tiles' rects disjoint — while their goal keys are
  // absent. The units' numberMaps declare moveGoalX/moveGoalY SENTINELS
  // (unit-1: world position (528,528), unit-2: cell (11,13)): number_map.get decides
  // presence eagerly at declaration, and
  // the engine re-evaluates a registered live axis every tick — a live goal
  // stamps its cell, a cleared goal (the goal-empty fire removes the keys)
  // resolves non-finite and the engine keeps the declared geometry: the
  // parked position. NOTE: in the sim context runtime.number.of is the
  // IDENTITY (it returns the raw number), so an .orElse default is a RAW
  // value — the multiplication lives INSIDE the map callback.
  const PARK_X = 528
  const PARK_Y = [528, 624] // park row per declaration index (96px stride): unit-1 -> 528, unit-2 -> 624
  const solidAnim = (name, file) =>
    runtime.setAnimation(string.of(name), {
      frames: [{ sprite: hostApi.ui.getSpritePNG(file) }],
      duration: number.of(1),
    })
  const solid = (animation) => ({
    animation,
    fill: /** @type {const} */ ({ width: "stretch", height: "stretch" }),
  })
  const palette = [
    solid(solidAnim("view-marker-red-tex", "marker_red.png")),
    solid(solidAnim("view-marker-blue-tex", "marker_blue.png")),
    solid(solidAnim("view-marker-green-tex", "marker_green.png")),
  ]
  const goalFill = solid(solidAnim("view-goal-tex", "marker_gold.png"))
  const markerWindow = (id, handle, fill) =>
    hostApi.ui.window(
      "marker-" + id,
      {
        panel: {
          x: handle.number_map.get("x").map((g) => g.multiply(SCALE)).orElse(number.of(0)),
          y: handle.number_map.get("y").map((g) => g.multiply(SCALE)).orElse(number.of(0)),
          width: hostApi.runtime.number.of(96),
          height: hostApi.runtime.number.of(96),
          background: fill,
        },
      },
      [],
    )
  const goalWindow = (id, handle, parkY) =>
    hostApi.ui.window(
      "goal-" + id,
      {
        panel: {
          x: handle.number_map.get("moveGoalX").map((g) => g.multiply(SCALE)).orElse(number.of(PARK_X)),
          y: handle.number_map.get("moveGoalY").map((g) => g.multiply(SCALE)).orElse(number.of(parkY)),
          width: hostApi.runtime.number.of(96),
          height: hostApi.runtime.number.of(96),
          background: goalFill,
        },
      },
      [],
    )

  // 1000x1000 backdrop (the project resolution is 1920x1080), declared
  // first so every other window (and every viewport crop in the tests)
  // has a deterministic scene behind it.
  hostApi.ui.window(
    "backdrop",
    {
      panel: {
        x: number.of(0),
        y: number.of(0),
        width: hostApi.runtime.number.of(1000),
        height: hostApi.runtime.number.of(1000),
        background: solid(solidAnim("view-backdrop-tex", "view_backdrop.png")),
      },
    },
    [],
  )

  // The board window: children in paint order (map first, then the units,
  // goal markers on top).
  hostApi.ui.window(
    "board",
    {
      panel: {
        x: number.of(60),
        y: number.of(60),
        width: hostApi.runtime.number.of(480),
        height: hostApi.runtime.number.of(480),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("map", mapEntity, palette[2]),
      markerWindow("unit-1", unit1, palette[0]),
      markerWindow("unit-2", unit2, palette[1]),
      goalWindow("unit-1", unit1, PARK_Y[0]),
      goalWindow("unit-2", unit2, PARK_Y[1]),
    ],
  )
}
