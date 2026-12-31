// ─── Selection ─────────────────────────────────────────────────────────────
// The selection filter and the generic click-to-toggle effect/action factory.
//
// REPLACEMENT SEMANTICS (the ecocide selection contract): selection is
// UNIQUE — selecting an entity clears `selected` on every other entity and
// sets it on the target. The toggle flavour survives for the SAME entity:
// re-clicking the currently-selected entity toggles it OFF (the detail
// window closes; the move/build gates read `selected > 0`, so every gated
// surface disarms together). Uniqueness is what lets the build module find
// its target with a plain [isResource, selected > 0] filter — at most one
// entity matches.
export const createSelectionModule = (hostApi, mcv) => {
    const { number, string, condition, maybe } = hostApi.runtime;
    // `selected > 0` drives BOTH the detail window's entity-view filter and
    // the move-order gate below (a move order is only issued while selected).
    // Absent `selected` never matches (the resource patches only materialise
    // the key through this effect's put).
    const isSelected = {
        filters: [
            (e) => e.number_map.get(string.of("selected"))
                .map((v) => v.isGreaterThan(number.of(0)))
                .orElse(condition.of(false)),
        ],
    };
    // One cached effect/action pair per entity, keyed by the entity id (the
    // view callbacks call toggleSelect(entity) every render tick; without the
    // cache every tick would re-register the pair).
    const cache = new Map();
    const toggleSelect = (entity) => {
        const key = String(entity.id);
        const hit = cache.get(key);
        if (hit !== undefined)
            return hit;
        // The toggle effect. Two passes, both through the branch contract (no
        // JS-side condition reads — the effect phase is the engine's):
        //  1. CLEAR pass: every OTHER selected entity is reset to 0 (the target
        //     passes its CURRENT value through unchanged — the toggle below owns
        //     it). Under replacement semantics this empties the previous
        //     selection, so the [resource, selected] discovery filter in the
        //     build module sees at most one match.
        //  2. TOGGLE pass: the target flips — on shows the detail window and
        //     arms the move/build gates; off closes the window and disarms them.
        //
        // The registered names carry the ENTITY ID suffix: the engine's action/
        // effect registry replaces entries on a duplicate NAME (one name = one
        // registration), and dispatch resolves the emitted handle's name against
        // that registry — so per-entity pairs sharing one fixed name would let
        // the LAST registrant hijack every entity's toggle (the MCV marker's
        // click would toggle whichever patch registered last). The suffix keeps
        // one name per pair; the "ecocide-toggle-select-" prefix is the spec's
        // registered-name scheme.
        const toggleSelectEffect = hostApi.runtime.setEffect({
            name: string.of("ecocide-toggle-select-effect:" + key),
            apply: (ctx) => {
                ctx.getMutableEntityBy({ filters: isSelected.filters })
                    .forEach((u) => u.number_map.put("selected", (cur) => u.isSameEntity(entity)
                    .ifTrue(() => cur)
                    .or(() => maybe.of(number.of(0)))));
                ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(entity)] })
                    .forEach((u) => u.number_map.put("selected", (cur) => cur.map((v) => v.isGreaterThan(number.of(0)))
                    .orElse(condition.of(false))
                    .ifTrue(() => maybe.of(number.of(0)))
                    .or(() => maybe.of(number.of(1)))));
            },
        });
        // The action shell the marker click emits (the same shape as the deploy
        // action: the action phase only emits; the effect owns the mutation).
        const action = hostApi.runtime.setAction({
            name: string.of("ecocide-toggle-select-action:" + key),
            apply: (ctx) => { ctx.emitEffect(toggleSelectEffect, {}); },
        });
        cache.set(key, action);
        return action;
    };
    // The MCV marker's click action: a thin wrapper kept for compatibility
    // (the map view's deps and index.ts wire this name).
    const toggleSelectMcv = toggleSelect(mcv);
    return { isSelected, toggleSelect, toggleSelectMcv };
};
