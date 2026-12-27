/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string } = hostApi.runtime
  const buyAction = hostApi.runtime.setAction({
    name: string.of("buy"),
    apply: () => {
      hostApi.runtime.log("___From module buy fired line___")
    },
  })

  hostApi.ui.window(
    "buy-btn",
    {
      panel: {
        width: hostApi.runtime.number.of(120),
        height: hostApi.runtime.number.of(60),
        x: hostApi.runtime.number.of(20),
        y: hostApi.runtime.number.of(20),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(buyAction)
          })
        },
      },
    },
    [],
  )
}
