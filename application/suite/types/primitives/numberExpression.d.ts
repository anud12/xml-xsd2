import {Expression} from "../Expression";
import {ConditionReadOnlyExpression} from "./conditionExpression";
import {MaybeReadOnlyExpression} from "./maybeExpression";
import {PrimitiveReadOnlyExpression} from "./primitiveExpression";
import {StringReadOnlyExpression} from "./stringExpression";

export type NumberReadOnlyExpressionApi = {
  of: (number:number) => NumberReadOnlyExpression,
  /**
   * Random integer draw from the LXM (LCG + Xorshift + MurmurHash3 mixer)
   * PRNG. The seed is set per module at load time (default: 2147483647,
   * 0x7FFFFFFF, Mersenne prime M31).
   *
   * Two arguments: a uniform integer in [fromInclusive, toInclusive].
   *
   * Three arguments — rejection sampling: candidates are drawn uniformly
   * until `accept(candidate)` allows one (capped at 1024 trials; every
   * trial consumes one LXM draw, so the accepted value stays reproducible
   * for a fixed seed and predicate; a throwing predicate rejects its
   * candidate). The predicate must return a ConditionExpression: a plain
   * boolean or an object carrying the ifTrue/ifFalse branch protocol —
   * the sampler reads the result through those branches, and any other
   * result (a bare object such as a Maybe, a number, a string, null)
   * reads as false and rejects the candidate. Absent when no candidate
   * was accepted within the cap.
   *
   * Bounds may be given in either order: `from`/`to` are normalized to the
   * inclusive range they span.
   */
  random: {
    (fromInclusive: NumberReadOnlyExpression, toInclusive: NumberReadOnlyExpression): NumberReadOnlyExpression;
    (fromInclusive: NumberReadOnlyExpression, toInclusive: NumberReadOnlyExpression,
     accept: (candidate: NumberReadOnlyExpression) => ConditionReadOnlyExpression<Expression>): MaybeReadOnlyExpression<NumberReadOnlyExpression>;
  },
  asRule:(ruleName: string, numberExpression: NumberReadOnlyExpression) => NumberReadOnlyExpressionApi,
  getRule: (ruleName: string) => NumberReadOnlyExpressionApi,
  /** Marker for HostApi surfaces */
  type: unknown,
}


export type NumberReadOnlyExpression = PrimitiveReadOnlyExpression & {
  of: (number:number) => NumberReadOnlyExpression,
  sum: (numberExpression:NumberReadOnlyExpression) => NumberReadOnlyExpression,
  subtract: (numberExpression:NumberReadOnlyExpression) => NumberReadOnlyExpression,
  multiply: (numberExpression:NumberReadOnlyExpression) => NumberReadOnlyExpression,
  divide: (numberExpression:NumberReadOnlyExpression) => NumberReadOnlyExpression,
  modulo: (numberExpression:NumberReadOnlyExpression) => NumberReadOnlyExpression,

  /** Comparison operations returning a lazy ConditionReadOnlyExpression carrying this value. Prefix 'is' required. */
  isGreaterThan: (other: NumberReadOnlyExpression) => ConditionReadOnlyExpression<NumberReadOnlyExpression>,
  isLessThan: (other: NumberReadOnlyExpression) => ConditionReadOnlyExpression<NumberReadOnlyExpression>,
  isGreaterOrEqualTo: (other: NumberReadOnlyExpression) => ConditionReadOnlyExpression<NumberReadOnlyExpression>,
  isLessOrEqualTo: (other: NumberReadOnlyExpression) => ConditionReadOnlyExpression<NumberReadOnlyExpression>,
  isEqualTo: (other: NumberReadOnlyExpression) => ConditionReadOnlyExpression<NumberReadOnlyExpression>,
  isNotEqualTo: (other: NumberReadOnlyExpression) => ConditionReadOnlyExpression<NumberReadOnlyExpression>,

  /** Converts this numeric expression to a string expression (e.g. for display or use as an id). */
  toStringExpression: () => StringReadOnlyExpression,
}