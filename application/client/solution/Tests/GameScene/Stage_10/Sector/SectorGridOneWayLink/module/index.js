/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const cave = hostApi.world.sectorGrid(string.of("cave"))

  // A single-cell sector "room-a" at [0,0]. It declares NO openings, so it
  // can never link to a neighbour: a doorway on the other side of the shared
  // wall is not enough to form a portal.
  hostApi.runtime.setEntity({
    id: string.of("room-a"),
    entityListMap: { members: [] },
    sector: {
      grid: cave,
      footprint: [[0, 0]],
      at: [0, 0],
      openings: [],
    },
  })

  // The effect: creates "room-b" at (1,0), directly east of A, with a WEST
  // opening facing A. Because A has no opening facing back, this opening is
  // unlinked: a red dead-end shaft on the A-B wall, and no portal forms.
  const createB = hostApi.runtime.setEffect({
    name: string.of("create-b"),
    apply: () => {
      hostApi.runtime.setEntity({
        id: string.of("room-b"),
        entityListMap: { members: [] },
        sector: {
          grid: cave,
          footprint: [[0, 0]],
          at: [1, 0],
          openings: [{ cell: [0, 0], side: "W", start: number.of(0), length: number.of(1) }],
        },
      })
    },
  })

  // The action the test fires: it delegates to an effect.
  hostApi.runtime.setAction({
    name: string.of("build-b"),
    apply: (ctx) => {
      ctx.emitEffect(createB, {})
    },
  })

  const viewbg = hostApi.runtime.setAnimation(string.of("viewbg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("viewbg.png") }],
    duration: number.of(1),
  })
  const cell = hostApi.runtime.setAnimation(string.of("cell"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("cell.png") }],
    duration: number.of(1),
  })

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
