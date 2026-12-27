/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const styledFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 24,
    color: "#FF0000",
  })
  const defaultFont = hostApi.ui.setFont({
    file: "fonts/Ubuntu-Regular.ttf",
    size: 16,
    color: "#FFFFFF",
  })

  hostApi.ui.window(
    "font-window",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(50),
        x: hostApi.runtime.number.of(100),
        y: hostApi.runtime.number.of(100),
      },
    },
    [hostApi.ui.text("font-text", "Hello", styledFont)],
  )

  hostApi.ui.window(
    "plain-window",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(50),
        x: hostApi.runtime.number.of(100),
        y: hostApi.runtime.number.of(200),
      },
    },
    [hostApi.ui.text("plain-text", "World", defaultFont)],
  )
}
