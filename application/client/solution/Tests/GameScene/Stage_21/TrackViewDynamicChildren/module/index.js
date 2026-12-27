/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  runtime.setEntity({ id: runtime.string.of("moving"), numberMap: { col: 0, row: 0, active: 1 } })
  runtime.setEntity({ id: runtime.string.of("other"), numberMap: { col: 1, row: 0, active: 0 } })
  ui.window(
    "dynamic-host",
    { panel: { x: runtime.number.of(100), y: runtime.number.of(100), width: runtime.number.of(200), height: runtime.number.of(120), background: "window-bg.png" } },
    [
      ui.trackView(
        "tracks",
        {
          panel: { width: 200, height: 120 },
          trackView: {
            headerLength: 20,
            headerBackground: "window-bg.png",
            columns: () => ({ 0: { length: 50 }, 1: { length: 50 }, 2: { length: 50 } }),
            rows: () => ({ 0: { length: 40 }, 1: { length: 40 } }),
          },
        },
        (ctx) =>
          ["moving", "other"]
            .filter((id) => ctx.numberValue(id, "active", 0) === 1)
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
