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
  for (const config of [
    { id: "b-in", x: hostApi.runtime.number.of(40) },
    { id: "b-out", x: hostApi.runtime.number.of(200), placement: "outside" },
    { id: "b-title", x: hostApi.runtime.number.of(360), title: "Inside" },
  ]) {
    hostApi.ui.window(
      config.id,
      {
        panel: {
          x: config.x,
          y: hostApi.runtime.number.of(40),
          width: hostApi.runtime.number.of(100),
          height: hostApi.runtime.number.of(100),
          ...(config.title ? { title: { name: config.title, background: { animation: background, fill: { width: "stretch", height: "stretch" } } } } : {}),
          background: { animation: background, fill: { width: "stretch", height: "stretch" } },
          border: {
            ...(config.id === "b-out" ? { placement: "outside" } : { placement: "inside" }),
            width: 15,
            texture: { animation: frameAnim, fill: { width: "stretch", height: "stretch" } },
            resize: { horizontal: true, vertical: true },
          },
        },
      },
      [hostApi.ui.panel(`${config.id}-child`, { panel: { width: hostApi.runtime.number.of(1), height: hostApi.runtime.number.of(1) } }, [])],
    )
  }
}
