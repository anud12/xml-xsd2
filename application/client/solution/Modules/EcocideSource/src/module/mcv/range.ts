import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { ActionReadOnlyExpression } from "module_types/dataExpression/action";

export type RangeModule = {
  /** Rule-facing surface: rewrite the MCV's logisticRange (WORLD units). */
  setLogisticRange: ActionReadOnlyExpression;
};

// ─── Logistic range ─────────────────────────────────────────────────────────

// The action/effect pair that lets game rules raise or lower the MCV's
// logisticRange (the selection-ring radius, WORLD units). The payload rides
// ctx.args (the moveMcv/moveStep pattern: prepare passes the input through,
// the effect writes the field). The ring view re-reads the field every tick,
// so a rewrite resizes the ring on the next tick with no view-side change.
export const createRangeModule = (hostApi: HostApi, mcv: EntityReadOnlyExpression): RangeModule => {
  const { number, string, maybe } = hostApi.runtime;

  const setLogisticRangeEffect = hostApi.runtime.setEffect({
    name: string.of("ecocide-set-logistic-range-effect"),
    prepare: (_ctx, input: { range: number }) => input,
    apply: (ctx, input) => {
      ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv)] })
        .forEach((u) => u.number_map.put("logisticRange", () => maybe.of(number.of(input.range))));
    },
  });

  const setLogisticRange = hostApi.runtime.setAction({
    name: string.of("ecocide-set-logistic-range"),
    apply: (ctx) => { ctx.emitEffect(setLogisticRangeEffect, { range: ctx.args.range }); },
  });

  return { setLogisticRange };
};