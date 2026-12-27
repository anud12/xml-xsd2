/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const { number, string } = hostApi.runtime
  const entity = hostApi.runtime.setEntity({
    id: string.of("entity_id"),
    stringMap: { textKey: string.of("textValue") },
  })
  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "top-right",
    {
      panel: {
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
        align: "center",
      },
    },
    [
      hostApi.ui.field(
        "content",
        { entity: entity, map: "text", name: "textKey", fallback: "" },
        font,
      ),
    ],
  )
}
