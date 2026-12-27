/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const titledTex = hostApi.runtime.setAnimation(hostApi.runtime.string.of("titled-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("titled", {
    title: {
      name: "My Window",
      background: { animation: titledTex, fill: { width: "stretch", height: "stretch" } },
    },
    panel: {
      x: hostApi.runtime.number.of(100),
      y: hostApi.runtime.number.of(100),
      width: hostApi.runtime.number.of(200),
      height: hostApi.runtime.number.of(120),
    },
  })
  const tex = hostApi.runtime.setAnimation(hostApi.runtime.string.of("title-still"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("titled-texture", {
    title: {
      name: "Texture",
      background: { animation: tex, fill: { width: "stretch", height: "stretch" } },
    },
    panel: {
      x: hostApi.runtime.number.of(100),
      y: hostApi.runtime.number.of(250),
      width: hostApi.runtime.number.of(200),
      height: hostApi.runtime.number.of(120),
    },
  })
  const anim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("title-anim"), {
    frames: [
      { sprite: hostApi.ui.getSpritePNG("title-frame-a.png") },
      { sprite: hostApi.ui.getSpritePNG("title-frame-b.png") },
    ],
    duration: hostApi.runtime.number.of(1),
    loop: true,
  })
  hostApi.ui.window("titled-animated", {
    title: {
      name: "Animated",
      background: { animation: anim, fill: { width: "stretch", height: "stretch" } },
    },
    panel: {
      x: hostApi.runtime.number.of(400),
      y: hostApi.runtime.number.of(250),
      width: hostApi.runtime.number.of(200),
      height: hostApi.runtime.number.of(120),
    },
  })
  const borderAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("titled-resizable", {
    panel: {
      x: hostApi.runtime.number.of(400),
      y: hostApi.runtime.number.of(100),
      width: hostApi.runtime.number.of(200),
      height: hostApi.runtime.number.of(120),
      // @ts-ignore legacy string-title compatibility is under test.
      title: "Resizable",
      border: {
        placement: "inside",
        width: 3,
        texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
        resize: { horizontal: true, vertical: true },
      },
    },
  })
}
