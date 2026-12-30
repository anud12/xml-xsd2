/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21), the Stage_31
  // pin geometry: 32x32 footprints (half-extents 16) on a 260x120 board.
  // Standalone collision (decision 6): the world stands ALONE as a
  // declaration — but movement is pathfinding-only (decision 12): the walk
  // rides a MINIMAL pathfinding declaration (setGoal/advance — the Stage_29
  // move idiom) over the SAME collision world. unit-1 walks the DIRECT
  // chord (0,0) -> (120,0) and lands EXACTLY (the arrival); unit-2's chord
  // (0,24) -> (150,24) crosses the rock's (160,24) west face (the expanded
  // rect 128..192 x -8..56 — the step end rests strictly inside it) and
  // GLIDES: the normal clamps to the exact touching (x = 128; the
  // footprint's east edge 128+16 = 144 == the rock's west face), never
  // strictly overlapping.

  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(0), y: number.of(24) },
  })
  const rock = runtime.setEntity({
    id: string.of("rock"),
    numberMap: { x: number.of(160), y: number.of(24) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, unit2, rock] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const board = area.fromBoundingPoints([[0, -60], [260, -60], [260, 60], [0, 60]])
  const footprint = area.fromRectangle(32, 32)

  // The COLLISION world — the units' walk surface. Every mover needs a
  // footprint (decision 3): the units and the rock carry the 32x32 cell
  // rectangle.
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("unit-2"), idFilter("rock")] },
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    isStatic: () => condition.of(false),
  })

  // The rock's OWN stamped world: its isStatic holds for every mover, so
  // its footprint blocks (the separately configured static pattern — the
  // world's own stamped verdict wins the per-encounter lookup).
  const rockWorld = runtime.extensions.collision({
    key: "rock-world",
    entities: { filters: [] },
    getArea: () => list.of(footprint),
    isStatic: () => condition.of(true),
  })
  rock.withReadOnlyExtensions([rockWorld])

  // The minimal pathfinding declaration over the SAME collision world
  // (decision 12 — movement is pathfinding-only): one declaration drives
  // both units (the route store is per-entity); the config speed lambda is
  // the rate source and commits the stepped positions.
  const route = runtime.extensions.pathfinding({
    key: "walk",
    initial: { x: number.of(0), y: number.of(0) },
    speed: () => number.of(240),
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("x", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("y", () => maybe.of(next)),
    },
  })

  // The recurring walk effect (the Stage_29 move idiom): setGoal + advance
  // per tick, gated on active() — the first tick commits the whole chord at
  // this speed (the direct arrival / the clamped glide); the route clears on
  // arrival and the gate goes dormant (the rest holds). ONE EFFECT INSTANCE
  // PER UNIT: two emits of the SAME effect in one tick overwrite each
  // other's payload in the queue.
  const mkWalk = (name) => runtime.setEffect({
    name: string.of(name),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        u.number_map.put("targetX", () => maybe.of(number.of(output.x)))
        u.number_map.put("targetY", () => maybe.of(number.of(output.y)))
        const r = u.withEffectExtensions(ctx, [route]).extensions.walk
        r.setGoal({ groupId: string.of("map"), x: output.x, y: output.y })
        r.advance()
      })
    },
    reoccurAfterMs: (ctx, executionCount, input) => {
      let target = input.entityId
      ctx.getEntityBy(idFilter(input.entityId)).forEach((u) => {
        target = u
      })
      const active = target.withReadOnlyExtensions([route]).extensions.walk.active()
      return active
        .isPresent()
        .ifTrue(() => maybe.of(number.of(1)))
        .or(() => maybe.none())
    },
  })
  const walk1 = mkWalk("walk-1")
  const walk2 = mkWalk("walk-2")

  // The per-unit move actions (the C# emitAction args are NUMERIC-ONLY —
  // the target unit rides the action, not the payload).
  const moveTo1 = runtime.setAction({
    name: string.of("move-1"),
    apply: (ctx) => {
      ctx.emitEffect(walk1, { entityId: "unit-1", x: ctx.args.x, y: ctx.args.y })
    },
  })
  const moveTo2 = runtime.setAction({
    name: string.of("move-2"),
    apply: (ctx) => {
      ctx.emitEffect(walk2, { entityId: "unit-2", x: ctx.args.x, y: ctx.args.y })
    },
  })

  // ---- per-node visual view (the Stage_29 convention) ----------------
  // The board window (the 260x120 world rect at SCALE 2 = 520x240) on a
  // 1000x1000 backdrop, with one 64x64 marker window per mover ("marker-
  // <entity-id>") bound to the entity's LIVE x/y * SCALE. The board's
  // child y axis is offset by the world's bottom edge (-60).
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
        x: number.of(60),
        y: number.of(60),
        width: hostApi.runtime.number.of(520),
        height: hostApi.runtime.number.of(240),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("unit-1", unit1, solid(solidAnim("view-marker-red-tex", "marker_red.png")), 60),
      markerWindow("unit-2", unit2, solid(solidAnim("view-marker-amber-tex", "marker_amber.png")), 60),
      markerWindow("rock", rock, solid(solidAnim("view-marker-purple-tex", "marker_purple.png")), 60),
    ],
  )
}
