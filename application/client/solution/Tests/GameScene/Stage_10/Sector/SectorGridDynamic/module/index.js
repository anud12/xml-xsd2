/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const cave = hostApi.world.sectorGrid(string.of("cave"))

  // An L-shaped sector at [0,0] over cells (0,0),(1,0),(0,1). Its (1,0) arm has
  // an opening on the south edge, facing the (currently empty) square (1,1).
  // With no sector there yet, that opening is unlinked: a dead-end doorway
  // rendered as a red shaft on the L's boundary edge.
  hostApi.runtime.setEntity({
    id: string.of("room-l"),
    entityListMap: { members: [] },
    sector: {
      grid: cave,
      footprint: [
        [0, 0],
        [1, 0],
        [0, 1],
      ],
      at: [0, 0],
      openings: [{ cell: [1, 0], side: "S", start: number.of(0), length: number.of(1) }],
    },
  })

  // The effect: creates a brand-new single-cell sector "room-b" at (1,1),
  // directly south of the L's (1,0) arm, with a north opening that faces the
  // L's south opening. This links the two sectors and forms a portal, and the
  // L's previously-unlinked doorway resolves into that linked portal.
  const createRoom = hostApi.runtime.setEffect({
    name: string.of("create-room"),
    apply: () => {
      hostApi.runtime.setEntity({
        id: string.of("room-b"),
        entityListMap: { members: [] },
        sector: {
          grid: cave,
          footprint: [[0, 0]],
          at: [1, 1],
          openings: [{ cell: [0, 0], side: "N", start: number.of(0), length: number.of(1) }],
        },
      })
    },
  })

  // The action the test fires: it does nothing itself, it delegates to an
  // effect (an action -> effect indirection).
  hostApi.runtime.setAction({
    name: string.of("build-room"),
    apply: (ctx) => {
      ctx.emitEffect(createRoom, {})
    },
  })

  // Solid-color textures for the view background and the cells.
  const viewbg = hostApi.runtime.setAnimation(string.of("viewbg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("viewbg.png") }],
    duration: number.of(1),
  })
  const cell = hostApi.runtime.setAnimation(string.of("cell"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("cell.png") }],
    duration: number.of(1),
  })

  // A top-down view of the grid. The L occupies (0,0),(1,0),(0,1); the
  // dynamically created room-b appears at (1,1) after the action fires.
  hostApi.ui.sectorGrid(
    "caveview",
    {
      grid: cave,
      cellSize: 40,
      cellGap: 8,
      panel: {
        width: hostApi.runtime.number.of(700),
        height: hostApi.runtime.number.of(400),
        x: number.of(200),
        y: number.of(200),
        background: {
          animation: viewbg,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    (item) =>
      hostApi.ui.window(item.id, {
        panel: {
          background: {
            animation: cell,
            fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
          },
        },
      }),
  )
}
