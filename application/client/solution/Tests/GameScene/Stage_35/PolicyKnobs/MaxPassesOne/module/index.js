/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21). The
  // maxPasses knob (decision 7) pin — the cargo scene
  // `collision_max_passes_knob_feeds_the_pipeline` rebuilt as a module:
  // a crosses b (northbound vs westbound — the GLIDE pair) and d/e meet
  // head-on (the BUMP pair). With the DEFAULT cap (4 passes) the tick
  // resolves the glide in pass 1 and the (d,e) bump in pass 2 — d
  // freezes at 70 at iteration 2. With `resolve: { maxPasses: 1 }` only
  // the glide resolves per tick: the (d,e) bump is DEFERRED a tick — d
  // steps one further (80 at iteration 2, the frozen hold of the default
  // scene) before the contact resolves and d resumes (final 120).

  const unitA = runtime.setEntity({
    id: string.of("unit-a"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  const unitB = runtime.setEntity({
    id: string.of("unit-b"),
    numberMap: { x: number.of(40), y: number.of(-10) },
  })
  const unitD = runtime.setEntity({
    id: string.of("unit-d"),
    numberMap: { x: number.of(60), y: number.of(40) },
  })
  const unitE = runtime.setEntity({
    id: string.of("unit-e"),
    numberMap: { x: number.of(100), y: number.of(40) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unitA, unitB, unitD, unitE] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  // The board covers every route (all four units are movers — none
  // enters the planner obstacle set); the board never blocks.
  const board = area.fromBoundingPoints([[-320, -80], [320, -80], [320, 240], [-320, 240]])
  const footprint = area.fromRectangle(32, 32)

  // The KNOBBED world: resolve.maxPasses 1 (decision 7).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-a"), idFilter("unit-b"), idFilter("unit-d"), idFilter("unit-e")] },
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    isStatic: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => condition.of(false)).or(() => condition.of(true)),
    resolve: { maxPasses: 1 },
  })

  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    speed: (entity) => number.of(10),
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("x", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("y", () => maybe.of(next)),
    },
  })

  // The march: ten ticks of setGoal + advance for all four units (the
  // cargo scene's loop — ALL GOALS FIRST, then the advances, so every
  // unit is a mover before any route resolves: the planner obstacle set
  // excludes the movers); the schedule stops after the tenth
  // application.
  const march = runtime.setEffect({
    name: string.of("march-queue"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit-a")).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: number.of(0), y: number.of(200) })
      })
      ctx.getMutableEntityBy(idFilter("unit-b")).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: number.of(-200), y: number.of(-10) })
      })
      ctx.getMutableEntityBy(idFilter("unit-d")).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: number.of(300), y: number.of(40) })
      })
      ctx.getMutableEntityBy(idFilter("unit-e")).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: number.of(-300), y: number.of(40) })
      })
      ctx.getMutableEntityBy(idFilter("unit-a")).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.advance()
      })
      ctx.getMutableEntityBy(idFilter("unit-b")).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.advance()
      })
      ctx.getMutableEntityBy(idFilter("unit-d")).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.advance()
      })
      ctx.getMutableEntityBy(idFilter("unit-e")).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.advance()
      })
    },
    reoccurAfterMs: (ctx, executionCount, input) =>
      executionCount < 10 ? maybe.of(number.of(1)) : maybe.none(),
  })

  const move = runtime.setAction({
    name: string.of("move-queue"),
    apply: (ctx) => {
      ctx.emitEffect(march, {})
    },
  })

  // ---- per-node visual view (the Stage_29 convention) ----------------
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
  const markerWindow = (id, handle, fill, offsetY) =>
    hostApi.ui.window(
      "marker-" + id,
      {
        panel: {
          x: handle.number_map.get("x").map((g) => g.multiply(SCALE)).orElse(number.of(0)),
          y: handle.number_map.get("y").map((g) => g.sum(number.of(offsetY)).multiply(SCALE)).orElse(number.of(0)),
          width: number.of(MARKER),
          height: number.of(MARKER),
          background: fill,
        },
      },
      [],
    )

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

  hostApi.ui.window(
    "board",
    {
      panel: {
        x: number.of(20),
        y: number.of(20),
        width: hostApi.runtime.number.of(640),
        height: hostApi.runtime.number.of(320),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("unit-a", unitA, solid(solidAnim("view-marker-red-tex", "marker_red.png")), 80),
      markerWindow("unit-b", unitB, solid(solidAnim("view-marker-amber-tex", "marker_amber.png")), 80),
      markerWindow("unit-d", unitD, solid(solidAnim("view-marker-purple-tex", "marker_purple.png")), 80),
      markerWindow("unit-e", unitE, solid(solidAnim("view-marker-gold-tex", "marker_gold.png")), 80),
    ],
  )
}
