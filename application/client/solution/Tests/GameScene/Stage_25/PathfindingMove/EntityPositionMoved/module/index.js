/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // The emit payload carries the unit as a plain id string (the pending /
  // replay pipeline stashes the raw JSON, so a string survives verbatim);
  // normalize proxies to their id if one ever arrives instead.

  // 10x10 cell grid container: the walk world is the map's declared board
  // area (cells 0..9 — the sizeX/sizeY bounds group left the collision
  // path), and the entityListMap keeps the map group the same shape as the
  // siblings.
  // CRITICAL DIFFERENCE from EntityMovesOnBoard: unit-1 carries ONLY its
  // real position keys x/y — no separate worldX/worldY display fields. The
  // container position IS what moves here.
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1] },
    // The walk world's centre: the declared board area (below) is
    // anchored here, so the rectangle covers exactly cells 0..9. The
    // sizeX/sizeY bounds group left the collision path.
    numberMap: { x: number.of(4.5), y: number.of(4.5) },
  })

  // Frozen-design blueprint with state.x/y publishing to the unit's ACTUAL
  // position keys ("x"/"y" — the keys Entity::position() reads via
  // position_keys). NOTE: the native __nativePathAdvance bridge ALREADY
  // writes the position keys on every step (same value it returns to the JS
  // wrapper, which then fires these callbacks) — so this publication mirrors
  // the native write with an identical value; the native write remains the
  // single source of truth and the two can never disagree.
  // The COLLISION world (feature/collision-extension): the walk
  // surface (participants, getArea, isStatic) lives on its own
  // extension declaration; the pathfinding config below consumes
  // it by reference (the required family reference).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1")] },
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

  // Field readouts (supporting evidence): ui.field nodes bound DIRECTLY to
  // the unit's real position keys — here the displayed numbers and the
  // container position cannot diverge.
  hostApi.ui.window(
    "hx",
    { panel: { width: hostApi.runtime.number.of(80), height: hostApi.runtime.number.of(40), x: number.of(10), y: number.of(10) } },
    [hostApi.ui.field("hx-value", { entity: unit1, map: "number", name: "x", fallback: "0" })],
  )
  hostApi.ui.window(
    "hy",
    { panel: { width: hostApi.runtime.number.of(80), height: hostApi.runtime.number.of(40), x: number.of(100), y: number.of(10) } },
    [hostApi.ui.field("hy-value", { entity: unit1, map: "number", name: "y", fallback: "0" })],
  )

  // Move command button: click => rts-move-to-cell for unit-1 at (3, 0).
  hostApi.ui.window(
    "cmd",
    {
      panel: {
        width: hostApi.runtime.number.of(120),
        height: hostApi.runtime.number.of(40),
        x: number.of(10),
        y: number.of(100),
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(rtsMove, { unit: "unit-1", x: 3, y: 0 })
          }),
      },
    },
    [],
  )

  // THE BOARD: the unit rendered as a moving UI node on a 10x10 track grid.
  // The trackView reads the unit's x/y position keys DIRECTLY, so the visible
  // board movement IS the container position movement — there is no separate
  // display field in between. Deterministic geometry: 10 header px + 20 px per
  // cell, so the item node sits at (10 + 20*x, 10 + 20*y) inside the view —
  // the C# side asserts that exact on-screen position every tick.
  const boardBg = runtime.setAnimation(string.of("board-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("board_bg.png") }],
    duration: number.of(1),
  })
  const unitTex = runtime.setAnimation(string.of("unit-sprite"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "board",
    {
      panel: {
        width: hostApi.runtime.number.of(210),
        height: hostApi.runtime.number.of(210),
        x: number.of(300),
        y: number.of(300),
        background: { animation: boardBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.trackView(
        "board-view",
        {
          panel: { width: 210, height: 210 },
          trackView: {
            headerLength: 10,
            headerBackground: "board_bg.png",
            columns: () => Object.fromEntries(Array.from({ length: 10 }, (_, i) => [i, 20])),
            rows: () => Object.fromEntries(Array.from({ length: 10 }, (_, i) => [i, 20])),
          },
        },
        (ctx) => [
          ctx.add(
            unit1,
            {
              x: (entity) => entity.number_map.get("x").orElse(number.of(0)),
              y: (entity) => entity.number_map.get("y").orElse(number.of(0)),
              spanX: () => number.of(1),
              spanY: () => number.of(1),
            },
            {
              background: { animation: unitTex, fill: { width: "stretch", height: "stretch" } },
            },
          ),
        ],
      ),
    ],
  )
}
