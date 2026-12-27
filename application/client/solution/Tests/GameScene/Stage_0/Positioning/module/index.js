/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  hostApi.ui.window(
    "base",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
      },
    },
    [],
  )

  hostApi.ui.window(
    "offset",
    {
      panel: {
        width: hostApi.runtime.number.of(50),
        height: hostApi.runtime.number.of(50),
        x: hostApi.runtime.number.of(20),
        y: hostApi.runtime.number.of(30),
      },
    },
    [],
  )

  hostApi.ui.window(
    "tl",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        anchor: "top-left",
      },
    },
    [],
  )

  hostApi.ui.window(
    "br",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        anchor: "bottom-right",
      },
    },
    [],
  )

  hostApi.ui.window(
    "bl",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        anchor: "bottom-left",
      },
    },
    [],
  )

  hostApi.ui.window(
    "tr",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        anchor: "top-right",
      },
    },
    [],
  )
}
