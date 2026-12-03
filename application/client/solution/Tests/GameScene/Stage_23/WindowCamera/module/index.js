export default (hostApi) => {
  const titleTex = hostApi.runtime.setAnimation(
    hostApi.runtime.string.of("stage23-camera-title-tex"),
    {
      frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
      duration: hostApi.runtime.number.of(1),
    },
  )
  const borderAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  const plain = { panel: { width: 120, height: 80 } }
  // Two distinct backgrounds: the blue checker is the window's chrome
  // background (camera transforms must never move it); the tan stripes are
  // the content child's background (must pan/zoom with the camera).
  const winBg = "bg-checker.png"
  const childBg = "bg-stripes.png"
  const p = { panel: { width: 120, height: 80, background: winBg } }
  const content = (id) => [
    hostApi.ui.window(id, { panel: { x: 4, y: 4, width: 30, height: 12, background: childBg } }, [
      hostApi.ui.text(id + "-label", "Camera content"),
    ]),
  ]
  hostApi.ui.window("camera-omitted", plain, [])
  hostApi.ui.window("camera-empty", { ...p, camera: {} }, [])
  hostApi.ui.window("camera-pan", { ...p, camera: { pan: true } }, [])
  hostApi.ui.window(
    "camera-combined",
    {
      ...p,
      camera: {
        pan: true,
        keyboardPan: true,
        zoom: "pointerAnchor",
        edgePan: true,
        rotate: true,
        limit: { overscroll: "allowOutside", offset: 0 },
      },
    },
    [],
  )
  hostApi.ui.window("camera-center", { ...p, camera: { zoom: "viewportCenterAnchor" } }, [])
  hostApi.ui.window(
    "camera-plain",
    { ...plain, panel: { x: 80, y: 70, width: 120, height: 80 } },
    [],
  )
  hostApi.ui.window(
    "camera-layout",
    { ...p, panel: { ...p.panel, x: 240, y: 70 }, camera: { pan: true } },
    [
      hostApi.ui.window("camera-child", { panel: { width: 30, height: 12, background: childBg } }, [
        hostApi.ui.text("camera-label", "Child"),
      ]),
    ],
  )
  hostApi.ui.window(
    "plain-layout",
    { ...plain, panel: { x: 380, y: 70, width: 120, height: 80 } },
    [
      hostApi.ui.window("plain-child", { panel: { width: 30, height: 12, background: childBg } }, [
        hostApi.ui.text("plain-label", "Child"),
      ]),
    ],
  )
  hostApi.ui.window(
    "camera-title",
    {
      ...p,
      panel: {
        ...p.panel,
        x: 20,
        y: 200,
        title: {
          name: "Drag",
          background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
        },
      },
      camera: { pan: true },
    },
    [],
  )
  hostApi.ui.window(
    "camera-anchor",
    {
      ...p,
      panel: {
        ...p.panel,
        position: {
          link: {
            target: "camera-plain",
            anchor: "bottom-right",
            selfAnchor: "top-left",
            offset: { x: 10, y: 10 },
          },
        },
      },
      camera: { pan: true },
    },
    [],
  )
  hostApi.ui.window(
    "plain-anchor",
    {
      ...plain,
      panel: {
        ...plain.panel,
        position: {
          link: {
            target: "camera-plain",
            anchor: "bottom-right",
            selfAnchor: "top-left",
            offset: { x: 10, y: 10 },
          },
        },
      },
    },
    [],
  )
  hostApi.ui.window(
    "camera-resize",
    {
      ...p,
      panel: {
        ...p.panel,
        x: 340,
        y: 200,
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: true },
        },
      },
      camera: { pan: true },
    },
    [
      hostApi.ui.window(
        "resize-child",
        { panel: { x: 5, y: 6, width: 30, height: 12, background: childBg } },
        [hostApi.ui.text("resize-label", "Resize")],
      ),
    ],
  )
  hostApi.ui.window(
    "camera-grab",
    { ...p, panel: { ...p.panel, x: 5, y: 285, width: 160, height: 100 }, camera: { pan: true } },
    content("camera-grab-content"),
  )
  hostApi.ui.window(
    "camera-steer",
    { ...p, panel: { ...p.panel, x: 5, y: 395, width: 160, height: 100 }, camera: { pan: true } },
    content("camera-steer-content"),
  )
  hostApi.ui.window(
    "camera-dead-zone",
    { ...p, panel: { ...p.panel, x: 330, y: 285, width: 160, height: 100 }, camera: { pan: true } },
    content("camera-dead-zone-content"),
  )
  hostApi.ui.window(
    "camera-release",
    { ...p, panel: { ...p.panel, x: 330, y: 395, width: 160, height: 100 }, camera: { pan: true } },
    content("camera-release-content"),
  )
  hostApi.ui.window(
    "camera-edge",
    {
      ...p,
      panel: {
        ...p.panel,
        x: 330,
        y: 495,
        width: 160,
        height: 100,
        title: {
          name: "Edge",
          background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
        },
      },
      camera: { edgePan: true },
    },
    content("camera-edge-content"),
  )
}
