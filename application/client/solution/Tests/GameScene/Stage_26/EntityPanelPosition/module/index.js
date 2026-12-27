/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const hero = hostApi.runtime.setEntity({
    id: string.of("panel-hero"),
    numberMap: { px: number.of(10), py: number.of(20), qx: number.of(50), qy: number.of(70) },
    stringMap: { filter_key: string.of("panel-hero") },
  })

  const bumpEffect = hostApi.runtime.setEffect({
    name: string.of("bump"),
    apply: (context) => {
      hostApi.runtime.log("bump effect apply")
      context
        .getMutableEntityBy({
          filters: [
            (e) =>
              e.string_map
                .get("filter_key")
                .map((t) => t.isContainingExactly(string.of("panel-hero")))
                .orElse(hostApi.runtime.condition.of(false)),
          ],
        })
        .exactlyOne()
        .ifPresent((entity) => {
          const cur = entity.number_map.get("px").orElse(number.of(0))
          entity.number_map.put("px", () => hostApi.runtime.maybe.of(cur.sum(number.of(15))))
        })
    },
  })

  const bumpAction = hostApi.runtime.setAction({
    name: string.of("bump"),
    apply: (context) => {
      context.emitEffect(bumpEffect, {})
    },
  })

  const titleTex = hostApi.runtime.setAnimation(string.of("stage26-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })

  // Solid-color checkerboard tiles (32x32, 8px cells), each image with its
  // own base color pair: slate light/dark for grid_bg.png (node and scene
  // backgrounds), amber light/dark for title-tex.png (the title strips), so
  // a crop never mixes up which texture painted it. Both are tiled at native
  // pixel size, keeping the references visually readable and each node's
  // placement/movement obvious.
  const gridTex = hostApi.runtime.setAnimation(string.of("stage26-grid-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("grid_bg.png") }],
    duration: number.of(1),
  })
  // Both checkerboard tiles carry 0.5 alpha so the scene behind shows
  // through. The @type {const} cast keeps the fill axes as the literal
  // "tile" (TextureFillAxis) instead of widening to string, so the shared
  // consts type-check as UiTexture when passed into panel options.
  const gridBg = {
    animation: gridTex,
    fill: /** @type {const} */ ({ width: "tile", height: "tile" }),
  }
  const titleBg = {
    animation: titleTex,
    fill: /** @type {const} */ ({ width: "tile", height: "tile" }),
  }

  // Checkerboard scene background: fills the viewport behind every node under
  // test (declared first, so every other node paints above it), so the
  // full-viewport screenshot references show absolute placement.
  hostApi.ui.window(
    "bg",
    {
      panel: { x: number.of(0), y: number.of(0), width: hostApi.runtime.number.of(1152), height: hostApi.runtime.number.of(648), background: gridBg },
    },
    [],
  )

  // (a) Static expression position: resolves once and sticks.
  hostApi.ui.window(
    "static",
    { panel: { x: number.of(300), y: number.of(300), width: hostApi.runtime.number.of(40), height: hostApi.runtime.number.of(30), background: gridBg } },
    [],
  )

  // (b) Entity-driven position: tracks the entity's number fields. The title
  // strip (a window-level option) makes the window draggable (drag-override
  // test).
  hostApi.ui.window(
    "bound",
    {
      title: { name: "Bound", background: titleBg },
      panel: {
        x: hero.number_map.get("px").orElse(number.of(0)),
        y: hero.number_map.get("py").orElse(number.of(0)),
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(30),
        background: gridBg,
      },
    },
    [],
  )

  // (c) Throwing expression falls back to the declared/default geometry;
  // a missing field falls back to the .orElse default. The throwing axis is
  // a raw expression object (not a NumberReadOnlyExpressionApi literal), so
  // it is cast for the type-checker.
  const throwingX = /** @type {any} */ ({
    get _raw() {
      throw new Error("boom")
    },
  })
  hostApi.ui.window(
    "throwing",
    {
      panel: {
        x: throwingX,
        y: hero.number_map.get("nope").orElse(number.of(9)),
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(30),
        background: gridBg,
      },
    },
    [],
  )

  // Clicking bumps the entity's px by +15 (drives (b) across ticks).
  hostApi.ui.window(
    "bump",
    {
      panel: {
        x: number.of(300),
        y: number.of(400),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(30),
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(bumpAction)
          }),
      },
    },
    [hostApi.ui.text("bump-label", "Bump")],
  )

  // (d) Entity-driven *panel* (division) position: tracks the entity's qx/qy
  // fields. A division with x/y is reparented directly under its parent
  // window and positioned against the parent's rect.
  const bumpPanelEffect = hostApi.runtime.setEffect({
    name: string.of("bump-panel"),
    apply: (context) => {
      hostApi.runtime.log("bump-panel effect apply")
      context
        .getMutableEntityBy({
          filters: [
            (e) =>
              e.string_map
                .get("filter_key")
                .map((t) => t.isContainingExactly(string.of("panel-hero")))
                .orElse(hostApi.runtime.condition.of(false)),
          ],
        })
        .exactlyOne()
        .ifPresent((entity) => {
          const cur = entity.number_map.get("qx").orElse(number.of(0))
          entity.number_map.put("qx", () => hostApi.runtime.maybe.of(cur.sum(number.of(15))))
        })
    },
  })

  const bumpPanelAction = hostApi.runtime.setAction({
    name: string.of("bump-panel"),
    apply: (context) => {
      context.emitEffect(bumpPanelEffect, {})
    },
  })

  hostApi.ui.window(
    "host-panel",
    {
      panel: { x: number.of(400), y: number.of(300), width: hostApi.runtime.number.of(140), height: hostApi.runtime.number.of(140), background: gridBg },
    },
    [
      hostApi.ui.panel(
        "bound-panel",
        {
          panel: {
            x: hero.number_map.get("qx").orElse(number.of(0)),
            y: hero.number_map.get("qy").orElse(number.of(0)),
            width: hostApi.runtime.number.of(60),
            height: hostApi.runtime.number.of(30),
            background: gridBg,
          },
        },
        [hostApi.ui.text("bound-panel-label", "Panel")],
      ),
    ],
  )

  // Clicking bumps the entity's qx by +15 (drives (d) across ticks).
  hostApi.ui.window(
    "bump-panel",
    {
      panel: {
        x: number.of(300),
        y: number.of(440),
        width: hostApi.runtime.number.of(80),
        height: hostApi.runtime.number.of(30),
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(bumpPanelAction)
          }),
      },
    },
    [hostApi.ui.text("bump-panel-label", "Bump P")],
  )
}
