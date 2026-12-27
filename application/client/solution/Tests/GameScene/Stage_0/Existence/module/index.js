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
}
