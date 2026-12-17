/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime;

  // The "pool" container starts empty. A reoccurring tick effect reads the
  // pool's live member count and, while below the cap (3), creates a fresh
  // item entity (monotonic id) and adds it to the pool.
  const genKey = "spawnGen";
  const maxCount = number.of(3);
  const one = number.of(1);
  const zero = number.of(0);

  hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: { [genKey]: number.of(0) },
  });

  hostApi.runtime.setEntity({
    id: string.of("pool"),
    entityListMap: { members: [] },
  });

  const tick = hostApi.runtime.setEffect({
    name: string.of("top-up-tick"),
    reoccurAfterMs: () => hostApi.runtime.maybe.of(number.of(10)),
    apply: (context) => {
      let poolCount = context.getMutableEntityBy({
        filters: [(c) => c.id.isContainingExactly(string.of("pool"))],
      }).map((container) => container.members("members").count())
        .exactlyOne()
        .orElse(number.of(0));

      poolCount.isLessThan(maxCount).ifTrue((count) => {
        context.getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        }).forEach((game) => {
          const gen = game.number_map.get(genKey).orElse(zero);
          const next = gen.sum(one);
          const item = hostApi.runtime.setEntity({
            id: next.toStringExpression(),
            numberMap: { weight: number.of(5) },
            stringMap: { name: string.of("Item") },
          });
          context.createEntity(item);
          context.getMutableEntityBy({
            filters: [(c) => c.id.isContainingExactly(string.of("pool"))],
          }).forEach((container) => container.addMember("members", item));
          game.number_map.put(genKey, () => hostApi.runtime.maybe.of(next));
        });
        return hostApi.runtime.condition.of(true);
      }).or(() => hostApi.runtime.condition.of(false));
    },
  });

  hostApi.runtime.emitEvent(tick, {});
}