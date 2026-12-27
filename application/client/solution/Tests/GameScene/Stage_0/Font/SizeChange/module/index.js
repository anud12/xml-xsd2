/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const smallFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 12,
    color: "#FFFFFF",
  })
  const largeFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 32,
    color: "#FFFFFF",
  })

  hostApi.ui.window(
    "small-window",
    {
      panel: { width: hostApi.runtime.number.of(200), height: hostApi.runtime.number.of(50), x: hostApi.runtime.number.of(100), y: hostApi.runtime.number.of(100)},
    },
    [hostApi.ui.text("small-text", "Small", smallFont)],
  )

  hostApi.ui.window(
    "large-window",
    {
      panel: { width: hostApi.runtime.number.of(200), height: hostApi.runtime.number.of(60), x: hostApi.runtime.number.of(100), y: hostApi.runtime.number.of(200)},
    },
    [hostApi.ui.text("large-text", "Large", largeFont)],
  )
}
