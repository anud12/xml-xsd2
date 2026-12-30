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

  // The state.isMoving hook fires per movement step (the x/y cadence) and on
  // the clear transition; the lambda transforms the flag VALUE (the existing
  // condition primitive) into a number for the numeric store.
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0), moving: number.of(0), moveGoalX: number.of(528), moveGoalY: number.of(528), },
  })
  const mapEntity = runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1] },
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
    entities: { or: [idFilter("map"), idFilter("unit-1")] },
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    isStatic: () => condition.of(false),
  })
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    speed: (entity) => number.of(48),
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("x", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("y", () => maybe.of(next)),
      isMoving: (entity, next) =>
        entity.number_map.put(
          "moving",
          // The lambda takes the flag value (next) and transforms it into a
          // number for the numeric store (maybe.of wraps it for put).
          () => maybe.of(next.ifTrue(() => number.of(1)).or(() => number.of(0))),
        ),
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

  const move1 = runtime.setAction({
    name: string.of("move-1"),
    apply: (ctx) => {
      ctx.emitEffect(move, { entityId: "unit-1", x: ctx.args.x, y: ctx.args.y })
    },
  })

  // ---- per-node visual view ------------------------------------------
  // The 480x480 board drawn as a "board" window (480x480 board in world px units) with one marker window per entity ("marker-<entity-id>", a
  // 96x96 tile) positioned at the entity's LIVE x/y: panel.x/y
  // are NumberReadOnlyExpressions re-evaluated every tick against the
  // live entity state (the Stage_26 EntityPanelPosition pattern). unit-1
  // is red (index 0), the map green (index 2); the goal marker
  // ("goal-unit-1", gold) binds moveGoalX/moveGoalY and parks off-board
  // at cell (528, 528+96i) — a 96px stride keeps the 96px tiles' rects
  // disjoint; the sole unit is declaration index 0, so it parks at cell
  // (11,11) — on the 1000x1000 backdrop while the goal keys are absent,
  // so a board crop shows the goal only while it is live; the per-entity
  // park rows (unit i -> row 528+96i) keep every goal node's parked rect
  // unique and disjoint, so composite-viewport crops isolate one node's
  // paint.
  const SCALE = number.of(1)
  // The goal marker parks off-board at cell (528, 528+96i) — 96px stride
  // keeps the 96px tiles' rects disjoint; the sole unit is declaration
  // index 0, so it parks at world position (528,528).
  // The unit's numberMap declares moveGoalX/moveGoalY SENTINELS at that
  // cell: number_map.get decides presence eagerly at declaration, and
  // the engine re-evaluates a registered live axis every tick — a live goal
  // stamps its cell, a cleared goal (the goal-empty fire removes the keys)
  // resolves non-finite and the engine keeps the declared geometry: the
  // parked position. NOTE: in the sim context runtime.number.of is the
  // IDENTITY (it returns the raw number), so an .orElse default is a RAW
  // value — the multiplication lives INSIDE the map callback.
  const PARK_X = 528
  const PARK_Y = 528 + 0 * 96 // declaration index 0 -> park row 528
  const solidAnim = (name, file) =>
    runtime.setAnimation(string.of(name), {
      frames: [{ sprite: hostApi.ui.getSpritePNG(file) }],
      duration: number.of(1),
    })
  const solid = (animation) => ({
    animation,
    fill: /** @type {const} */ ({ width: "stretch", height: "stretch" }),
  })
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

  // The board window: children in paint order (map first, then the unit,
  // the goal marker on top).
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
      markerWindow("map", mapEntity, solid(solidAnim("view-marker-green-tex", "marker_green.png"))),
      markerWindow("unit-1", unit1, solid(solidAnim("view-marker-red-tex", "marker_red.png"))),
      hostApi.ui.window(
        "goal-unit-1",
        {
          panel: {
            x: unit1.number_map.get("moveGoalX").map((g) => g.multiply(SCALE)).orElse(number.of(PARK_X)),
            y: unit1.number_map.get("moveGoalY").map((g) => g.multiply(SCALE)).orElse(number.of(PARK_Y)),
            width: hostApi.runtime.number.of(96),
            height: hostApi.runtime.number.of(96),
            background: solid(solidAnim("view-goal-tex", "marker_gold.png")),
          },
        },
        [],
      ),
    ],
  )
}
