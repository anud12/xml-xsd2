/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const win = hostApi.ui.window("add-child", {
    panel: {
      x: hostApi.runtime.number.of(100),
      y: hostApi.runtime.number.of(100),
      width: hostApi.runtime.number.of(200),
      height: hostApi.runtime.number.of(120),
    },
  })
  // Appended to the window handle after creation (not via the children
  // parameter): present in the first snapshot.
  win.addChild(hostApi.ui.text("early", "early", font))
  const button = hostApi.ui.window("button", {
    panel: {
      x: hostApi.runtime.number.of(0),
      y: hostApi.runtime.number.of(80),
      width: hostApi.runtime.number.of(60),
      height: hostApi.runtime.number.of(20),
      onInputWhileHovered: (ctx) => {
        ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
          // Appended at runtime (after the first paint): the next tick's
          // snapshot must carry it.
          win.addChild(hostApi.ui.text("late", "late", font))
        })
      },
    },
  })
  win.addChild(button)
}
