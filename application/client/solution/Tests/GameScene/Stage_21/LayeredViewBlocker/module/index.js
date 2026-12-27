// Layered click blocker-arbitration regression fixture — checkpoint o78 (D1).
//
// Identical to the LayeredViewPassthrough checkpoint-2 fixture (ONE host
// window "layer-host" with a trackView "tracks" reparented into the host's
// auto `box` painted below, and a "members" covering window placed as a LATER
// direct child of the host painted above), PLUS a third authored sibling:
// a plain window "layer-blocker" with an onInputWhileHovered, declared BETWEEN the
// trackView and the members covering. The explicit panel x/y makes the engine
// place it as another direct child of the host, between the two in paint order:
//
//   host -> [box(tracks), layer-blocker, members]
//
// The "members" covering is a plain ui.window (not a view): its children are
// an explicit 4x3 grid of 30px cell windows at authored coordinates. Each
// empty cell is named $$gridEmpty: so the engine treats it as a decorative
// passive tile (MouseFilter Pass) — the passivity a covering grid needs so
// presses fall through to the layers below.
//
// Scenario layout (all global rects, host at (20,20) size 240x180):
//   tracks    (20,20)-(220,130)   inside host `box`, painted below
//   blocker   (50,60)-(130,120)   explicit x:30,y:40 w:80 h:60, onInputWhileHovered
//   members   (60,50)-(180,140)   4x3 grid of 30px cells, painted above
//   probe     ~= (105, 97.5)      center of the trackView empty cell (1,1)
//                                 intersection with the members empty cell
//                                 (col 1,row 1) — the shared probe of the
//                                 passthrough fixture, now covered by the
//                                 blocker as well.
//
// Semantics this fixture pins (click-capable blocker): the covering
// ("members", topmost passive at the probe) routes the press to the
// FRONTMOST click-capable window below it inside the host — the blocker
// itself — and never past it down to the trackView. The blocker therefore
// receives the routed click even though it sits below the covering, and a
// click on its exposed strip outside the covering (global x 50-60) fires it
// natively. The genuine D1 decline case (a plain, click-LESS Stop blocker
// between covering and lower view) is the module-plain variant.
//
// Observation channels: unique log lines via runtime actions, same
// convention as the passthrough fixture.
/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  const { string, number } = runtime
  const cellAnim = runtime.setAnimation(string.of("layer-cell"), {
    frames: [{ sprite: ui.getSpritePNG("item.png") }],
    duration: number.of(1),
  })
  const tileAnim = runtime.setAnimation(string.of("layer-tile"), {
    frames: [{ sprite: ui.getSpritePNG("tile.png") }],
    duration: number.of(1),
  })
  const memberAnim = runtime.setAnimation(string.of("layer-member"), {
    frames: [{ sprite: ui.getSpritePNG("member.png") }],
    duration: number.of(1),
  })
  const fill = { width: "stretch", height: "stretch", keepAspectRatio: false }

  // Click observation actions: one unique log line each.
  const logAction = (name, line) =>
    runtime.setAction({
      name: string.of(name),
      apply: () => runtime.log(line),
    })
  logAction("layer-lower-click", "___LAYER_LOWER_CLICK___")
  logAction("layer-blocker-click", "___LAYER_BLOCKER_CLICK___")

  // Entities. The member cell is (2,0) and the trackView item sits in
  // col 0/row 1, so the probe cell (grid col 1/row 1, track col 1/row 1)
  // stays EMPTY (passive) on the tracks/members layers.
  runtime.setEntity({
    id: string.of("track-member"),
    numberMap: { col: 0, row: 1 },
  })

  // Shared trackView declaration: 20px leading headers, columns 50/100,
  // rows 45/45, textured (pass-through) empty cells.
  const trackConfig = () => ({
    columns: () => ({ 0: { length: 50, name: "A" }, 1: { length: 100, name: "B" } }),
    rows: () => ({ 0: { length: 45 }, 1: { length: 45 } }),
    headerLength: 20,
    headerBackground: "window-bg.png",
    emptyCell: () => ({ animation: cellAnim }),
  })
  const trackRender = (entity) => (ctx) => [
    ctx.add(
      entity,
      {
        x: (e) => e.number_map.get("col").orElse(0),
        y: (e) => e.number_map.get("row").orElse(0),
      },
      { background: { animation: memberAnim } },
    ),
  ]

  // The member grid is drawn as explicit cell windows at exact coordinates.
  // Cell (2,0) holds the member; every other cell is a passive empty tile.
  // Each empty cell is named $$gridEmpty: so the engine treats it as a
  // decorative passive tile (MouseFilter Pass), letting presses fall through
  // to the layers below.
  const CELL = 30
  const memberCells = []
  for (let row = 0; row < 3; row++) {
    for (let col = 0; col < 4; col++) {
      const x = number.of(col * CELL)
      const y = number.of(row * CELL)
      if (col === 2 && row === 0) {
        memberCells.push(
          ui.window(
            "member-cell",
            {
              panel: { x, y, width: number.of(CELL), height: number.of(CELL) },
            },
            [
              ui.window(
                "member-marker",
                {
                  panel: { width: runtime.number.of(10), height: runtime.number.of(10), background: { animation: memberAnim, fill } },
                },
                [],
              ),
            ],
          ),
        )
      } else {
        memberCells.push(
          ui.window(
            "$$gridEmpty:" + col + ":" + row,
            {
              panel: { x, y, width: number.of(CELL), height: number.of(CELL), background: { animation: tileAnim, fill } },
            },
            [],
          ),
        )
      }
    }
  }

  // Single host with the three authored siblings.
  ui.window(
    "layer-host",
    {
      panel: {
        x: number.of(20),
        y: number.of(20),
        width: runtime.number.of(240),
        height: runtime.number.of(180),
        background: "window-bg.png",
      },
    },
    [
      // LOWER layer: the trackView (reparented into the host box by the
      // engine; painted below the blocker and the members covering). View-level
      // onInputWhileHovered — the window the router must NOT reach past the blocker.
      ui.trackView(
        "tracks",
        {
          panel: {
            width: 200,
            height: 110,
            onInputWhileHovered: (ctx) =>
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction("layer-lower-click")
              }),
          },
          trackView: trackConfig(),
        },
        trackRender("track-member"),
      ),
      // MIDDLE layer: the blocker. Explicit x/y makes it a direct child of
      // the host declared after the tracks and before the members covering, i.e.
      // painted between them. It carries an onInputWhileHovered (native Stop control) —
      // the covering above must not route clicks past it.
      ui.window(
        "layer-blocker",
        {
          panel: {
            x: number.of(30),
            y: number.of(40),
            width: runtime.number.of(80),
            height: runtime.number.of(60),
            background: "window-bg.png",
            onInputWhileHovered: (ctx) =>
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction("layer-blocker-click")
              }),
          },
        },
        [],
      ),
      // UPPER layer: the members covering — a plain window holding the
      // explicit cell grid. The explicit panel x/y makes the engine place it
      // as the LAST direct child of the host, painted over both the blocker
      // and the trackView box. It carries no onInputWhileHovered, so the engine keeps it
      // a passive covering for the router.
      ui.window(
        "members",
        {
          panel: { x: number.of(40), y: number.of(30), width: runtime.number.of(120), height: runtime.number.of(90) },
        },
        memberCells,
      ),
    ],
  )
}
