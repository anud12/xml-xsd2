/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  const { string, number } = runtime
  runtime.setEntity({ id: string.of("near"), numberMap: { col: 0, row: 0 } })
  runtime.setEntity({ id: string.of("far"), numberMap: { col: 2, row: 1 } })
  runtime.setEntity({
    id: string.of("extra"),
    numberMap: { col: 3, row: 2, active: 0, extraCol: 100, extraRow: 100 },
  })
  const texture = (name) =>
    runtime.setAnimation(string.of(name), {
      frames: [{ sprite: ui.getSpritePNG(name + ".png") }],
      duration: number.of(1),
    })
  const track = texture("scroll_track"),
    grabber = texture("scroll_grabber")
  ui.window(
    "scroll-host",
    { panel: { x: number.of(100), y: number.of(100), width: runtime.number.of(299), height: runtime.number.of(194), background: "window-bg.png" } },
    [
      ui.trackView(
        "tracks",
        {
          panel: {
            width: 300,
            height: 200,
            background: "window-bg.png",
            overflow: {
              width: "scroll",
              height: "scroll",
              barSize: 8,
              texture: {
                track: { animation: track, fill: { width: "stretch", height: "stretch" } },
                grabber: { animation: grabber, fill: { width: "stretch", height: "stretch" } },
              },
            },
          },
          trackView: {
            headerLength: 65,
            headerBackground: "window-bg.png",
            columns: (e) => ({
              0: { length: 100, name: "N Col" },
              1: { length: 100, name: "M Col" },
              2: { length: 100, name: "F C" },
              3: { length: e.number_map.get("extraCol").orElse(100) },
            }),
            rows: (e) => ({
              0: { length: 100, name: "N R" },
              1: { length: 100, name: "F R" },
              2: { length: e.number_map.get("extraRow").orElse(100) },
            }),
          },
        },
        (ctx) =>
          ["near", "far", "extra"]
            .filter((id) => id !== "extra" || ctx.numberValue(id, "active", 0) > 0)
            .map((id) =>
              ctx.add(
                id,
                {
                  x: (e) => e.number_map.get("col").orElse(0),
                  y: (e) => e.number_map.get("row").orElse(0),
                  spanX: () => 1,
                  spanY: () => 1,
                },
                { background: "item.png" },
              ),
            ),
      ),
    ],
  )
}
