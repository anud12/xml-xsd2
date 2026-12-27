/** @type {ModuleEntrypoint} */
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
  const plain = { panel: { width: hostApi.runtime.number.of(120), height: hostApi.runtime.number.of(80) } }
  // Two distinct backgrounds: the blue checker is the window's chrome
  // background (camera transforms must never move it); the tan stripes are
  // the content child's background (must pan/zoom with the camera).
  const winBg = "bg-checker.png"
  const childBg = "bg-stripes.png"
  const p = { panel: { width: hostApi.runtime.number.of(120), height: hostApi.runtime.number.of(80), background: winBg } }
  const content = (id) => [
    hostApi.ui.window(id, { panel: { x: hostApi.runtime.number.of(4), y: hostApi.runtime.number.of(4), width: hostApi.runtime.number.of(30), height: hostApi.runtime.number.of(12), background: childBg } }, [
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
    { ...plain, panel: { x: hostApi.runtime.number.of(80), y: hostApi.runtime.number.of(70), width: hostApi.runtime.number.of(120), height: hostApi.runtime.number.of(80) } },
    [],
  )
  hostApi.ui.window(
    "camera-layout",
    { ...p, panel: { ...p.panel, x: hostApi.runtime.number.of(240), y: hostApi.runtime.number.of(70)}, camera: { pan: true } },
    [
      hostApi.ui.window("camera-child", { panel: { width: hostApi.runtime.number.of(30), height: hostApi.runtime.number.of(12), background: childBg } }, [
        hostApi.ui.text("camera-label", "Child"),
      ]),
    ],
  )
  hostApi.ui.window(
    "plain-layout",
    { ...plain, panel: { x: hostApi.runtime.number.of(380), y: hostApi.runtime.number.of(70), width: hostApi.runtime.number.of(120), height: hostApi.runtime.number.of(80) } },
    [
      hostApi.ui.window("plain-child", { panel: { width: hostApi.runtime.number.of(30), height: hostApi.runtime.number.of(12), background: childBg } }, [
        hostApi.ui.text("plain-label", "Child"),
      ]),
    ],
  )
  hostApi.ui.window(
    "camera-title",
    {
      ...p,
      title: {
        name: "Drag",
        background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
      },
      panel: {
        ...p.panel,
        x: hostApi.runtime.number.of(20),
        y: hostApi.runtime.number.of(200),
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
        x: hostApi.runtime.number.of(340),
        y: hostApi.runtime.number.of(200),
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
        { panel: { x: hostApi.runtime.number.of(5), y: hostApi.runtime.number.of(6), width: hostApi.runtime.number.of(30), height: hostApi.runtime.number.of(12), background: childBg } },
        [hostApi.ui.text("resize-label", "Resize")],
      ),
    ],
  )
  hostApi.ui.window(
    "camera-grab",
    { ...p, panel: { ...p.panel, x: hostApi.runtime.number.of(5), y: hostApi.runtime.number.of(285), width: hostApi.runtime.number.of(160), height: hostApi.runtime.number.of(100) }, camera: { pan: true } },
    content("camera-grab-content"),
  )
  hostApi.ui.window(
    "camera-steer",
    { ...p, panel: { ...p.panel, x: hostApi.runtime.number.of(5), y: hostApi.runtime.number.of(395), width: hostApi.runtime.number.of(160), height: hostApi.runtime.number.of(100) }, camera: { pan: true } },
    content("camera-steer-content"),
  )
  hostApi.ui.window(
    "camera-dead-zone",
    { ...p, panel: { ...p.panel, x: hostApi.runtime.number.of(330), y: hostApi.runtime.number.of(285), width: hostApi.runtime.number.of(160), height: hostApi.runtime.number.of(100) }, camera: { pan: true } },
    content("camera-dead-zone-content"),
  )
  hostApi.ui.window(
    "camera-release",
    { ...p, panel: { ...p.panel, x: hostApi.runtime.number.of(330), y: hostApi.runtime.number.of(395), width: hostApi.runtime.number.of(160), height: hostApi.runtime.number.of(100) }, camera: { pan: true } },
    content("camera-release-content"),
  )
  hostApi.ui.window(
    "camera-edge",
    {
      ...p,
      title: {
        name: "Edge",
        background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
      },
      panel: {
        ...p.panel,
        x: hostApi.runtime.number.of(330),
        y: hostApi.runtime.number.of(495),
        width: hostApi.runtime.number.of(160),
        height: hostApi.runtime.number.of(100),
      },
      camera: { edgePan: true },
    },
    content("camera-edge-content"),
  )
}
