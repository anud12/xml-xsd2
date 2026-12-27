/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const titleTex = hostApi.runtime.setAnimation(string.of("stage15-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })
  const hover = hostApi.runtime.setAnimation(string.of("hover"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("hover.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "hover-parent",
    { title: { name: "Parent", background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } } }, panel: { x: number.of(100), y: number.of(100), width: hostApi.runtime.number.of(140), height: hostApi.runtime.number.of(140) } },
    [
      hostApi.ui.window(
        "hover-source",
        {
          panel: {
            x: number.of(10),
            y: number.of(10),
            width: hostApi.runtime.number.of(100),
            height: hostApi.runtime.number.of(100),
            onHover: {
              texture: { animation: hover, fill: { width: "stretch", height: "stretch" } },
              thickness: 10,
              window: (ctx) =>
                ctx.node.id === "hover-source" && ctx.window.id === "hover-source"
                  ? {
                      options: {
                        title: { name: "Pinned", background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } } },
                        panel: {
                          x: 300,
                          y: 300,
                          width: hostApi.runtime.number.of(80),
                          height: hostApi.runtime.number.of(60),
                          pinnable: { key: "P" },
                        },
                      },
                      children: [hostApi.ui.text("tooltip-label", "Visible")],
                    }
                  : null,
            },
          },
        },
        [],
      ),
    ],
  )
}
