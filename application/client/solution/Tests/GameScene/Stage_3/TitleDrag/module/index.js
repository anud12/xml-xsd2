/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const titledTex = hostApi.runtime.setAnimation(hostApi.runtime.string.of("titled-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("titled", {
    panel: {
      x: 100,
      y: 100,
      width: 200,
      height: 120,
      title: {
        name: "My Window",
        background: { animation: titledTex, fill: { width: "stretch", height: "stretch" } },
      },
    },
  })
  const tex = hostApi.runtime.setAnimation(hostApi.runtime.string.of("title-still"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-texture.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("titled-texture", {
    panel: {
      x: 100,
      y: 250,
      width: 200,
      height: 120,
      title: {
        name: "Texture",
        background: { animation: tex, fill: { width: "stretch", height: "stretch" } },
      },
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
    panel: {
      x: 400,
      y: 250,
      width: 200,
      height: 120,
      title: {
        name: "Animated",
        background: { animation: anim, fill: { width: "stretch", height: "stretch" } },
      },
    },
  })
  const borderAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window("titled-resizable", {
    panel: {
      x: 400,
      y: 100,
      width: 200,
      height: 120,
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
