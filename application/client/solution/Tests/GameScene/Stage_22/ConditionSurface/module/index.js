// Stage_22 / ConditionSurface fixture: exercises the FULL condition
// surface promised by the module .d.ts — negate, and/or, and ifTrue /
// ifFalse with .or chaining — on hostApi.runtime.condition.of inside a
// module entry. The minimal hostApi shim used to under-implement it (no
// negate; ifTrue returned undefined, so .or chaining threw), silently
// killing any module that used the documented combinators.
//
// Every gate stores its taken branch's number in the entity's number map,
// so the test can assert the condition actually branched as promised.
var entry = function (hostApi) {
  var r = hostApi.runtime;

  // negate(): false inverted -> true takes the primary branch (11).
  var negated = r.condition.of(false).negate()
    .ifTrue(function () { return r.number.of(11); })
    .or(function () { return r.number.of(0); });

  // ifTrue/or: a true condition takes the primary branch (22).
  var chained = r.condition.of(true)
    .ifTrue(function () { return r.number.of(22); })
    .or(function () { return r.number.of(0); });

  // or(): false or true -> true -> primary branch (33).
  var orGate = r.condition.of(false).or(r.condition.of(true))
    .ifTrue(function () { return r.number.of(33); })
    .or(function () { return r.number.of(0); });

  // ifFalse/or: a true condition skips the primary and takes .or (44).
  var ifFalseGate = r.condition.of(true)
    .ifFalse(function () { return r.number.of(0); })
    .or(function () { return r.number.of(44); });

  // and(): true and negate(false) -> true -> primary branch (55).
  var andGate = r.condition.of(true).and(r.condition.of(false).negate())
    .ifTrue(function () { return r.number.of(55); })
    .or(function () { return r.number.of(0); });

  r.setEntity({
    id: r.string.of("gate"),
    numberMap: {
      negated: negated,
      chained: chained,
      orGate: orGate,
      ifFalseGate: ifFalseGate,
      andGate: andGate,
    },
  });
};

export default entry;