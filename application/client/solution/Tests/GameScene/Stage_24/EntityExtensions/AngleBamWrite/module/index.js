/** @type {ModuleEntrypoint} */
export default (host) => {
  const runtime = host.runtime
  const { string, number, maybe } = runtime
  const byId = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const publish = (entity, field, value) => entity.number_map.put(field, () => maybe.of(value))
  const position = runtime.extensions.vector2({
    key: "position",
    initial: { x: number.of(0), y: number.of(0) },
    state: {
      x: (entity, value) => publish(entity, "cbx", value),
      y: (entity, value) => publish(entity, "cby", value),
    },
  })
  const cases = [
    { id: "bam_quarter", bam: 16384, length: 5 },
    { id: "bam_diag", bam: 8192, length: 10 },
    { id: "deg_down", degrees: 270, length: 3 },
    { id: "deg_left", degrees: 180, length: 4 },
    { id: "deg_diag", degrees: 45, length: 10 },
    { id: "same_value", bam: 16384, length: 6 },
    { id: "callback", degrees: 270, length: 3 },
  ]
  for (const { id } of cases) runtime.setEntity({ id: string.of(id) })
  const effect = runtime.setEffect({
    name: string.of("exercise"),
    apply: (ctx) => {
      for (const test of cases) {
        ctx.getMutableEntityBy(byId(test.id)).map((e) => {
          const mutable = e.withEffectExtensions(ctx, [position]).extensions.position
          if (test.id === "same_value") {
            mutable.setAngleDegrees(number.of(90), number.of(6))
            mutable.setCoordinates({ x: number.of(2), y: number.of(2) })
          }
          if (test.bam !== undefined)
            mutable.setAngleBinaryMeasurement(number.of(test.bam), number.of(test.length))
          if (test.degrees !== undefined)
            mutable.setAngleDegrees(number.of(test.degrees), number.of(test.length))
          const view = e.withReadOnlyExtensions([position]).extensions.position
          publish(e, "bam", view.angleBinaryMeasurement())
          publish(e, "deg", view.angleDegree())
          const components = view.get()
          publish(e, "x", components.x)
          publish(e, "y", components.y)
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
