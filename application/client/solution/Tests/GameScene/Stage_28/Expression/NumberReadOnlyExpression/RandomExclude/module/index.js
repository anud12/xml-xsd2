/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const { number, string, maybe, condition } = hostApi.runtime

  const entity = hostApi.runtime.setEntity({
    id: string.of("entity_id"),
    stringMap: {
      excluded: string.of("pending"),
      exhausted: string.of("pending"),
      first: string.of("pending"),
    },
  })

  // The exclusion predicate: the candidate must differ from every banned
  // cell. Built per candidate inside the lambda — the condition evaluates
  // against the candidate's value at draw time. number.random redraws
  // until the predicate allows a candidate (rejection sampling), so a
  // present draw is proof the sampler honoured the exclusion.
  const banned = [3, 7, 11]
  const notBanned = (c) =>
    banned.reduce((acc, b) => acc.and(c.isNotEqualTo(number.of(b))), condition.of(true))

  const effect = hostApi.runtime.setEffect({
    name: string.of("roll-exclude"),
    reoccurAfterMs: () => maybe.none(),
    apply: (context) => {
      context
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("entity_id"))],
        })
        .forEach((el) => {
          // 1) Rejection: 25 draws over [0, 20] avoiding {3, 7, 11}. Every
          //    draw must come back present (the domain has 18 free values,
          //    far above the sampler's trial cap).
          const draws = []
          for (let i = 0; i < 25; i++) {
            draws.push(number.random(number.of(0), number.of(20), notBanned))
          }
          draws.forEach((m) => m.ifPresent((v) => hostApi.runtime.log("EX:" + v.toString())))
          const allPresent = draws.reduce((acc, m) => acc.and(m.isPresent()), condition.of(true))
          el.string_map.put("excluded", () => maybe.of(
            allPresent.ifTrue(() => string.of("ok")).or(() => string.of("fail"))))

          // 2) Exhaustion: a single-value domain whose predicate never
          //    allows => the draw comes back ABSENT. Expected text: "absent"
          //    (a wrongly-present draw would report "present").
          const stuck = number.random(number.of(5), number.of(5), () => condition.of(false))
          el.string_map.put("exhausted", () => maybe.of(
            stuck.isPresent().ifTrue(() => string.of("present")).or(() => string.of("absent"))))

          // 3) The first accepted draw, for the seeded-reproducibility tests.
          draws[0].ifPresent((v) => el.string_map.put("first", () => maybe.of(v.toStringExpression())))
        })
    },
  })

  hostApi.runtime.emitEvent(effect, {})

  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })
  hostApi.ui.window(
    "center",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        anchor: "center",
        align: "center",
        background: {
          animation: texture,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: true },
        },
      },
    },
    [
      hostApi.ui.field(
        "excluded",
        { entity: entity, map: "text", name: "excluded", fallback: "?" },
        font,
      ),
      hostApi.ui.field(
        "exhausted",
        { entity: entity, map: "text", name: "exhausted", fallback: "?" },
        font,
      ),
      hostApi.ui.field(
        "first",
        { entity: entity, map: "text", name: "first", fallback: "?" },
        font,
      ),
    ],
  )
}
