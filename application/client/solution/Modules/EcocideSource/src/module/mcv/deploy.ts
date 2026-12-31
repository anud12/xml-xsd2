import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { ActionReadOnlyExpression } from "module_types/dataExpression/action";
import { DEPLOY_BUILDING_POINTS } from "../../constants";

export type DeployModule = {
  /** Toggle-free action: MCV -> Construction Yard (irreversible). */
  deployMcv: ActionReadOnlyExpression;
};

// ─── Deploy ────────────────────────────────────────────────────────────────

// The deploy action. Deploying is IRREVERSIBLE: the MCV's `isMovable` tag
// flips 1 -> 0 and its displayed name becomes "Construction Yard". The tag
// is what the movement module gates on (isMovable > 0), so the yard is
// immobile; the detail view hides the deploy button once the tag is 0.
// The yard also GRANTS its one-time building-points budget
// (numberMap.buildingPoints: 0 -> DEPLOY_BUILDING_POINTS) — a movable MCV
// carries 0, so the put only ever fires on the real deploy branch.
// The guard reads the live tag, so re-emitting the action on a yard is a
// no-op — there is no undeploy path. The yard has no actions of its own
// yet (no build/train orders).
export const createDeployModule = (hostApi: HostApi, mcv: EntityReadOnlyExpression): DeployModule => {
  const { number, string, condition, maybe } = hostApi.runtime;

  const deployEffect = hostApi.runtime.setEffect({
    name: string.of("ecocide-deploy"),
    apply: (ctx) => {
      ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv)] })
        .forEach((u) => {
          // Branch on the CURRENT tag: only a movable MCV deploys; a yard
          // re-emitting the action keeps its state untouched. Both the tag
          // and the displayed name flip together (the name is what the
          // detail window renders).
          const isMcv = u.number_map.get(string.of("isMovable"))
            .map((v) => v.isGreaterThan(number.of(0)))
            .orElse(condition.of(false));
          isMcv
            .ifTrue(() => u
            .number_map.put("isMovable", () => maybe.of(number.of(0)))
            .number_map.put("buildingPoints", () => maybe.of(number.of(DEPLOY_BUILDING_POINTS)))
            .string_map.put("name", () => maybe.of(string.of("Construction Yard"))))
            .or(() => u);
        });
    },
  });

  const deployMcv = hostApi.runtime.setAction({
    name: string.of("ecocide-deploy-action"),
    apply: (ctx) => { ctx.emitEffect(deployEffect, {}); },
  });

  return { deployMcv };
};
