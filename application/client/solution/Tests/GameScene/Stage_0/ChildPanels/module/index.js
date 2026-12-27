/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  hostApi.ui.window(
    "parent",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            width: hostApi.runtime.number.of(20),
            height: hostApi.runtime.number.of(20),
            x: hostApi.runtime.number.of(10),
            y: hostApi.runtime.number.of(10),
          },
        },
        [],
      ),
      hostApi.ui.window(
        "child_2",
        {
          panel: {
            width: hostApi.runtime.number.of(20),
            height: hostApi.runtime.number.of(20),
            x: hostApi.runtime.number.of(30),
            y: hostApi.runtime.number.of(30),
          },
        },
        [],
      ),
    ],
  )
}
