/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const background = hostApi.runtime.setAnimation(hostApi.runtime.string.of("background"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("background.png") }],
    duration: hostApi.runtime.number.of(1),
  })

  // Fit fill: uniform scale (min), centered, letterboxed (contain).
  hostApi.ui.window("fitted", {
    panel: {
      width: hostApi.runtime.number.of(100),
      height: hostApi.runtime.number.of(100),
      background: {
        animation: background,
        fill: { width: "fit", height: "fit" },
      },
    },
  })
}
