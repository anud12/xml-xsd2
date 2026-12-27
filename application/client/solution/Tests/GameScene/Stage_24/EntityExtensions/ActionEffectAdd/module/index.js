/** @type {ModuleEntrypoint} */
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
  const actor = runtime.setEntity({
    id: string.of("actor"),
    numberMap: { velX: number.of(0), velY: number.of(0) },
  })
  const button = runtime.setEntity({
    id: string.of("button"),
    numberMap: { velX: number.of(0), velY: number.of(0) },
  })
  // The effect performs the deferred velocity write: it reads the actor's
  // current vector and sets the incremented pair. (Actions only emit effects;
  // mutation happens here, in the effect phase.)
  const effect = runtime.setEffect({
    name: string.of("velocity-add"),
    apply: (ctx) =>
      ctx.getMutableEntityBy(filter("actor")).forEach((e) => {
        const current = e.withReadOnlyExtensions([velocity]).extensions.velocity.get()
        e.withEffectExtensions(ctx, [velocity]).extensions.velocity.setCoordinates({
          x: current.x.sum(number.of(1)),
          y: current.y.sum(number.of(0)),
        })
      }),
  })
  const action = runtime.setAction({
    name: string.of("request-action"),
    apply: (ctx) => ctx.args.target.isSameEntity(button).ifTrue(() => ctx.emitEffect(effect, {})),
  })
  host.ui.window("exercise", {
    panel: {
      x: number.of(50),
      y: number.of(50),
      width: runtime.number.of(100),
      height: runtime.number.of(40),
      onInputWhileHovered: (ctx) =>
        ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
          ctx.emitAction(action, { target: button })
        }),
    },
  })

  // Dedicated screenshot assertion window ("probe"): fixed position/size so
  // the C#-side crop is deterministic; the 0.5-alpha checkerboard background
  // makes the window visibly distinct in the capture; the bound fields make
  // the capture reflect the live velocity state of both entities (the effect
  // writes only the actor's velocity, so the button's fields stay at 0).
  const probeBg = runtime.setAnimation(string.of("probe-bg"), {
    frames: [{ sprite: host.ui.getSpritePNG("probe_bg.png") }],
    duration: number.of(1),
  })
  host.ui.window(
    "probe",
    {
      panel: {
        width: runtime.number.of(200),
        height: runtime.number.of(100),
        x: number.of(300),
        y: number.of(300),
        background: { animation: probeBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      host.ui.field("probe-actor-x", { entity: actor, map: "number", name: "velX", fallback: "0" }),
      host.ui.field("probe-actor-y", { entity: actor, map: "number", name: "velY", fallback: "0" }),
      host.ui.field("probe-button-x", {
        entity: button,
        map: "number",
        name: "velX",
        fallback: "0",
      }),
      host.ui.field("probe-button-y", {
        entity: button,
        map: "number",
        name: "velY",
        fallback: "0",
      }),
    ],
  )
}
