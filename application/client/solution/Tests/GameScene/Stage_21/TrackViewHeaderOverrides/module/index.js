/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  runtime.setEntity({ id: runtime.string.of("member") })
  ui.window(
    "override-host",
    { panel: { x: runtime.number.of(100), y: runtime.number.of(100), width: runtime.number.of(180), height: runtime.number.of(130), background: "window-bg.png" } },
    [
      ui.trackView(
        "tracks",
        {
          panel: { width: 170, height: 120 },
          trackView: {
            headerLength: 20,
            headerBackground: "window-bg.png",
            columns: () => ({ 0: { length: 50, name: "A" }, 1: { length: 100, name: "B" } }),
            rows: () => ({ 0: { length: 50 }, 1: { length: 50 } }),
            overrideColumnHeaders: ({ column }) =>
              column === 1 ? { label: "Custom B", background: "member.png" } : null,
            overrideRowHeaders: ({ row }) => (row === 0 ? { label: "Row Zero" } : null),
          },
        },
        (ctx) => [
          ctx.add(
            "member",
            { x: () => 0, y: () => 0, spanX: () => 1, spanY: () => 1 },
            { background: "item.png" },
          ),
        ],
      ),
    ],
  )
}
