/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number, maybe, numberBlueprint: nb, entityBlueprint: eg } = hostApi.runtime

  // A range blueprint: the closed integer interval [1, 10] — STRUCTURE. The
  // probes (generateValue()/isGeneratedBy() calls and their LXM draws) are
  // deferred to the probe effect's commit-time apply below.
  const r = nb.range(1, 10)

  // A two-piece union: [1,3] and [5,7]; 4 is a gap between the pieces.
  const two = nb.oneOf(() => [nb.range(1, 3), nb.range(5, 7)])

  // A number blueprint plugged into an entity's numberMap field: "code" is
  // generated from the [1,10] range, "kind" is the fixed literal 0.
  const gen = eg.oneOf(() => [
    { textMap: { tag: string.of("n") }, numberMap: { code: r, kind: number.of(0) } },
  ])

  // The probe entity carries placeholder values; the effect fills them.
  hostApi.runtime.setEntity({
    id: string.of("probe"),
    numberMap: { rangeVal: number.of(-1), code: number.of(-999) },
    stringMap: {
      present: string.of("0"),
      inRange: string.of("0"),
      twoPieces: string.of("0"),
      gap: string.of("0"),
      inP1: string.of("0"),
      inP2: string.of("0"),
      codeInRange: string.of("0"),
      kindZero: string.of("0"),
      sampleMember: string.of("0"),
    },
  })

  // One-shot probe effect: evaluates the blueprints at COMMIT time and writes
  // the results to the probe entity (never during the one-shot entry). The
  // seeded LXM stream keeps the draws reproducible across installs.
  const probe = hostApi.runtime.setEffect({
    name: string.of("nb-probe"),
    prepare: () => ({ value: true }),
    reoccurAfterMs: () => maybe.none(),
    apply: (ctx) => {
      ctx
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("probe"))],
        })
        .forEach((entity) => {
          const put = (key, value) => entity.string_map.put(key, () => maybe.of(string.of(value)))
          const flag = (cond) => cond.ifTrue(() => "1").or(() => "0")

          // generateValue() on a non-empty range is present, and yields a
          // value in range.
          let present = "0"
          r.generateValue().isPresent().ifTrue(() => { present = "1" })
          put("present", present)

          const rv = r.generateValue().orElse(number.of(-1))
          entity.number_map.put("rangeVal", () => maybe.of(rv))
          put("inRange", flag(rv.isGreaterOrEqualTo(number.of(1)).and(rv.isLessOrEqualTo(number.of(10)))))

          // [1,3] and [5,7] stay two pieces; 4 (a gap) is not a member, 2
          // and 6 are.
          put("twoPieces", String(two.pieces().length))
          put("gap", flag(two.isGeneratedBy(4)))
          put("inP1", flag(two.isGeneratedBy(2)))
          put("inP2", flag(two.isGeneratedBy(6)))

          // "code" is generated from the [1,10] range and "kind" is the
          // fixed 0; the instantiated entity is a member of its own language.
          const sample = gen.generateValue()
          const codeW = sample.number_map.get("code").orElse(number.of(-999))
          const kindW = sample.number_map.get("kind").orElse(number.of(0))
          entity.number_map.put("code", () => maybe.of(codeW))
          put("codeInRange", flag(codeW.isGreaterOrEqualTo(number.of(1)).and(codeW.isLessOrEqualTo(number.of(10)))))
          put("kindZero", flag(kindW.isEqualTo(number.of(0))))
          let sampleMember = "0"
          gen.isGeneratedBy(sample).ifTrue(() => { sampleMember = "1" })
          put("sampleMember", sampleMember)
        })
    },
  })
  hostApi.runtime.emitEvent(probe, {})
}