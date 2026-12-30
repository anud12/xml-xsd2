/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21). The
  // decision-10 FAST area-query pin: the unit's query area (ENTITY-LOCAL,
  // translated by its LIVE x/y — the registration convention) checked with
  // `overlapsAny` against every registered area of every participant (the
  // world union), EXCLUDING the unit's own areas. `overlapsAny` is the
  // strict-INTERIOR overlap CONDITION (AABB broad phase + SAT first-hit,
  // short-circuits on the first hit, never computes an intersection
  // polygon); TOUCHING (edge/point) is NOT overlap. Geometry mirrors the
  // cargo pin `collision_area_query_ops_read_from_the_view`: unit (100,0)
  // + rock-a (140,0) + rock-b (140,40), all 32x32 footprints.
  // EXTENDED for the two follow-up scenarios: rock-far (a FAR participant —
  // its footprint 4..36 x 29..61 is clear of every near query) and the
  // ghost (a NON-participant ABSENT from the collision `entities` filter,
  // whose 32x32 shape (94..126 x 14..46) geometrically overlaps the q=1/
  // q=2/q=4/q=5 query zones — the participant set is the SOLE source of
  // hits). The condition outcome RENDERS through the "hit-probe" window at
  // the bottom (the Stage_33 dispatch-probe idiom) — see the probe section.

  const unit = runtime.setEntity({
    id: string.of("unit"),
    numberMap: { x: number.of(100), y: number.of(0) },
  })
  const rockA = runtime.setEntity({
    id: string.of("rock-a"),
    numberMap: { x: number.of(140), y: number.of(0) },
  })
  const rockB = runtime.setEntity({
    id: string.of("rock-b"),
    numberMap: { x: number.of(140), y: number.of(40) },
  })
  // A FAR participant — its footprint (4..36 x 29..61) is clear of every
  // query EXCEPT q=6, which hits it alone (the union includes it).
  const rockFar = runtime.setEntity({
    id: string.of("rock-far"),
    numberMap: { x: number.of(20), y: number.of(45) },
  })
  // The NON-participant: same 32x32 shape, ABSENT from the collision
  // `entities` filter — (94..126 x 14..46) geometrically overlaps the
  // q=1/q=2/q=4/q=5 query zones, yet it never registers a hit.
  const ghost = runtime.setEntity({
    id: string.of("ghost"),
    numberMap: { x: number.of(110), y: number.of(30) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit, rockA, rockB, rockFar, ghost] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const footprint = area.fromRectangle(32, 32)

  // The collision world — the query surface. The board ("map") is a VISUAL
  // backdrop ONLY (NOT a participant): the board area would otherwise
  // strictly overlap every query centred on the unit (polluting the
  // touching/free pins), and so is the GHOST (the non-participant trap: its
  // shape geometrically overlaps the near queries). Participants: the unit
  // + the three rocks.
  const world = runtime.extensions.collision({
    key: "world",
    entities: {
      or: [idFilter("unit"), idFilter("rock-a"), idFilter("rock-b"), idFilter("rock-far")],
    },
    getArea: () => list.of(footprint),
    isStatic: () => condition.of(false),
  })

  // The FAST-query probe (an EFFECT — the action context carries no entity
  // access). The query rides the action payload (the C# emitAction args are
  // NUMERIC-ONLY — `q` selects one of six ENTITY-LOCAL queries):
  //   q=1  60x60 centred: world (70..130, -30..30) — STRICTLY overlaps
  //        rock-a (124..156, -16..16) -> anyHit 1 (the ghost ALSO overlaps
  //        this zone but registers nothing).
  //   q=2  east edge exactly on rock-a's west face (x=124): world
  //        (70..124, -30..30) — TOUCHING is NOT overlap; the ghost's shape
  //        DOES strictly overlap this zone (94..124, 14..30) yet the
  //        participant set excludes it -> anyHit 0.
  //   q=3  far clear of every participant: world (-80..-50, -80..-50)
  //        -> anyHit 0.
  //   q=4  MULTIPLE-PARTICIPANT HIT: 60x120 world (70..130, -30..90) —
  //        STRICTLY overlaps rock-a AND rock-b at once (a single bool, but
  //        the scan covers the union) -> anyHit 1.
  //   q=5  GHOST-ONLY OVERLAP: 28x24 world (94..122, 18..42) — the ONLY
  //        geometric overlap is the NON-participant ghost (the rocks clear
  //        by 2, rock-far by 58) -> anyHit 0 — the fast path honors the
  //        participant set.
  //   q=6  FAR-PARTICIPANT-ONLY HIT: 20x20 world (10..30, 35..55) — hits
  //        rock-far ALONE (every near query clears it) -> anyHit 1 — the
  //        union includes EVERY participant; far from a query, a far
  //        participant changes nothing (q=1..q=5 are unaffected).
  const probeAnyHit = runtime.setEffect({
    name: string.of("probe-anyhit"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit")).forEach((u) => {
        const v = u.withReadOnlyExtensions([world]).extensions.world
        const q =
          output.q === 1
            ? area.fromBoundingPoints([
                [-30, -30],
                [30, -30],
                [30, 30],
                [-30, 30],
              ])
            : output.q === 2
              ? area.fromBoundingPoints([
                  [-30, -30],
                  [24, -30],
                  [24, 30],
                  [-30, 30],
                ])
              : output.q === 3
                ? area.fromBoundingPoints([
                    [-180, -180],
                    [-150, -180],
                    [-150, -150],
                    [-180, -150],
                  ])
                : output.q === 4
                  ? area.fromBoundingPoints([
                      [-30, -30],
                      [30, -30],
                      [30, 90],
                      [-30, 90],
                    ])
                  : output.q === 5
                    ? area.fromBoundingPoints([
                        [-6, 18],
                        [22, 18],
                        [22, 42],
                        [-6, 42],
                      ])
                    : area.fromBoundingPoints([
                        [-90, 35],
                        [-70, 35],
                        [-70, 55],
                        [-90, 55],
                      ])
        const hit = v.overlapsAny(q)
        u.number_map.put("anyHit", () =>
          maybe.of(hit.ifTrue(() => number.of(1)).or(() => number.of(0))),
        )
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const probe = runtime.setAction({
    name: string.of("probe"),
    apply: (ctx) => {
      ctx.emitEffect(probeAnyHit, { q: ctx.args.q })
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
          x: handle.number_map
            .get("x")
            .map((g) => g.multiply(SCALE))
            .orElse(number.of(0)),
          y: handle.number_map
            .get("y")
            .map((g) => g.sum(number.of(offsetY)).multiply(SCALE))
            .orElse(number.of(0)),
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
      markerWindow("unit", unit, solid(solidAnim("view-marker-red-tex", "marker_red.png")), 60),
      markerWindow(
        "rock-a",
        rockA,
        solid(solidAnim("view-marker-amber-tex", "marker_amber.png")),
        60,
      ),
      markerWindow(
        "rock-b",
        rockB,
        solid(solidAnim("view-marker-purple-tex", "marker_purple.png")),
        60,
      ),
      markerWindow(
        "rock-far",
        rockFar,
        solid(solidAnim("view-marker-teal-tex", "marker_teal.png")),
        60,
      ),
      markerWindow("ghost", ghost, solid(solidAnim("view-marker-pink-tex", "marker_pink.png")), 60),
    ],
  )

  // ---- the rendered condition probe (the Stage_33 dispatch-probe idiom) ---
  // The CONDITION OUTCOME RENDERS: a text probe bound to the unit's
  // `anyHit` number-map key shows the LAST query's result ("1" / "0") in
  // large glyphs. The "hit-probe" window OVERLAPS the board (declared
  // after it, so it paints on top) — the DECISIVE crop (the ghost-only
  // q=5 query, expected/ghost-only/board.png) therefore carries BOTH the
  // probe mark "0" AND the ghost marker visibly overlapping the board in
  // ONE image: the exclusion IS the visual story. The font rides the
  // module archive (the Stage_33 font-in-archive constraint — the static
  // font cache must not leak a theme-default face into a cold process).
  const probeFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 48,
    color: "#FFFFFF",
  })
  hostApi.ui.window(
    "hit-probe",
    {
      panel: {
        x: number.of(100),
        y: number.of(80),
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(80),
      },
    },
    [
      hostApi.ui.field(
        "hit-probe-label",
        { entity: unit, map: "number", name: "anyHit", fallback: "" },
        probeFont,
      ),
    ],
  )
}
