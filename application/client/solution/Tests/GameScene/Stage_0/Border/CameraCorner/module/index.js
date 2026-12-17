/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const frame = hostApi.runtime.setAnimation(hostApi.runtime.string.of('cgc-frame'), {
    frames: [{ sprite: hostApi.ui.getSpritePNG('frame.png') }],
    duration: hostApi.runtime.number.of(1),
  })
  hostApi.ui.window('cgc-window', {
    panel: {
      x: hostApi.runtime.number.of(60), y: hostApi.runtime.number.of(50), width: 240, height: 200, background: 'bg-grad.png',
      border: { placement: "inside", width: 50, texture: { animation: frame, fill: { width: 'stretch', height: 'stretch' } } },
    },
    camera: { pan: true },
  }, [hostApi.ui.window('cgc-plate', { panel: { x: hostApi.runtime.number.of(20), y: hostApi.runtime.number.of(20), width: 100, height: 60, background: 'plate.png' } }, [])])
}
