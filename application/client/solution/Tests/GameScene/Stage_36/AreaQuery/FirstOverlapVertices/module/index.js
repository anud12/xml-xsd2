/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  // WORLD PX UNITS (1 unit = 1 px, i64 integer — decision 21). The
  // decision-10 overlap-area pin: `overlapArea` returns the FIRST overlap's
  // intersection polygon (deterministic order: sorted participant id, then
  // the registered area's numeric index), `none` when free. The query
  // (60x60 centred at the unit) overlaps THREE rocks; the sorted participant
  // id picks rock-a. Sutherland–Hodgman clipped (the registered convex
  // pieces are the clippers); expressed in the VIEWING ENTITY's local frame
  // (the world intersection minus the live x/y), centre-anchored. Geometry
  // mirrors the cargo pin `collision_area_query_ops_read_from_the_view`:
  // the intersection (124..130, -16..16) world = (24,-16)..(30,16) unit-
  // local, size 6x32.
  // EXTENDED for the follow-up scenarios: rock-c (a THIRD overlapping rock —
  // its intersection 80..112 x -30..-28 would be picked if the order
  // inherited anything but the sorted id), the ghost (a NON-participant
  // ABSENT from the collision `entities` filter — (94..126 x 14..46) does
  // geometrically overlap the query AND its id would sort FIRST ("ghost" <
  // "rock-a"), yet it is never picked) and rock-far (a FAR participant —
  // its footprint 4..36 x 29..61 is clear of the query). The sorted-first
  // pick's id RENDERS through the "pick-probe" window at the bottom (the
  // Stage_33 dispatch-probe idiom) — see the probe section.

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
  // The THIRD candidate: (80..112 x -60..-28) — strictly overlaps the
  // query's south strip (80..112 x -30..-28, size 32x2 — a DIFFERENT
  // polygon from every other candidate's).
  const rockC = runtime.setEntity({
    id: string.of("rock-c"),
    numberMap: { x: number.of(96), y: number.of(-44) },
  })
  // A FAR participant — its footprint (4..36 x 29..61) is clear of the
  // query; it is simply absent from the result.
  const rockFar = runtime.setEntity({
    id: string.of("rock-far"),
    numberMap: { x: number.of(20), y: number.of(45) },
  })
  // The NON-participant: same 32x32 shape, ABSENT from the collision
  // `entities` filter — (94..126 x 14..30) of it geometrically overlaps the
  // query; its id would sort FIRST if it were ever picked.
  const ghost = runtime.setEntity({
    id: string.of("ghost"),
    numberMap: { x: number.of(110), y: number.of(30) },
  })
  runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit, rockA, rockB, rockC, rockFar, ghost] },
    numberMap: { x: number.of(0), y: number.of(0) },
  })

  const footprint = area.fromRectangle(32, 32)

  // The collision world — the query surface. The board ("map") is a VISUAL
  // backdrop ONLY (NOT a participant), and so is the GHOST (the
  // non-participant trap: its shape geometrically overlaps the query, the
  // participant set is the sole source). Participants: the unit + the four
  // rocks.
  const world = runtime.extensions.collision({
    key: "world",
    entities: {
      or: [
        idFilter("unit"),
        idFilter("rock-a"),
        idFilter("rock-b"),
        idFilter("rock-c"),
        idFilter("rock-far"),
      ],
    },
    getArea: () => list.of(footprint),
    isStatic: () => condition.of(false),
  })

  // The overlap-area probe (an EFFECT — the action context carries no
  // entity access): the 60x60 query (world 70..130 x -30..30) overlaps
  // rock-a (124..156 x -16..16), rock-b (124..156 x 24..56) AND rock-c
  // (80..112 x -60..-28); the sorted participant id picks rock-a — the
  // ghost's overlapping shape (94..126 x 14..46) is NOT a participant (its
  // id would sort FIRST) and the far rock-far is clear. The probe writes
  // the FIRST intersection's vertices (sorted by x then y, unit-local) +
  // the bounding-box size to the number map for the C# side to pin.
  const probeOverlap = runtime.setEffect({
    name: string.of("probe-overlap"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter("unit")).forEach((u) => {
        const v = u.withReadOnlyExtensions([world]).extensions.world
        const q = area.fromBoundingPoints([
          [-30, -30],
          [30, -30],
          [30, 30],
          [-30, 30],
        ])
        v.overlapArea(q).ifPresent((region) => {
          // The raw area expression carries the clipped polygon (the
          // areaBlueprint.js shape — `__points`: viewer-local, centre-
          // anchored, the live x/y subtracted).
          const pts = /** @type {any} */ (region).__points
            .slice()
            .sort((a, b) => a[0] - b[0] || a[1] - b[1])
          u.number_map.put("ovX0", () => maybe.of(number.of(pts[0][0])))
          u.number_map.put("ovY0", () => maybe.of(number.of(pts[0][1])))
          u.number_map.put("ovX1", () => maybe.of(number.of(pts[1][0])))
          u.number_map.put("ovY1", () => maybe.of(number.of(pts[1][1])))
          u.number_map.put("ovX2", () => maybe.of(number.of(pts[2][0])))
          u.number_map.put("ovY2", () => maybe.of(number.of(pts[2][1])))
          u.number_map.put("ovX3", () => maybe.of(number.of(pts[3][0])))
          u.number_map.put("ovY3", () => maybe.of(number.of(pts[3][1])))
          // The bounding-box size (the declared `getSize` surface).
          u.number_map.put("ovW", () => maybe.of(region.getSize().width))
          u.number_map.put("ovH", () => maybe.of(region.getSize().height))
          // The FIRST PICK's id (the crop's story): match the returned
          // polygon's vertices against each candidate rock's expected
          // query∩footprint intersection (unit-local, sorted by x then y —
          // the same order as `pts`). The id is DERIVED from the region the
          // op actually returned, not hard-coded: a rival pick (rock-b's
          // 6x6 or rock-c's 32x2 strip) matches NO candidate and the probe
          // renders "".
          const qBox = [70, 130, -30, 30] // the 60x60 query, world bbox
          const candidates = [
            ["rock-a", 124, 156, -16, 16],
            ["rock-b", 124, 156, 24, 56],
            ["rock-c", 80, 112, -60, -28],
          ]
          const localVerts = (r) => {
            const x0 = Math.max(r[1], qBox[0]) - 100
            const x1 = Math.min(r[2], qBox[1]) - 100
            const y0 = Math.max(r[3], qBox[2])
            const y1 = Math.min(r[4], qBox[3])
            return [
              [x0, y0],
              [x0, y1],
              [x1, y0],
              [x1, y1],
            ]
          }
          const json = (a) => JSON.stringify(a)
          const match = candidates.filter((r) => json(localVerts(r)) === json(pts))
          const pick = match.length === 0 ? "" : String(match[0][0])
          u.string_map.put("picked", () => maybe.of(string.of(pick)))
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
        "rock-far",
        rockFar,
        solid(solidAnim("view-marker-teal-tex", "marker_teal.png")),
        60,
      ),
      markerWindow("ghost", ghost, solid(solidAnim("view-marker-pink-tex", "marker_pink.png")), 60),
    ],
  )

  // ---- the rendered pick probe (the Stage_33 dispatch-probe idiom) -------
  // The SELECTED intersection RENDERS: a text probe bound to the unit's
  // `picked` text-map key shows the sorted-first id ("rock-a") in large
  // glyphs over the board — the "pick-probe" window overlaps the board
  // (declared after it, so it paints on top) and ALL rival markers stay
  // visible, so the DECISIVE crop (expected/first-pick/board.png) proves
  // the sorted-first pick against the rivals (rock-b / rock-c) and the
  // non-participant ghost. The font rides the module archive (the
  // Stage_33 font-in-archive constraint).
  const probeFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 40,
    color: "#FFFFFF",
  })
  hostApi.ui.window(
    "pick-probe",
    {
      panel: {
        x: number.of(80),
        y: number.of(80),
        width: hostApi.runtime.number.of(160),
        height: hostApi.runtime.number.of(80),
      },
    },
    [
      hostApi.ui.field(
        "pick-probe-label",
        { entity: unit, map: "text", name: "picked", fallback: "" },
        probeFont,
      ),
    ],
  )
}
