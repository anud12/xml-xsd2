/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number, maybe } = hostApi.runtime

  hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: { counter: number.of(0), "applied": number.of(0) },
  })

  // Reoccurring effect: adds 1 every tick, stops after 5 applications.
  const recurEffect = hostApi.runtime.setEffect({
    name: string.of("recur"),
    reoccurAfterMs: (context) => {
      // Guard on entity-owned state: the "applied" counter lives on the
      // entity, so the cap survives hot reload (a module-scope JS variable
      // would reset while the entity value is preserved).
      const applied = context
        .getEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        })
        .map((el) => el.number_map.get("applied").orElse(number.of(0)))
        .exactlyOne()
        .orElse(number.of(0))
      return applied
        .isLessThan(number.of(5))
        .ifTrue(() => maybe.of(number.of(1)))
        .or(() => maybe.none())
    },
    apply: (context) => {
      context
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        })
        .forEach((entity) => {
          entity.number_map.put("counter", (current) => current.map((v) => v.sum(number.of(1))))
          entity.number_map.put("applied", (current) => current.map((v) => v.sum(number.of(1))))
        })
    },
  })

  // Action-triggered effect: adds 10 each time it fires.
  const actionEffect = hostApi.runtime.setEffect({
    name: string.of("action-effect"),
    apply: (context) => {
      context
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        })
        .forEach((entity) => {
          entity.number_map.put("counter", (current) => current.map((v) => v.sum(number.of(10))))
        })
    },
  })

  // Action that triggers the action-effect.
  hostApi.runtime.setAction({
    name: string.of("action-effect"),
    apply: (context) => {
      context.emitEffect(actionEffect, {})
    },
  })

  hostApi.runtime.emitEvent(recurEffect, {})
}