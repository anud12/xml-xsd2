/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number, maybe, stringBlueprint: sg, entityBlueprint: eg } = hostApi.runtime

  // L(gen) = { alpha/10, beta/10, static/20 }. The blueprint set is produced by
  // the list-maker lambda (evaluated at generateValue()/isGeneratedBy() time); a
  // generated "name" grammar (two alternatives) feeds blueprint A. Blueprints
  // carry no id; generateValue() assigns one at instantiation. The blueprint is
  // STRUCTURE: every draw and membership probe is deferred to the probe
  // effect's commit-time apply below — the entry only declares.
  const gen = eg.oneOf(() => {
    const names = sg.oneOf(() => [string.of("alpha"), string.of("beta")])
    const a = {
      textMap: { name: names.generateValue() },
      numberMap: { hp: number.of(10) },
    }
    const b = {
      textMap: { name: string.of("static") },
      numberMap: { hp: number.of(20) },
    }
    return [a, b]
  })

  // The probe entity carries placeholder values; the effect fills them.
  hostApi.runtime.setEntity({
    id: string.of("probe"),
    numberMap: { genHp: number.of(-1) },
    stringMap: {
      present: string.of("0"),
      emptyAbsent: string.of("0"),
      sampleIsMember: string.of("0"),
      sampleId: string.of(""),
      genName: string.of(""),
      alpha10: string.of("0"),
      beta10: string.of("0"),
      static10: string.of("0"),
      static20: string.of("0"),
      alpha20: string.of("0"),
      static99: string.of("0"),
    },
  })

  // One-shot probe effect: instantiates the sample entity and evaluates the
  // membership probes at COMMIT time, writing the results to the probe
  // entity. The seeded LXM stream keeps the instantiation reproducible.
  const probe = hostApi.runtime.setEffect({
    name: string.of("eb-probe"),
    prepare: () => ({ value: true }),
    reoccurAfterMs: () => maybe.none(),
    apply: (ctx) => {
      // Read a raw value out of a runtime Maybe (an entity-proxy field).
      const raw = (value) => {
        let v = null
        value.ifPresent((w) => {
          v = w.value
        })
        return v
      }

      ctx
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("probe"))],
        })
        .forEach((entity) => {
          const put = (key, value) => entity.string_map.put(key, () => maybe.of(string.of(value)))
          const flag = (cond) => {
            let v = "0"
            cond.ifTrue(() => { v = "1" })
            return v
          }

          // Non-empty language: generateValue is present. Empty language
          // (oneOf([])): absent.
          let present = "0"
          const firstDraw = gen.generateValue()
          if (firstDraw !== undefined) present = "1"
          put("present", present)

          let emptyAbsent = "0"
          try {
            eg.oneOf(() => []).generateValue()
          } catch (_) {
            emptyAbsent = "1"
          }
          put("emptyAbsent", emptyAbsent)

          // A concrete sample: instantiated as a new entity, returned as a
          // proxy. Read it back through the proxy and mirror it on the probe.
          const sample = gen.generateValue()
          const sampleId = sample.id.value
          const name = raw(sample.string_map.get("name")) ?? "none"
          const hp = raw(sample.number_map.get("hp"))
          put("sampleId", String(sampleId))
          put("genName", String(name))
          entity.number_map.put("genHp", () => maybe.of(number.of(hp)))

          // The generated entity (read back through its proxy) is a language
          // member.
          put("sampleIsMember", flag(gen.isGeneratedBy(sample)))

          // Exact-field membership probes over the language (name + hp pairs):
          // only the pairs in the language pass; mismatched pairs fail.
          const memberProbe = (n, memberHp) =>
            flag(gen.isGeneratedBy({ textMap: { name: string.of(n) }, numberMap: { hp: number.of(memberHp) } }))
          put("alpha10", memberProbe("alpha", 10))
          put("beta10", memberProbe("beta", 10))
          put("static10", memberProbe("static", 10))
          put("static20", memberProbe("static", 20))
          put("alpha20", memberProbe("alpha", 20))
          put("static99", memberProbe("static", 99))
        })
    },
  })
  hostApi.runtime.emitEvent(probe, {})
}