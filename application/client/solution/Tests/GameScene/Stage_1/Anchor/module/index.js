/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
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
    [],
  )
  hostApi.ui.window(
    "anchor-parent",
    { panel: { x: hostApi.runtime.number.of(0), y: hostApi.runtime.number.of(0), width: hostApi.runtime.number.of(1000), height: hostApi.runtime.number.of(1000), anchorChild: "center" } },
    [
      hostApi.ui.window(
        "anchor-first",
        { panel: { width: hostApi.runtime.number.of(100), height: hostApi.runtime.number.of(100), anchor: "bottom-right" } },
        [],
      ),
      hostApi.ui.window("anchor-second", { panel: { x: hostApi.runtime.number.of(23), y: hostApi.runtime.number.of(34), width: hostApi.runtime.number.of(100), height: hostApi.runtime.number.of(100) } }, []),
    ],
  )
  hostApi.ui.window(
    "anchor-xy-parent",
    { panel: { x: hostApi.runtime.number.of(0), y: hostApi.runtime.number.of(0), width: hostApi.runtime.number.of(1000), height: hostApi.runtime.number.of(1000), anchorChild: "center" } },
    [hostApi.ui.window("anchor-xy", { panel: { x: hostApi.runtime.number.of(12), y: hostApi.runtime.number.of(34), width: hostApi.runtime.number.of(100), height: hostApi.runtime.number.of(100) } }, [])],
  )
  hostApi.ui.setScreen(
    { screen: { anchorChild: "center" } },
    hostApi.ui.window("screen-anchor-first", { panel: { width: hostApi.runtime.number.of(100), height: hostApi.runtime.number.of(100) } }, []),
  )
}
