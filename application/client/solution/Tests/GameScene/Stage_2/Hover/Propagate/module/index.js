/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  hostApi.runtime.setAction({
    name: string.of("hoverProp:enter"),
    apply: () => {
      hostApi.runtime.log("___hover prop enter fired line___")
    },
  })
  hostApi.runtime.setAction({
    name: string.of("hoverProp:exit"),
    apply: () => {
      hostApi.runtime.log("___hover prop exit fired line___")
    },
  })
  // The hover emitAction reference is the base action name; the engine appends
  // ":enter"/":exit" when firing, so the handle must name the base.
  const hoverProp = hostApi.runtime.setAction({
    name: string.of("hoverProp"),
    apply: () => {},
  })
  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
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
          emitAction: hoverProp,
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
            x: number.of(20),
            y: number.of(20),
          },
        },
        [],
      ),
    ],
  )
}
