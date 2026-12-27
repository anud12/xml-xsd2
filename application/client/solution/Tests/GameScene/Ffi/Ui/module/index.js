/** @type {ModuleEntrypoint} */
export default (hostApi) => {
    const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" });
  const { number, string } = hostApi.runtime;
  const hero = hostApi.runtime.setEntity({
    id: string.of("hero"),
    numberMap: { hp: number.of(7), max: number.of(10) },
  });
  hostApi.ui.window("slab-win", { panel: { width: hostApi.runtime.number.of(200), height: hostApi.runtime.number.of(100) }, camera: { pan: true, zoom: "pointerAnchor", limit: { overscroll: "allowOutside", offset: 0 } } }, [
    hostApi.ui.text("slab-text", "slab", font),
    hostApi.ui.field("slab-field", {
      entity: hero,
      map: "number",
      name: "hp",
      fallback: "n/a"
    }, font)
  ]);
  // Still images are single-frame animations.
  const fill = hostApi.runtime.setAnimation(string.of("fill"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("art/fill.png") }],
    duration: number.of(1),
  });
  const track = hostApi.runtime.setAnimation(string.of("track"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("art/track.png") }],
    duration: number.of(1),
  });
  /** @type {{width: "tile" | "stretch", height: "tile" | "stretch"}} */
  const hFill = { width: "tile", height: "stretch" };
  hostApi.ui.window("slab-progress-win", {
    panel: {},
  }, [
    hostApi.ui.progress("slab-progress", {
      panel: { x: number.of(0), y: number.of(0)},
      progress: {
        fill: { animation: fill, fill: hFill },
        track: { animation: track, fill: hFill },
        orientation: "horizontal",
        entity: hero,
        value: (entity) => entity.number_map.get("hp").orElse(number.of(0)),
        max: (entity) => entity.number_map.get("max").orElse(number.of(1))
      }
    }),
  ]);
};