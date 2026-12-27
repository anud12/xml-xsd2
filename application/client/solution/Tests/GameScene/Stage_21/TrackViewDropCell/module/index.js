/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  const { number, string, maybe } = runtime
  runtime.setEntity({
    id: string.of("track-member"),
    numberMap: { col: number.of(0), row: number.of(0) },
  })
  runtime.setEntity({
    id: string.of("drop-result"),
    numberMap: {
      droppedOnCell: number.of(-2),
      cellCol: number.of(-2),
      cellRow: number.of(-2),
      count: number.of(0),
    },
  })
  const effect = runtime.setEffect({
    name: string.of("record-drop"),
    // The record action emits the cursor payload as the effect input;
    // prepare passes it through and apply receives it as `output`.
    prepare: (context, input) => input,
    apply: (context, output) => {
      context
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("drop-result"))],
        })
        .forEach((entity) => {
          for (const key of ["droppedOnCell", "cellCol", "cellRow"])
            entity.number_map.put(key, () => maybe.of(number.of(output[key])))
          entity.number_map.put("count", (current) => current.map((v) => v.sum(number.of(1))))
        })
    },
  })
  const action = runtime.setAction({
    name: string.of("record-drop-action"),
    apply: (ctx) => ctx.emitEffect(effect, ctx.args),
  })
  const highlight = runtime.setAnimation(string.of("highlight"), {
    frames: [{ sprite: ui.getSpritePNG("drop_highlight.png") }],
    duration: number.of(1),
  })
  const font = ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 22, color: "#FFFFFF" })
  const channel = ui.dragAndDropChannel({
    name: "track-drop",
    description: "Track cell drop",
    onDrop: (ctx) =>
      ctx.emitAction(action, {
        droppedOnCell: ctx.cursor.hasCell,
        cellCol: ctx.cursor.getCellX(),
        cellRow: ctx.cursor.getCellY(),
      }),
    feedback: {
      onDrag: {
        animation: highlight,
        fill: { width: "stretch", height: "stretch" },
        text: { value: string.of("DROP"), font },
      },
      onHover: {
        animation: highlight,
        fill: { width: "stretch", height: "stretch" },
        text: { value: string.of("HERE"), font },
      },
    },
  })
  ui.window(
    "source",
    {
      panel: {
        x: number.of(20),
        y: number.of(150),
        width: runtime.number.of(100),
        height: runtime.number.of(80),
        draggable: channel.draggable({ payload: { entityId: 1, sourceContainerId: "source" } }),
      },
    },
    [],
  )
  ui.window("holder", { panel: { x: number.of(200), y: number.of(150), width: runtime.number.of(220), height: runtime.number.of(160) } }, [
    ui.trackView(
      "drop-tracks",
      {
        panel: { width: 220, height: 160, droppable: channel.droppable() },
        trackView: {
          columns: () => ({ "-1": { length: 40 }, 0: { length: 60 }, 1: { length: 60 } }),
          rows: () => ({ "-1": { length: 40 }, 0: { length: 60 } }),
          headerLength: 10,
          headerBackground: "drop_highlight.png",
        },
      },
      (ctx) => [
        ctx.add(
          "track-member",
          {
            x: (e) => e.number_map.get("col").orElse(0),
            y: (e) => e.number_map.get("row").orElse(0),
          },
          {},
        ),
      ],
    ),
  ])
}
