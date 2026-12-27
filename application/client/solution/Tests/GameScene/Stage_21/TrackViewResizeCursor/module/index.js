/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  runtime.setEntity({ id: runtime.string.of("member"), numberMap: { col: 0, row: 0 } })
  const view = (id, resize) =>
    ui.trackView(
      id,
      {
        panel: { width: 100, height: 80, ...(resize ? { resize: true } : {}) },
        trackView: {
          columns: () => ({ 0: { length: 50 } }),
          rows: () => ({ 0: { length: 40 } }),
          headerLength: 20,
          headerBackground: "window-bg.png",
        },
      },
      (ctx) => [
        ctx.add(
          "member",
          {
            x: (e) => e.number_map.get("col").orElse(0),
            y: (e) => e.number_map.get("row").orElse(0),
          },
          {},
        ),
      ],
    )
  ui.window("cursor-window", { panel: { x: runtime.number.of(100), y: runtime.number.of(100), width: runtime.number.of(100), height: runtime.number.of(80) } }, [
    view("resizable-tracks", true),
  ])
  ui.window("fixed-window", { panel: { x: runtime.number.of(300), y: runtime.number.of(100), width: runtime.number.of(100), height: runtime.number.of(80) } }, [
    view("fixed-tracks", false),
  ])
}
