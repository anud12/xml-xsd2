/** @type {ModuleEntrypoint} */
export default (host) => {
  const runtime = host.runtime
  const { string, number, maybe } = runtime
  const byId = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const publish = (entity, field, value) => entity.number_map.put(field, () => maybe.of(value))
  const position = runtime.extensions.vector2({
    key: "position",
    initial: { x: number.of(0), y: number.of(0) },
  })
  const vectors = [
    { id: "three_four", x: 3, y: 4 },
    { id: "northeast", x: 1, y: 1 },
  ]
  for (const { id } of vectors) runtime.setEntity({ id: string.of(id) })
  const effect = runtime.setEffect({
    name: string.of("exercise"),
    apply: (ctx) => {
      for (const { id, x, y } of vectors) {
        ctx.getMutableEntityBy(byId(id)).map((e) => {
          const mutable = e.withEffectExtensions(ctx, [position]).extensions.position
          mutable.setCoordinates({ x: number.of(x), y: number.of(y) })
          const view = e.withReadOnlyExtensions([position]).extensions.position
          publish(e, "bam", view.angleBinaryMeasurement())
          publish(e, "deg", view.angleDegree())
          publish(e, "deg2", view.angleDegree(2))
          publish(e, "deg13", view.angleDegree(13))
        })
      }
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
