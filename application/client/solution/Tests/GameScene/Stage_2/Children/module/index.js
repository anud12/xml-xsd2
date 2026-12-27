/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  const texture_2 = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture_2"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture_2.png") }],
    duration: hostApi.runtime.number.of(1),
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
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: hostApi.runtime.number.of(0),
            y: hostApi.runtime.number.of(0),
            background: {
              animation: texture_2,
              fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
            },
          },
        },
        [],
      ),
      hostApi.ui.window(
        "child_2",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: hostApi.runtime.number.of(0),
            y: hostApi.runtime.number.of(10),
            background: {
              animation: texture_2,
              fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
            },
          },
        },
        [],
      ),
    ],
  )
}
