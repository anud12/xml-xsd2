/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // The emit payload carries the unit as a plain id string (the pending /
  // replay pipeline stashes the raw JSON, so a string survives verbatim);
  // normalize proxies to their id if one ever arrives instead.

  // 10x10 cell grid: sizeX/sizeY are the INCLUSIVE maximum cells (0..9).
  // unit-1 is declared first so the group's entityListMap can carry the
  // entity expression directly (it serializes to its id on the wire, the
  // same value the plain id string produced before).
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0), worldX: number.of(0), worldY: number.of(0) },
  })

  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1] },
    numberMap: { sizeX: number.of(9), sizeY: number.of(9) },
  })

  // Frozen-design blueprint: state.x/y publish the per-step position,
  // state.goal publishes (present) / removes (empty) the moveGoalX/Y keys.
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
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

  // The single recurring move effect. All three hooks scope to input.entityId;
  // re-fires replay the cached emit payload verbatim (plain id strings), so
  // setGoal idempotency makes the replay a no-op.
  // Gate: active() present => 1 GTU, absent => the schedule dies.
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

  // Action shell. UI-click dispatch binds an EMPTY actor, so the command
  // target rides in args.unit (ctx.actor stays the fallback for actor-bound
  // dispatches); everything downstream is identical to the frozen design.
  const rtsMove = runtime.setAction({
    name: string.of("rts-move-to-cell"),
    apply: (ctx) => {
      const targetId = ctx.args.unit ?? ctx.actor.id.value
      ctx.emitEffect(move, { entityId: targetId, x: ctx.args.x, y: ctx.args.y })
    },
  })

  // Viewport readouts: ui.field nodes bound to the unit's published fields.
  hostApi.ui.window(
    "hx",
    { panel: { width: 80, height: 40, x: number.of(10), y: number.of(10) } },
    [hostApi.ui.field("hx-value", { entity: unit1, map: "number", name: "worldX", fallback: "0" })],
  )
  hostApi.ui.window(
    "hy",
    { panel: { width: 80, height: 40, x: number.of(100), y: number.of(10) } },
    [hostApi.ui.field("hy-value", { entity: unit1, map: "number", name: "worldY", fallback: "0" })],
  )

  // Move command button: click => rts-move-to-cell for unit-1 at (4, 0).
  hostApi.ui.window(
    "cmd",
    {
      panel: {
        width: 120,
        height: 40,
        x: number.of(10),
        y: number.of(100),
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(rtsMove, { unit: "unit-1", x: 4, y: 0 })
          }),
      },
    },
    [],
  )

  // Dedicated screenshot assertion window ("probe"): fixed position/size so
  // the C#-side crop is deterministic; the background is this test's 0.5-alpha
  // checkerboard PNG asset (module/probe_bg.png) so the window is visibly
  // distinct in the capture; the bound fields make the capture reflect the
  // live move state.
  const probeBg = runtime.setAnimation(string.of("probe-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("probe_bg.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "probe",
    {
      panel: {
        width: 200,
        height: 100,
        x: number.of(300),
        y: number.of(300),
        background: { animation: probeBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.field("probe-x", { entity: unit1, map: "number", name: "worldX", fallback: "0" }),
      hostApi.ui.field("probe-y", { entity: unit1, map: "number", name: "worldY", fallback: "0" }),
    ],
  )
}
