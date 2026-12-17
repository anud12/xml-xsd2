/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  runtime.setEntity({ id: runtime.string.of("track-member"), numberMap: { col: 0, row: 1 } })
  const emptyTexture = runtime.setAnimation(runtime.string.of("track-empty"), {
    frames: [{ sprite: ui.getSpritePNG("item.png") }],
    duration: runtime.number.of(1),
  })
  ui.window("track-probe", { panel: { x: runtime.number.of(10), y: runtime.number.of(10), width: 20, height: 20 } }, [])
  ui.window(
    "track-view-window",
    { panel: { x: runtime.number.of(100), y: runtime.number.of(100), width: 200, height: 110, background: "window-bg.png" } },
    [
      ui.trackView(
        "tracks",
        {
          panel: { width: 200, height: 100 },
          trackView: {
            columns: () => ({ "-1": { length: 30, name: "Old" }, 0: { length: 40, name: "Next" } }),
            rows: () => ({ 0: { length: 25 }, 1: { length: 25 } }),
            headerLength: 10,
            headerBackground: "window-bg.png",
            emptyCell: () => ({ animation: emptyTexture }),
          },
        },
        (ctx) => [
          ctx.add(
            "track-member",
            {
              x: (e) => e.number_map.get("col").orElse(0),
              y: (e) => e.number_map.get("row").orElse(0),
              spanX: () => 1,
              spanY: () => 1,
            },
            { background: "member.png" },
          ),
        ],
      ),
    ],
  )
}
