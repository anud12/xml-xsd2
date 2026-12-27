/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const frames = [
    { sprite: hostApi.ui.getSpritePNG("frame_1.png") },
    { sprite: hostApi.ui.getSpritePNG("frame_2.png") },
    { sprite: hostApi.ui.getSpritePNG("frame_3.png") },
    { sprite: hostApi.ui.getSpritePNG("frame_4.png") },
    { sprite: hostApi.ui.getSpritePNG("frame_5.png") },
  ]

  const fastSequence = hostApi.runtime.setAnimation(string.of("fastSequence"), {
    frames: frames,
    duration: number.of(5),
  })

  const slowSequence = hostApi.runtime.setAnimation(string.of("slowSequence"), {
    frames: frames,
    duration: number.of(10),
  })

  hostApi.ui.window(
    "fastPanel",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        x: number.of(100),
        y: number.of(100),
        background: {
          animation: fastSequence,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )

  hostApi.ui.window(
    "slowPanel",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        x: number.of(300),
        y: number.of(100),
        background: {
          animation: slowSequence,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
}
