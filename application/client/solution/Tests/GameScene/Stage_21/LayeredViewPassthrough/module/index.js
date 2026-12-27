// Layered members-covering / trackView stacking regression fixture — CHECKPOINT 2.
//
// ONE host window ("layer-host") with TWO direct authored sibling children:
// a ui.trackView ("tracks") and a "members" covering window. This checkpoint
// sets up ONLY the first scenario: the members covering stacks OVER the
// trackView.
//
// The "members" covering is a plain ui.window (not a view): its children are
// an explicit 4x3 grid of 30px cell windows at authored coordinates. Each
// empty cell is named $$gridEmpty: so the engine treats it as a decorative
// passive tile (MouseFilter Pass) — the passivity a covering grid needs so
// presses fall through to the layers below.
//
// Engine reparenting caveat (observed in checkpoint 1, see the h71 report):
// the trackView is always reparented into the host's inset `box` (painted
// below), while a window whose panel carries an explicit x/y becomes a
// LATER direct child of the host (painted above). So the authored sibling
// pair materializes as: host -> [background, box(tracks), members]. That is
// exactly the "members over trackView" order. The explicit x/y on the
// members panel is REQUIRED for this placement (without it the window
// flows inside the box, Stage_7 style). Declaration order below (trackView
// first, members second) also matches the intended paint order; in the
// h71 dumps declaration order alone did NOT decide stacking — the x/y
// reparenting did.
//
// Scenario layout (all global rects, host at (20,20) size 240x180):
//   tracks    (20,20)-(220,130)   inside host `box`, 20px headers,
//                                 columns 50/100, rows 45/45
//   members   (60,50)-(180,140)   4x3 grid of 30px cells at panel x:40,y:30
//   overlap   (60,50)-(180,130)
//
// Probe point (computed by tests, stable by construction):
//   the center of the intersection of
//     "$$trackViewEmpty:tracks:1:1"   global (90,85) 100x45
//     the members grid empty cell (col 1,row 1)
//                                     global (90,80) 30x30
//   => intersection (90,85)-(120,110), center ~= (105, 97.5).
//   At that point the upper covering is PASSIVE (empty cell, mouse filter
//   Pass) and the point lands on the LOWER trackView's EMPTY cell (1,1) —
//   never on an interactive item. The track item sits at col 0/row 1
//   (global (40,85)-(90,130)) and the member cell at grid (2,0)
//   (global (120,50)-(150,80)), both away from the probe.
//
// Observation channels:
//   - Lower trackView: VIEW-LEVEL onInputWhileHovered + onHover on the trackView panel
//     (the proven TrackViewPanel.Empty_cell_click_reaches_view pattern — a
//     click landing on an empty cell reaches the view's onInputWhileHovered). NOTE: do
//     NOT try to observe clicks via ctx.add item options; item onInputWhileHovered is
//     not wired by the engine (checkpoint 1 finding).
//   - Hover: view-level onHover with emitAction on the same panel; the
//     deepest hover-capable window under the pointer owns hover, and the
//     upper covering has no hover option, so the lower trackView keeps
//     hover ownership through the passive upper layer (same convention as
//     the checkpoint-1 hoverA test, which passed).
//   - Upper covering item cell: declared child window with onInputWhileHovered
//     ("member-cell"), so a later checkpoint can still assert direct clicks
//     on the upper view's interactive item.
//
// Every interesting pointer result emits a runtime log line via an action,
// asserted with AssertRuntimeOutputContains.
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
  logAction("layer-upper-click", "___LAYER_UPPER_CLICK___")

  // Hover observation: the engine appends ":enter"/":exit" to the base name.
  const lowerHover = runtime.setAction({
    name: string.of("layer-lower-hover"),
    apply: () => {},
  })
  runtime.setAction({
    name: string.of("layer-lower-hover:enter"),
    apply: () => runtime.log("___LAYER_LOWER_HOVER_ENTER___"),
  })
  runtime.setAction({
    name: string.of("layer-lower-hover:exit"),
    apply: () => runtime.log("___LAYER_LOWER_HOVER_EXIT___"),
  })

  // Entities. The member cell is (2,0) and the trackView item sits in
  // col 0/row 1, so the probe cell (grid col 1/row 1, track col 1/row 1)
  // stays EMPTY (passive) on both layers.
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
  // NOTE: no onInputWhileHovered in ctx.add panel options here — the engine does not
  // wire item-level onInputWhileHovered (checkpoint 1 finding). Clicks on this item are
  // swallowed by the item; the view-level onInputWhileHovered below only fires for hits
  // that pass through the passive empty cells.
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
              panel: {
                x,
                y,
                width: number.of(CELL),
                height: number.of(CELL),
                // Upper interactive item: declared child window onInputWhileHovered (works,
                // unlike ctx.add item onInputWhileHovered); must still respond on direct
                // clicks at later checkpoints.
                onInputWhileHovered: (ctx) =>
                  ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                    ctx.emitAction("layer-upper-click")
                  }),
              },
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

  // Single host with the two authored sibling children.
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
      // engine; painted below the members covering). View-level onInputWhileHovered + onHover.
      ui.trackView(
        "tracks",
        {
          panel: {
            width: 200,
            height: 110,
            // Fires when a click reaches the view through its passive empty
            // cells (proven pattern) — the probe point exercises this.
            onInputWhileHovered: (ctx) =>
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction("layer-lower-click")
              }),
            onHover: { emitAction: lowerHover },
          },
          trackView: trackConfig(),
        },
        trackRender("track-member"),
      ),
      // UPPER layer: the members covering — a plain window holding the
      // explicit cell grid. The explicit panel x/y makes the engine place it
      // as a LATER direct child of the host, i.e. painted OVER the trackView
      // box (the checkpoint-1 host-a arrangement). It carries no onInputWhileHovered, so
      // the engine keeps it a passive covering for the click router.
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
