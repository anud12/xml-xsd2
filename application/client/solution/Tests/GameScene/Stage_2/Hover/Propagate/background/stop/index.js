/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  const hover = hostApi.runtime.setAnimation(hostApi.runtime.string.of("hover"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("hover.png") }],
    duration: hostApi.runtime.number.of(1),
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
          background: {
            animation: hover,
            fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
          },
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
            x: hostApi.runtime.number.of(40),
            y: hostApi.runtime.number.of(40),
            background: {
              animation: texture,
              fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
            },
            onHover: {
              background: {
                animation: hover,
                fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
              },
              stopPropagation: true,
            },
          },
        },
        [],
      ),
    ],
  )
}
