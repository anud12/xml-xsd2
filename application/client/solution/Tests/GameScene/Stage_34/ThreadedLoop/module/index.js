/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number } = hostApi.runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })

  // The selection toggle: the entity carries `selected`; the toggle action
  // emits the toggle effect (the plan's emit step queues it; RunIteration's
  // process_pending_effects fires it against the persistent sim context).
  const unit1 = hostApi.runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { selected: number.of(0) },
  })

  const toggle = hostApi.runtime.setEffect({
    name: string.of("toggle-selected"),
    prepare: (ctx, input) => input,
    apply: (ctx) => {
      ctx.getMutableEntityBy(idFilter("unit-1")).forEach((entity) => {
        entity.number_map.put("selected", (current) => current.map((v) => v.sum(number.of(1))))
      })
    },
  })

  hostApi.runtime.setAction({
    name: string.of("toggle-select"),
    apply: (ctx) => {
      ctx.emitEffect(toggle, {})
    },
  })

  // ---- the rendered selection state ----------------------------------
  // The post-dispatch evidence RENDERS: a field window bound to the
  // entity's LIVE `selected` number key (the Stage_2 EntityNumberValue
  // pattern) — the reference shows "1" once the threaded emit landed and
  // "0" while it was swallowed. No new fixture entity: the window binds
  // the unit-1 the module already carries.
  // LARGE glyphs: the viewport crop's pixel diff between "1" (landed) and
  // "0" (swallowed) must clear the 1% ViewportMatches tolerance.
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 48, color: "#FFFFFF" })
  hostApi.ui.window(
    "state-panel",
    {
      panel: {
        x: number.of(400),
        y: number.of(400),
        width: hostApi.runtime.number.of(240),
        height: hostApi.runtime.number.of(120),
      },
    },
    [
      hostApi.ui.field("selected-label", { entity: unit1, map: "number", name: "selected", fallback: "0" }, font),
    ],
  )
}