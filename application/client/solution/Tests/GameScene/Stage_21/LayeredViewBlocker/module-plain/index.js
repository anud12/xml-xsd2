// Layered click blocker-arbitration regression fixture — checkpoint o78 (D1),
// PLAIN-BLOCKER variant.
//
// Identical to module/index.js EXCEPT the middle blocker window carries no
// onInputWhileHovered — only a title (which makes it pass-through-ineligible, so it
// keeps its native Stop filter and swallows presses instead of turning
// passive). This is the genuine D1 shape: a Stop control that is NOT a
// click-routing candidate painting between the passive covering ("members")
// and the lower trackView ("tracks"). Without the covering the blocker would
// be the topmost control at the probe and swallow the press, so the router
// must decline instead of firing the trackView below it.
//
// Layout (all global rects, host at (20,20) size 240x180):
//   tracks    (20,20)-(220,130)   inside host `box`, painted below
//   blocker   (50,60)-(130,120)   explicit x:30,y:40 w:80 h:60, titled, NO onInputWhileHovered
//   members   (60,50)-(180,140)   4x3 grid of 30px cells, painted above
//   probe     ~= (105, 97.5)      shared passthrough probe, covered by all three
//
// Control point (35,100): on the exposed trackView strip LEFT of the blocker
// and the covering — proves the lower view's onInputWhileHovered is observable at all in
// this fixture, so a suppressed probe click is a real arbitration decision.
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

  // Click observation action: one unique log line.
  runtime.setAction({
    name: string.of("layer-lower-click"),
    apply: () => runtime.log("___LAYER_LOWER_CLICK___"),
  })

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
      // MIDDLE layer: the PLAIN blocker. Explicit x/y makes it a direct child
      // of the host painted between the tracks and the members covering. No onInputWhileHovered:
      // the title option keeps it out of the layered pass-through eligibility
      // (a title-barred window is never turned passive), so it keeps its
      // native Stop filter and would swallow the press if it were topmost.
      ui.window(
        "layer-blocker",
        {
          panel: {
            x: number.of(30),
            y: number.of(40),
            width: runtime.number.of(80),
            height: runtime.number.of(60),
            title: "blocker",
            background: "window-bg.png",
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
