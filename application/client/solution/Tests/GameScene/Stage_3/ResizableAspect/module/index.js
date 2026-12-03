/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  const borderAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window(
    "aspect",
    {
      panel: {
        width: 200,
        height: 100,
        x: 100,
        y: 100,
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: true, keepAspectRatio: true },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
}
