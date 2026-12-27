/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const { number, string } = hostApi.runtime
  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })

  // Screen A's clickable child: swaps the current screen to screen B.
  const target = hostApi.ui.window("s1-target", {
    panel: {
      x: number.of(50),
      y: number.of(50),
      width: hostApi.runtime.number.of(100),
      height: hostApi.runtime.number.of(40),
      background: {
        animation: texture,
        fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
      },
      onInputWhileHovered: (ctx) => {
        ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
          hostApi.ui.setScreen(
            {
              screen: {
                background: {
                  animation: texture,
                  fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
                },
              },
            },
            hostApi.ui.window("s2-screen", { panel: {} }, [
              hostApi.ui.text("s2-label", "screen-b", font),
            ]),
          )
        })
      },
    },
  })

  // The current screen: full viewport, below app buttons and windows.
  hostApi.ui.setScreen(
    {
      screen: {
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    target,
  )

  // A regular window: above the screen.
  hostApi.ui.window("top-win", {
    panel: {
      x: number.of(400),
      y: number.of(400),
      width: hostApi.runtime.number.of(50),
      height: hostApi.runtime.number.of(50),
      background: {
        animation: texture,
        fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
      },
    },
  })
}
