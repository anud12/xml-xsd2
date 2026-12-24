/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, maybe, stringBlueprint: sg } = hostApi.runtime

  // A "person name" grammar: <first> + " " + <last>. Each part draws from two
  // alternatives, so the composed language is their ordered product. The
  // blueprint handles are STRUCTURE: every generateValue()/isGeneratedBy()
  // call (and hence every LXM draw and membership result) is deferred to the
  // probe effect's commit-time apply below — the entry only declares.
  const first = sg.oneOf(() => [string.of("Al"), string.of("Bo")])
  const last = sg.oneOf(() => [string.of("Smith"), string.of("Jones")])

  // The probe entity carries placeholder values; the effect fills them.
  hostApi.runtime.setEntity({
    id: string.of("sg"),
    stringMap: {
      alSmith: string.of("0"),
      alJones: string.of("0"),
      boSmith: string.of("0"),
      boJones: string.of("0"),
      substring: string.of("0"),
      prefix: string.of("0"),
      notInVocab: string.of("0"),
      caseSensitive: string.of("0"),
      present: string.of("0"),
      emptyAbsent: string.of("0"),
      sampleIsMember: string.of("0"),
      genName: string.of(""),
      genFirst: string.of(""),
      genConcat: string.of(""),
      genFallback: string.of("FALLBACK"),
      genNameIsMember: string.of("0"),
      genFirstIsMember: string.of("0"),
      genConcatIsMember: string.of("0"),
    },
  })

  // One-shot probe effect: computes the membership probes and the generated
  // samples at COMMIT time (the apply body), so the assertions observe
  // results rather than values baked during the one-shot entry. The seeded
  // LXM stream still makes the picks reproducible across installs.
  const probe = hostApi.runtime.setEffect({
    name: string.of("sg-probe"),
    prepare: () => ({ value: true }),
    reoccurAfterMs: () => maybe.none(),
    apply: (ctx) => {
      ctx
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("sg"))],
        })
        .forEach((entity) => {
          const put = (key, value) => entity.string_map.put(key, () => maybe.of(string.of(value)))

          // Full-match membership probe -> "1"/"0". The captured flag is a
          // local of this commit-time body, not module state.
          const memberFlag = (grammar, candidate) => {
            let v = "0"
            grammar.isGeneratedBy(candidate).ifTrue(() => { v = "1" })
            return v
          }

          // The composed name grammar (its draws happen here, at commit time).
          const name = sg.concat([first.generateValue(), string.of(" "), last.generateValue()])

          // <first> x <last> is an ordered product: every combination is a member.
          put("alSmith", memberFlag(name, string.of("Al Smith")))
          put("alJones", memberFlag(name, string.of("Al Jones")))
          put("boSmith", memberFlag(name, string.of("Bo Smith")))
          put("boJones", memberFlag(name, string.of("Bo Jones")))

          // isGeneratedBy is full-match membership: not a substring/prefix
          // test, case-sensitive, and rejects out-of-vocabulary strings.
          put("substring", memberFlag(name, string.of("Smith")))
          put("prefix", memberFlag(name, string.of("Bo Jon")))
          put("notInVocab", memberFlag(name, string.of("Zed Jones")))
          put("caseSensitive", memberFlag(name, string.of("al smith")))

          // Presence: a non-empty language generates; an empty one is absent.
          const generated = name.generateValue()
          put("present", generated ? "1" : "0")
          let emptyAbsent = "0"
          try {
            // @ts-expect-error Exercise the runtime check for an empty language.
            sg.oneOf(() => []).generateValue()
          } catch (_) {
            emptyAbsent = "1"
          }
          put("emptyAbsent", emptyAbsent)

          // Self-consistency: a generated grammar is a member of its own
          // language.
          const sample = name.generateValue()
          put("sampleIsMember", memberFlag(name, sample))

          // Concrete generateValue() results are RANDOM members of the
          // language, drawn from the shared seeded LXM stream at commit time.
          // The exact string is not fixed; each is verified as a valid member
          // of its own language (isGeneratedBy), and the raw values are
          // exposed for the seed-reproducibility test.
          const genName = name.generateValue()
          const genFirst = first.generateValue()
          const genConcatGen = sg.concat([
            sg.oneOf(() => [string.of("x"), string.of("y")]).generateValue(),
            sg.oneOf(() => [string.of("1"), string.of("2")]).generateValue(),
          ])
          const genConcat = genConcatGen.generateValue()

          put("genName", String(genName))
          put("genFirst", String(genFirst))
          put("genConcat", String(genConcat))
          put("genNameIsMember", memberFlag(name, genName))
          put("genFirstIsMember", memberFlag(first, genFirst))
          put("genConcatIsMember", memberFlag(genConcatGen, genConcat))
        })
    },
  })
  hostApi.runtime.emitEvent(probe, {})
}