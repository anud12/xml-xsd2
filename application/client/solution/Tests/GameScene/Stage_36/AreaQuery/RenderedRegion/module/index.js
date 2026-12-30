/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21). The
  // decision-10 rendered-overlap-region pin: `overlapArea` returns the
  // FIRST overlap's intersection polygon (unit-local, centre-anchored); the
  // probe writes it onto the unit's "__overlap" area and the
  // areaOutline/container-view surface (the Stage_11 AreaVisual wiring)
  // renders the TRUE polygon. Liveness (verified by a throwaway spike): the
  // areaOutline item re-reads `entity.polygon("__overlap")` every tick —
  // host.js `expandAreaOutlineViews` re-invokes the render lambda each tick
  // and the handle's toJSON reads the current store — so a __nativeSetArea
  // write between ticks renders on the next tick. The viewport pin crops
  // the board with ALL FOUR shapes — the declared query diamond, the TWO
  // rocks' footprint rects and the intersection triangle.
  // Geometry: unit (100,44) 32x32; rock-a (140,44) 48x48 (world 116..164 x
  // 20..68); the DIAMOND query (unit-local (-40,0),(0,-40),(40,0),(0,40);
  // world (60,44),(100,4),(140,44),(100,84)) -> the intersection with the
  // axis-aligned rock is the TRIANGLE world (116,20),(140,44),(116,68) =
  // unit-local (16,-24),(40,0),(16,24) — a genuine polygon, not a bbox. The
  // view group ("shapes") maps the 260x120 world rect onto the 520x240 board
  // (cell = 2x2). y=44 (not 32) so the diamond's north vertex (view y 8)
  // stays inside the view — the top tip clipped at y=32 (view y -16).
  // EXTENDED for the follow-up scenarios: rock-b (a SECOND rock the query
  // ALSO overlaps — 48x48 at (100,4), world 76..124 x -12..28; its
  // intersection with the diamond is the triangle world (76,28),(124,28),
  // (100,4) — the sorted id order must STILL pick rock-a FIRST), the ghost
  // (a NON-participant ABSENT from the collision `entities` filter — (44..76
  // x 28..60) geometrically overlaps the query; it sits in the view group
  // but its render branch draws NOTHING — invisible) and rock-far (a FAR
  // participant — (4..36 x 29..61) clear of the query, NOT in the view
  // group — absent from the board).

  const unit = runtime.setEntity({
    id: string.of("unit"),
    numberMap: { x: number.of(100), y: number.of(44) },
  })
  const rockA = runtime.setEntity({
    id: string.of("rock-a"),
    numberMap: { x: number.of(140), y: number.of(44) },
  })
  // The SECOND rock the query also overlaps — the op contract must still
  // return rock-a's intersection ("rock-a" < "rock-b").
  const rockB = runtime.setEntity({
    id: string.of("rock-b"),
    numberMap: { x: number.of(100), y: number.of(4) },
  })
  // The NON-participant ghost (a plain 32x32 shape; NOT in the collision
  // `entities` filter — in the view group but INVISIBLE).
  const ghost = runtime.setEntity({
    id: string.of("ghost"),
    numberMap: { x: number.of(60), y: number.of(44) },
  })
  // The FAR participant — clear of the query; NOT in the view group (the
  // board shows no trace of it).
  const rockFar = runtime.setEntity({
    id: string.of("rock-far"),
    numberMap: { x: number.of(20), y: number.of(45) },
  })
  // The view group for the areaOutline surface: the rendered shapes — the
  // TWO rocks FIRST (the engine stacks later siblings on top, so the unit's
  // diamond + amber triangle read over the rocks' rects), the ghost (which
  // renders NOTHING), the unit LAST — sized so the 520x240 view maps world
  // units to board pixels at SCALE 2.
  runtime.setEntity({
    id: string.of("shapes"),
    entityListMap: { members: [rockB, rockA, ghost, unit] },
    numberMap: { sizeX: number.of(260), sizeY: number.of(120) },
  })

  const footprint = area.fromRectangle(32, 32)
  const bigFootprint = area.fromRectangle(48, 48)
  // The diamond query's DECLARED vertices (unit-local) — used for BOTH the
  // query expression and the `__query` render write, so the rendered
  // diamond is exactly the declared query.
  const QUERY_PTS = /** @type {const} */ ([
    [-40, 0],
    [0, -40],
    [40, 0],
    [0, 40],
  ])

  // The collision world — the query surface. Participants: the unit + the
  // THREE rocks (the ghost is NOT one — its shape geometrically overlaps
  // the query; the participant set is the sole source).
  const world = runtime.extensions.collision({
    key: "world",
    entities: {
      or: [idFilter("unit"), idFilter("rock-a"), idFilter("rock-b"), idFilter("rock-far")],
    },
    getArea: (entity) =>
      entity.id
        .isContainingExactly(string.of("rock-a"))
        .or(entity.id.isContainingExactly(string.of("rock-b")))
        .ifTrue(() => list.of(bigFootprint))
        .or(() => list.of(footprint)),
    isStatic: () => condition.of(false),
  })

  // The overlap-region probe (an EFFECT — the action context carries no
  // entity access): the probe writes the render-channel areas through the
  // registration path (__nativeSetArea == set_entity_area) — the query
  // diamond, the TWO rocks' footprints and (inside ifPresent) the
  // intersection — and the areaOutline view re-reads + renders them on the
  // next tick.
  const probeOverlap = runtime.setEffect({
    name: string.of("probe-overlap"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit")).forEach((u) => {
        const v = u.withReadOnlyExtensions([world]).extensions.world
        // The render channel: the three INPUT shapes first — the declared
        // query diamond + the TWO rocks' footprints (read from the SAME
        // bigFootprint expression the world's getArea uses, via `__points` —
        // pure render names, no `__collision:` prefix, so the channel stays
        // decoupled from the snapshot's registered pieces).
        globalThis.__nativeSetArea("unit", "__query", JSON.stringify(QUERY_PTS))
        globalThis.__nativeSetArea(
          "rock-a",
          "__rockShape",
          JSON.stringify(/** @type {any} */ (bigFootprint).__points),
        )
        globalThis.__nativeSetArea(
          "rock-b",
          "__rockShape",
          JSON.stringify(/** @type {any} */ (bigFootprint).__points),
        )
        // A DIAMOND query (rotated square) so the intersection with the
        // axis-aligned rocks is a genuine polygon — a triangle, not a bbox.
        // The op picks rock-a (the sorted-first id) — rock-b's triangle and
        // the ghost's (not a participant) are never rendered.
        const q = area.fromBoundingPoints(QUERY_PTS)
        v.overlapArea(q).ifPresent((region) => {
          // The raw area expression carries the clipped polygon (the
          // areaBlueprint.js shape — `__points`: unit-local, centre-anchored).
          const pts = /** @type {any} */ (region).__points
          globalThis.__nativeSetArea("unit", "__overlap", JSON.stringify(pts))
        })
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const probe = runtime.setAction({
    name: string.of("probe"),
    apply: (ctx) => {
      ctx.emitEffect(probeOverlap, {})
    },
  })

  // ---- per-node visual view (the Stage_29 convention) ----------------
  // The board window (the 260x120 world rect at SCALE 2 = 520x240) on a
  // 1000x1000 backdrop. The areaOutline view (the Stage_11 AreaVisual
  // wiring) renders the shapes — one item per group member (except the
  // ghost, which renders NOTHING), each positioned by the engine from the
  // member's live x/y + the group's cell geometry, the polygon points
  // translated into view-local units every tick: the TWO rocks' green
  // footprint rects (bottom), the unit's blue query diamond and — LAST in
  // the entries list so it reads on top — the amber intersection triangle.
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
        width: hostApi.runtime.number.of(520),
        height: hostApi.runtime.number.of(240),
        background: solid(solidAnim("view-board-tex", "view_board.png")),
      },
    },
    [
      hostApi.ui.areaOutlineView(
        "overlap-view",
        {
          group: "shapes",
          list: "members",
          panel: { width: 520, height: 240 },
        },
        (entity) => {
          const id = String(entity.id)
          // The TWO rocks render their green footprint rects (rock-b's rect
          // sits at the diamond's bottom tip — the SECOND overlapping
          // candidate); the ghost renders NOTHING (the non-participant trap:
          // in the group, geometrically overlapping the query, invisible);
          // the unit's blue query diamond + amber intersection triangle render
          // LAST (the engine stacks later siblings on top).
          if (id === "rock-a" || id === "rock-b") {
            return [
              hostApi.ui.window(
                id,
                {
                  panel: {
                    areaOutline: [
                      {
                        polygon: entity.polygon("__rockShape"),
                        color: [0.45, 0.9, 0.5, 1],
                        bodyColor: [0.4, 0.85, 0.45, 0.3],
                        thickness: 3,
                      },
                    ],
                  },
                },
                [],
              ),
            ]
          }
          if (id === "ghost") {
            return []
          }
          return [
            hostApi.ui.window(
              id,
              {
                panel: {
                  areaOutline: [
                    {
                      polygon: entity.polygon("__query"),
                      color: [0.3, 0.55, 1, 1],
                      bodyColor: [0.35, 0.6, 1, 0.3],
                      thickness: 3,
                    },
                    {
                      polygon: entity.polygon("__overlap"),
                      color: [1, 0.55, 0.12, 1],
                      bodyColor: [1, 0.62, 0.2, 0.5],
                      thickness: 3,
                    },
                  ],
                },
              },
              [],
            ),
          ]
        },
      ),
    ],
  )
}
