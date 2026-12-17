/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string } = hostApi.runtime
  const stageAction = hostApi.runtime.setAction({
    name: string.of("stageAction"),
    apply: () => {
      hostApi.runtime.log("___From module stageAction fired line___")
    },
  })
  const childAction = hostApi.runtime.setAction({
    name: string.of("childAction"),
    apply: () => {
      hostApi.runtime.log("___From module childAction fired line___")
    },
  })

  hostApi.ui.window(
    "parent",
    {
      panel: {
        width: 100,
        height: 100,
        onClick: (ctx) => {
          ctx.emitAction(stageAction)
        },
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            width: 10,
            height: 10,
            x: hostApi.runtime.number.of(10),
            y: hostApi.runtime.number.of(10),
            onClick: (ctx) => {
              ctx.emitAction(childAction)
            },
          },
        },
        [],
      ),
    ],
  )
}
