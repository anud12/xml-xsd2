/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const border = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("default", {
    panel: {
      width: hostApi.runtime.number.of(120),
      height: hostApi.runtime.number.of(120),
      border: { placement: "inside", width: 1, texture: { animation: border, fill: { width: "stretch", height: "stretch" } } },
    },
  })
}
