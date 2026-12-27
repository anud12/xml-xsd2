/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  hostApi.runtime.setAction({
    name: string.of("parentHover:enter"),
    apply: () => {
      hostApi.runtime.log("___parent hover enter fired line___")
    },
  })
  hostApi.runtime.setAction({
    name: string.of("parentHover:exit"),
    apply: () => {
      hostApi.runtime.log("___parent hover exit fired line___")
    },
  })
  hostApi.runtime.setAction({
    name: string.of("childHover:enter"),
    apply: () => {
      hostApi.runtime.log("___child hover enter fired line___")
    },
  })
  hostApi.runtime.setAction({
    name: string.of("childHover:exit"),
    apply: () => {
      hostApi.runtime.log("___child hover exit fired line___")
    },
  })
  const parentHover = hostApi.runtime.setAction({
    name: string.of("parentHover"),
    apply: () => {
      hostApi.runtime.log("___parentHover fired line___")
    },
  })
  const childHover = hostApi.runtime.setAction({
    name: string.of("childHover"),
    apply: () => {
      hostApi.runtime.log("___childHover fired line___")
    },
  })
  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "parent",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
        onHover: {
          emitAction: parentHover,
        },
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            width: hostApi.runtime.number.of(20),
            height: hostApi.runtime.number.of(20),
            x: number.of(40),
            y: number.of(40),
            onHover: {
              emitAction: childHover,
              stopPropagation: true,
            },
          },
        },
        [],
      ),
    ],
  )
}
