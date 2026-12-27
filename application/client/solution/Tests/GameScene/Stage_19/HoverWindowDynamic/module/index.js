/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const titleTex = hostApi.runtime.setAnimation(string.of("stage19-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })
  const panel = { x: 100, y: 100, width: 120, height: 100, onHover: { emitAction: "source-hover" } }
  const callback = (ctx) =>
    ctx.node.id === "source" &&
    ctx.window.id === "source" &&
    ctx.cursor.x === 110 &&
    ctx.cursor.y === 110 &&
    ctx.rect.width === 120
      ? {
          options: {
            title: {
              name: "Tooltip",
              background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
            },
            panel: {
              width: hostApi.runtime.number.of(60),
              height: hostApi.runtime.number.of(40),
              position: { cursor: { offset: { x: 12, y: 12 } } },
            },
          },
          children: [hostApi.ui.text("tooltip-label", "Visible")],
        }
      : null
  hostApi.ui.window("source", { panel }, [hostApi.ui.text("source-label", "Source")])
  hostApi.ui.window(
    "unrelated",
    {
      panel: {
        x: number.of(400),
        y: number.of(100),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(40),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            panel.height = panel.height === 100 ? 101 : 100
          })
        },
      },
    },
    [hostApi.ui.text("other-label", "Other")],
  )
  hostApi.ui.window(
    "toggle",
    {
      panel: {
        x: number.of(300),
        y: number.of(100),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(40),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            if (panel.onHover.window) delete panel.onHover.window
            else panel.onHover.window = callback
          })
        },
      },
    },
    [hostApi.ui.text("toggle-label", "Toggle")],
  )
}
