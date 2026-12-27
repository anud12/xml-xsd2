/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const cave = hostApi.world.sectorGrid(string.of("cave"))

  // An L-shaped sector at [0,0] over cells (0,0),(1,0),(0,1). Its (1,0) arm opens
  // south toward the box's (1,1) north edge, and its (0,1) cell opens east toward
  // the box's (1,1) west edge.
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
      openings: [
        { cell: [1, 0], side: "S", start: number.of(0), length: number.of(1) },
        { cell: [0, 1], side: "E", start: number.of(0), length: number.of(1) },
      ],
    },
  })

  // A 1x1 "box" sector at [1,1]: opens north (to L's (1,0) S) and west (to L's
  // (0,1) E), forming two portals with the L sector.
  hostApi.runtime.setEntity({
    id: string.of("room-b"),
    entityListMap: { members: [] },
    sector: {
      grid: cave,
      footprint: [[0, 0]],
      at: [1, 1],
      openings: [
        { cell: [0, 0], side: "N", start: number.of(0), length: number.of(1) },
        { cell: [0, 0], side: "W", start: number.of(0), length: number.of(1) },
      ],
    },
  })

  // Solid-color textures for the view background and the cells. Portals are
  // drawn by the engine as headless shafts, not by the module.
  const viewbg = hostApi.runtime.setAnimation(string.of("viewbg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("viewbg.png") }],
    duration: number.of(1),
  })
  const cell = hostApi.runtime.setAnimation(string.of("cell"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("cell.png") }],
    duration: number.of(1),
  })

  // A top-down view of the 2x2 grid: 40px cells with an 8px gap. The render is
  // invoked once per cell and returns the node to place; portals are rendered by
  // the engine itself (headless shafts).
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
