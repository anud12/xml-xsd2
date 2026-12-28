/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const hostAction = hostApi.runtime.setAction({
    name: string.of("hostAction"),
    apply: () => {
      hostApi.runtime.log("___From module hostAction fired line___")
    },
  })
  const padAction = hostApi.runtime.setAction({
    name: string.of("padAction"),
    apply: () => {
      hostApi.runtime.log("___From module padAction fired line___")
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

  // The host: an interactive window (100x100 at (100,100)) carrying two
  // children. "pad" is a small interactive panel OUTSIDE the host's own
  // rect but UNDER the decorative panel's overhang; "deco" is a large
  // DECORATIVE panel (no handler) declared LAST so it paints over the pad
  // and extends well beyond the host — the shape of any large passive
  // overlay (a selection ring over a map, a HUD frame over the board).
  hostApi.ui.window(
    "host",
    {
      panel: {
        x: number.of(100),
        y: number.of(100),
        width: number.of(100),
        height: number.of(100),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(hostAction)
          })
        },
      },
    },
    [
      hostApi.ui.panel(
        "pad",
        {
          panel: {
            x: number.of(120),
            y: number.of(120),
            width: number.of(50),
            height: number.of(50),
            background: {
              animation: texture_2,
              fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
            },
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction(padAction)
              })
            },
          },
        },
        [],
      ),
      hostApi.ui.panel(
        "deco",
        {
          panel: {
            x: number.of(80),
            y: number.of(80),
            width: number.of(200),
            height: number.of(200),
            background: {
              animation: texture_2,
              fill: { width: "stretch", height: "stretch", keepAspectRatio: false },
            },
          },
        },
        [],
      ),
    ],
  )
}