/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const action = hostApi.runtime.setAction({
    name: string.of("action"),
    apply: () => {
      hostApi.runtime.log("___From module action fired line___")
    },
  })
  const childAction = hostApi.runtime.setAction({
    name: string.of("childAction"),
    apply: () => {
      hostApi.runtime.log("___From module childAction fired line___")
    },
  })
  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })
  const texture_2 = hostApi.runtime.setAnimation(string.of("texture_2"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture_2.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "center",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(action)
          })
        },
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            x: number.of(20),
            y: number.of(20),
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            background: {
              animation: texture_2,
              fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
            },
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction(childAction)
              })
            },
          },
        },
        [],
      ),
    ],
  )
}
