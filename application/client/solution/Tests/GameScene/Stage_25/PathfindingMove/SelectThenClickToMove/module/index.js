/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const runtime = hostApi.runtime
  const { string, number, maybe, area, list, condition } = runtime
  const idFilter = (id) => ({ filters: [(e) => e.id.isContainingExactly(string.of(id))] })
  const stretchFill = { width: "stretch", height: "stretch", keepAspectRatio: false }

  // 10x10 cell field shared by BOTH units: sizeX/sizeY = 10 gives the
  // areaOutlineView renderer and the click->cursor resolver the SAME 10 cells
  // (renderer: cell = view/size; resolver: clamp(0, sizeX-1)), so a click on
  // a pixel maps to exactly the cell rendered there. All gameplay coordinates
  // stay within 0..9. The pathfinding walk world is the map's declared board
  // area (the same 10 cells); sizeX/sizeY stay for the UI views only.
  const unit1 = runtime.setEntity({
    id: string.of("unit-1"),
    numberMap: { x: number.of(1), y: number.of(1), worldX: number.of(1), worldY: number.of(1) },
  })
  const unit2 = runtime.setEntity({
    id: string.of("unit-2"),
    numberMap: { x: number.of(8), y: number.of(2), worldX: number.of(8), worldY: number.of(2) },
  })

  const map = runtime.setEntity({
    id: string.of("map"),
    entityListMap: { members: [unit1, unit2] },
    // The board area anchors at the map's position; sizeX/sizeY stay
    // for the areaOutlineView renderer + click resolver (the pathfinding
    // walk world now comes from the declared board area below).
    numberMap: { x: number.of(4.5), y: number.of(4.5), sizeX: number.of(10), sizeY: number.of(10) },
  })

  // The selection lives in a UI SLOT, not on an entity: ui.setSlot stores
  // live expressions. Click handlers write it with ctx.emitSetter;
  // readers compose over selection.state (the field click routing uses the
  // id mirror; the probe field binds the label expression directly).
  const selection = hostApi.ui.setSlot("selection", {
    initial: { unit: unit1, id: string.of("unit-1"), label: string.of("unit-1") },
    setters: {
      select: (current, unit, id) => ({ unit: unit, id: string.of(id), label: string.of(id) }),
    },
  })

  // One shared blueprint: state.x/y publish the per-step position to BOTH the
  // real x/y keys (the areaOutlineView renders items from them, so the markers move
  // on screen) and the worldX/worldY readouts (assertion/screenshot evidence);
  // state.goal publishes (present) / removes (empty) the moveGoalX/Y keys.
  // The COLLISION world (feature/collision-extension): the walk
  // surface (participants, getArea, isStatic) lives on its own
  // extension declaration; the pathfinding config below consumes
  // it by reference (the required family reference).
  const world = runtime.extensions.collision({
    key: "world",
    entities: { or: [idFilter("map"), idFilter("unit-1"), idFilter("unit-2")] },
    // The board is the map's declared area — the static board rectangle
    // that replaces the sizeX/sizeY bounds group. Every mover needs a
    // footprint (the mover footprint contract): the units carry the 1x1
    // cell rectangle — non-static like the board, so they still collide
    // with nothing (the board never blocks; the verdict below opts every
    // participant out).
    getArea: (entity) => entity.id.isContainingExactly(string.of("map"))
      .ifTrue(() => list.of(area.fromRectangle(10, 10)))
      .or(() => list.of(area.fromRectangle(1, 1))),
    // The board IS the walk world: it never blocks (static footprints
    // block by default; the world rectangle opts out).
    isStatic: () => condition.of(false),
  })
  const route = runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    // Units per tick for this entity (the walker's rate source; the
    // per-order setGoal speed stays an optional override).
    speed: (entity) => number.of(1),
    collision: world,
    state: {
      x: (entity, next) => {
        entity.number_map.put("x", () => maybe.of(next))
        entity.number_map.put("worldX", () => maybe.of(next))
      },
      y: (entity, next) => {
        entity.number_map.put("y", () => maybe.of(next))
        entity.number_map.put("worldY", () => maybe.of(next))
      },
      goal: (entity, goal) => {
        goal.ifPresent((t) => {
          entity.number_map.put("moveGoalX", () => maybe.of(t.x))
          entity.number_map.put("moveGoalY", () => maybe.of(t.y))
        })
        goal.isEmpty().ifTrue(() => {
          entity.number_map.remove("moveGoalX")
          entity.number_map.remove("moveGoalY")
          return number.of(0) // inert branch value; ifTrue's result is unused
        })
      },
    },
  })

  // The single recurring move effect, parameterized by input.entityId.
  const move = runtime.setEffect({
    name: string.of("move-entity"),
    prepare: (ctx, input) => input,
    apply: (ctx, output) => {
      ctx.getMutableEntityBy(idFilter(output.entityId)).forEach((u) => {
        const r = u.withEffectExtensions(ctx, [route]).extensions.route
        r.setGoal({ groupId: string.of("map"), x: output.x, y: output.y, speed: number.of(1) })
        r.advance()
      })
    },
    reoccurAfterMs: (ctx, executionCount, input) => {
      let target = input.entityId
      ctx.getEntityBy(idFilter(input.entityId)).forEach((u) => {
        target = u
      })
      const active = target.withReadOnlyExtensions([route]).extensions.route.active()
      // Keep the schedule armed while the route is active; .ifTrue/.or is
      // the condition API's branch (eagerly evaluated), not an if statement.
      return active
        .isPresent()
        .ifTrue(() => maybe.of(number.of(1)))
        .or(() => maybe.none())
    },
  })

  // Action shell: UI args carry the command target id.
  const rtsMove = runtime.setAction({
    name: string.of("rts-move-to-cell"),
    apply: (ctx) => {
      ctx.emitEffect(move, { entityId: ctx.args.unit, x: ctx.args.x, y: ctx.args.y })
    },
  })

  const fieldBg = runtime.setAnimation(string.of("field-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("field_bg.png") }],
    duration: number.of(1),
  })
  const unit1Tex = runtime.setAnimation(string.of("unit-1-sprite"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit1.png") }],
    duration: number.of(1),
  })
  const unit2Tex = runtime.setAnimation(string.of("unit-2-sprite"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit2.png") }],
    duration: number.of(1),
  })
  // Selected variants: solid marker with a white border ring, rendered while
  // the unit is the selection slot's held entity.
  const unit1SelTex = runtime.setAnimation(string.of("unit-1-sel-sprite"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit1-sel.png") }],
    duration: number.of(1),
  })
  const unit2SelTex = runtime.setAnimation(string.of("unit-2-sel-sprite"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("unit2-sel.png") }],
    duration: number.of(1),
  })
  // Per-unit render descriptor: entity handle + plain/selected sprites. The
  // areaOutlineView item renderer looks entries up by id — a table lookup
  // replaces any conditional selection.
  const unitDescriptors = {
    "unit-1": { handle: unit1, sprite: unit1Tex, selected: unit1SelTex },
    "unit-2": { handle: unit2, sprite: unit2Tex, selected: unit2SelTex },
  }
  // The field window hosts the areaOutlineView: the window carries the position and
  // this test's 0.5-alpha teal checkerboard background; the view fills it and
  // its onInputWhileHovered implements the RTS loop for EMPTY cells:
  //  - click any cell => command the SLOT-HELD unit to pathfind (A*) there.
  // Clicks on a unit's own cell select it via the marker's onInputWhileHovered: the
  // marker covers its whole cell, so the view handler only ever sees empty
  // cells. Every branch is a condition combinator (eagerly evaluated) —
  // no control flow and no hidden global reads.
  hostApi.ui.window(
    "field",
    {
      panel: {
        width: hostApi.runtime.number.of(270),
        height: hostApi.runtime.number.of(270),
        x: number.of(300),
        y: number.of(60),
        background: {
          animation: fieldBg,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: false },
        },
      },
    },
    [
      hostApi.ui.areaOutlineView(
        "field-view",
        {
          group: "map",
          list: "members",
          panel: {
            width: 270,
            height: 270,
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                // A click on a group-bound view always carries a cursor cell. A
                // unit's own cell is covered by its marker, whose onInputWhileHovered owns that
                // click — so this handler only ever sees EMPTY cells: command the
                // unit held by the selection slot, via condition combinators.
                const x = ctx.input.cursor.getX()
                const y = ctx.input.cursor.getY()
                const isSel = (id) => selection.state.id.isContainingExactly(string.of(id))
                isSel("unit-1").ifTrue(() =>
                  ctx.emitAction(rtsMove, { unit: "unit-1", x: x, y: y }),
                )
                isSel("unit-2").ifTrue(() =>
                  ctx.emitAction(rtsMove, { unit: "unit-2", x: x, y: y }),
                )
              })
            },
          },
        },
        (item) => {
          // Per-unit descriptor lookup — no conditional expressions.
          const id = String(item.id)
          const d = unitDescriptors[id]
          // Godot's gui_input bubbling stops at the first Stop-filter control, and
          // the item marker covers its whole cell — so the marker itself carries
          // the onInputWhileHovered: clicking a unit writes the selection slot, while clicks
          // on empty cells fall through to the view handler above.
          return [
            hostApi.ui.window(id + "-cell", { panel: {} }, [
              hostApi.ui.panel(id + "-marker", {
                panel: {
                  width: hostApi.runtime.number.of(27),
                  height: hostApi.runtime.number.of(27),
                  // The background composes over the selection slot: the ringed
                  // sprite renders while this unit is the slot's selection.
                  background: () =>
                    selection.state.unit
                      .isSameEntity(d.handle)
                      .ifTrue(() => d.selected)
                      .or(() => d.sprite),
                  onInputWhileHovered: (ctx) =>
                    ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                      ctx.emitSetter(selection.setters.select, d.handle, id)
                    }),
                },
              }),
            ]),
          ]
        },
      ),
    ],
  )

  // PROBE: fixed-position screenshot window with this test's 0.5-alpha purple
  // checkerboard; the bound fields make the capture reflect the selection and
  // BOTH units' live positions.
  const probeBg = runtime.setAnimation(string.of("probe-bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("probe_bg.png") }],
    duration: number.of(1),
  })
  const row = (id, children) =>
    hostApi.ui.panel(id + "-row", { panel: { layout: "row" } }, children)
  hostApi.ui.window(
    "probe",
    {
      panel: {
        width: hostApi.runtime.number.of(260),
        height: hostApi.runtime.number.of(160),
        x: number.of(20),
        y: number.of(420),
        layout: "column",
        background: {
          animation: probeBg,
          fill: { width: "stretch", height: "stretch", keepAspectRatio: false },
        },
      },
    },
    [
      row("sel", [
        hostApi.ui.text("sel-label", "sel: "),
        // Bound straight to the slot: the field renders the slot's label.
        hostApi.ui.field("sel", { value: selection.state.label }),
      ]),
      row("u1", [
        hostApi.ui.text("u1-label", "u1: "),
        hostApi.ui.field("u1x", { entity: unit1, map: "number", name: "worldX", fallback: "0" }),
        hostApi.ui.text("u1-sep", ", "),
        hostApi.ui.field("u1y", { entity: unit1, map: "number", name: "worldY", fallback: "0" }),
      ]),
      row("u2", [
        hostApi.ui.text("u2-label", "u2: "),
        hostApi.ui.field("u2x", { entity: unit2, map: "number", name: "worldX", fallback: "0" }),
        hostApi.ui.text("u2-sep", ", "),
        hostApi.ui.field("u2y", { entity: unit2, map: "number", name: "worldY", fallback: "0" }),
      ]),
    ],
  )
}
