import { HostApi } from "module_types/HostApi";

export type EcocideTextures = {
  borderTex: ReturnType<HostApi["runtime"]["setAnimation"]>;
  titleTex: ReturnType<HostApi["runtime"]["setAnimation"]>;
  titleStrip: ReturnType<HostApi["runtime"]["setAnimation"]>;
  commandFrame: ReturnType<HostApi["runtime"]["setAnimation"]>;
  buttonFace: ReturnType<HostApi["runtime"]["setAnimation"]>;
  portrait: ReturnType<HostApi["runtime"]["setAnimation"]>;
  yard: ReturnType<HostApi["runtime"]["setAnimation"]>;
  mapCell: ReturnType<HostApi["runtime"]["setAnimation"]>;
  resource: ReturnType<HostApi["runtime"]["setAnimation"]>;
  ring: ReturnType<HostApi["runtime"]["setAnimation"]>;
  extractor: ReturnType<HostApi["runtime"]["setAnimation"]>;
  selectionCircle: ReturnType<HostApi["runtime"]["setAnimation"]>;
};

// ─── Textures ──────────────────────────────────────────────────────────────

// Registers every animation (single-frame sprites) the module's views use.
export const createTexturesModule = (hostApi: HostApi): EcocideTextures => {
  const { number, string } = hostApi.runtime;

  const borderTex = hostApi.runtime.setAnimation(string.of("ecocide-border-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
    duration: number.of(1),
  });
  const titleTex = hostApi.runtime.setAnimation(string.of("ecocide-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
    duration: number.of(1),
  });
  // The command-panel title banner (64x20 RGB strip, stretched across the
  // window's title strip) and the nine-patch command frame (48x48, 8px
  // border band — the window declares panel.border width 8 over it) and
  // the raised button face (64x20) every command-panel button paints.
  // Contract with the art agent: res/assets/title-strip.png,
  // res/assets/command-frame.png, res/assets/button.png.
  const titleStrip = hostApi.runtime.setAnimation(string.of("ecocide-title-strip"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/title-strip.png") }],
    duration: number.of(1),
  });
  const commandFrame = hostApi.runtime.setAnimation(string.of("ecocide-command-frame"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/command-frame.png") }],
    duration: number.of(1),
  });
  const buttonFace = hostApi.runtime.setAnimation(string.of("ecocide-button-face"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/button.png") }],
    duration: number.of(1),
  });
  const portrait = hostApi.runtime.setAnimation(string.of("ecocide-mcv-portrait"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/mcv-portrait.png") }],
    duration: number.of(1),
    loop: true,
  });
  // The deployed Construction Yard marker graphic (distinct from the MCV).
  const yard = hostApi.runtime.setAnimation(string.of("ecocide-yard"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/yard.png") }],
    duration: number.of(1),
    loop: true,
  });
  const mapCell = hostApi.runtime.setAnimation(string.of("ecocide-map-cell"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/map-cell.png") }],
    duration: number.of(1),
    loop: true,
  });
  // The gold-ore resource-patch marker graphic.
  const resource = hostApi.runtime.setAnimation(string.of("ecocide-resource"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/resource.png") }],
    duration: number.of(1),
    loop: true,
  });

  // The selection ring: a hollow circle whose STROKE carries the 0.3 opacity
  // (alpha 76/255 baked into assets/ring.png — the panel options expose no
  // opacity channel), stretched over the sized ring panel by ringView.ts.
  const ring = hostApi.runtime.setAnimation(string.of("ecocide-ring"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/ring.png") }],
    duration: number.of(1),
    loop: true,
  });
  // The built-extractor marker graphic: the resource patch with a derrick
  // silhouette (assets/extractor.png, RGB like resource.png) — the marker
  // view swaps a patch's panel to this sprite once extractor > 0.
  const extractor = hostApi.runtime.setAnimation(string.of("ecocide-extractor"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/extractor.png") }],
    duration: number.of(1),
    loop: true,
  });
  // The selection highlight: a blue ring on TRANSPARENT ground (64x64 RGBA —
  // the interior and exterior carry no pixels), stretched over the sized
  // selection-circle child panel. Unlike the logistic ring (which bakes a
  // stroke opacity), the highlight is a solid overlay on the marker, so the
  // sprite carries its own alpha and the panel paints it fill-stretch.
  const selectionCircle = hostApi.runtime.setAnimation(string.of("ecocide-selection-circle"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("assets/selection-circle.png") }],
    duration: number.of(1),
    loop: true,
  });

  return { borderTex, titleTex, titleStrip, commandFrame, buttonFace, portrait, yard, mapCell, resource, ring, extractor, selectionCircle };
};