// Ecocide module entry: wires the module's files together. Each concern
// lives in its own file under src/module; this entry only composes them in
// declaration order (entities -> resources -> map -> selection -> movement ->
// textures -> views).
import { createMcvModule, createMapModule } from "./module/mcv/mcv";
import { createResourceModule } from "./module/resources/resource";
import { createSelectionModule } from "./module/mcv/selection";
import { createDeployModule } from "./module/mcv/deploy";
import { createBuildModule } from "./module/mcv/build";
import { createMovementModule } from "./module/movement/movement";
import { createTexturesModule } from "./module/ui/textures";
import { createMapViewModule } from "./module/ui/mapView";
import { createRingViewModule } from "./module/ui/ringView";
import { createRangeModule } from "./module/mcv/range";
import { createCommandPanelModule } from "./module/ui/commandPanel";
import { createResourceViewModule } from "./module/ui/resourceView";
const entry = (hostApi) => {
    // Entities: the MCV (with its isMovable tag). Its x/y are world-unit
    // positions on the 10_000_000 x 10_000_000 world (raw i64 integer
    // units — 1 unit = 1/1000 of a declared px of the old scale).
    const { mcv, isMovable } = createMcvModule(hostApi);
    // Resources: procedurally placed gold-ore patches at distinct positions
    // (rejection-sampled draws off the shared seeded stream over the inner
    // world rectangle, MIN_SPACING away from the MCV spawn and each other).
    // The drawn patches join the collision participant set with
    // 320_000x320_000 footprints.
    const { resources, isResource } = createResourceModule(hostApi);
    // The map group: the click->world resolution carrier (sizeX/sizeY = the
    // world extent); owns the MCV and every resource patch as its member
    // inventory.
    const { map } = createMapModule(hostApi, { mcv, resources });
    // Selection: the `selected > 0` filter and the click-to-toggle factory
    // (toggleSelect(entity) — selection REPLACES across every entity).
    const { isSelected, toggleSelect } = createSelectionModule(hostApi, mcv);
    // Pre-warm the per-entity toggle registrations: the resource view's
    // render lambda runs in the SIM context only, but the click-dispatch
    // action registry (last_action_rows) is built from the EXTRACTION pass —
    // so every resource's toggle pair must be registered at module init (the
    // entry runs in BOTH contexts), not lazily inside the per-tick render.
    // The selection module caches per entity id, so the views' later
    // toggleSelect(entity) calls resolve to these very registrations.
    for (const r of resources)
        toggleSelect(r);
    // Deploy: the irreversible MCV -> Construction Yard action (flips
    // isMovable to 0; the yard is immobile and action-less).
    const { deployMcv } = createDeployModule(hostApi, mcv);
    // Logistic range: the rule-facing action that rewrites the MCV's
    // logisticRange (the selection-ring radius). Created for its registration
    // side effect; hosts and tests emit the action by name.
    createRangeModule(hostApi, mcv);
    // Build: the extractor rule — canBuildExtractor(entity) gates the detail
    // view's Build Extractor row (resource + unbuilt + MCV deployed + inside
    // the logistic range + affordable), and buildExtractor is the action the
    // row emits (the effect re-gates defensively and spends 2 building
    // points for 2 upkeep on the selected resource).
    const { canBuildExtractor, buildExtractor } = createBuildModule(hostApi, { mcv });
    // Movement: the visibility-graph route blueprint + the pending-target
    // slot (moveX/moveY) + recurring step effect + move/stop actions. Gates:
    // a step only fires while selected AND movable (isMovable > 0). Steps
    // SPEED (51_500) world units per tick. A move command REPLACES the pending
    // one (last-wins; the kick fires iff the slot was empty before the put).
    // isResource: the patches join the collision participant set (the planner
    // routes around their footprint-inflated corners and the contact model
    // bumps the MCV against them).
    const { moveMcv, stopMove } = createMovementModule(hostApi, mcv, [...isSelected.filters, isMovable], isResource);
    // stopMove: the module's stop surface (removes the pending slot + clears
    // the goal). The map view wires move orders; the stop action is the
    // module's public surface for hosts and tests (UI wiring is a later step).
    // Textures: every animation the views reference.
    const textures = createTexturesModule(hostApi);
    // The selection ring: the logistic-range circle shown while the MCV is
    // selected (entity view over `selected > 0`; size = logisticRange x
    // VIEW_SCALE; 0.3 opacity baked into the sprite stroke alpha).
    const ringView = createRingViewModule(hostApi, { mcv, textures });
    // Views: the detail window (top-right host, carries the deploy button and
    // the gated Build Extractor row), the single selection-driven "Command
    // Panel" (name/position rows + deploy/build controls) and the camera map
    // screen (world -> screen at a single scale; the MCV marker + the resource
    // patch markers bind position x VIEW_SCALE; every marker carries the
    // conditional selection-circle child).
    createCommandPanelModule(hostApi, { isSelected, deployMcv, canBuildExtractor, buildExtractor, textures });
    createMapViewModule(hostApi, { mcv, map, moveMcv, toggleSelect, textures, isResource, ringView });
    // The resource bar: the always-visible "Resources" window listing every
    // resource type with its current amount (Building Points = the held
    // budget, Upkeep = the upkeep sum — both ride the MCV's numberMap; the
    // bound fields re-resolve every tick).
    createResourceViewModule(hostApi, { mcv, textures });
};
export default entry;
