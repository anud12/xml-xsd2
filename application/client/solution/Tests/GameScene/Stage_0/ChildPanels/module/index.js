/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  hostApi.ui.window(
    "parent",
    {
      panel: {
        width: 100,
        height: 100,
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            width: 20,
            height: 20,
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
            width: 20,
            height: 20,
            x: hostApi.runtime.number.of(30),
            y: hostApi.runtime.number.of(30),
          },
        },
        [],
      ),
    ],
  )
}
