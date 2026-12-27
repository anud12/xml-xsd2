/** @type {ModuleEntrypoint} */
export default (host) => {
  const runtime = host.runtime
  const { string, number, maybe } = runtime
  const filter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const publish = (field) => (entity, value) => entity.number_map.put(field, () => maybe.of(value))
  const position = runtime.extensions.vector2({
    key: "position",
    initial: { x: number.of(0), y: number.of(0) },
    state: { x: publish("worldX"), y: publish("worldY") },
  })
  runtime.setEntity({ id: string.of("actor") })
  const effect = runtime.setEffect({
    name: string.of("exercise"),
    apply: (ctx) => {
      ctx.getMutableEntityBy(filter("actor")).map((e) => {
        const view = e.withEffectExtensions(ctx, [position]).extensions.position
        view.setCoordinates({ x: number.of(2.9), y: number.of(-1.5) })
        publish("addX")(e, view.get().x)
        publish("addY")(e, view.get().y)
        view.setCoordinates({ x: number.of(4.9), y: number.of(-4.9) })
        publish("setX")(e, view.get().x)
        publish("setY")(e, view.get().y)
        // sqrt(16 + 16) = 5.656...; truncation gives 5.
        publish("length")(e, view.length())
        // The point truncates to (1, 0): sqrt(3*3 + (-4)*(-4)) = 5.
        publish("distance")(e, view.distanceTo({ x: number.of(1.9), y: number.of(0) }))
        view.setCoordinates({ x: number.of(1), y: number.of(1) })
        // sqrt(2) truncates to 1.
        publish("unitLength")(e, view.length())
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
