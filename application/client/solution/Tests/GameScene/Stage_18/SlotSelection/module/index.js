/** @type {ModuleEntrypoint} */
export default ({ ui, runtime }) => {
  const { string, number } = runtime
  const ids = ["entity-a", "entity-b", "entity-c"]
  const entities = ids.map((id) =>
    runtime.setEntity({
      id: string.of(id),
      stringMap: { label: string.of(id) },
      numberMap: { touched: number.of(0) },
    }),
  )
  /** @typedef {typeof entities[number]} Entity */
  const selection = ui.setSlot("selection", {
    initial: { entity: entities[0], label: string.of("none"), stats: { count: number.of(0) } },
    setters: {
      select: (current, /** @type {Entity} */ entity) => ({
        entity,
        label: entity.string_map.get("label").orElse(string.of("none")),
        stats: { count: current.stats.count.sum(number.of(1)) },
      }),
    },
  })

  const touch = runtime.setEffect({
    name: string.of("touch-selected"),
    prepare: (_ctx, /** @type {{ entity: Entity, count: number }} */ input) => input,
    apply: (ctx, { entity: target, count }) => {
      ctx
        .getMutableEntityBy({ filters: [(entity) => entity.isSameEntity(target)] })
        .forEach((entity) =>
          entity.number_map.put("touched", () => runtime.maybe.of(number.of(count))),
        )
    },
  })
  const useSelection = runtime.setAction({
    name: string.of("use-selection"),
    apply: (ctx) => ctx.emitEffect(touch, ctx.args),
  })

  /** @returns {import("../../../../../../../module_types/ui/Ui").UiTexture} */
  const texture = (name, file) => ({
    animation: runtime.setAnimation(string.of(name), {
      frames: [{ sprite: ui.getSpritePNG(file) }],
      duration: number.of(1),
    }),
    fill: { width: "stretch", height: "stretch" },
  })
  const idle = texture("entity-idle", "idle.png")
  const selected = texture("entity-selected", "selected.png")

  entities.forEach((entity, index) => {
    ui.window(
      `select-${ids[index]}`,
      {
        panel: {
          x: number.of(20 + index * 120),
          y: number.of(50),
          width: runtime.number.of(100),
          height: runtime.number.of(80),
          background: () =>
            selection.state.stats.count
              .isGreaterThan(number.of(0))
              .ifTrue(() =>
                selection.state.entity
                  .isSameEntity(entity)
                  .ifTrue(() => selected)
                  .or(() => idle),
              )
              .or(() => idle),
          onInputWhileHovered: (ctx) =>
            ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
              ctx.emitSetter(selection.setters.select, entity)
            }),
        },
      },
      [],
    )
  })

  ui.window(
    "use-selection",
    {
      panel: {
        x: number.of(20),
        y: number.of(130),
        width: runtime.number.of(160),
        height: runtime.number.of(80),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            selection.state.stats.count.isGreaterThan(number.of(0)).ifTrue(() => {
              ctx.emitAction(useSelection, {
                entity: selection.state.entity,
                count: selection.state.stats.count,
              })
              return selection.state.stats.count
            })
          })
        },
      },
    },
    [ui.field("selected-entity", { value: selection.state.label })],
  )
}
