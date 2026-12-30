/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })

  // 10x10 cell grid shared by BOTH units: the walk world is the map's
  // declared board area (cells 0..9).
  // The units are declared first so the group's entityListMap can carry the
  // entity expressions directly (they serialize to their ids on the wire,
  // the same values the plain id strings produced before).
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0), worldX: number.of(0), worldY: number.of(0) },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(0), y: number.of(4), worldX: number.of(0), worldY: number.of(4) },
  })

  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, unit2] },
    // The walk world's centre: the declared board area (below) is
    // anchored here, so the rectangle covers exactly cells 0..9. The
    // sizeX/sizeY bounds group left the collision path.
    numberMap: { x: number.of(4.5), y: number.of(4.5) },
  })

  // One shared blueprint: the route store and the state callbacks are
  // per (entity, key), so the same definition drives both units.
  // The COLLISION world (feature/collision-extension): the walk
  // surface (participants, getArea, isStatic) lives on its own
  // extension declaration; the pathfinding config below consumes
  // it by reference (the required family reference).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("unit-2")] },
    // The board is the map's declared area — the static board rectangle
    // that replaces the sizeX/sizeY bounds group. Every mover needs a
    // footprint (the mover footprint contract): the units carry the 1x1
    // cell rectangle — non-static like the board, so they still collide
    // with nothing (the board never blocks; the verdict below opts every
    // participant out).
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(area.fromRectangle(10, 10)))
      .or(() => list.of(area.fromRectangle(1, 1))),
    // The board IS the walk world: it never blocks (static footprints
    // block by default; the world rectangle opts out).
    isStatic: () => condition.of(false),
  })
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    // Units per tick for this entity (the walker's rate source; the
    // per-order setGoal speed stays an optional override).
    speed: (entity) => number.of(1),
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("worldX", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("worldY", () => maybe.of(next)),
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

  // The single recurring move effect, parameterized by input.entityId: two units
  // commanded keep two independent schedule entries, each replaying its own
  // cached (unit, goal) payload.
  const move = runtime.setEffect({
    name: string.of("move-entity"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: output.x, y: output.y, speed: number.of(1) })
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

  // Action shell: UI args carry the command target id; ctx.actor is the
  // fallback for actor-bound dispatches.
  const rtsMove = runtime.setAction({
    name: string.of("rts-move-to-cell"),
    apply: (ctx) => {
      const targetId = ctx.args.unit ?? ctx.actor.id.value
      ctx.emitEffect(move, { entityId: targetId, x: ctx.args.x, y: ctx.args.y })
    },
  })

  // Viewport readouts for both units.
  hostApi.ui.window(
    "hx1",
    { panel: { width: hostApi.runtime.number.of(80), height: hostApi.runtime.number.of(40), x: number.of(10), y: number.of(10) } },
    [
      hostApi.ui.field("hx1-value", {
        entity: unit1,
        map: "number",
        name: "worldX",
        fallback: "0",
      }),
    ],
  )
  hostApi.ui.window(
    "hy1",
    { panel: { width: hostApi.runtime.number.of(80), height: hostApi.runtime.number.of(40), x: number.of(100), y: number.of(10) } },
    [
      hostApi.ui.field("hy1-value", {
        entity: unit1,
        map: "number",
        name: "worldY",
        fallback: "0",
      }),
    ],
  )
  hostApi.ui.window(
    "hx2",
    { panel: { width: hostApi.runtime.number.of(80), height: hostApi.runtime.number.of(40), x: number.of(10), y: number.of(60) } },
    [
      hostApi.ui.field("hx2-value", {
        entity: unit2,
        map: "number",
        name: "worldX",
        fallback: "0",
      }),
    ],
  )
  hostApi.ui.window(
    "hy2",
    { panel: { width: hostApi.runtime.number.of(80), height: hostApi.runtime.number.of(40), x: number.of(100), y: number.of(60) } },
    [
      hostApi.ui.field("hy2-value", {
        entity: unit2,
        map: "number",
        name: "worldY",
        fallback: "4",
      }),
    ],
  )

  // Two move commands: unit-1 => (3, 0), unit-2 => (4, 4).
  hostApi.ui.window(
    "cmd1",
    {
      panel: {
        width: hostApi.runtime.number.of(120),
        height: hostApi.runtime.number.of(40),
        x: number.of(10),
        y: number.of(110),
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(rtsMove, { unit: "unit-1", x: 3, y: 0 })
          }),
      },
    },
    [],
  )
  hostApi.ui.window(
    "cmd2",
    {
      panel: {
        width: hostApi.runtime.number.of(120),
        height: hostApi.runtime.number.of(40),
        x: number.of(10),
        y: number.of(160),
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(rtsMove, { unit: "unit-2", x: 4, y: 4 })
          }),
      },
    },
    [],
  )

  // Dedicated screenshot assertion window ("probe"): fixed position/size so
  // the C#-side crop is deterministic; the background is this test's 0.5-alpha
  // checkerboard PNG asset (module/probe_bg.png) so the window is visibly
  // distinct in the capture; the bound fields make the capture reflect BOTH
  // units' live move states.
  const probeBg = runtime.setAnimation(string.of("probe-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("probe_bg.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "probe",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: number.of(300),
        y: number.of(300),
        background: { animation: probeBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.field("probe-x1", { entity: unit1, map: "number", name: "worldX", fallback: "0" }),
      hostApi.ui.field("probe-y1", { entity: unit1, map: "number", name: "worldY", fallback: "0" }),
      hostApi.ui.field("probe-x2", { entity: unit2, map: "number", name: "worldX", fallback: "0" }),
      hostApi.ui.field("probe-y2", { entity: unit2, map: "number", name: "worldY", fallback: "4" }),
    ],
  )
}
