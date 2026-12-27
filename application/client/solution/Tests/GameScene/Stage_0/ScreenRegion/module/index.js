/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  // Centered: top-left at the viewport center (500, 500).
  hostApi.ui.window(
    "panel",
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
  // Overlays the top-left quarter of panel — the region under the overlay
  // must show the overlay's background, not the panel's.
  hostApi.ui.window(
    "overlay",
    {
      panel: {
        width: hostApi.runtime.number.of(50),
        height: hostApi.runtime.number.of(50),
        x: hostApi.runtime.number.of(500),
        y: hostApi.runtime.number.of(500),
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
}
