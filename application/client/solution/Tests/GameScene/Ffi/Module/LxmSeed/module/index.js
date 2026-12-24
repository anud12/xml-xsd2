/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string, maybe } = hostApi.runtime;

  // The LXM draw happens in the effect's apply — at COMMIT time, not inside
  // the one-shot entry (the entry only declares; values built there would be
  // structure, not results). The draw still comes from the module's seeded
  // LXM stream, so it stays reproducible for a fixed seed — same template as
  // Stage_0/Expression/NumberReadOnlyExpression/Random.
  const roll = hostApi.runtime.setEffect({
    name: string.of("roll"),
    reoccurAfterMs: () => maybe.none(),
    apply: () => {
      const value = number.random(number.of(0), number.of(1000000));
      hostApi.runtime.log("RND:" + value.toString());
    },
  });

  hostApi.runtime.emitEvent(roll, {});
};