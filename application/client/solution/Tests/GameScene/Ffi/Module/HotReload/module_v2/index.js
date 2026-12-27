/** @type {ModuleEntrypoint} */
export default (hostApi) => {
    const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" });
 const {number, string} = hostApi.runtime;

  const node1 = hostApi.runtime.setEntity({
    id: string.of("node-1"),
    numberMap: { "key": number.of(0) },
  });

  // New in v2: an extra entity...
  const node2 = hostApi.runtime.setEntity({
    id: string.of("node-2"),
    numberMap: { "x": number.of(1), "y": number.of(1) },
  });

  // ...and a container holding both entities.
  hostApi.runtime.setEntity({
    id: string.of("grid-2"),
    entityListMap: { members: [
      node1,
      node2,
    ] },
    numberMap: { sizeX: number.of(10), sizeY: number.of(5) },
    stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
  });

  // The v2 module reoccurs every 5 units instead of every 10.
  const repeat = hostApi.runtime.setEffect({
    name: string.of("repeat"),
    reoccurAfterMs: (context, executionCount, input, output) => {
      return hostApi.runtime.maybe.of(number.of(5));
    },
    apply: (context, output) => {
      context.getMutableEntityBy({
        filters: [(e) => e.id.isContainingExactly(string.of("node-1"))],
      })
        .forEach(elementExpr => {
          elementExpr.number_map.put("key", (current) => current.map(v => v.sum(number.of(1))));
        })
    }
  });

  // New in v2: an extra action the reloaded module registers.
  hostApi.runtime.setAction({
    name: string.of("ping"),
    apply: () => {
      hostApi.runtime.log("___hot-reload ping fired___");
    }
  });

  hostApi.runtime.emitEvent(repeat, {});

  // Same panel id, new texture in v2. A still image is a single-frame
  // animation.
  const tex2 = hostApi.runtime.setAnimation(string.of("tex2"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("tex2.png") }],
    duration: number.of(1),
  });

  hostApi.ui.window("badge", {
    panel: {
      width: hostApi.runtime.number.of(60),
      height: hostApi.runtime.number.of(60),
      x: number.of(10),
      y: number.of(10),
      background: { animation: tex2, fill: { width: "stretch", height: "stretch", keepAspectRatio: true } },
    },
  }, [
    hostApi.ui.field("content", { entity: node1, map: "number", name: "key", fallback: "0" }, font),
  ]);
}