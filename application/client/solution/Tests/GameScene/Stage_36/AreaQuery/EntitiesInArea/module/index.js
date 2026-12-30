/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21). The
  // decision-11 area-query pin: `overlappingEntities` — the ids of ALL
  // participants whose registered areas STRICTLY overlap the unit's query
  // (ENTITY-LOCAL, translated by its LIVE x/y — the registration
  // convention), DEDUPED by id and ordered id-ascending, the unit's own
  // areas excluded. Geometry mirrors the cargo pins
  // `entities_in_area_is_sorted_and_deduped` /
  // `entities_in_area_strict_exclusion_and_live_position` AND the
  // `AreaQuery/FastPathCondition` scene: unit (100,0) + rock-a (140,0) +
  // rock-b (140,40), all 32x32 footprints — PLUS a second registered area
  // on rock-b (the dedup case: two areas of ONE entity collapse to ONE id).
  // EXTENDED for the three follow-up scenarios: rock-c (the third hit),
  // rock-d + rock-e (a pair whose OWN registered areas mutually overlap),
  // rock-far (a far participant) and the ghost (a NON-participant whose
  // 32x32 shape geometrically overlaps the queries — the participant set
  // is the SOLE source of reported ids). The hit list RENDERS through the
  // "hit-list-probe" window at the bottom (the Stage_33 dispatch-probe
  // idiom) — see the probe section.

  const unit = runtime.setEntity({
    id: string.of("unit"),
    numberMap: { x: number.of(100), y: number.of(0) },
  })
  // rock-c is created FIRST among the rocks (and listed FIRST in the
  // participants filter below): the q=6 result is id-ascending
  // "rock-a,rock-b,rock-c" NEITHER the creation order NOR the filter order
  // could produce — the sort is pinned, not inherited.
  const rockC = runtime.setEntity({
    id: string.of("rock-c"),
    numberMap: { x: number.of(176), y: number.of(32) },
  })
  const rockA = runtime.setEntity({
    id: string.of("rock-a"),
    numberMap: { x: number.of(140), y: number.of(0) },
  })
  const rockB = runtime.setEntity({
    id: string.of("rock-b"),
    numberMap: { x: number.of(140), y: number.of(40) },
  })
  // The mutually-overlapping pair: rock-d (184..216 x -36..-4) and rock-e
  // (204..236 x -36..-4) — their OWN registered areas intersect at
  // 204..216 x -36..-4 (world px).
  const rockD = runtime.setEntity({
    id: string.of("rock-d"),
    numberMap: { x: number.of(200), y: number.of(-20) },
  })
  const rockE = runtime.setEntity({
    id: string.of("rock-e"),
    numberMap: { x: number.of(220), y: number.of(-20) },
  })
  // A FAR participant — its footprint (4..36 x 29..61) is clear of every
  // query; the q=9 pin proves far participants are simply absent.
  const rockFar = runtime.setEntity({
    id: string.of("rock-far"),
    numberMap: { x: number.of(20), y: number.of(45) },
  })
  // The NON-participant: same 32x32 shape, ABSENT from the collision
  // `entities` filter — (94..126 x 14..46) geometrically overlaps the
  // q=1/q=2/q=3/q=6/q=9 query zones, yet it is never reported.
  const ghost = runtime.setEntity({
    id: string.of("ghost"),
    numberMap: { x: number.of(110), y: number.of(30) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit, rockC, rockA, rockB, rockD, rockE, rockFar, ghost] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const footprint = area.fromRectangle(32, 32)
  // rock-b's SECOND registered area — ENTITY-LOCAL (translated by its LIVE
  // x/y (140,40) — the registration convention): centred at (0,-60), i.e.
  // world (124..156, -36..-4). It STRICTLY overlaps the q=1 query like
  // rock-b's first footprint, but only TOUCHES the q=3 query at its west
  // face (x=124) — the dedup and the touching pins both exercise it.
  const rockBSecond = area.fromBoundingPoints([
    [-16, -76],
    [16, -76],
    [16, -44],
    [-16, -44],
  ])

  // The collision world — the query surface. The board ("map") is a VISUAL
  // backdrop ONLY (NOT a participant — the FastPathCondition centred-board
  // trap: the board area would strictly overlap every query centred on the
  // unit), and so is the GHOST (the non-participant trap: its shape
  // geometrically overlaps the queries, the participant set is the sole
  // source). Participants: the unit + rock-c..rock-far (rock-c listed
  // FIRST — the filter order deliberately disagrees with the id-ascending
  // result order).
  const world = runtime.extensions.collision({
    key: "world",
    entities: {
      or: [
        idFilter("unit"),
        idFilter("rock-c"),
        idFilter("rock-a"),
        idFilter("rock-b"),
        idFilter("rock-d"),
        idFilter("rock-e"),
        idFilter("rock-far"),
      ],
    },
    getArea: (entity) =>
      entity.id
        .isContainingExactly(string.of("rock-b"))
        .ifTrue(() => list.of(rockBSecond, footprint))
        .or(() => list.of(footprint)),
    isStatic: () => condition.of(false),
  })

  // The id-list probe (an EFFECT — the action context carries no entity
  // access). The query rides the action payload (the C# emitAction args are
  // NUMERIC-ONLY — `q` selects one of nine ENTITY-LOCAL queries):
  //   q=1  60x60 centred: world (70..130, -30..30) — STRICTLY overlaps
  //        rock-a AND rock-b (BOTH of its areas) -> "rock-a,rock-b"
  //        (sorted, deduped — the two rock-b areas collapse to ONE id).
  //   q=2  the unit's OWN 32x32 footprint: world (84..116, -16..16) — the
  //        unit's own area is excluded and nothing else reaches -> "".
  //   q=3  east edge exactly on the rocks' west face (x=124): world
  //        (70..124, -30..30) — TOUCHING is NOT overlap -> "".
  //   q=4  far clear of every participant: world (-180..-150, -180..-150)
  //        -> "".
  //   q=5  60x40 BELOW the rocks' row: world (100..160, -60..-20) — ONLY
  //        rock-b's SECOND registered area (124..156, -36..-4) overlaps it
  //        (rock-a's footprint clears above by 4, rock-b's own footprint is
  //        far above) -> "rock-b" — the second registered area participates
  //        on its own (the q=1 dedup only means something because this area
  //        is real).
  //   q=6  MULTIPLE-ENTITY HIT: 60x100 world (120..180, -20..80) — spans
  //        rock-a AND rock-b AND rock-c at once -> "rock-a,rock-b,rock-c"
  //        (id-ascending; NEITHER the creation order NOR the participants
  //        filter order — rock-c is FIRST in both — could produce it).
  //   q=7  MULTIPLE-ENTITY COLLISIONS, broad query: 38x40 world
  //        (190..228, -40..0) — covers BOTH rock-d and rock-e ->
  //        "rock-d,rock-e".
  //   q=8  MULTIPLE-ENTITY COLLISIONS, mutual-zone query: 8x20 world
  //        (206..214, -30..-10) — STRICTLY INSIDE the rock-d x rock-e
  //        mutual overlap (204..216, -36..-4) alone -> "rock-d,rock-e"
  //        (the op checks each participant against the QUERY, never
  //        pairwise — the mutual overlap of the AREAS is invisible to it;
  //        the order is id-ascending regardless).
  //   q=9  SOME ENTITIES NOT COLLIDING: 20x20 world (120..140, 0..20) —
  //        overlaps ONLY rock-a's footprint among the PARTICIPANTS (far
  //        rock-far is clear; rock-b's areas clear by >= 4) while the
  //        NON-participant ghost (94..126, 14..46) geometrically overlaps
  //        it -> "rock-a" — the far participant is absent and the ghost is
  //        NEVER reported (the participant set is the sole source).
  const probeIds = runtime.setEffect({
    name: string.of("probe-entities-in-area"),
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
                  [-16, -16],
                  [16, -16],
                  [16, 16],
                  [-16, 16],
                ])
              : output.q === 3
                ? area.fromBoundingPoints([
                    [-30, -30],
                    [24, -30],
                    [24, 30],
                    [-30, 30],
                  ])
                : output.q === 4
                  ? area.fromBoundingPoints([
                      [-180, -180],
                      [-150, -180],
                      [-150, -150],
                      [-180, -150],
                    ])
                  : output.q === 5
                    ? area.fromBoundingPoints([
                        [0, -60],
                        [60, -60],
                        [60, -20],
                        [0, -20],
                      ])
                    : output.q === 6
                      ? area.fromBoundingPoints([
                          [20, -20],
                          [80, -20],
                          [80, 80],
                          [20, 80],
                        ])
                      : output.q === 7
                        ? area.fromBoundingPoints([
                            [90, -40],
                            [128, -40],
                            [128, 0],
                            [90, 0],
                          ])
                        : output.q === 8
                          ? area.fromBoundingPoints([
                              [106, -30],
                              [114, -30],
                              [114, -10],
                              [106, -10],
                            ])
                          : area.fromBoundingPoints([
                              [20, 0],
                              [40, 0],
                              [40, 20],
                              [20, 20],
                            ])
        const ids = v.overlappingEntities(q)
        let csv = ""
        ids.forEach((m) => {
          csv = csv + (csv === "" ? "" : ",") + String(m)
        })
        u.string_map.put("entitiesProbe", () => maybe.of(string.of(csv)))
      })
    },
    reoccurAfterMs: () => maybe.none(),
  })
  const probe = runtime.setAction({
    name: string.of("probe"),
    apply: (ctx) => {
      ctx.emitEffect(probeIds, { q: ctx.args.q })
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
        "rock-c",
        rockC,
        solid(solidAnim("view-marker-green-tex", "marker_green.png")),
        60,
      ),
      markerWindow(
        "rock-d",
        rockD,
        solid(solidAnim("view-marker-blue-tex", "marker_blue.png")),
        60,
      ),
      markerWindow(
        "rock-e",
        rockE,
        solid(solidAnim("view-marker-gold-tex", "marker_gold.png")),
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

  // ---- the rendered hit-list probe (the Stage_33 dispatch-probe idiom) ---
  // The HIT LIST RENDERS: a text probe bound to the unit's `entitiesProbe`
  // text-map key shows the LAST query's comma list in large glyphs. The
  // "hit-list-probe" window overlaps the board (declared after it, so it
  // paints on top) and ALL entity markers stay visible, so the DECISIVE
  // crop (the multi-hit q=6 query, expected/triple-hit/board.png) shows
  // the list "rock-a,rock-b,rock-c" AND the scene context in ONE image.
  // The font rides the module archive (the Stage_33 font-in-archive
  // constraint).
  const probeFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 32,
    color: "#FFFFFF",
  })
  hostApi.ui.window(
    "hit-list-probe",
    {
      panel: {
        x: number.of(80),
        y: number.of(70),
        width: hostApi.runtime.number.of(360),
        height: hostApi.runtime.number.of(80),
      },
    },
    [
      hostApi.ui.field(
        "hit-list-probe-label",
        { entity: unit, map: "text", name: "entitiesProbe", fallback: "" },
        probeFont,
      ),
    ],
  )
}
