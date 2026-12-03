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
        width: 100,
        height: 100,
        x: 100,
        y: 100,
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
        width: 100,
        height: 100,
        x: 300,
        y: 100,
        background: {
          animation: slowSequence,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [],
  )
}
