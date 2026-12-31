import { MAP_VIEW, MARKER, VIEW_SCALE } from "../../constants";
// The selection highlight's on-view size: slightly larger than the MARKER
// (19.2 px) so the blue ring reads as a halo AROUND the marker footprint
// rather than inside it. The panel is a marker CHILD (it rides the marker's
// per-tick position binding) centred via the half-size offset below.
const SEL_CIRCLE = 24;
// The centring offset inside the marker: (MARKER - SEL_CIRCLE) / 2 — the
// circle's centre coincides with the marker's centre.
const SEL_CIRCLE_OFFSET = (MARKER - SEL_CIRCLE) / 2;
// ─── Map view ──────────────────────────────────────────────────────────────
// Builds the camera-driven map window: the MCV marker (an entity view whose
// graphic swaps between the MCV portrait and the deployed Construction Yard
// sprite), the resource-patch entity view (one marker panel per resource
// entity at its world position — swapping to the EXTRACTOR sprite once the
// patch carries an extractor), and the click-to-move map panel, installed
// as the module's screen. Every marker carries a conditional blue selection
// circle CHILD panel while its entity is selected (selected > 0) — the
// circle rides the marker's position binding; the big logistic ring
// (ringView) stays as it is.
//
// WORLD -> SCREEN convention (documented): the square MAP_VIEW x MAP_VIEW
// window maps the square WORLD x WORLD world with a SINGLE scale,
// VIEW_SCALE = MAP_VIEW / WORLD screen px per world unit. The marker nodes
// bind `position x VIEW_SCALE` and draw at a MARKER x MARKER screen px
// (the footprint at 1:1 with the hitbox — MARKER = FOOTPRINT x VIEW_SCALE,
// so a marker's pixels ARE its collision footprint's pixels), CENTRED on
// the bound position (the x/y offset is -MARKER/2 on
// both axes) — the same convention for the MCV and every patch marker. The
// click mapping is the inverse: the layout group's sizeX/sizeY carry the
// world extent, so the layout group's resolved cursor cell IS the world-unit
// destination (the square panel keeps both axes on the same scale — the
// inverse of the view transform).
export const createMapViewModule = (hostApi, deps) => {
    const { mcv, map, moveMcv, toggleSelect, textures, isResource, ringView } = deps;
    const { number, string, condition } = hostApi.runtime;
    // The MCV's toggle action, resolved ONCE at module build: the selection
    // module registers its effect/action pair per entity proxy, and calling
    // the factory from the per-tick render lambda would re-register every
    // tick. The resource view memoises per-entity actions the same way (see
    // the toggle cache below).
    const mcvToggle = toggleSelect(mcv);
    // The `selected > 0` gate for a marker's entity — the same shape the
    // selection module's filter uses; drives the conditional selection-circle
    // child on EVERY marker (the engine re-evaluates it every tick, so the
    // id-diff adds/removes the circle with the selection state).
    const isSelectedOf = (entity) => entity.number_map.get(string.of("selected"))
        .map((v) => v.isGreaterThan(number.of(0)))
        .orElse(condition.of(false));
    // The selection-circle child panel: a blue ring stretched over a square
    // slightly larger than the marker, centred on it, declared as a CHILD of
    // the marker panel (so it rides the marker's live position binding and
    // stays inside the marker's own press chain — a press on the circle
    // bubbles up the ancestor walk to the marker's toggle handler, the same
    // arrangement the logistic ring uses).
    const selectionCirclePanel = (markerId, entity) => isSelectedOf(entity)
        .ifTrue(() => [hostApi.ui.panel(markerId + "-sel-circle", {
            panel: {
                width: number.of(SEL_CIRCLE), height: number.of(SEL_CIRCLE),
                x: number.of(SEL_CIRCLE_OFFSET), y: number.of(SEL_CIRCLE_OFFSET),
                background: { animation: textures.selectionCircle, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
            },
        }, [])])
        .or(() => []);
    // The MCV marker is a plain panel whose x/y are live entity-bound
    // expressions: the engine re-evaluates panel position axes every tick
    // (evalAllPanelPos), so the marker tracks the MCV's world-unit position
    // with no view expansion of its own. The `.orElse(...)` unwrap yields the
    // live number wrapper; multiply/sum keep it live (re-read per access).
    // The binding is position x VIEW_SCALE, minus the half-marker centring
    // offset (the marker's centre sits on the entity's position).
    const markerX = mcv.number_map.get(string.of("x"))
        .orElse(number.of(0))
        .multiply(number.of(VIEW_SCALE))
        .sum(number.of(-MARKER / 2));
    const markerY = mcv.number_map.get(string.of("y"))
        .orElse(number.of(0))
        .multiply(number.of(VIEW_SCALE))
        .sum(number.of(-MARKER / 2));
    // The marker is an entity view over the MCV. Its render re-runs every
    // tick, so the marker graphic swaps with the entity's state: the MCV
    // portrait while movable, the yard sprite once deployed. The two states
    // use DISTINCT node ids — the engine's id-diff reconciles the swap as a
    // remove+add, so the new node's background is applied fresh. The marker
    // consumes LEFT presses only (buttonIndex 1, no modifiers): clicking it
    // toggles its selection; right/middle/wheel events pass through to the
    // map panel beneath (move resolution lives there; the marker only knows
    // its own local coordinates, not world positions).
    const markerView = hostApi.ui.entityView("ecocide-mcv-marker-view", { filter: { filters: [(e) => e.isSameEntity(mcv)] } }, (entity) => {
        const isMcv = entity.number_map.get(string.of("isMovable"))
            .map((v) => v.isGreaterThan(number.of(0)))
            .orElse(condition.of(false));
        const markerId = isMcv
            .ifTrue(() => "ecocide-mcv-marker")
            .or(() => "ecocide-yard-marker");
        const sprite = isMcv
            .ifTrue(() => textures.portrait)
            .or(() => textures.yard);
        return [hostApi.ui.panel(markerId, {
                panel: {
                    width: number.of(MARKER), height: number.of(MARKER),
                    x: markerX, y: markerY,
                    background: { animation: sprite, fill: { width: "fit", height: "fit", keepAspectRatio: true } },
                    onInputWhileHovered: (ctx) => {
                        // Selection = a plain LEFT press (Godot MouseButton.LEFT = 1);
                        // the buttonIndex predicate excludes right/middle/wheel events.
                        ctx.onInput([
                            (i) => i.type.isMouseButton().pressed,
                            (i) => i.type.isMouseButton().buttonIndex.isEqualTo(number.of(1)),
                        ]).execute(() => {
                            ctx.emitAction(mcvToggle, {});
                        });
                    },
                },
            }, [ringView, ...selectionCirclePanel(markerId, entity)])];
    });
    // The resource patches: one marker panel per matching entity, positioned
    // from the entity's own world-unit x/y with the SAME binding convention
    // as the MCV marker (position x VIEW_SCALE, centred — the engine
    // re-evaluates panel position axes every tick). The node id carries the
    // view's match index (stable for the static resource set), so each patch
    // gets a distinct node in the id-diff.
    //
    // The panel id SWAPS with the patch's build state (the mcv/yard marker's
    // id-diff pattern): "ecocide-resource-<i>" while extractor is 0, "
    // ecocide-extractor-<i>" once an extractor stands on the patch — the
    // distinct ids make the engine reconcile the swap as a remove+add, so the
    // new sprite's background is applied fresh. LEFT-clicking a patch
    // marker selects it (toggleSelect — selection replaces across every
    // entity); the toggle actions are memoised per entity id because the
    // render lambda re-runs every tick.
    const toggleCache = new Map();
    const resourceView = hostApi.ui.entityView("ecocide-resource-view", { filter: { filters: [isResource] } }, (entity, index) => {
        const resX = entity.number_map.get(string.of("x"))
            .orElse(number.of(0))
            .multiply(number.of(VIEW_SCALE))
            .sum(number.of(-MARKER / 2));
        const resY = entity.number_map.get(string.of("y"))
            .orElse(number.of(0))
            .multiply(number.of(VIEW_SCALE))
            .sum(number.of(-MARKER / 2));
        const hasExtractor = entity.number_map.get(string.of("extractor"))
            .map((v) => v.isGreaterThan(number.of(0)))
            .orElse(condition.of(false));
        const markerId = hasExtractor
            .ifTrue(() => "ecocide-extractor-" + index)
            .or(() => "ecocide-resource-" + index);
        const sprite = hasExtractor
            .ifTrue(() => textures.extractor)
            .or(() => textures.resource);
        const key = String(entity.id);
        let patchToggle = toggleCache.get(key);
        if (!patchToggle) {
            patchToggle = toggleSelect(entity);
            toggleCache.set(key, patchToggle);
        }
        const patchToggleAction = patchToggle;
        return [hostApi.ui.panel(markerId, {
                panel: {
                    width: number.of(MARKER), height: number.of(MARKER),
                    x: resX, y: resY,
                    background: { animation: sprite, fill: { width: "fit", height: "fit", keepAspectRatio: true } },
                    onInputWhileHovered: (ctx) => {
                        // Selecting a patch = a plain LEFT press (the same convention the
                        // MCV marker uses; selection replaces any previous selection).
                        ctx.onInput([
                            (i) => i.type.isMouseButton().pressed,
                            (i) => i.type.isMouseButton().buttonIndex.isEqualTo(number.of(1)),
                        ]).execute(() => {
                            ctx.emitAction(patchToggleAction, {});
                        });
                    },
                },
            }, selectionCirclePanel(markerId, entity))];
    });
    // The map panel: a mouse-button press issues a move order for the clicked
    // WORLD position. The layout group resolves the press to a cell
    // (0..sizeX-1) off the ecocide-map group's sizeX/sizeY — which carry the
    // WORLD extent, so the resolved cursor cell IS the world-unit destination
    // (the view transform's inverse on both axes). The step effect's gates
    // (selected > 0 AND isMovable > 0) make a press while nothing is selected
    // — or while the MCV is deployed — a no-op. Every button state reaches
    // the handler; the press predicate accepts RIGHT presses only
    // (Godot MouseButton.RIGHT = 2), so scroll-wheel and middle clicks
    // never issue orders (the move gate still decides).
    const mapContent = hostApi.ui.panel("ecocide-map-view-content", {
        panel: {
            width: number.of(MAP_VIEW), height: number.of(MAP_VIEW),
            // The board pattern: the layout group maps click positions to cells
            // (0..sizeX-1) off the ecocide-map group's sizeX/sizeY (world units).
            layout: { group: map },
            background: { animation: textures.mapCell, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
            onInputWhileHovered: (ctx) => {
                ctx.onInput([
                    (i) => i.type.isMouseButton().pressed,
                    (i) => i.type.isMouseButton().buttonIndex.isEqualTo(number.of(2)),
                ]).execute((i) => {
                    ctx.emitAction(moveMcv, {
                        x: i.cursor.getX(),
                        y: i.cursor.getY(),
                    });
                });
            },
        },
    }, [markerView, resourceView]);
    hostApi.ui.setScreen({ screen: { anchorChild: "center" } }, hostApi.ui.window("ecocide-map-view", {
        panel: { width: number.of(MAP_VIEW), height: number.of(MAP_VIEW), anchorChild: "center" },
        camera: {
            edgePan: true,
            pan: true,
            keyboardPan: true,
            zoom: "viewportCenterAnchor",
        },
    }, [mapContent]));
};
