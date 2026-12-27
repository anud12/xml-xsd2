/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const borderAnim = hostApi.runtime.setAnimation(string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: number.of(1),
  })

  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of("node-1"),
    numberMap: { column: number.of(0), row: number.of(0) },
    stringMap: { xKey: "column", yKey: "row" },
  })

  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of("grid-1"),
    entityListMap: { members: [hostApi.runtime.string.of("node-1")] },
    numberMap: { sizeX: number.of(10), sizeY: number.of(5) },
    stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
  })

  // The click handler forwards the cursor cell as the teleport destination.
  hostApi.runtime.setAction({
    name: string.of("teleport-to-cursor"),
    apply: (ctx) => {
      ctx.teleportTo({
        groupId: string.of("grid-1"),
        entityId: string.of("node-1"),
        x: ctx.args.x,
        y: ctx.args.y,
        clamp: true,
      })
    },
  })

  // A 400x200 view of the 10x5 container (cell pitch 40x40) that is user-
  // resizable. The view's marker geometry is fixed at the declared 400x200
  // (the runtime position pass uses the declared viewWidth/viewHeight, which
  // never change), so a click must resolve its cell against that declared
  // extent, not the live (resized) size.
  hostApi.ui.window(
    "plane-host",
    {
      panel: {
        x: number.of(10),
        y: number.of(10),
        width: hostApi.runtime.number.of(400),
        height: hostApi.runtime.number.of(200),
        border: {
          placement: "inside",
          width: 3,
          texture: {
            animation: borderAnim,
            fill: { width: "stretch", height: "stretch" },
          },
          resize: { horizontal: true, vertical: true },
        },
      },
    },
    [
      hostApi.ui.areaOutlineView(
        "plane",
        {
          group: "grid-1",
          list: "members",
          panel: {
            width: 400,
            height: 200,
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction("teleport-to-cursor", {
                  x: ctx.input.cursor.getX(),
                  y: ctx.input.cursor.getY(),
                })
              })
            },
          },
        },
        (entity) => [
          hostApi.ui.window(String(entity.id), {}, [
            hostApi.ui.window(String(entity.id) + "-marker", {
              panel: {
                width: hostApi.runtime.number.of(10),
                height: hostApi.runtime.number.of(10),
              },
            }),
          ]),
        ],
      ),
    ],
  )
}
