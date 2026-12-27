/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string } = hostApi.runtime
  const buyAction = hostApi.runtime.setAction({
    name: string.of("buy"),
    apply: () => {
      hostApi.runtime.log("___From module buy fired line___")
    },
  })

  // The host window is a plain sized surface (no onInputWhileHovered). It contains a
  // nested panel window "click-panel" that owns the onInputWhileHovered. Clicking the
  // nested panel records the panel's own node id, not the host's.
  hostApi.ui.window(
    "host",
    {
      panel: {
        width: hostApi.runtime.number.of(220),
        height: hostApi.runtime.number.of(140),
        x: hostApi.runtime.number.of(20),
        y: hostApi.runtime.number.of(20),
      },
    },
    [
      hostApi.ui.window(
        "click-panel",
        {
          panel: {
            width: hostApi.runtime.number.of(90),
            height: hostApi.runtime.number.of(50),
            x: hostApi.runtime.number.of(15),
            y: hostApi.runtime.number.of(15),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction(buyAction)
              })
            },
          },
        },
        [],
      ),
    ],
  )
}
