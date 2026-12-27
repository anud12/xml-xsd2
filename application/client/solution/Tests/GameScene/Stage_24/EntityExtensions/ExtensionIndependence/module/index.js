/** @type {ModuleEntrypoint} */
export default (host) => {
  const runtime = host.runtime
  const { string, number, maybe } = runtime
  const filter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const publish = (field) => (entity, value) => entity.number_map.put(field, () => maybe.of(value))
  const position = runtime.extensions.vector2({
    key: "position",
    initial: { x: number.of(10), y: number.of(20) },
    state: { x: publish("worldX"), y: publish("worldY") },
  })
  const velocity = runtime.extensions.vector2({
    key: "velocity",
    initial: { x: number.of(0), y: number.of(0) },
    state: { x: publish("velX"), y: publish("velY") },
  })
  runtime.setEntity({
    id: string.of("actor"),
    numberMap: {
      worldX: number.of(0),
      worldY: number.of(0),
      velX: number.of(0),
      velY: number.of(0),
    },
  })
  const effect = runtime.setEffect({
    name: string.of("exercise"),
    apply: (ctx) => {
      ctx.getMutableEntityBy(filter("actor")).map((e) => {
        e.withEffectExtensions(ctx, [position]).extensions.position.setCoordinates({
          x: number.of(13),
          y: number.of(24),
        })
        e.withEffectExtensions(ctx, [velocity]).extensions.velocity.setCoordinates({
          x: number.of(1),
          y: number.of(0),
        })
      })
    },
  })
  const action = runtime.setAction({
    name: string.of("exercise-action"),
    apply: (ctx) => ctx.emitEffect(effect, {}),
  })
  host.ui.window("exercise", {
    panel: {
      x: number.of(50),
      y: number.of(50),
      width: runtime.number.of(100),
      height: runtime.number.of(40),
      onInputWhileHovered: (ctx) =>
        ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
          ctx.emitAction(action)
        }),
    },
  })
}
