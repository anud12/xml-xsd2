export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const titleTex = hostApi.runtime.setAnimation(string.of("stage20-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })
  let armed = false
  const panel = {
    x: 100,
    y: 100,
    width: 120,
    height: 100,
    onHover: {
      window: () =>
        armed
          ? {
              options: {
                panel: {
                  width: 60,
                  height: 40,
                  title: { name: "Tooltip", background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } } },
                  position: { cursor: { offset: { x: 12, y: 12 } } },
                },
              },
              children: [hostApi.ui.text("tooltip-label", "Visible")],
            }
          : null,
    },
  }
  hostApi.ui.window("source", { panel }, [hostApi.ui.text("source-label", "Source")])
  hostApi.ui.window(
    "toggle",
    {
      panel: {
        x: 300,
        y: 100,
        width: 60,
        height: 40,
        onClick: () => {
          armed = !armed
          panel.height = armed ? 101 : 100
        },
      },
    },
    [hostApi.ui.text("toggle-label", "Toggle")],
  )
}
