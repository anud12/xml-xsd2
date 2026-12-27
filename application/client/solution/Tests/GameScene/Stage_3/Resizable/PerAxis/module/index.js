/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const texture = hostApi.runtime.setAnimation(hostApi.runtime.string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })

  // Two rows of 200x100 (2:1) windows. Only the enabled axes and the
  // keepAspectRatio flag differ:
  //   row 1 (y:100)  -> keepAspectRatio: true
  //   row 2 (y:300)  -> no keepAspectRatio (free resize)
  // and each column pins one axis configuration:
  //   horizontal-only -> width resizes, height stays fixed
  //   vertical-only   -> height resizes, width stays fixed
  //   both            -> ratio locked (row 1) vs free (row 2)

  // --- Row 1: keepAspectRatio: true ---
  const borderAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })

  hostApi.ui.window(
    "resizable-h",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: hostApi.runtime.number.of(100),
        y: hostApi.runtime.number.of(100),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: false, keepAspectRatio: true },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "resizable-v",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: hostApi.runtime.number.of(400),
        y: hostApi.runtime.number.of(100),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { vertical: true, horizontal: false, keepAspectRatio: true },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "resizable-both",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: hostApi.runtime.number.of(700),
        y: hostApi.runtime.number.of(100),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: true, keepAspectRatio: true },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )

  // --- Row 2: free resize (no keepAspectRatio) ---
  hostApi.ui.window(
    "resizable-h-free",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: hostApi.runtime.number.of(100),
        y: hostApi.runtime.number.of(300),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: false },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "resizable-v-free",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: hostApi.runtime.number.of(400),
        y: hostApi.runtime.number.of(300),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { vertical: true, horizontal: false },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "resizable-both-free",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(100),
        x: hostApi.runtime.number.of(700),
        y: hostApi.runtime.number.of(300),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: true },
        },
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
}
