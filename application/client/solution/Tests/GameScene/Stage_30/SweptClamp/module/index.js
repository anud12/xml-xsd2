/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21): the swept-clamp
  // (CCD) pin geometry mirrors the Rust slab-test pins in state/collision.rs
  // (`tunnel_stop_clamps_at_the_expanded_boundary_then_holds`): the mover is
  // a 32x32 footprint (half-extents 16) marching from (0,0) at 103 units/tick
  // — a step that EXCEEDS the 64-unit footprint overlap window — across a
  // static 32x32 rock centred on the line at (100,0). The rock's
  // footprint-inflated rect is 68..132 x -32..32 (the Minkowski sum with the
  // mover's half-extents); the planner (visibility graph) detours around it.

  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  const rock = runtime.setEntity({
    id: string.of("rock"),
    numberMap: { x: number.of(100), y: number.of(0) },
  })
  const mapEntity = runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, rock] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  // The world rect: the board spans 0..240 x -80..80 (the detour corners
  // (68, ±32) / (132, ±32) lie strictly inside it).
  const board = area.fromBoundingPoints([[0, -80], [240, -80], [240, 80], [0, 80]])
  const footprint = area.fromRectangle(32, 32)

  // The COLLISION world (feature/collision-extension): the walk
  // surface (participants, getArea, isStatic) lives on its own
  // extension declaration; the pathfinding config below consumes
  // it by reference (the required family reference).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("rock")] },
    // The board is the map's declared area; every other participant (the
    // mover, the rock) carries the 32x32 footprint.
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    // The shared verdict: nothing blocks by the shared config alone.
    isStatic: () => condition.of(false),
  })
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    speed: (entity) => number.of(103),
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

  // Building the rock's view stamps the world registry, which the walker's
  // per-encounter verdict lookup prefers (the Stage_29 IsStaticGate rock-a).
  // The static's OWN collision world: its isStatic holds for every
  // mover, so its footprint blocks (the separately configured
  // static pattern — the world's own stamped verdict wins the
  // walker's per-encounter lookup).
  const rockWorld = runtime.extensions.collision({
    key: "rock-world",
    entities: { filters: [] },
    getArea: () => list.of(footprint),
    isStatic: () => condition.of(true),
  })
  const rockBp = runtime.extensions.pathfinding({
    key: "rock",
    initial: { x: number.of(100), y: number.of(0) },
    speed: (entity) => number.of(103),
    collision: rockWorld,
  })
  rock.withReadOnlyExtensions([rockBp])

  const move = runtime.setEffect({
    name: string.of("move-entity"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        // The optional per-order speed rides the order payload (absent => the
        // config lambda's 103/tick is the rate); the glide test orders a
        // slower 48/tick march over the same geometry.
        r.setGoal({ groupId: string.of("map"), x: output.x, y: output.y, speed: output.speed })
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
      ctx.emitEffect(move, { entityId: "unit-1", x: ctx.args.x, y: ctx.args.y, speed: ctx.args.speed })
    },
  })

  // ---- per-node visual view (the Stage_29 convention) ----------------
  // The board is drawn as a "board" window (the 240x160 world rect at
  // SCALE 2 = 480x320) on a 1000x1000 backdrop, with one 64x64 marker
  // window per participant ("marker-<entity-id>") whose panel x/y are
  // NumberReadOnlyExpressions bound to the entity's LIVE x/y * SCALE
  // (the Stage_26 EntityPanelPosition pattern). SCALE 2 renders the
  // 32-px footprints at 64 px and the touching/overlap seams at 4 px —
  // the decisive doorstep/glide moments stay legible in the viewport
  // crops. The board's child y axis is offset by the world's bottom
  // edge (-80) so the whole world rect lands inside the board window.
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

  // The board window: children in paint order (the mover first, the rock
  // on top — the 0.5-alpha checker makes the touch/overlap seam visible).
  hostApi.ui.window(
    "board",
    {
      panel: {
        x: number.of(60),
        y: number.of(60),
        width: hostApi.runtime.number.of(480),
        height: hostApi.runtime.number.of(320),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("unit-1", unit1, solid(solidAnim("view-marker-red-tex", "marker_red.png")), 80),
      markerWindow("rock", rock, solid(solidAnim("view-marker-amber-tex", "marker_amber.png")), 80),
    ],
  )
}
