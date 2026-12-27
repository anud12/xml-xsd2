/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const greenFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 16,
    color: "#00FF00",
  })
  const blueFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 16,
    color: "#0000FF",
  })

  hostApi.ui.window(
    "green-window",
    {
      panel: { width: hostApi.runtime.number.of(200), height: hostApi.runtime.number.of(50), x: hostApi.runtime.number.of(100), y: hostApi.runtime.number.of(100)},
    },
    [hostApi.ui.text("green-text", "Green", greenFont)],
  )

  hostApi.ui.window(
    "blue-window",
    {
      panel: { width: hostApi.runtime.number.of(200), height: hostApi.runtime.number.of(50), x: hostApi.runtime.number.of(100), y: hostApi.runtime.number.of(200)},
    },
    [hostApi.ui.text("blue-text", "Blue", blueFont)],
  )
}
