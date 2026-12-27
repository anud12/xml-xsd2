/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  const { string, number } = runtime
  const item = runtime.setEntity({
    id: string.of("panel-member"),
    numberMap: { x: 0, y: 0 },
    stringMap: { xKey: "x", yKey: "y" },
  })
  const group = runtime.setEntity({
    id: string.of("panel-group"),
    entityListMap: { members: [item] },
    numberMap: { sizeX: 2, sizeY: 2 },
    stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
  })
  const move = runtime.setAction({
    name: string.of("move-item-to-cell"),
    apply: (ctx) =>
      ctx.teleportTo({ groupId: group, entityId: item, x: ctx.args.x, y: ctx.args.y, clamp: true }),
  })
  const titleTex = runtime.setAnimation(string.of("stage21-track-title-tex"), {
    frames: [{ sprite: ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })
  const sprite = runtime.setAnimation(string.of("panel-item"), {
    frames: [{ sprite: ui.getSpritePNG("item.png") }],
    duration: number.of(1),
    loop: true,
  })
  ui.window(
    "panel-window",
    {
      panel: {
        x: number.of(100),
        y: number.of(100),
        width: runtime.number.of(150),
        height: runtime.number.of(100),
        background: "window-bg.png",
      },
    },
    [
      ui.trackView(
        "panel-tracks",
        {
          panel: {
            width: 150,
            height: 100,
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction(move, { x: ctx.input.cursor.getX(), y: ctx.input.cursor.getY() })
              })
            },
            onHover: {
              texture: "outline.png",
              thickness: 4,
              window: (ctx) =>
                ctx.cell && ctx.cell.x === 1 && ctx.cell.y === 1
                  ? {
                      options: {
                        title: {
                          name: "Cell",
                          background: {
                            animation: titleTex,
                            fill: { width: "stretch", height: "stretch" },
                          },
                        },
                        panel: {
                          width: 120,
                          height: 65,
                          background: "tooltip-bg.png",
                          position: { cursor: { offset: { x: 12, y: 12 } } },
                        },
                      },
                      children: [ui.text("cell-label", "Cell 1,1")],
                    }
                  : null,
            },
          },
          trackView: {
            emptyCell: () => ({ animation: sprite, fill: { width: "stretch", height: "stretch" } }),
            headerLength: 20,
            headerBackground: "window-bg.png",
            columns: () => ({ 0: { length: 50, name: "A" }, 1: { length: 100, name: "B" } }),
            rows: () => ({ 0: { length: 50 }, 1: { length: 50 } }),
          },
        },
        (ctx) => [
          ctx.add(
            item,
            {
              x: (e) => e.number_map.get("x").orElse(0),
              y: (e) => e.number_map.get("y").orElse(0),
            },
            { background: { animation: sprite } },
          ),
        ],
      ),
    ],
  )
}
