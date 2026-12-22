/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const { number, string } = hostApi.runtime

  const marker = hostApi.runtime.setAnimation(string.of("marker"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("marker.png") }],
    duration: number.of(1),
  })

  hostApi.runtime.setEntity({
    id: string.of("node-1"),
    numberMap: { column: number.of(0), row: number.of(0) },
    stringMap: { xKey: "column", yKey: "row" },
  })

  // A 10x5 container: the 700x500 plane is split into 10 columns of 70 and 5
  // rows of 100, so each container cell maps to exactly one grid cell.
  hostApi.runtime.setEntity({
    id: string.of("grid-1"),
    entityListMap: { members: [string.of("node-1")] },
    numberMap: { sizeX: number.of(10), sizeY: number.of(5) },
    stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
  })

  // A speed-1 move toward (3,2): advances one cell per tick along a diagonal.
  // The shorter axis (y) settles at 2 and holds; the move keeps going until x
  // also reaches its target — the destination (3,2) — at which point it stops.
  hostApi.runtime.setAction({
    name: string.of("march-node-1"),
    apply: (ctx) => {
      ctx.moveTo({
        groupId: string.of("grid-1"),
        entityId: string.of("node-1"),
        x: 3,
        y: 2,
        speed: 1,
      })
    },
  })

  // Readouts bind node-1's column/row so the rendered labels follow the move.
  hostApi.ui.window(
    "col",
    {
      panel: {
        width: 80,
        height: 40,
        x: number.of(10),
        y: number.of(10),
      },
    },
    [
      hostApi.ui.field(
        "col-value",
        { entity: "node-1", map: "number", name: "column", fallback: "0" },
        font,
      ),
    ],
  )

  hostApi.ui.window(
    "row",
    {
      panel: {
        width: 80,
        height: 40,
        x: number.of(100),
        y: number.of(10),
      },
    },
    [
      hostApi.ui.field(
        "row-value",
        { entity: "node-1", map: "number", name: "row", fallback: "0" },
        font,
      ),
    ],
  )

  // The 700x500 view of the 10x5 container: each container cell is 70x100, and
  // the view places the entity panel exactly on its cell, re-resolved each tick
  // so the panel tracks the move.
  hostApi.ui.window(
    "plane-host",
    {
      panel: {
        x: number.of(10),
        y: number.of(80),
        width: 700,
        height: 500,
      },
    },
    [
      hostApi.ui.areaOutlineView(
        "plane",
        {
          group: "grid-1",
          list: "members",
          panel: {
            width: 700,
            height: 500,
          },
        },
        (entity) =>
          [hostApi.ui.window(String(entity.id), {}, [
            hostApi.ui.window(String(entity.id) + "-marker", {
              panel: {
                background: {
                  animation: marker,
                  fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
                },
              },
            }),
          ])],
      ),
    ],
  )
}
