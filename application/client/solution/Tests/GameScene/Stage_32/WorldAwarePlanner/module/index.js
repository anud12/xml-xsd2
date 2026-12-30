/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21): the
  // world-aware-planner pin geometry: the world rect (the board) spans
  // 0..240 x 0..120; the static obstacle is a 32x32 footprint centred a
  // footprint-distance inside the BOTTOM edge at (100,16) (84..116 x 0..32 —
  // its footprint touches the world's bottom edge); the mover (32x32, half
  // 16) spawns at the world's corner (0,0); the goal (200,0) lies beyond the
  // obstacle. The footprint-inflated rect is 68..132 x -16..48: its BOTTOM
  // corners (68,-16) / (132,-16) lie OUT OF WORLD. Pre-fix the planner
  // resolved the (shorter) bottom detour and clamp_to_world FLATTENED the
  // out-of-world corners onto the world boundary — the route slid the mover
  // ALONG the bottom edge OVER the obstacle; post-fix (commit 466bc408,
  // js_executor/visibility.rs segment_in_world) every non-cached leg must be
  // FULLY COVERED by the world union, so the route bends over the obstacle's
  // inflated TOP corners (68,48) / (132,48) — in-world.

  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  const obstacle = runtime.setEntity({
    id: string.of("obstacle"),
    numberMap: { x: number.of(100), y: number.of(16) },
  })
  const mapEntity = runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, obstacle] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const board = area.fromBoundingPoints([[0, 0], [240, 0], [240, 120], [0, 120]])
  const footprint = area.fromRectangle(32, 32)

  // The COLLISION world (feature/collision-extension): the walk
  // surface (participants, getArea, isStatic) lives on its own
  // extension declaration; the pathfinding config below consumes
  // it by reference (the required family reference).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("obstacle")] },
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

  // Building the obstacle's view stamps the world registry, which the
  // walker's per-encounter verdict lookup prefers.
  // The static's OWN collision world: its isStatic holds for every
  // mover, so its footprint blocks (the separately configured
  // static pattern — the world's own stamped verdict wins the
  // walker's per-encounter lookup).
  const obstacleWorld = runtime.extensions.collision({
    key: "obstacle-world",
    entities: { filters: [] },
    getArea: () => list.of(footprint),
    isStatic: () => condition.of(true),
  })
  const obstacleBp = runtime.extensions.pathfinding({
    key: "obstacle",
    initial: { x: number.of(100), y: number.of(16) },
    speed: (entity) => number.of(48),
    collision: obstacleWorld,
  })
  obstacle.withReadOnlyExtensions([obstacleBp])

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

  // ---- per-node visual view (the Stage_29 convention) ----------------
  // The board is drawn as a "board" window (the 240x120 world rect at
  // SCALE 2 = 480x240) on a 1000x1000 backdrop, with one 64x64 marker
  // window per participant ("marker-<entity-id>") whose panel x/y are
  // NumberReadOnlyExpressions bound to the entity's LIVE x/y * SCALE
  // (the Stage_26 EntityPanelPosition pattern). SCALE 2 renders the
  // 32-px footprints at 64 px — the in-world detour bend over the
  // obstacle's inflated top corners stays legible in the viewport crop
  // (a pre-fix along-the-edge slide at y == 0 renders a clearly
  // different board). The world's y starts at 0, so no child-y offset
  // is needed.
  const SCALE = number.of(2)
  const MARKER = 64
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
          width: number.of(MARKER),
          height: number.of(MARKER),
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

  // The board window: children in paint order (the mover first, the
  // obstacle on top — the 0.5-alpha checker makes the touch/overlap
  // seam visible).
  hostApi.ui.window(
    "board",
    {
      panel: {
        x: number.of(60),
        y: number.of(60),
        width: hostApi.runtime.number.of(480),
        height: hostApi.runtime.number.of(240),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("unit-1", unit1, solid(solidAnim("view-marker-red-tex", "marker_red.png"))),
      markerWindow("obstacle", obstacle, solid(solidAnim("view-marker-blue-tex", "marker_blue.png"))),
    ],
  )
}
