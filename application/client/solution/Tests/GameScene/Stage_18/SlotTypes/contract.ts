import type { HostApi } from "../../../../../../module_types/HostApi";
import type { EntityReadOnlyExpression } from "../../../../../../module_types/dataExpression/Entity";
import type { NumberReadOnlyExpression } from "../../../../../../module_types/primitives/numberExpression";
import type { StringReadOnlyExpression } from "../../../../../../module_types/primitives/stringExpression";

type Equal<A, B> = (<T>() => T extends A ? 1 : 2) extends
  (<T>() => T extends B ? 1 : 2) ? true : false;
type Expect<T extends true> = T;

export function slotContract({ ui, runtime }: HostApi) {
  const { number, string } = runtime;
  const entity = runtime.setEntity({ id: string.of("example") });
  const selection = ui.setSlot("selection", {
    initial: {
      entity,
      display: { label: string.of("None"), count: number.of(0) },
    },
    setters: {
      select: (current, selected: EntityReadOnlyExpression) => {
        type CurrentEntity = Expect<Equal<typeof current.entity, EntityReadOnlyExpression>>;
        type CurrentCount = Expect<Equal<typeof current.display.count, NumberReadOnlyExpression>>;
        return { entity: selected, display: { count: current.display.count.sum(number.of(1)) } };
      },
      rename: (_current, payload: { label: StringReadOnlyExpression }) => ({
        display: { label: payload.label },
      }),
      reset: () => ({ display: { count: number.of(0) } }),
    },
  });

  type ReadEntity = Expect<Equal<typeof selection.state.entity, EntityReadOnlyExpression>>;
  type ReadLabel = Expect<Equal<typeof selection.state.display.label, StringReadOnlyExpression>>;
  type ReadCount = Expect<Equal<typeof selection.state.display.count, NumberReadOnlyExpression>>;

  // @ts-expect-error Reading an undeclared leaf must fail.
  selection.state.display.missing;
  // @ts-expect-error A slot leaf can only be changed through a setter.
  selection.state.display.count = number.of(1);

  ui.panel("slot-contract", {
    panel: {
      onInputWhileHovered: (ctx) => {
        ctx.emitSetter(selection.setters.select, selection.state.entity);
        ctx.emitSetter(selection.setters.rename, { label: selection.state.display.label });
        ctx.emitSetter(selection.setters.reset);

        // @ts-expect-error An entity setter requires an entity expression.
        ctx.emitSetter(selection.setters.select, selection.state.display.label);
        // @ts-expect-error A label setter cannot take a numeric expression.
        ctx.emitSetter(selection.setters.rename, { label: selection.state.display.count });
        // @ts-expect-error The setter declares a required payload.
        ctx.emitSetter(selection.setters.select);
        // @ts-expect-error The reset setter declares no payload.
        ctx.emitSetter(selection.setters.reset, { label: selection.state.display.label });
      },
    },
  });

  ui.setSlot("invalid-patch", {
    initial: { display: { count: number.of(0) } },
    setters: {
      // @ts-expect-error The setter must return the declared expression type at this path.
      wrongType: () => ({ display: { count: string.of("wrong") } }),
      // @ts-expect-error A setter cannot add an undeclared nested leaf.
      unknownLeaf: () => ({ display: { missing: number.of(0) } }),
    },
  });
}
