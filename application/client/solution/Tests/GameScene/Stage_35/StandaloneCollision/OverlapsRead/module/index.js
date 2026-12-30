/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21), the Stage_31
  // pin geometry: 32x32 footprints (half-extents 16) on a 260x120 board.
  // The overlaps() read op (decision 6): unit-1 marches INTO unit-2 (the
  // separately configured blocker at (24,0) — its footprint 8..40 is under
  // the 32-unit contact distance from unit-1 at (0,0), so the pair
  // OVERLAPS at the snapshot and the contact STANDS). The march chord
  // (0,0) -> (40,0) STARTS inside the blocker's footprint-inflated rect:
  // the arrival-landing guard rests the landing at the start (the chord
  // never lands — the documented hold). While the contact stands,
  // overlaps() on BOTH entities reports the other's id (asserted from the
  // READ-ONLY view too — the read op works in every phase); when unit-2
  // retreats the cause contact prunes (the retreat's second advance
  // re-ticks the world) and the read CLEARS. The march and the retreat
  // ride a minimal pathfinding declaration over the SAME collision world
  // (decision 12 — movement is pathfinding-only).

  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(24), y: number.of(0) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, unit2] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const board = area.fromBoundingPoints([[0, -60], [260, -60], [260, 60], [0, 60]])
  const footprint = area.fromRectangle(32, 32)

  // The COLLISION world — the units' walk surface (the world declaration
  // stands alone; the movement rides the pathfinding declaration below).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("unit-2")] },
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    // The mover is contactable too (the units carry the contactable
    // verdict — the pair freezes on the snapshot overlap); the board
    // never blocks.
    isStatic: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => condition.of(false)).or(() => condition.of(true)),
  })

  // unit-2's OWN stamped world: its isStatic holds for every mover, so
  // its footprint blocks (the separately configured static pattern — the
  // world's own stamped verdict wins the per-encounter lookup). Building
  // the view stamps the registry.
  const blockerWorld = runtime.extensions.collision({
    key: "blocker-world",
    entities: { filters: [] },
    getArea: () => list.of(footprint),
    isStatic: () => condition.of(true),
  })
  unit2.withReadOnlyExtensions([blockerWorld])

  // The minimal pathfinding declaration over the SAME collision world
  // (decision 12 — movement is pathfinding-only); the route's state.x/y
  // commit the stepped positions.
  const route = runtime.extensions.pathfinding({
    key: "walk",
    initial: { x: number.of(0), y: number.of(0) },
    speed: () => number.of(400),
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("x", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("y", () => maybe.of(next)),
    },
  })

  // The recurring march (the Stage_29 move idiom): setGoal + advance per
  // tick, gated on active() — the march chord starts inside the blocker's
  // expanded rect and the arrival guard rests unit-1 at its position (the
  // route clears on the guarded arrival, the gate goes dormant).
  const walk = runtime.setEffect({
    name: string.of("walk-to"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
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

  // One-shot retreat (the contact resolution): the blocker walks away;
  // the SECOND advance re-ticks the world so the separated contact prunes
  // (the tick is the contact table's only writer — the probe read that
  // follows reflects it).
  const retreat = runtime.setEffect({
    name: string.of("retreat-to"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.walk
        r.setGoal({ groupId: string.of("map"), x: output.x, y: output.y })
        r.advance()
        r.advance()
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })

  const moveTo = runtime.setAction({
    name: string.of("move-1"),
    apply: (ctx) => {
      ctx.emitEffect(walk, { entityId: "unit-1", x: ctx.args.x, y: ctx.args.y })
    },
  })
  const retreatTo = runtime.setAction({
    name: string.of("retreat-2"),
    apply: (ctx) => {
      ctx.emitEffect(retreat, { entityId: "unit-2", x: ctx.args.x, y: ctx.args.y })
    },
  })

  // The overlaps probes (EFFECTS — the action context carries no entity
  // access): the read op from the READ-ONLY view (every phase), the
  // contact ids committed to the entity's text map for the test (one
  // action per unit — the C# emitAction args are numeric-only).
  const probeRun1 = runtime.setEffect({
    name: string.of("probe-overlaps-1"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit-1")).forEach((u) => {
        const c = u.withReadOnlyExtensions([world]).extensions.world
        const ids = c.overlaps()
        let csv = ""
        ids.forEach((m) => {
          csv = csv + (csv === "" ? "" : ",") + String(m)
        })
        u.string_map.put("overlapProbe", () => maybe.of(string.of(csv)))
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const probeRun2 = runtime.setEffect({
    name: string.of("probe-overlaps-2"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit-2")).forEach((u) => {
        const c = u.withReadOnlyExtensions([world]).extensions.world
        const ids = c.overlaps()
        let csv = ""
        ids.forEach((m) => {
          csv = csv + (csv === "" ? "" : ",") + String(m)
        })
        u.string_map.put("overlapProbe", () => maybe.of(string.of(csv)))
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const probeOverlaps1 = runtime.setAction({
    name: string.of("probe-1"),
    apply: (ctx) => {
      ctx.emitEffect(probeRun1, {})
    },
  })
  const probeOverlaps2 = runtime.setAction({
    name: string.of("probe-2"),
    apply: (ctx) => {
      ctx.emitEffect(probeRun2, {})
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
        x: number.of(60),
        y: number.of(60),
        width: hostApi.runtime.number.of(520),
        height: hostApi.runtime.number.of(240),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("unit-1", unit1, solid(solidAnim("view-marker-red-tex", "marker_red.png")), 60),
      markerWindow("unit-2", unit2, solid(solidAnim("view-marker-purple-tex", "marker_purple.png")), 60),
    ],
  )
}
