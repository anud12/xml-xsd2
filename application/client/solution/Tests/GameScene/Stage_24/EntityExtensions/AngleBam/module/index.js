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
    { id: "east", x: 1, y: 0 },
    { id: "north", x: 0, y: 1 },
    { id: "west", x: -1, y: 0 },
    { id: "south", x: 0, y: -1 },
    { id: "northeast", x: 1, y: 1 },
    { id: "northwest", x: -1, y: 1 },
    { id: "southeast", x: 1, y: -1 },
    { id: "southwest", x: -1, y: -1 },
    { id: "zero", x: 0, y: 0 },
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
