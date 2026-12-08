export default (host) => {
  const runtime = host.runtime
  const { string, number, maybe } = runtime
  const filter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const publish = (field) => (entity, value) => entity.number_map.put(field, () => maybe.of(value))
  const velocity = runtime.extensions.vector2({
    key: "velocity",
    initial: { x: number.of(0), y: number.of(0) },
    state: { x: publish("velX"), y: publish("velY") },
  })
  runtime.setEntity({
    id: string.of("actor"),
    numberMap: { velX: number.of(0), velY: number.of(0) },
  })
  const button = runtime.setEntity({
    id: string.of("button"),
    numberMap: { velX: number.of(0), velY: number.of(0) },
  })
  const action = runtime.setAction({
    name: string.of("request-action"),
    apply: (ctx) =>
      ctx.args.target
        .isSameEntity(button)
        .ifTrue(() =>
          ctx
            .getEntityBy(filter("actor"))
            .map((e) =>
              e
                .withActionExtensions(ctx, [velocity])
                .extensions.velocity.requestAdd({ x: number.of(1), y: number.of(0) }),
            ),
        ),
  })
  host.ui.window("exercise", {
    panel: {
      x: 50,
      y: 50,
      width: 100,
      height: 40,
      onClick: (ctx) => ctx.emitAction(action, { target: button }),
    },
  })
}
