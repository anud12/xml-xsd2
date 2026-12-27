/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  hostApi.ui.window(
    "small",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
      },
    },
    [],
  )

  hostApi.ui.window(
    "wide",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(50),
        x: hostApi.runtime.number.of(250),
      },
    },
    [],
  )

  hostApi.ui.window(
    "tall",
    {
      panel: {
        width: hostApi.runtime.number.of(50),
        height: hostApi.runtime.number.of(200),
        x: hostApi.runtime.number.of(500),
      },
    },
    [],
  )
}
