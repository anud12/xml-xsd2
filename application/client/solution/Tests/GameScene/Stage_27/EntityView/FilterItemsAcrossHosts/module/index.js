/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, condition, maybe } = runtime

  // Two units (hp > 0) and one shrub (no hp): only the units match the view
  // filter, so the shrub never materializes an item.
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(1), y: number.of(1), hp: number.of(2) },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(4), y: number.of(2), hp: number.of(1) },
  })
  runtime.setEntity({
    id: string.of("shrub"),
    numberMap: { x: number.of(2), y: number.of(2) },
  })

  // The view's single FilterArg, evaluated per entity per tick: hp > 0.
  const alive = {
    filters: [
      (e) =>
        e.number_map
          .get(string.of("hp"))
          .map((v) => v.isGreaterThan(number.of(0)))
          .orElse(condition.of(false)),
    ],
  }

  // Selection lives in a UI SLOT (the Stage_25 pattern): the item's onInputWhileHovered
  // writes it; the probe field binds the label.
  const selection = hostApi.ui.setSlot("selection", {
    initial: { unit: unit1, id: string.of("unit-1"), label: string.of("unit-1") },
    setters: {
      select: (current, unit, id) => ({ unit: unit, id: string.of(id), label: string.of(id) }),
    },
  })

  // Kill/revive toggle for unit-1: the bump window's onInputWhileHovered emits this,
  // flipping unit-1's hp between 2 and 0, so the filter (and therefore the
  // view's items) flip live across ticks.
  const toggle = runtime.setEffect({
    name: string.of("toggle-unit-1"),
    apply: (ctx) => {
      ctx
        .getMutableEntityBy({ filters: [(e) => e.id.isContainingExactly(string.of("unit-1"))] })
        .forEach((u) => {
          const cur = u.number_map.get("hp").orElse(number.of(0))
          u.number_map.put("hp", () =>
            cur
              .isGreaterThan(number.of(0))
              .ifTrue(() => maybe.of(number.of(0)))
              .or(() => maybe.of(number.of(2))),
          )
        })
    },
  })
  const toggleAction = runtime.setAction({
    name: string.of("toggle-unit-1-action"),
    apply: (ctx) => {
      ctx.emitEffect(toggle, {})
    },
  })

  // Textures: the field's teal checkerboard, the purple checkerboard (probe,
  // minimap, bump), and per-unit sprites (plain + white-ring selected).
  const fieldBgTex = runtime.setAnimation(string.of("ev-field-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("field_bg.png") }],
    duration: number.of(1),
  })
  const purpleTex = runtime.setAnimation(string.of("ev-purple-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("probe_bg.png") }],
    duration: number.of(1),
  })
  const unit1Tex = runtime.setAnimation(string.of("ev-unit-1"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit1.png") }],
    duration: number.of(1),
  })
  const unit2Tex = runtime.setAnimation(string.of("ev-unit-2"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit2.png") }],
    duration: number.of(1),
  })
  const unit1SelTex = runtime.setAnimation(string.of("ev-unit-1-sel"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit1-sel.png") }],
    duration: number.of(1),
  })
  const unit2SelTex = runtime.setAnimation(string.of("ev-unit-2-sel"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit2-sel.png") }],
    duration: number.of(1),
  })

  // Per-unit sprite descriptor; the render looks entries up by entity id.
  const sprites = {
    "unit-1": { handle: unit1, sprite: unit1Tex, selected: unit1SelTex },
    "unit-2": { handle: unit2, sprite: unit2Tex, selected: unit2SelTex },
  }

  // The entity view: one 30x30 window per matched entity, positioned at
  // (x*40 + 5, y*40 + 5) INSIDE whatever host it is embedded in. The item's
  // onInputWhileHovered writes the selection slot; the background swaps to the ringed
  // sprite while this unit is the slot's selection.
  const roster = hostApi.ui.entityView("roster", { filter: alive }, (entity) => {
    const id = String(entity.id)
    const d = sprites[id]
    const x = Number("" + entity.number_map.get(string.of("x")).orElse(number.of(0)))
    const y = Number("" + entity.number_map.get(string.of("y")).orElse(number.of(0)))
    return [
      hostApi.ui.window(
        id + "-win",
        {
          panel: {
            width: hostApi.runtime.number.of(30),
            height: hostApi.runtime.number.of(30),
            x: number.of(x * 40 + 5),
            y: number.of(y * 40 + 5),
            background: () =>
              selection.state.unit
                .isSameEntity(entity)
                .ifTrue(() => d.selected)
                .or(() => d.sprite),
            onInputWhileHovered: (ctx) =>
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitSetter(selection.setters.select, entity, id)
              }),
          },
        },
        [],
      ),
    ]
  })

  // BOTH hosts embed the SAME handle: "field" (site 0) gets the render's
  // base items; "minimap" (site 1) gets the per-site clones (@1 suffix).
  hostApi.ui.window(
    "field",
    {
      panel: {
        width: hostApi.runtime.number.of(270),
        height: hostApi.runtime.number.of(270),
        x: number.of(300),
        y: number.of(60),
        background: {
          animation: fieldBgTex,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: false },
        },
      },
    },
    [roster],
  )

  hostApi.ui.window(
    "minimap",
    {
      panel: {
        width: hostApi.runtime.number.of(160),
        height: hostApi.runtime.number.of(160),
        x: number.of(20),
        y: number.of(420),
        background: { animation: purpleTex, fill: { width: "tile", height: "tile" } },
      },
    },
    [roster],
  )

  // Bump window: its onInputWhileHovered emits the kill/revive toggle.
  hostApi.ui.window(
    "bump",
    {
      panel: {
        width: hostApi.runtime.number.of(90),
        height: hostApi.runtime.number.of(40),
        x: number.of(220),
        y: number.of(420),
        background: { animation: purpleTex, fill: { width: "tile", height: "tile" } },
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(toggleAction, {})
          }),
      },
    },
    [],
  )

  // PROBE: fixed-position window with the purple checkerboard; the bound
  // fields make the capture reflect the selection label and both units'
  // live x/y.
  const row = (id, children) =>
    hostApi.ui.panel(id + "-row", { panel: { layout: "row" } }, children)
  hostApi.ui.window(
    "probe",
    {
      panel: {
        width: hostApi.runtime.number.of(260),
        height: hostApi.runtime.number.of(160),
        x: number.of(620),
        y: number.of(60),
        layout: "column",
        background: { animation: purpleTex, fill: { width: "tile", height: "tile" } },
      },
    },
    [
      row("sel", [
        hostApi.ui.text("sel-label", "sel: "),
        hostApi.ui.field("sel", { value: selection.state.label }),
      ]),
      row("u1", [
        hostApi.ui.text("u1-label", "u1: "),
        hostApi.ui.field("u1x", { entity: unit1, map: "number", name: "x", fallback: "0" }),
        hostApi.ui.text("u1-sep", ", "),
        hostApi.ui.field("u1y", { entity: unit1, map: "number", name: "y", fallback: "0" }),
      ]),
      row("u2", [
        hostApi.ui.text("u2-label", "u2: "),
        hostApi.ui.field("u2x", { entity: unit2, map: "number", name: "x", fallback: "0" }),
        hostApi.ui.text("u2-sep", ", "),
        hostApi.ui.field("u2y", { entity: unit2, map: "number", name: "y", fallback: "0" }),
      ]),
    ],
  )
}
