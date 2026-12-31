import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { FilterLambda } from "module_types/EntityFilter";
import { ConditionReadOnlyExpression } from "module_types/primitives/conditionExpression";
import { Expression } from "module_types/Expression";
import { MARKER, VIEW_SCALE } from "../../constants";
import { EcocideTextures } from "./textures";

// ─── Logistic-area ring ────────────────────────────────────────────────────

// The ring shown while the MCV is SELECTED — and ALWAYS once it is DEPLOYED
// (isMovable <= 0): the logistic area of a Construction Yard is standing
// information, not a selection affordance. One entity view whose filter ORs
// the two states (selected > 0, OR the MCV entity AND deployed) whose single
// panel stretches the hollow ring sprite over a square sized from the
// entity's OWN logisticRange field (WORLD units x VIEW_SCALE = screen px),
// centred on the entity's live x/y. The render re-runs every tick (the same
// contract the marker swap rides), so a rules rewrite of logisticRange
// resizes the ring on the next tick with no view expansion of its own; the
// position axes re-stamp per tick exactly like the marker's. The 0.3 opacity
// is baked into the sprite's stroke alpha (assets/ring.png — alpha 76/255),
// because the panel options expose no opacity channel. Existence IS the
// visibility: the id-diff removes the node on deselect (while undeployed) —
// while deployed the MCV branch of the filter keeps it up.
export const createRingViewModule = (
  hostApi: HostApi,
  deps: { mcv: EntityReadOnlyExpression; textures: EcocideTextures },
): ReturnType<HostApi["ui"]["entityView"]> => {
  const { mcv, textures } = deps;
  const { number, string, condition } = hostApi.runtime;

  // selected > 0 (any entity — the selection shows its range) OR
  // (the MCV entity AND deployed). Condition .or/.and composition (the
  // filter lambdas carry conditions, so the OR lives INSIDE one lambda —
  // the { filters: [...] } array form is an AND chain). The cast bridges
  // the two branches' value generics: isSameEntity carries the ENTITY view
  // while the number-read branch carries the number view — .or's parameter
  // is typed with the RECEIVER's generic, and both reduce to the same
  // ConditionReadOnlyExpression<Expression> at runtime.
  const ringVisible: FilterLambda = (e) => {
    const selected = e.number_map.get(string.of("selected"))
      .map((v) => v.isGreaterThan(number.of(0)))
      .orElse(condition.of(false));
    const deployed = e.isSameEntity(mcv).and(
      e.number_map.get(string.of("isMovable"))
        .map((v) => v.isLessOrEqualTo(number.of(0)))
        .orElse(condition.of(false)) as unknown as ConditionReadOnlyExpression<EntityReadOnlyExpression>);
    // Both sides cast to the lambda's declared condition type (see above).
    return (selected as unknown as ConditionReadOnlyExpression<Expression>)
      .or(deployed as unknown as ConditionReadOnlyExpression<Expression>);
  };

  return hostApi.ui.entityView("ecocide-ring-view", { filter: { filters: [ringVisible] } }, (entity) => {
    const id = String(entity.id);
    // Diameter as a LIVE expression: logisticRange (WORLD) x VIEW_SCALE x 2
    // (screen px). The panel declaration serializes through the number
    // wrapper's toJSON, so width/height carry the expression with no raw
    // unwrap; the view re-renders every tick, so a logisticRange rewrite
    // resizes the ring on the next tick.
    //
    // logisticRange is MCV-ONLY — and this view's filter (isSelected) matches
    // ANY selected entity, so a selected RESOURCE patch carries no
    // logisticRange. In the sim context number.of is the IDENTITY (number.of(0)
    // is a raw 0 with no expression surface), so the old
    // `get(...).orElse(number.of(0)).multiply(...)` shape threw
    // "0.multiply is not a function" on the selected patch and killed the
    // whole ui tick (the snapshot/diff never ran — the detail window never
    // materialized). Branch through map(): present keeps the live diameter
    // expression; absent collapses to the raw 0 (the panel geometry accepts
    // raw numbers — number.of IS the raw number) and the centring arithmetic
    // below is guarded for that shape.
    const diameter = entity.number_map.get(string.of("logisticRange"))
      .map((v) => v.multiply(number.of(VIEW_SCALE)).multiply(number.of(2)))
      .orElse(number.of(0));
    // Marker-LOCAL centring, pure expression arithmetic: the ring hangs under
    // the marker panel whose top-left already tracks (entityX,Y) x VIEW_SCALE
    // - MARKER/2 every tick, so the child offset is half-markers minus
    // half-ring — an expression of the same diameter (re-stamped per tick).
    // The guard keeps the absent-logisticRange shape (raw 0 — no expression
    // surface) total: the ring collapses to the marker centre.
    const centred = (d: any): any =>
      typeof d?.multiply === "function"
        ? d.multiply(number.of(-0.5)).sum(number.of(MARKER / 2))
        : number.of(MARKER / 2);
    const ringX = centred(diameter);
    const ringY = centred(diameter);
    return [hostApi.ui.panel(id + "-ring", {
      panel: {
        // width/height are NumberReadOnlyExpressions — the per-tick diameter
        // drives the ring's size directly, no cast needed.
        width: diameter, height: diameter,
        x: ringX, y: ringY,
        background: { animation: textures.ring, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
        // The ring is a CHILD of the marker panel (mapView splices this view
        // into the marker's children): the engine's press walk delivers
        // GuiInput along the mouse-over ANCESTOR chain, so a sibling on top
        // of the marker would swallow the press before the marker sees it.
        // Nested under the marker the ring stays in the marker's own chain
        // and the toggle keeps working while the ring is up. Coordinates are
        // marker-local: the marker's top-left sits at (entityX,Y) x VIEW_SCALE
        // - MARKER/2, so the centring offset is MARKER/2 - d/2.
      },
    }, [])];
  });
};