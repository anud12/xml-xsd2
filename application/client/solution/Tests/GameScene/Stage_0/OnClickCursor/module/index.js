/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const node_1 = hostApi.runtime.setEntity({
    id: string.of("node-1"),
    numberMap: { column: number.of(0), row: number.of(0) },
    stringMap: { xKey: "column", yKey: "row" },
  })

  const grid_1 = hostApi.runtime.setEntity({
    id: string.of("grid-1"),
    entityListMap: { members: [node_1] },
    numberMap: { sizeX: number.of(3), sizeY: number.of(3) },
    stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
  })

  const action = hostApi.runtime.setAction({
    name: string.of("move"),
    apply: (ctx) => {
      hostApi.runtime.log("___move fired x=" + ctx.args.x + " y=" + ctx.args.y + "___")
    },
  })

  hostApi.ui.window(
    "board",
    {
      panel: {
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        layout: {
          columns: [{ scale: 1 }, { scale: 1 }, { scale: 1 }],
          rows: [{ scale: 1 }, { scale: 1 }, { scale: 1 }],
          group: grid_1,
        },
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            if (!ctx.input.cursor) return
            ctx.emitAction(action, {
              x: ctx.input.cursor.getX(),
              y: ctx.input.cursor.getY(),
            })
          })
        },
      },
    },
    [],
  )

  // A second grid board, offset to the right of "board": its handler reads
  // the clicked cell from the surface handed to the execute callback rather
  // than from ctx.input.
  hostApi.ui.window(
    "cursorBoard",
    {
      panel: {
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        x: number.of(320),
        y: number.of(0),
        layout: {
          columns: [{ scale: 1 }, { scale: 1 }, { scale: 1 }],
          rows: [{ scale: 1 }, { scale: 1 }, { scale: 1 }],
          group: grid_1,
        },
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute((i) => {
            ctx.emitAction(action, {
              x: i.cursor.getX(),
              y: i.cursor.getY(),
            })
          })
        },
      },
    },
    [],
  )
}
