/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const frameAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("frame"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("frame.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  const background = hostApi.runtime.setAnimation(hostApi.runtime.string.of("background"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("background.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("frame-open", {
    panel: {
      x: hostApi.runtime.number.of(100),
      y: hostApi.runtime.number.of(100),
      width: hostApi.runtime.number.of(120),
      height: hostApi.runtime.number.of(120),
      background: { animation: background, fill: { width: "stretch", height: "stretch" } },
      border: {
        placement: "inside",
        width: 3,
        texture: { animation: frameAnim, fill: { width: "stretch", height: "stretch" } },
        resize: { horizontal: true, vertical: true },
      },
    },
  })
}
