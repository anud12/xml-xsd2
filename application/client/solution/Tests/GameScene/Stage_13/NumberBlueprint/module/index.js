/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number, numberBlueprint: nb, entityBlueprint: eg } = hostApi.runtime

  // A range blueprint: the closed integer interval [1, 10].
  const r = nb.range(1, 10)

  // generateValue() on a non-empty range is present, and yields a value in range.
  let present = "0"
  r.generateValue()
    .isPresent()
    .ifTrue(() => {
      present = "1"
      return string.of("1")
    })
  const rv = r.generateValue().orElse(number.of(-1))
  const rVal = rv.value
  const inRange = rv
    .isGreaterOrEqualTo(number.of(1))
    .and(rv.isLessOrEqualTo(number.of(10)))
    .ifTrue(() => "1")
    .or(() => "0")

  // A two-piece union: [1,3] and [5,7]; 4 is a gap between the pieces.
  const two = nb.oneOf(() => [nb.range(1, 3), nb.range(5, 7)])
  // pieces() is a plain JS array (probe read); no expression surface here.
  const twoPieces = String(two.pieces().length)
  const gap = two.isGeneratedBy(4).ifTrue(() => "1").or(() => "0")
  const inP1 = two.isGeneratedBy(2).ifTrue(() => "1").or(() => "0")
  const inP2 = two.isGeneratedBy(6).ifTrue(() => "1").or(() => "0")

  // A number blueprint plugged into an entity's numberMap field: "code" is
  // generated from the [1,10] range, "kind" is the fixed literal 0.
  const gen = eg.oneOf(() => [
    { textMap: { tag: string.of("n") }, numberMap: { code: r, kind: number.of(0) } },
  ])
  const sample = gen.generateValue()
  const codeW = sample.number_map.get("code").orElse(number.of(-999))
  const kindW = sample.number_map.get("kind").orElse(number.of(0))
  const code = codeW.value
  const kind = kindW.value
  const codeInRange = codeW
    .isGreaterOrEqualTo(number.of(1))
    .and(codeW.isLessOrEqualTo(number.of(10)))
    .ifTrue(() => "1")
    .or(() => "0")
  const kindZero = kindW.isEqualTo(number.of(0)).ifTrue(() => "1").or(() => "0")
  let sampleMember = "0"
  gen.isGeneratedBy(sample).ifTrue(() => {
    sampleMember = "1"
    return string.of("1")
  })

  hostApi.runtime.setEntity({
    id: string.of("probe"),
    numberMap: { rangeVal: number.of(rVal), code: number.of(code) },
    stringMap: {
      present: string.of(present),
      inRange: string.of(inRange),
      twoPieces: string.of(twoPieces),
      gap: string.of(gap),
      inP1: string.of(inP1),
      inP2: string.of(inP2),
      codeInRange: string.of(codeInRange),
      kindZero: string.of(kindZero),
      sampleMember: string.of(sampleMember),
    },
  })
}
