/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const { number, string } = hostApi.runtime
  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "center-right",
    {
      panel: {
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
        align: "center-right",
      },
    },
    [hostApi.ui.text("content", "center-right", font)],
  )
}
