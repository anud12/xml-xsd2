/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number, maybe } = hostApi.runtime

  hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: { counter: number.of(0), "applied-a": number.of(0), "applied-b": number.of(0) },
  })

  // Effect A: adds 1 every tick, stops after 5 applications.
  const effectA = hostApi.runtime.setEffect({
    name: string.of("effect-a"),
    reoccurAfterMs: (context) => {
      // Guard on entity-owned state: the "applied-a" counter lives on the
      // entity, so the cap survives hot reload (a module-scope JS variable
      // would reset while the entity value is preserved).
      const applied = context
        .getEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        })
        .map((el) => el.number_map.get("applied-a").orElse(number.of(0)))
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
          entity.number_map.put("applied-a", (current) => current.map((v) => v.sum(number.of(1))))
        })
    },
  })

  // Effect B: adds 10 every tick, stops after 5 applications.
  const effectB = hostApi.runtime.setEffect({
    name: string.of("effect-b"),
    reoccurAfterMs: (context) => {
      // Guard on the entity-owned "applied-b" counter (see effect A).
      const applied = context
        .getEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        })
        .map((el) => el.number_map.get("applied-b").orElse(number.of(0)))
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
          entity.number_map.put("counter", (current) => current.map((v) => v.sum(number.of(10))))
          entity.number_map.put("applied-b", (current) => current.map((v) => v.sum(number.of(1))))
        })
    },
  })

  hostApi.runtime.emitEvent(effectA, {})
  hostApi.runtime.emitEvent(effectB, {})
}