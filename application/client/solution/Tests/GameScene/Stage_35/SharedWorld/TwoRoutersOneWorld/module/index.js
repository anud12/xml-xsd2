/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21): 32x32
  // footprints (half-extents 16) on a 420x120 board. Decision 2 (the
  // shared contact table): TWO pathfinding declarations — "route" (the
  // leader, 10 units/tick) and "trail" (the follower, 14 units/tick) —
  // reference ONE collision world: the follower catches the leader up
  // (contact distance 32), BUMPS it from the OTHER declaration and
  // freezes behind it; the leader keeps marching (the follower is a
  // mover — out of its obstacle/sweep set), the separation prunes the
  // contact and the follower RESUMES; both land on the goal (200, 0).

  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(-60), y: number.of(0) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, unit2] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const board = area.fromBoundingPoints([[-100, -60], [320, -60], [320, 60], [-100, 60]])
  const footprint = area.fromRectangle(32, 32)

  // The ONE shared collision world (decision 2): both declarations below
  // reference it — their contacts resolve in a SINGLE shared pass.
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("unit-2")] },
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of(footprint)),
    isStatic: () => condition.of(false),
  })

  // The leader's declaration.
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    speed: (entity) => number.of(10),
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

  // The follower's declaration — the SAME world.
  const trail = runtime.extensions.pathfinding({
    key: "trail",
    initial: { x: number.of(-60), y: number.of(0) },
    speed: (entity) => number.of(14),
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

  // The one-shot order: the leader stops at (160, 0) and the follower
  // marches on to (240, 0) — set ONCE so the leader's route CLEARS on
  // arrival (the release: a cleared route makes the leader
  // non-contactable and the follower walks the freed lane past the
  // stopped leader to its own goal).
  const order = runtime.setEffect({
    name: string.of("order-both"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit-1")).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: number.of(160), y: number.of(0) })
      })
      ctx.getMutableEntityBy(idFilter("unit-2")).forEach((u) => {
        const t = u.withEffectExtensions(ctx, [trail]).extensions.trail
        t.setGoal({ groupId: string.of("map"), x: number.of(240), y: number.of(0) })
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })

  // The shared march: one advance per tick through each unit's own
  // declaration on the shared world.
  const march = runtime.setEffect({
    name: string.of("march-both"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit-1")).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.advance()
      })
      ctx.getMutableEntityBy(idFilter("unit-2")).forEach((u) => {
        u.withEffectExtensions(ctx, [trail]).extensions.trail.advance()
      })
    },
    reoccurAfterMs: () => maybe.of(number.of(1)),
  })

  const move = runtime.setAction({
    name: string.of("move-both"),
    apply: (ctx) => {
      ctx.emitEffect(order, {})
      ctx.emitEffect(march, {})
    },
  })

  // The leader's STOP: clearGoal on arrival — the route is released, the
  // leader is no longer contactable and the follower walks the freed
  // lane past the stopped leader (the Stage_29 BumpWaitRelease idiom).
  const stop1 = runtime.setEffect({
    name: string.of("stop-leader"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit-1")).forEach((u) => {
        u.withEffectExtensions(ctx, [route]).extensions.route.clearGoal()
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const stopLeader = runtime.setAction({
    name: string.of("stop-1"),
    apply: (ctx) => {
      ctx.emitEffect(stop1, {})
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
        width: hostApi.runtime.number.of(840),
        height: hostApi.runtime.number.of(240),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      markerWindow("unit-1", unit1, solid(solidAnim("view-marker-red-tex", "marker_red.png")), 60),
      markerWindow("unit-2", unit2, solid(solidAnim("view-marker-amber-tex", "marker_amber.png")), 60),
    ],
  )
}
