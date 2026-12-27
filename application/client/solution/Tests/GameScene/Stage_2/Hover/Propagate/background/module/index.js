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
    "hoverParent",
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
        "inner",
        {
          panel: {
            width: hostApi.runtime.number.of(30),
            height: hostApi.runtime.number.of(30),
            x: hostApi.runtime.number.of(20),
            y: hostApi.runtime.number.of(20),
          },
        },
        [],
      ),
    ],
  )
}
