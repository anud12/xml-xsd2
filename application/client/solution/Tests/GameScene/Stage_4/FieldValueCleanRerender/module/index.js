/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime;
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" });

  // The "game" entity carries a "property" number bound to a single `field`.
  // A reoccurring tick subtracts 10 every 10ms, so the bound label is
  // re-rendered over and over; the label must always show exactly the current
  // value (never an accumulation of every value it has shown).
  const game = hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: { property: number.of(1000) },
  });

  const tick = hostApi.runtime.setEffect({
    name: string.of("property-tick"),
    reoccurAfterMs: () => hostApi.runtime.maybe.of(number.of(10)),
    apply: (context) => {
      context.getMutableEntityBy({
        filters: [(e) => e.id.isContainingExactly(string.of("game"))],
      }).forEach((entity) => {
        entity.number_map.put("property", (current) => current.map(v => v.sum(number.of(-10))));
      });
    },
  });
  hostApi.runtime.emitEvent(tick, {});

  hostApi.ui.window("value-window", {
    panel: { x: number.of(100), y: number.of(100), width: hostApi.runtime.number.of(120), height: hostApi.runtime.number.of(40) },
  }, [
    hostApi.ui.field("value-field", { entity: game, map: "number", name: "property", fallback: "0" }, font),
  ]);
}