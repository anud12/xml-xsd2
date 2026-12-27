/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  const { string, number } = runtime
  runtime.setEntity({ id: string.of("near"), numberMap: { col: 0, row: 0 } })
  const texture = (name) =>
    runtime.setAnimation(string.of(name), {
      frames: [{ sprite: ui.getSpritePNG(name + ".png") }],
      duration: number.of(1),
    })
  const track = texture("scroll_track"),
    grabber = texture("scroll_grabber")
  ui.window(
    "scroll-host",
    {
      panel: {
        x: number.of(100),
        y: number.of(100),
        width: runtime.number.of(299),
        height: runtime.number.of(194),
        overflow: {
          width: "scroll",
          height: "scroll",
          barSize: 8,
          texture: {
            track: { animation: track, fill: { width: "stretch", height: "stretch" } },
            grabber: { animation: grabber, fill: { width: "stretch", height: "stretch" } },
          },
        },
        background: "window-bg.png",
      },
    },
    [
      ui.trackView(
        "content",
        {
          panel: { width: 500, height: 400, background: "window-bg.png" },
          trackView: {
            headerLength: 65,
            headerBackground: "window-bg.png",
            columns: () => ({
              0: { length: 150, name: "First" },
              1: { length: 150, name: "Middle" },
              2: { length: 200, name: "Last" },
            }),
            rows: () => ({
              0: { length: 100, name: "One" },
              1: { length: 150, name: "Two" },
              2: { length: 150, name: "Three" },
            }),
          },
        },
        (ctx) => [
          ctx.add(
            "near",
            {
              x: (e) => e.number_map.get("col").orElse(0),
              y: (e) => e.number_map.get("row").orElse(0),
              spanX: () => 1,
              spanY: () => 1,
            },
            {},
          ),
        ],
      ),
    ],
  )
}
