/** @type {ModuleEntrypoint} */
export default (host) => {
  const runtime = host.runtime
  const { string, number, maybe } = runtime
  const filter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const publish = (field) => (entity, value) => entity.number_map.put(field, () => maybe.of(value))
  const position = runtime.extensions.vector2({
    key: "position",
    initial: { x: number.of(3), y: number.of(4) },
  })
  runtime.setEntity({
    id: string.of("actor"),
  })
  const effect = runtime.setEffect({
    name: string.of("exercise"),
    apply: (ctx) => {
      ctx.getMutableEntityBy(filter("actor")).map((e) => {
        const view = e.withReadOnlyExtensions([position]).extensions.position
        e.string_map.put("setType", () => maybe.of(string.of(typeof view.set)))
        e.string_map.put("addType", () => maybe.of(string.of(typeof view.add)))
        publish("length")(e, view.length())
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
