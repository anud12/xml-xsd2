import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { FilterLambda } from "module_types/EntityFilter";
import { ActionReadOnlyExpression } from "module_types/dataExpression/action";
import { ConditionReadOnlyExpression } from "module_types/primitives/conditionExpression";
import { Expression } from "module_types/Expression";
import { EcocideTextures } from "./textures";

// ─── Command panel (single window, one command panel PER TARGET) ──────────

// ONE window ("ecocide-command-panel", title "Command Panel") carries every
// selection's commands — but the CONTENT is no longer one shared row set
// with conditional rows: the entity view over isSelected BRANCHES on the
// entity's tags and materializes the target's OWN panel:
//   * RESOURCE (isResource > 0): Name + Position rows, then the Build
//     Extractor button row (gated by canBuildExtractor(entity)); once the
//     extractor is built (extractor > 0) the button row is REPLACED by a
//     read-only "Extractor: built" text row (no dead button).
//   * MCV (isMovable > 0): Name + Position rows + the Deploy button.
//   * YARD (else — the deployed MCV): Name + Position rows + the read-only
//     economy rows ("Building Points" / "Upkeep", bound to the yard's own
//     numberMap — the selected entity IS the MCV in this branch, so the
//     "<id>-points"/"<id>-upkeep" fields bind `entity` exactly like
//     resourceView binds its carrier).
// The branch rides the existing conditional-row idiom (.ifTrue(...)/.or(...)
// over the branch arrays), so the render re-runs every tick and the panel
// swaps live (e.g. the deploy button row becomes the economy rows the
// moment the MCV deploys). The per-entity container keeps the "<id>-detail"
// id (hosts and tests resolve it); the window id stays
// "ecocide-command-panel".
//
// ROW GEOMETRY: every row carries an explicit width AND height (number.of
// on the row panel) so rows never stack on each other. BOTH axes are
// required: the engine stamps an explicit-size division to the DECLARED
// size, so a height-only row would declare a (0, 22) extent and the row's
// HBox would collapse every child onto the row origin (text-on-text
// overlap). Every BUTTON is its own node with its own buttonFace graphic
// (fill fit, keepAspectRatio) and its own condition; its label text sits
// INSIDE the button face (child of the button panel, centred by the
// button's row layout + align), never a sibling that could overlap the
// face.
//
// NOTE: the row-height constants live INSIDE the factory — the runtime
// evaluates the module's emitted files as ONE concatenated script scope, so
// a module-level `ROW_HEIGHT` here would collide with resourceView.ts's
// top-level ROW_HEIGHT (a redeclaration SyntaxError that kills the whole
// bundle — no entity, no view).
export const createCommandPanelModule = (
  hostApi: HostApi,
  deps: {
    isSelected: { filters: FilterLambda[] };
    deployMcv: ActionReadOnlyExpression;
    /** UI gate for the Build Extractor row (build module contract). */
    canBuildExtractor: (entity: EntityReadOnlyExpression) => ConditionReadOnlyExpression<Expression>;
    /** The action the Build Extractor button emits. */
    buildExtractor: ActionReadOnlyExpression;
    textures: EcocideTextures;
  },
): void => {
  const { isSelected, deployMcv, canBuildExtractor, buildExtractor, textures } = deps;
  const { number, string, condition } = hostApi.runtime;

  // Row heights (explicit, per row — rows never stack on each other).
  const ROW_HEIGHT = 22;
  const BUTTON_ROW_HEIGHT = 26;

  // ── Row factories (per-target panels share the shapes, not the nodes:
  //    every call inside a taken branch materializes fresh nodes for THIS
  //    entity, and only the taken branch runs) ──────────────────────────────

  const nameRow = (id: string, entity: EntityReadOnlyExpression) =>
    hostApi.ui.panel(id + "-name-row", { panel: { layout: "row", width: number.of(230), height: number.of(ROW_HEIGHT) } }, [
      hostApi.ui.text(id + "-name-label", "Name: "),
      hostApi.ui.field(id + "-name", { entity, map: "text", name: "name", fallback: "?" }),
    ]);

  const posRow = (id: string, entity: EntityReadOnlyExpression) =>
    hostApi.ui.panel(id + "-pos-row", { panel: { layout: "row", width: number.of(230), height: number.of(ROW_HEIGHT) } }, [
      hostApi.ui.text(id + "-pos-label", "Position: "),
      hostApi.ui.field(id + "-x", { entity, map: "number", name: "x", fallback: "0" }),
      hostApi.ui.text(id + "-pos-sep", ", "),
      hostApi.ui.field(id + "-y", { entity, map: "number", name: "y", fallback: "0" }),
    ]);

  // A raised-face button: its OWN panel, its OWN buttonFace background
  // (fit, keepAspectRatio), its own input predicate; the label sits INSIDE
  // the face (child of the button panel, centred by the layout + align).
  const button = (
    id: string,
    label: string,
    width: number,
    emit: ActionReadOnlyExpression,
  ) =>
    hostApi.ui.panel(id, {
      panel: {
        layout: "row",
        align: "center",
        width: number.of(width),
        height: number.of(BUTTON_ROW_HEIGHT - 4),
        background: { animation: textures.buttonFace, fill: { width: "fit", height: "fit", keepAspectRatio: true } },
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(emit, {});
          });
        },
      },
    }, [hostApi.ui.text(id + "-label", label)]);

  // The entity's tag predicates (the same number_map tag reads the
  // conditional rows used before — the branch keys off the ENTITY's tags).
  const tag = (entity: EntityReadOnlyExpression, key: string) =>
    entity.number_map.get(string.of(key))
      .map((v) => v.isGreaterThan(number.of(0)))
      .orElse(condition.of(false));

  // ── The entity view: branch on the target's tags ─────────────────────────

  const commandView = hostApi.ui.entityView("mcv-detail-view", { filter: isSelected }, (entity) => {
    const id = String(entity.id);
    // The content container rides the window's flow (top-left); the window
    // itself carries the frame + title, so the container stays transparent.
    return [hostApi.ui.panel(id + "-detail", {
      panel: {
        width: number.of(230), height: number.of(140),
        layout: "column",
      },
    }, [
      // RESOURCE: name + position, then either the gated Build Extractor
      // button row or — once the extractor stands — the read-only
      // "Extractor: built" row (no dead button).
      ...tag(entity, "isResource")
        .ifTrue(() => [
          nameRow(id, entity),
          posRow(id, entity),
          ...tag(entity, "extractor")
            .ifTrue(() => [hostApi.ui.panel(id + "-extractor-built-row", { panel: { layout: "row", width: number.of(230), height: number.of(ROW_HEIGHT) } }, [
              hostApi.ui.text(id + "-extractor-built", "Extractor: built"),
            ])])
            .or(() => canBuildExtractor(entity)
              .ifTrue(() => [hostApi.ui.panel(id + "-build-extractor-row", { panel: { layout: "row", width: number.of(230), height: number.of(BUTTON_ROW_HEIGHT) } }, [
                button(id + "-build-extractor-button", "Build Extractor", 120, buildExtractor),
              ])])
              .or(() => [])),
        ])
        // MCV (still movable): name + position + the Deploy button. The
        // render re-runs every tick, so the row disappears the moment the
        // MCV deploys (the branch flips to YARD).
        .or(() => tag(entity, "isMovable")
          .ifTrue(() => [
            nameRow(id, entity),
            posRow(id, entity),
            hostApi.ui.panel(id + "-deploy-row", { panel: { layout: "row", width: number.of(230), height: number.of(BUTTON_ROW_HEIGHT) } }, [
              button(id + "-deploy-button", "Deploy", 80, deployMcv),
            ]),
          ])
          // YARD (deployed MCV — the selected entity IS the MCV): name +
          // position + the read-only economy rows bound to the yard's own
          // numberMap (the same field idiom as resourceView).
          .or(() => [
            nameRow(id, entity),
            posRow(id, entity),
            hostApi.ui.panel(id + "-points-row", { panel: { layout: "row", width: number.of(230), height: number.of(ROW_HEIGHT) } }, [
              hostApi.ui.text(id + "-points-label", "Building Points: "),
              hostApi.ui.field(id + "-points", { entity, map: "number", name: "buildingPoints", fallback: "0" }),
            ]),
            hostApi.ui.panel(id + "-upkeep-row", { panel: { layout: "row", width: number.of(230), height: number.of(ROW_HEIGHT) } }, [
              hostApi.ui.text(id + "-upkeep-label", "Upkeep: "),
              hostApi.ui.field(id + "-upkeep", { entity, map: "number", name: "upkeep", fallback: "0" }),
            ]),
          ]))
    ])];
  });

  // The command panel sits fixed near the top-right of the viewport; while
  // no entity is selected it stays empty. Size: the title strip (20 px) +
  // the nine-patch frame inset (8 px per side) + a content area (~154 px,
  // fits the tallest target panel — 4 rows at 22/26 px each) => 250 x 190.
  // The black borderTex background stays under the frame; the frame itself
  // is a nine-patch whose centre paints nothing over it.
  hostApi.ui.window("ecocide-command-panel", {
    title: { name: "Command Panel", background: { animation: textures.titleStrip, fill: { width: "stretch", height: "stretch" } } },
    panel: {
      width: number.of(250), height: number.of(190),
      x: number.of(740), y: number.of(10),
      border: {
        texture: { animation: textures.commandFrame, fill: { width: "stretch", height: "stretch" } },
        width: 8,
        placement: "inside",
      },
      background: { animation: textures.borderTex, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
    },
  }, [commandView]);
};