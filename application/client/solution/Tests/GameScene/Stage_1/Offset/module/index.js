/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window(
    "top",
    {
      panel: {
        width: hostApi.runtime.number.of(10),
        height: hostApi.runtime.number.of(10),
        x: hostApi.runtime.number.of(495),
        y: hostApi.runtime.number.of(395),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "left",
    {
      panel: {
        width: hostApi.runtime.number.of(10),
        height: hostApi.runtime.number.of(10),
        x: hostApi.runtime.number.of(395),
        y: hostApi.runtime.number.of(495),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "bottom",
    {
      panel: {
        width: hostApi.runtime.number.of(10),
        height: hostApi.runtime.number.of(10),
        x: hostApi.runtime.number.of(495),
        y: hostApi.runtime.number.of(595),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "right",
    {
      panel: {
        width: hostApi.runtime.number.of(10),
        height: hostApi.runtime.number.of(10),
        x: hostApi.runtime.number.of(595),
        y: hostApi.runtime.number.of(495),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
}
