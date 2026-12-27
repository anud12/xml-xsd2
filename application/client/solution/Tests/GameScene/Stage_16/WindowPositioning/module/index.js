/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const titleTex = hostApi.runtime.setAnimation(string.of("stage16-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })
  const target = { x: 100, y: 100, width: 100, height: 80 }
  hostApi.ui.window(
    "target",
    {
      title: {
        name: "Target",
        background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
      },
      panel: target,
    },
    [],
  )
  hostApi.ui.window(
    "linked",
    {
      title: {
        name: "Linked",
        background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
      },
      panel: {
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(40),
        position: {
          link: {
            target: "target",
            anchor: "bottom-right",
            selfAnchor: "top-left",
            offset: { x: 7, y: 9 },
          },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "cursor",
    {
      title: {
        name: "Cursor",
        background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
      },
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        position: { cursor: { offset: { x: 10, y: 10 } } },
      },
    },
    [],
  )
  hostApi.ui.window(
    "parent",
    { panel: { x: number.of(450), y: number.of(100), width: hostApi.runtime.number.of(180), height: hostApi.runtime.number.of(160) } },
    [
      hostApi.ui.window(
        "missing",
        {
          title: {
            name: "Missing",
            background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
          },
          panel: {
            width: hostApi.runtime.number.of(30),
            height: hostApi.runtime.number.of(30),
            position: {
              link: { target: "absent", offset: { x: 12, y: 14 } },
            },
          },
        },
        [],
      ),
      hostApi.ui.text("parent-label", "Parent"),
    ],
  )
  hostApi.ui.window(
    "move",
    {
      panel: {
        x: number.of(20),
        y: number.of(300),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(40),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            target.x += 30
            target.y += 20
          })
        },
      },
    },
    [hostApi.ui.text("move-label", "Move")],
  )
  hostApi.ui.window(
    "resize",
    {
      panel: {
        x: number.of(100),
        y: number.of(300),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(40),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            target.width += 40
            target.height += 25
          })
        },
      },
    },
    [hostApi.ui.text("resize-label", "Resize")],
  )
}
