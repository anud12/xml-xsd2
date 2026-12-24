import { EntityReadOnlyExpression } from "../dataExpression/Entity";
import { ConditionReadOnlyExpression } from "../primitives/conditionExpression";
import { NumberReadOnlyExpression } from "../primitives/numberExpression";
import { StringReadOnlyExpression } from "../primitives/stringExpression";

export type UiSlotValue = EntityReadOnlyExpression | NumberReadOnlyExpression | StringReadOnlyExpression | ConditionReadOnlyExpression<any>;
export type UiSlotTree = { readonly [key: string]: UiSlotTree | UiSlotValue };

type StatePatch<State> = {
  [Key in keyof State]?: State[Key] extends UiSlotValue ? State[Key] : StatePatch<State[Key]>;
};

type ReadOnlyState<State> = {
  readonly [Key in keyof State]: State[Key] extends UiSlotValue ? State[Key] : ReadOnlyState<State[Key]>;
};

declare const setterArguments: unique symbol;
export type UiSlotSetter<Args extends [] | [payload: unknown]> = {
  readonly [setterArguments]: Args;
};

export type UiSlot<State, Setters extends Record<string, [] | [payload: unknown]>> = {
  readonly state: ReadOnlyState<State>;
  readonly setters: { readonly [Key in keyof Setters]: UiSlotSetter<Setters[Key]> };
};

export type SetUiSlot = <
  State extends UiSlotTree,
  Setters extends Record<string, [] | [payload: unknown]>,
>(name: string, declaration: {
  initial: State;
  setters: {
    /** Intent: **event-driven patch** — a setter lambda is a pure function of
     * the current slot state; the runtime computes the returned patch only
     * when the setter is emitted (via `emitUiSetter`), never during the
     * declaration pass. */
    [Key in keyof Setters]: (current: ReadOnlyState<NoInfer<State>>, ...args: Setters[Key]) => StatePatch<NoInfer<State>>;
  };
}) => UiSlot<State, Setters>;

export type EmitUiSetter = <Args extends [] | [payload: unknown]>(
  setter: UiSlotSetter<Args>,
  ...args: NoInfer<Args>
) => void;
