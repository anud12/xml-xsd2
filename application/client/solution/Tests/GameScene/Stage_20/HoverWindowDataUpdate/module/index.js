/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const titleTex = hostApi.runtime.setAnimation(string.of("stage20-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("title-tex.png") }],
    duration: number.of(1),
  })

  // The armed flag lives on an entity (written by the click path below), so
  // it survives hot reload and every reader re-resolves it from live data —
  // no module-scope variable, no mutation of the declared panel structure.
  const state = hostApi.runtime.setEntity({
    id: string.of("stage20-state"),
    numberMap: { armed: number.of(0) },
  })

  // Commit-time effect: flips the entity's armed flag (expression toggle,
  // no if/ternary). The action context has no mutable entity surface, so the
  // click path routes through an emitted effect (same pattern as
  // Stage_4/ConcurrentEffects module_action).
  const toggleEffect = hostApi.runtime.setEffect({
    name: string.of("toggle-armed-effect"),
    apply: (context) => {
      context
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("stage20-state"))],
        })
        .forEach((entity) => {
          entity.number_map.put("armed", (current) =>
            current.map((v) =>
              v
                .isEqualTo(number.of(0))
                .ifTrue(() => number.of(1))
                .or(() => number.of(0)),
            ),
          )
        })
    },
  })

  // Action: the click's event callback emits this; it only forwards to the
  // effect — the entity write happens in the effect's commit-time apply.
  const toggleAction = hostApi.runtime.setAction({
    name: string.of("toggle-armed"),
    apply: (context) => {
      context.emitEffect(toggleEffect, {})
    },
  })

  const panel = {
    x: 100,
    y: 100,
    width: 120,
    // Live height derived from the entity: the per-tick UI snapshot
    // re-resolves it (100 + armed), so the click-driven armed flip changes
    // the serialized geometry — which is what triggers the hover recheck —
    // without mutating anything after declaration.
    get height() {
      return state.number_map.get("armed").orElse(number.of(0)).sum(number.of(100))
    },
    onHover: {
      // Per-event lambda: reads the armed flag from the entity through the
      // expression surface and returns the tooltip window only while armed.
      window: () =>
        state.number_map
          .get("armed")
          .orElse(number.of(0))
          .isNotEqualTo(number.of(0))
          .ifTrue(() => ({
            options: {
              title: {
                name: "Tooltip",
                background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } },
              },
              panel: {
                width: hostApi.runtime.number.of(60),
                height: hostApi.runtime.number.of(40),
                position: { cursor: { offset: { x: 12, y: 12 } } },
              },
            },
            children: [hostApi.ui.text("tooltip-label", "Visible")],
          }))
          .or(() => null),
    },
  }
  hostApi.ui.window("source", { panel }, [hostApi.ui.text("source-label", "Source")])
  hostApi.ui.window(
    "toggle",
    {
      panel: {
        x: number.of(300),
        y: number.of(100),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(40),
        // Event callback: only emits the action; the entity write happens in
        // the action's commit-time apply.
        onInputWhileHovered: (ctx) =>
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(toggleAction, {})
          }),
      },
    },
    [hostApi.ui.text("toggle-label", "Toggle")],
  )
}
