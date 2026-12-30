/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21). The
  // mover footprint contract (decision 3) pin: the ghost's getArea
  // returns the EMPTY list — the first advance() must throw
  //   runtime.extensions: collision "world": mover "ghost" registers
  //   no area (getArea) — every mover needs a footprint
  // (the decision-3 fail-fast; no silent point-size fallback). The
  // instrumented-eval pattern (the Stage_34 idiom): the probe action
  // try/catches the advance and commits the caught message to the
  // entity's text map for the C# side to pin.

  const ghost = runtime.setEntity({
    id: string.of("ghost"),
    numberMap: { x: number.of(0), y: number.of(0) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [ghost] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const board = area.fromBoundingPoints([[-40, -60], [200, -60], [200, 60], [-40, 60]])

  // The world registers the board on the map and NOTHING on the ghost —
  // the ghost is a mover (it calls advance) with no footprint.
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("ghost")] },
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(board)).or(() => list.of()),
    isStatic: () => condition.of(false),
  })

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

  // The instrumented probe (an EFFECT — the action context carries no
  // entity access): setGoal + the FIRST advance() under a try/catch —
  // the decision-3 message rides to the text map ("ok" when the advance
  // unexpectedly succeeds; the empty rest when it never ran).
  const probeRun = runtime.setEffect({
    name: string.of("probe-ghost-run"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("ghost")).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        try {
          r.setGoal({ groupId: string.of("map"), x: number.of(100), y: number.of(0) })
          r.advance()
          u.string_map.put("probeError", () => maybe.of(string.of("ok")))
        } catch (e) {
          u.string_map.put("probeError", () => maybe.of(string.of(String((e && e.message) || e))))
        }
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const probe = runtime.setAction({
    name: string.of("probe-ghost"),
    apply: (ctx) => {
      ctx.emitEffect(probeRun, {})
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
        width: hostApi.runtime.number.of(480),
        height: hostApi.runtime.number.of(240),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      hostApi.ui.window(
        "marker-ghost",
        {
          panel: {
            x: ghost.number_map.get("x").map((g) => g.multiply(SCALE)).orElse(number.of(0)),
            y: ghost.number_map.get("y").map((g) => g.sum(number.of(60)).multiply(SCALE)).orElse(number.of(0)),
            width: number.of(MARKER),
            height: number.of(MARKER),
            background: solid(solidAnim("view-marker-red-tex", "marker_red.png")),
          },
        },
        [],
      ),
    ],
  )
}
