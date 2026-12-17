// Layered click blocker-arbitration regression fixture — checkpoint o78 (D1).
//
// Identical to the LayeredViewPassthrough checkpoint-2 fixture (ONE host
// window "layer-host" with a trackView "tracks" reparented into the host's
// auto `box` painted below, and a groupView "members" placed as a LATER
// direct child of the host painted above), PLUS a third authored sibling:
// a plain window "layer-blocker" with an onClick, declared BETWEEN the
// trackView and the groupView. The explicit panel x/y makes the engine place
// it as another direct child of the host, between the two in paint order:
//
//   host -> [box(tracks), layer-blocker, members]
//
// Scenario layout (all global rects, host at (20,20) size 240x180):
//   tracks    (20,20)-(220,130)   inside host `box`, painted below
//   blocker   (50,60)-(130,120)   explicit x:30,y:40 w:80 h:60, onClick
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

  // Entities. The groupView member sits in cell (2,0) and the trackView item
  // in col 0/row 1, so the probe cell (grid col 1/row 1, track col 1/row 1)
  // stays EMPTY (passive) on the tracks/members layers.
  const member = runtime.setEntity({
    id: string.of("member"),
    numberMap: { x: 2, y: 0 },
    stringMap: { xKey: "x", yKey: "y" },
  })
  runtime.setEntity({
    id: string.of("grid"),
    entityListMap: { members: [member] },
    numberMap: { sizeX: 4, sizeY: 3 },
    stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
  })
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

  // Single host with the three authored siblings.
  ui.window(
    "layer-host",
    { panel: { x: number.of(20), y: number.of(20), width: 240, height: 180, background: "window-bg.png" } },
    [
      // LOWER layer: the trackView (reparented into the host box by the
      // engine; painted below the blocker and the groupView). View-level
      // onClick — the window the router must NOT reach past the blocker.
      ui.trackView(
        "tracks",
        {
          panel: {
            width: 200,
            height: 110,
            onClick: (ctx) => ctx.emitAction("layer-lower-click"),
          },
          trackView: trackConfig(),
        },
        trackRender("track-member"),
      ),
      // MIDDLE layer: the blocker. Explicit x/y makes it a direct child of
      // the host declared after the tracks and before the groupView, i.e.
      // painted between them. It carries an onClick (native Stop control) —
      // the covering above must not route clicks past it.
      ui.window(
        "layer-blocker",
        {
          panel: {
            x: number.of(30),
            y: number.of(40),
            width: 80,
            height: 60,
            background: "window-bg.png",
            onClick: (ctx) => ctx.emitAction("layer-blocker-click"),
          },
        },
        [],
      ),
      // UPPER layer: the groupView (covering). Explicit panel x/y makes the
      // engine place it as the LAST direct child of the host, painted over
      // both the blocker and the trackView box.
      ui.groupView(
        "members",
        {
          group: "grid",
          list: "members",
          emptyCell: { animation: tileAnim, fill },
          panel: { x: number.of(40), y: number.of(30), width: 120, height: 90 },
        },
        (item) =>
          ui.window(item.id + "-cell", {
            panel: { width: 30, height: 30 },
          }, [
            ui.window(item.id + "-marker", {
              panel: { width: 10, height: 10, background: { animation: memberAnim, fill } },
            }, []),
          ]),
      ),
    ],
  )
}
