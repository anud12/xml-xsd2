(function (root, factory) {
    if (typeof module === 'object' && module.exports) {
        module.exports = factory(root);
    } else {
        root.__uiHost = factory(root);
    }
})(typeof globalThis !== 'undefined' ? globalThis : this,
function (root) {
    'use strict';

    var nodes = Object.create(null);
    var order = [];
    var stateNames = new Set();
    var stateSetters = new WeakMap();
    var stateLeaves = new WeakMap();

    // Read a ConditionExpression through the ifTrue/ifFalse branch protocol
    // (the raw boolean is not a property of the condition object).
    function condBool(c) {
        // One contract everywhere (canonical reader: the runtime's
        // __condToBool): a plain boolean passes through; an object reads
        // only through its ifTrue/ifFalse branch surface; anything else
        // false. Gated in practice — stateLeafType only classifies
        // condition objects, so bare booleans never reach this reader.
        if (typeof c === 'boolean') return c;
        var out;
        try { c.ifTrue(function () { out = true; }); } catch (e) { }
        if (out === undefined) { try { c.ifFalse(function () { out = false; }); } catch (e) { } }
        return out === true;
    }

    function stateLeafType(value) {
        if (typeof value === 'string') return 'string';
        if (typeof value === 'number' && Number.isFinite(value)) return 'number';
        if (!value || typeof value !== 'object') return null;
        if (root.__entityReferenceId && root.__entityReferenceId(value) !== undefined) return 'entity';
        if (typeof value.sum === 'function' && typeof value.value === 'number' && Number.isFinite(value.value)) return 'number';
        if (typeof value.isContainingExactly === 'function' && typeof value.value === 'string') return 'string';
        if (typeof value.ifTrue === 'function' && value.__isCondition === true) return 'condition';
        return null;
    }

    function stateExpression(value, type) {
        var leaf = stateLeaves.get(value);
        if (leaf) return leaf.current;
        if (typeof value !== 'object' || (type === 'condition' && typeof value.negate !== 'function')) {
            return root.host[type].of(type === 'condition' ? condBool(value) : value);
        }
        return value;
    }

    function stateRecord(value) {
        if (!value || typeof value !== 'object') return false;
        var proto = Object.getPrototypeOf(value);
        return proto === Object.prototype || proto === null;
    }

    function declareStateTree(initial, path) {
        var type = stateLeafType(initial);
        if (type) {
            var leaf = { type: type, current: stateExpression(initial, type) };
            leaf.live = new Proxy(Object.create(null), {
                get: function (_, key) {
                    var current = leaf.current;
                    // A condition leaf serializes through the branch protocol
                    // (condBool yields its raw boolean); other leaf types read .value.
                    if (key === 'toJSON') return function () { return leaf.type === 'condition' ? condBool(leaf.current) : leaf.current.value; };
                    var property = current[key];
                    return typeof property === 'function' ? property.bind(current) : property;
                },
                set: function () { return false; }
            });
            stateLeaves.set(leaf.live, leaf);
            return leaf;
        }
        if (!stateRecord(initial) || Object.keys(initial).length === 0) {
            throw new Error('ui.setSlot: expected a record or concrete expression at ' + path);
        }
        var children = Object.create(null);
        var live = Object.create(null);
        Object.keys(initial).forEach(function (key) {
            children[key] = declareStateTree(initial[key], path + '.' + key);
            live[key] = children[key].live;
        });
        return { children: children, live: Object.freeze(live) };
    }

    function collectStatePatch(tree, patch, path, changes) {
        if (!stateRecord(patch)) throw new Error('ui.emitSetter: expected a patch at ' + path);
        Object.keys(patch).forEach(function (key) {
            var child = tree.children[key];
            var value = patch[key];
            var childPath = path + '.' + key;
            if (!child) throw new Error('ui.emitSetter: unknown state key ' + childPath);
            if (child.children) {
                collectStatePatch(child, value, childPath, changes);
                return;
            }
            if (stateLeafType(value) !== child.type) {
                throw new Error('ui.emitSetter: expected a ' + child.type + ' expression at ' + childPath);
            }
            changes.push([child, stateExpression(value, child.type)]);
        });
    }
    var hoverWindows = Object.create(null);
    // Render lambdas for ui.entityList lists, keyed by list name. The engine
    // re-invokes these per entity during expansion (see expandEntityLists).
    // A list render returns an array of node ids; the items are flow children
    // placed by the parent's layout (insertion order).
    var entityListRenders = Object.create(null);
    // Item node ids materialized per container list by the last expansion, so
    // resetEntityViews can drop them and restore the list's marker between
    // engine ticks.
    var entityListItems = Object.create(null);
    // Live NumberReadOnlyExpression objects for declared panel position AND
    // size axes, keyed by node id then axis ("x"/"y"/"width"/"height"). The
    // engine re-evaluates them every tick via evalAllPanelPos and stamps the
    // resolved numbers into the snapshot's panel.x/y/width/height; the
    // serialized panel keeps the declaration-time number as the fallback
    // geometry.
    var panelPosExprs = Object.create(null);
    // { filter, render } entries for ui.entityView views, keyed by view name.
    // An entity view is NOT a node: the factory's handle stringifies to a
    // `$$entityView:` marker that a host node (window/panel) stores in its
    // children, and expansion splices the materialized items in at the marker.
    // The render lambda returns a LIST of node ids per entity; every item is
    // stamped with `options.entity = entityId`.
    var entityViewRenders = Object.create(null);
    // entityView name -> site index -> entityId -> [item node ids], from the
    // last expansion, so resetEntityViews can drop the items (including the
    // per-site clones) and restore each host's marker between engine ticks.
    var entityViewItems = Object.create(null);
    // Per-tick site counter per view name (reset with the items; expansion
    // increments it once per marker encountered, in scan order).
    var entityViewSites = Object.create(null);
    // Render lambdas + materialized item ids for ui.areaOutlineView views,
    // keyed by view name. Unlike entityView an area-outline view IS a node (a
    // window carrying group/viewWidth/viewHeight); the engine stamps each item's
    // cell geometry. The render lambda receives the entity proxy and returns a
    // LIST of node ids; each item may declare `panel.areaOutline` (a list of
    // { polygon, color, bodyColor, thickness }) whose `polygon` is an
    // `entity.polygon(name)` handle the engine resolves to view-local points.
    var areaOutlineViewRenders = Object.create(null);
    var areaOutlineViewItems = Object.create(null);
    var trackViewRenders = Object.create(null);
    var trackViewItems = Object.create(null);
    var trackViewEmptyCells = Object.create(null);
    var trackViewEmptyRender = Object.create(null);
    var trackViewHeaderRenders = Object.create(null);
    var trackViewHeaderIds = Object.create(null);
    var trackViewOverlays = Object.create(null);
    // Render lambdas for ui.sectorGrid views, keyed by view name. The render
    // takes a cell/portal descriptor (the grid's "container expression") and
    // returns a single node id; the engine positions + sizes that node from the
    // grid geometry, and the module sets its background/content.
    var sectorGridRenders = Object.create(null);
    // Item node ids (cell + portal windows) materialized per sector grid view
    // by the last expansion, so resetEntityViews can drop them and restore the
    // view's marker between engine ticks.
    var sectorGridItems = Object.create(null);
    // The single global screen: a top-level surface like a window. Each
    // setScreen call replaces the previous screen (and its subtree); the
    // per-call id keeps the replacement visible to the id-diff as a
    // remove + add.
    var screenCounter = 0;
    var currentScreen = null;
    // Registered fonts, keyed by name. setFont stores the resolved config
    // here; text/field nodes carry the config (plain JSON) on `font`.
    var fontRegistry = Object.create(null);
    var fontCounter = 0;

    function transport() {
        var t = root.__uiTransport;
        if (!t || typeof t.registerNode !== 'function') {
            throw new Error('ui: transport not installed on globalThis.__uiTransport');
        }
        return t;
    }

    var hoverReplacementIds = null;

    function requireId(id, kind) {
        if (typeof id !== 'string' || id.length === 0) {
            throw new Error('ui: mandatory id missing for ' + kind + ' node');
        }
        if (nodes[id] && !(hoverReplacementIds && hoverReplacementIds[id])) {
            throw new Error('ui: duplicate id "' + id + '" for ' + kind + ' node');
        }
    }

    // Cross-structure reference edges accept either a raw id string or a
    // registered *Expression handle (the object returned by set*/world.sectorGrid).
    // A handle carries its id on `.value`/`.name`/`.id` and a `toString`; this
    // normalizes it back to the plain id string the engine stores and matches on.
    function resolveId(v) {
        if (v == null) return v;
        if (typeof v === 'string') return v;
        if (typeof v === 'object') {
            if (typeof v.value === 'string' && v.value.length > 0) return v.value;
            if (typeof v.name === 'string' && v.name.length > 0) return v.name;
            if (typeof v.id === 'string' && v.id.length > 0) return v.id;
            if (typeof v.toString === 'function') {
                var s = String(v);
                if (s.length > 0 && s !== '[object Object]') return s;
            }
        }
        return String(v);
    }
    // Font reference for text/field nodes: a setFont handle, its name
    // string, or an inline config object. Resolves to the plain JSON config
    // { file, size, color, style? } that the engine forwards to the
    // renderer; null when no font is requested.
    function resolveFontRef(v) {
        if (v == null) return null;
        if (typeof v === 'string') {
            var reg = fontRegistry[v];
            if (reg) return reg;
            // Unregistered name: treat as an archive font path with the
            // engine defaults.
            return { file: v, size: 16, color: '#FFFFFF' };
        }
        if (typeof v === 'object') {
            if (v.__font) return v.__font;
            if (typeof v.file === 'string' && v.file.length > 0) {
                var c = { file: v.file };
                c.size = (typeof v.size === 'number' && v.size > 0) ? v.size : 16;
                c.color = (typeof v.color === 'string' && v.color.length > 0) ? v.color : '#FFFFFF';
                if (Array.isArray(v.style) && v.style.length > 0) c.style = v.style.slice();
                return c;
            }
            var key = resolveId(v);
            var byName = fontRegistry[key];
            if (byName) return byName;
            throw new Error('ui: unknown font reference "' + key + '"');
        }
        throw new Error('ui: fontRef must be a setFont handle, its name string, or a config object');
    }

    // A feedback text `value`: a StringExpression handle (which carries its
    // concrete string on `.value` and stringifies via toString/toJSON) or a raw
    // string. Resolves to the concrete string for validation / preview; "" when
    // the value is not a usable string.
    function stringExprToString(v) {
        if (typeof v === 'string') return v;
        if (v != null && typeof v === 'object') {
            if (typeof v.value === 'string') return v.value;
            if (typeof v.toString === 'function') {
                try { return String(v); } catch (e) { return ''; }
            }
        }
        return '';
    }

    // A child reference (a `children` element or a render result): a raw id
    // string or a node handle. Resolves to the plain id string the engine
    // stores; null when the value is not a usable reference.
    function childRefId(v) {
        if (typeof v === 'string') return v.length > 0 ? v : null;
        if (v != null && typeof v === 'object') {
            var s = resolveId(v);
            if (s.length > 0 && s !== '[object Object]') return s;
        }
        return null;
    }

    function childIds(children) {
        return (children || []).map(function (c) {
            var cid = childRefId(c);
            if (cid == null) {
                throw new Error('ui: children must be node ids or handles returned by ui.* factories');
            }
            return cid;
        });
    }

    function isMarker(c) {
        return typeof c === 'string' && c.indexOf('$$entityList:') === 0;
    }

    // Hover/border visuals carry a UiTexture shape ({ animation, fill,
    // nineSlice? }) or a bare animation reference. The engine needs a
    // concrete first-frame reference for the texture slot, so resolve the
    // animation with firstFrameRef and pass the paint rule / slice geometry
    // through.
    function resolveSlotVisual(v) {
        if (v == null) return null;
        if (typeof v === 'string') return v;
        if (!v || typeof v !== 'object') return null;
        if (v.animation != null) {
            var out = { animation: firstFrameRef(v.animation) };
            if (v.fill != null) out.fill = v.fill;
            if (v.nineSlice != null) out.nineSlice = v.nineSlice;
            return out;
        }
        return firstFrameRef(v);
    }

    // Hover visuals must carry a concrete texture reference (an archive path
    // or a sprite map ref) that the renderer can load directly; animation
    // registrations ({ frames: [...] }) resolve to their first frame's
    // reference.
    // Reads a registration duration that may be a plain number or a wrapped
    // NumberExpression ({ value }).
    function regDuration(reg) {
        if (!reg) return 1;
        var d = reg.duration;
        if (typeof d === 'number') return d;
        if (d && typeof d === 'object' && typeof d.value === 'number') return d.value;
        return 1;
    }

    function firstFrameRef(v) {
        if (typeof v === 'string' && v.length > 0) return v;
        if (!v || typeof v !== 'object') return null;
        // A named reference (a setAnimation handle or { name }) resolves
        // through the animation registration store.
        var frames = v.frames;
        if (!Array.isArray(frames) && typeof v.name === 'string') {
            var reg = (root.__registeredAnimations || {})[v.name];
            if (reg && Array.isArray(reg.frames)) frames = reg.frames;
        }
        if (!Array.isArray(frames)) return null;
        for (var i = 0; i < frames.length; i++) {
            var f = frames[i];
            if (typeof f === 'string' && f.length > 0) return f;
            if (f && typeof f === 'object' && f.sprite != null) {
                var s = f.sprite;
                if (typeof s === 'string' && s.length > 0) return s;
                if (typeof s === 'object' && s.__spriteMap) {
                    return JSON.stringify({
                        __spriteMap: true,
                        map: s.map,
                        layers: s.layers || []
                    });
                }
                if (typeof s === 'object' && typeof s.name === 'string') {
                    return s.name;
                }
            }
        }
        return null;
    }

    // A background may be a registered animation object (the registry
    // reference itself, with no name of its own). The renderer consumes a
    // named reference { name, duration, loop }, so resolve the object back to
    // its registry key by reference equality (ui.getAnimation returns the
    // stored object itself).
    function backgroundRef(v) {
        if (typeof v === 'function') {
            return { toJSON: function () { return backgroundRef(v()); } };
        }
        if (typeof v === 'string') return v;
        if (!v || typeof v !== 'object') return v;
        if (typeof v.name === 'string') {
            // A setAnimation handle stringifies to its bare name via toJSON,
            // which the engine would read as a static texture path. Normalize
            // it to a plain named reference (with the registration's timing).
            if (typeof v.toJSON === 'function') {
                var reg = (root.__registeredAnimations || {})[v.name];
                return {
                    name: v.name,
                    duration: regDuration(reg),
                    loop: !!(reg && reg.loop === true)
                };
            }
            return v;
        }
        // UiTexture shape: { animation, fill, nineSlice? }. Resolve the
        // animation ref (a registered object or {name}) and pass the paint
        // rule (fill) and slice geometry (nineSlice) through for the engine.
        if (v.animation != null) {
            var out = { animation: backgroundRef(v.animation), fill: v.fill };
            if (v.nineSlice != null) out.nineSlice = v.nineSlice;
            return out;
        }
        var store = root.__registeredAnimations || {};
        for (var k in store) {
            if (store[k] === v) {
                return {
                    name: k,
                    duration: typeof v.duration === 'number' ? v.duration : 1,
                    loop: v.loop === true
                };
            }
        }
        return v;
    }

    // A progress fill/track reference: a non-empty archive path string, a
    // named animation reference (the background shape, with a "name"), or a
    // UiTexture ({ animation, fill, nineSlice? }) whose animation is valid.
    function validProgressTexRef(v) {
        if (typeof v === 'string') return v.length > 0;
        if (!v || typeof v !== 'object') return false;
        if (v.animation != null) return validProgressTexRef(v.animation);
        return typeof v.name === 'string' && v.name.length > 0;
    }

    // A progress field (`value`/`min`/`max`) is a lambda
    // `(entity: EntityExpression) => NumberExpression` that either selects a
    // field off the entity's number map (e.g.
    // `(e) => e.number_map.get("hp").orElse(0)`) or returns a constant
    // NumberReadOnlyExpression (e.g. `(e) => number.of(3)`). We invoke the
    // lambda against a capturing proxy whose number_map.get records the
    // requested key and whose orElse records the default. When the lambda
    // selects a field the engine re-reads the key from the entity's number
    // data every tick and uses the captured orElse default when the key is
    // absent; when it returns a constant the value is used as-is (no re-read).
    // Returns { key, fallback } where key is null for a constant.
    function progressFieldRef(fn, entity, label) {
        var ref = { key: null, fallback: 0 };
        var proxy = {
            id: typeof entity === 'string' ? entity : (entity && entity.id),
            number_map: {
                get: function (key) {
                    ref.key = key;
                    return { orElse: function (def) { ref.fallback = def; return def; } };
                }
            },
            text_map: { get: function () { return ''; } },
            getNumber: function () { return undefined; },
            getText: function () { return ''; }
        };
        var result = fn(proxy);
        if (typeof ref.key !== 'string' || ref.key.length === 0) {
            // Constant lambda: no number_map.get call. In the simulation
            // number.of(n) yields a raw number; capture it as the fallback.
            var constant = typeof result === 'number' ? result
                : (result && typeof result.value === 'number' ? result.value : NaN);
            if (typeof constant !== 'number' || !isFinite(constant)) {
                throw new Error('ui: progress options.progress.' + label + ' lambda must select a number_map field or return a constant number');
            }
            return { key: null, fallback: constant };
        }
        if (typeof ref.fallback !== 'number' || !isFinite(ref.fallback)) {
            throw new Error('ui: progress options.progress.' + label + ' lambda .orElse default must be a finite number');
        }
        return ref;
    }

    // Capture each axis field independently so multiple bindings survive one invocation.
    function captureTrackAxis(fn) {
        function map() { return { get: function (key) { return { orElse: function (fallback) { return { key: key, fallback: fallback }; } }; } }; }
        var result = fn({ number_map: map(), text_map: map() });
        if (!result || typeof result !== 'object' || Array.isArray(result)) throw new Error('ui: invalid track axis');
        var axis = { keys: [], entries: {} };
        Object.keys(result).forEach(function (key) {
            if (!/^(0|-?[1-9]\d*)$/.test(key) || !Number.isSafeInteger(Number(key))) throw new Error('ui: invalid track index');
            var value = result[key], length = typeof value === 'number' ? value : value && value.length;
            var name = value && typeof value === 'object' ? value.name : null;
            function binding(v, type) {
                if (v == null) return null;
                if (typeof v === type) return { const: v };
                if (typeof v === 'object' && typeof v.key === 'string' && typeof v.fallback === type) return v;
                throw new Error('ui: invalid track binding');
            }
            axis.keys.push(Number(key));
            axis.entries[key] = { length: binding(length, 'number'), name: binding(name, 'string') };
        });
        return axis;
    }

    // A progress min/max is an entity-bound lambda (re-read every tick) or, if
    // omitted, a static default. Returns { key, fallback }: a lambda yields
    // { key: <captured field>, fallback: <orElse default> }; an omitted value
    // yields { key: null, fallback: <static default> }.
    function progressRange(opt, entity, label, staticDefault) {
        if (opt == null) {
            return { key: null, fallback: staticDefault };
        }
        if (typeof opt !== 'function') {
            throw new Error('ui: progress options.progress.' + label + ' must be a lambda (entity) => NumberExpression');
        }
        var ref;
        try {
            ref = progressFieldRef(opt, entity, label);
        } catch (e) {
            throw new Error('ui: progress options.progress.' + label + ' lambda threw: ' + (e && e.message));
        }
        return ref;
    }

    // Unwrap a NumberReadOnlyExpression to a concrete number. The only
    // accepted inputs are expression values: entity reads and arithmetic
    // results arrive as wrapped objects carrying _raw/value, while
    // number.of(n) evaluates to its raw number in the sim runtime (see
    // sim_entry.rs `number.of`). Both forms are read live, so re-unwraping an
    // entity-bound expression every tick tracks the entity's current number
    // map. Anything else (lambda, string, bare object) throws.
    function unwrapNumberExpr(v) {
        if (typeof v === 'number') return v;
        if (v && typeof v === 'object') {
            if (v._raw !== undefined) return Number(v._raw);
            if (v.value !== undefined) return Number(v.value);
        }
        throw new Error('ui: panel position/size axis is not a number expression');
    }

    // Panel position AND size axes (x/y/width/height) are
    // NumberReadOnlyExpressions or raw numbers (the declaration writes static
    // geometry as number.of(n); a bare raw number is still accepted and
    // freezes). Expression objects (entity reads, arithmetic results;
    // number.of(n) evaluates to a raw number in the sim) are registered per
    // node (panelPosExprs) and re-evaluated by the engine every tick
    // (evalAllPanelPos), which stamps the resolved number into
    // panel.x/y/width/height. The axis value serialized into the snapshot is the
    // declaration-time number, so a missing or throwing expression leaves the
    // declared/default geometry in place. Raw numbers freeze at their
    // declaration-time value (they are never re-stamped, so later mutations
    // of a shared options object still flow through). A non-expression value
    // (e.g. a leftover lambda) drops the axis.
    function capturePanelPositionAxes(panel, id) {
        ['x', 'y', 'width', 'height'].forEach(function (key) {
            var v = panel[key];
            if (v == null) return;
            if (typeof v === 'function') { delete panel[key]; return; }
            var declared;
            try { declared = unwrapNumberExpr(v); } catch (e) { delete panel[key]; return; }
            if (!isFinite(declared)) { delete panel[key]; return; }
            panel[key] = declared;
            // Only live expression objects are re-evaluated per tick; a raw
            // number (the number.of(n) value form) stays static geometry.
            if (v && typeof v === 'object') {
                var reg = panelPosExprs[id] || (panelPosExprs[id] = Object.create(null));
                reg[key] = v;
            }
        });
    }

    // Evaluate every registered panel position AND size axis against live
    // entity state. Returns { nodeId: { x?, y?, width?, height? } }; axes
    // whose expression throws or resolves non-finite are omitted (the engine
    // keeps the declared geometry for them).
    function evalAllPanelPos() {
        var out = Object.create(null);
        Object.keys(panelPosExprs).forEach(function (id) {
            var reg = panelPosExprs[id];
            var res = null;
            ['x', 'y', 'width', 'height'].forEach(function (key) {
                var expr = reg[key];
                if (expr === undefined) return;
                try {
                    var n = unwrapNumberExpr(expr);
                    if (isFinite(n)) { res = res || {}; res[key] = n; }
                } catch (e) {
                    // Throwing expression: keep the declared geometry.
                }
            });
            if (res) out[id] = res;
        });
        return out;
    }

    function validateWindowTitle(panel, id) {
        var title = panel && panel.title;
        if (title == null || typeof title !== 'object' || Array.isArray(title)) return;
        var background = title.background;
        var valid = typeof background === 'string' && background.length > 0
            || background != null && typeof background === 'object' && !Array.isArray(background)
                && (background.animation != null || background.name != null);
        if (!valid) throw new Error('ui: window "' + id + '" title.background is required (UiTexture)');
    }

    function normalizeOptions(options) {
        if (!options || typeof options !== 'object') return options;
        var title = options.title;
        var normalizeTitle = title != null && typeof title === 'object' && !Array.isArray(title)
            && title.background != null && typeof title.background !== 'string';
        if (normalizeTitle) {
            var titleBackground = backgroundRef(title.background);
            if (titleBackground !== title.background) {
                title.background = titleBackground;
            }
        }
        if (options.background == null) return options;
        var copy = null;
        function out() {
            if (!copy) {
                copy = {};
                for (var k in options) {
                    if (Object.prototype.hasOwnProperty.call(options, k)) copy[k] = options[k];
                }
            }
            return copy;
        }
        if (options.background != null) {
            var bg = backgroundRef(options.background);
            if (bg !== options.background) out().background = bg;
        }
        return copy || options;
    }

    function resolveHoverOptions(options) {
        if (!options || typeof options !== 'object') return options;
        var h = options.onHover;
        if (!h || typeof h !== 'object') return options;
        var needCopy = (h.texture != null && typeof h.texture !== 'string')
            || (h.background != null && typeof h.background !== 'string');
        if (!needCopy) return options;
        var copy = {};
        for (var k in options) {
            if (Object.prototype.hasOwnProperty.call(options, k)) copy[k] = options[k];
        }
        // Preserve all hover fields, including callbacks, while resolving visual
        // handles. The bridge is responsible for preparing function values.
        copy.onHover = {};
        for (var hk in h) {
            if (Object.prototype.hasOwnProperty.call(h, hk)) copy.onHover[hk] = h[hk];
        }
        if (copy.onHover.texture != null && typeof copy.onHover.texture !== 'string') {
            copy.onHover.texture = resolveSlotVisual(copy.onHover.texture);
        }
        if (copy.onHover.background != null && typeof copy.onHover.background !== 'string') {
            copy.onHover.background = resolveSlotVisual(copy.onHover.background);
        }
        return copy;
    }

    // A border's texture must carry a concrete texture reference (like the
    // hover visuals); an animation registration ({ frames: [...] }) resolves
    // to its first frame's reference.
    function resolveBorderOptions(options) {
        if (!options || typeof options !== 'object') return options;
        var b = options.border;
        if (!b || typeof b !== 'object' || Array.isArray(b)) return options;
        if (b.texture == null || typeof b.texture === 'string') return options;
        b.texture = resolveSlotVisual(b.texture);
        return options;
    }

    function validateWindowBorder(panel, id) {
        var border = panel && panel.border;
        if (!border || typeof border !== 'object' || Array.isArray(border)) return;
        var texture = border.texture;
        var validTexture = typeof texture === 'string' && texture.length > 0
            || texture != null && typeof texture === 'object' && texture.animation != null;
        if (!validTexture || typeof border.width !== 'number' || !Number.isFinite(border.width) || border.width <= 0) {
            throw new Error('ui: window "' + id + '" border requires texture (UiTexture) and width (number)');
        }
        if (border.placement !== 'inside' && border.placement !== 'outside') {
            throw new Error('ui: window "' + id + '" border.placement must be "inside" or "outside"');
        }
    }

    // An overflow scrollbar's texture slots (`overflow.texture.track/grabber`)
    // carry the same animation-ref shape as a background, so resolve their
    // animation handles to named references. Without this a setAnimation handle
    // survives to JSON.stringify (its toJSON yields the bare name), and the
    // engine's parse_background_ref ignores a bare string, so the texture is
    // dropped and the renderer keeps its default scrollbars.
    function normalizeOverflowOptions(options) {
        if (!options || typeof options !== 'object') return options;
        var ov = options.overflow;
        if (!ov || typeof ov !== 'object') return options;
        var tex = ov.texture;
        if (!tex || typeof tex !== 'object') return options;
        var track = tex.track;
        var grabber = tex.grabber;
        var needTrack = track != null && typeof track === 'object';
        var needGrabber = grabber != null && typeof grabber === 'object';
        if (!needTrack && !needGrabber) return options;
        var copy = {};
        for (var k in options) {
            if (Object.prototype.hasOwnProperty.call(options, k)) copy[k] = options[k];
        }
        var newOv = {};
        for (var ok in ov) {
            if (Object.prototype.hasOwnProperty.call(ov, ok)) newOv[ok] = ov[ok];
        }
        var newTex = {};
        for (var tk in tex) {
            if (Object.prototype.hasOwnProperty.call(tex, tk)) newTex[tk] = tex[tk];
        }
        if (needTrack) newTex.track = backgroundRef(track);
        if (needGrabber) newTex.grabber = backgroundRef(grabber);
        newOv.texture = newTex;
        copy.overflow = newOv;
        return copy;
    }

    /// Marks the children slot of a container list with `name`: the engine
    /// replaces this marker with the ids the render lambda declares, one item
    /// per entity of the container.
    function entityListMarker(name) {
        return '$$entityList:' + name;
    }

    // Marks the children slot of a sector grid view with `name`: same marker
    // mechanism as container views, but the engine materializes one cell
    // window per footprint square (positioned by cellSize) and one thin marker
    // per portal from the runtime's computed grid, not from a render lambda.
    function sectorGridMarker(name) {
        return '$$sectorGrid:' + name;
    }

    function isSectorGridMarker(c) {
        return typeof c === 'string' && c.indexOf('$$sectorGrid:') === 0;
    }

    // Marks a host node's children slot where a ui.entityView handle was
    // embedded. The view itself is not a node: expansion replaces the marker
    // with the item ids the filter produced for that site.
    function entityViewMarker(name) {
        return '$$entityView:' + name;
    }

    function isEntityViewMarker(c) {
        return typeof c === 'string' && c.indexOf('$$entityView:') === 0;
    }

    // Marks a ui.areaOutlineView window's children slot. The view node is a
    // real window; expansion replaces the marker with the item ids the render
    // lambda produced for the container's entities.
    function areaOutlineViewMarker(name) {
        return '$$areaOutlineView:' + name;
    }

    function isAreaOutlineViewMarker(c) {
        return typeof c === 'string' && c.indexOf('$$areaOutlineView:') === 0;
    }

    /// Replaces the marker in each node's children with the ids the stored
    /// render lambda declared for that node's container entities. The render
    /// lambda is declarative: re-invoking it per entity re-registers the same
    /// item node ids, so the engine's id-diff reconciles add/update/remove.
    /// `entitiesFor(node.options.group, node.options.list)` is injected by the engine and must return an array
    /// of entity ids for the list's container (empty array when unknown).
    /// `entityFor(id)` resolves each id to its read-only entity expression.
    function expandEntityLists(entitiesFor, entityFor) {
        for (var i = 0; i < order.length; i++) {
            var node = nodes[order[i]];
            if (!node || node.kind !== 'division') continue;
            if (!Array.isArray(node.children)) continue;
            var changed = false;
            for (var j = 0; j < node.children.length; j++) {
                var c = node.children[j];
                if (!isMarker(c)) continue;
                var name = c.slice('$$entityList:'.length);
                var render = entityListRenders[name];
                var entities = (typeof entitiesFor === 'function' && render)
                    ? entitiesFor(node.options.group, node.options.list) : [];
                var itemIds = [];
                if (render && Array.isArray(entities)) {
                    for (var e = 0; e < entities.length; e++) {
                        var result = render({ id: entities[e], index: e, entity: entityFor(entities[e]) });
                        if (result == null) continue;
                        var arr = Array.isArray(result) ? result : [result];
                        for (var k = 0; k < arr.length; k++) {
                            var cid2 = childRefId(arr[k]);
                            if (cid2 != null) itemIds.push(cid2);
                        }
                    }
                }
                entityListItems[name] = itemIds;
                for (var m = itemIds.length - 1; m >= 0; m--) {
                    node.children.splice(j, 0, itemIds[m]);
                }
                node.children.splice(j + itemIds.length, 1);
                changed = true;
                break;
            }
            if (changed) {
                // Children were replaced; re-scan this node in case the render
                // declared further markers (nested container lists).
                i--;
            }
        }
    }

    /// Deep-copies a registered item subtree with every id suffixed by
    /// `suffix` (per-site entity view instances) and registers the copies.
    /// Returns the cloned root's id, or null when the source is absent.
    function cloneSubtree(id, suffix) {
        if (!nodes[id]) return null;
        function walk(oldId) {
            var src = nodes[oldId];
            if (!src) return oldId;
            var copy = JSON.parse(JSON.stringify(src));
            copy.id = oldId + suffix;
            if (Array.isArray(src.children)) {
                copy.children = src.children.map(walk);
            }
            register(copy);
            return copy.id;
        }
        return walk(id);
    }

    /// Re-expands every ui.entityView: for each `$$entityView:` marker found
    /// in a host node's children, evaluates the view's filter over every
    /// entity (globalThis.__entityIds, sorted for a stable order) and splices
    /// the items in at the marker. Each marker is a SITE: the first site
    /// invokes the render lambda once per matched entity (stamping every item
    /// with `options.entity`); later sites clone site 0's item subtrees with
    /// ids suffixed `@site` (the render is never re-invoked per site, so its
    /// id-unique registrations stay unique). The render must return a list of
    /// node ids.
    function expandEntityViews() {
        var idList = (typeof root.__entityIds === 'function') ? root.__entityIds() : [];
        if (!Array.isArray(idList)) idList = [];
        var allIds = idList.slice().sort();
        for (var i = 0; i < order.length; i++) {
            var node = nodes[order[i]];
            if (!node || !Array.isArray(node.children)) continue;
            var changed = false;
            for (var j = 0; j < node.children.length; j++) {
                var c = node.children[j];
                if (!isEntityViewMarker(c)) continue;
                var name = c.slice('$$entityView:'.length);
                var entry = entityViewRenders[name];
                if (!entry) continue;
                var site = entityViewSites[name] || 0;
                entityViewSites[name] = site + 1;
                var matched = [];
                for (var m = 0; m < allIds.length; m++) {
                    var proxy = (typeof root.__entityProxy === 'function')
                        ? root.__entityProxy(allIds[m]) : allIds[m];
                    var hit = (typeof root.__evalFilterArg === 'function')
                        ? root.__evalFilterArg(entry.filter, proxy) : false;
                    if (hit) matched.push(allIds[m]);
                }
                var byEntity = Object.create(null);
                if (site === 0) {
                    for (var e = 0; e < matched.length; e++) {
                        var entityId = matched[e];
                        var renderEntity = (typeof root.__entityProxy === 'function')
                            ? root.__entityProxy(entityId) : entityId;
                        var result = entry.render(renderEntity, e);
                        if (!Array.isArray(result)) {
                            throw new Error('ui: entityView "' + name + '" render must return a list of node ids');
                        }
                        var entItems = [];
                        for (var k = 0; k < result.length; k++) {
                            var vid = childRefId(result[k]);
                            if (vid == null) continue;
                            // Stamp the item with its entity; clones inherit
                            // the stamp from the copied options.
                            var itemNode = nodes[vid];
                            if (itemNode) {
                                if (!itemNode.options || typeof itemNode.options !== 'object') itemNode.options = {};
                                itemNode.options.entity = entityId;
                            }
                            entItems.push(vid);
                        }
                        if (entItems.length) byEntity[entityId] = entItems;
                    }
                } else {
                    // Per-site instance: clone site 0's items for this site.
                    var base = (entityViewItems[name] || {})[0] || {};
                    for (var b = 0; b < matched.length; b++) {
                        var baseItems = base[matched[b]];
                        if (!baseItems) continue;
                        var clones = [];
                        for (var q = 0; q < baseItems.length; q++) {
                            var placed = cloneSubtree(baseItems[q], '@' + site);
                            if (placed != null) clones.push(placed);
                        }
                        if (clones.length) byEntity[matched[b]] = clones;
                    }
                }
                if (!entityViewItems[name]) entityViewItems[name] = {};
                entityViewItems[name][site] = byEntity;
                var itemIds = [];
                matched.forEach(function (eid) {
                    (byEntity[eid] || []).forEach(function (id) { itemIds.push(id); });
                });
                if (itemIds.length > 0) {
                    node.children.splice.apply(node.children, [j, 1].concat(itemIds));
                    changed = true;
                    i--;
                    break;
                }
                // No items this expansion: keep the marker in place so later ticks
                // can still find the view. resetEntityViews only restores markers
                // where items existed, so a view whose filter matched nothing would
                // otherwise lose its marker permanently (the splice above consumed
                // it even with an empty item list).
            }
            if (changed) i--;
        }
    }

    /// Re-expands every ui.areaOutlineView: for each `$$areaOutlineView:`
    /// marker in a view window's children, resolves the container's entities
    /// (`entitiesFor(group, list)`), invokes the render lambda with each entity's
    /// proxy, and splices the returned item ids in at the marker. Every item is
    /// stamped with `options.entity` so the engine's geometry pass can position
    /// it; the render lambda is what supplies each item's `panel.areaOutline`.
    function expandAreaOutlineViews(entitiesFor) {
        for (var i = 0; i < order.length; i++) {
            var node = nodes[order[i]];
            if (!node || node.kind !== 'window') continue;
            if (!Array.isArray(node.children)) continue;
            var changed = false;
            for (var j = 0; j < node.children.length; j++) {
                var c = node.children[j];
                if (!isAreaOutlineViewMarker(c)) continue;
                var name = c.slice('$$areaOutlineView:'.length);
                var render = areaOutlineViewRenders[name];
                var cid = node.options && node.options.group;
                var entities = (typeof entitiesFor === 'function' && render && typeof cid === 'string')
                    ? entitiesFor(cid, node.options.list) : [];
                var itemIds = [];
                if (render && Array.isArray(entities)) {
                    for (var e = 0; e < entities.length; e++) {
                        var entityId = entities[e];
                        var renderEntity = (typeof root.__entityProxy === 'function')
                            ? root.__entityProxy(entityId) : entityId;
                        var result = render(renderEntity, e);
                        if (!Array.isArray(result)) {
                            throw new Error('ui: areaOutlineView "' + name + '" render must return a list of node ids');
                        }
                        for (var k = 0; k < result.length; k++) {
                            var vid = childRefId(result[k]);
                            if (vid == null) continue;
                            var itemNode = nodes[vid];
                            if (itemNode) {
                                if (!itemNode.options || typeof itemNode.options !== 'object') itemNode.options = {};
                                itemNode.options.entity = entityId;
                            }
                            itemIds.push(vid);
                        }
                    }
                }
                areaOutlineViewItems[name] = itemIds;
                for (var m = itemIds.length - 1; m >= 0; m--) {
                    node.children.splice(j, 0, itemIds[m]);
                }
                node.children.splice(j + itemIds.length, 1);
                changed = true;
                break;
            }
            if (changed) i--;
        }
    }

    /// Re-expands every sector grid view's marker against the runtime's
    /// computed grids (globalThis.__uiSectorGrids, gridId -> { cells, portals
    /// }). For each footprint cell a window node is placed at
    /// (x*cellSize, y*cellSize) with span (cellSize, cellSize); for each
    /// portal a thin marker is centered on the shared boundary edge. The view
    /// node carries options.grid (grid id), options.cellSize (default 32) and
    /// options.portalThickness (default 6).
    function expandSectorGrids() {
        var grids = root.__uiSectorGrids || {};
        for (var i = 0; i < order.length; i++) {
            var node = nodes[order[i]];
            if (!node || node.kind !== 'window') continue;
            if (!Array.isArray(node.children)) continue;
            var changed = false;
            for (var j = 0; j < node.children.length; j++) {
                var c = node.children[j];
                if (!isSectorGridMarker(c)) continue;
                var name = c.slice('$$sectorGrid:'.length);
                var gridId = node.options && node.options.grid;
                var cellSize = (node.options && typeof node.options.cellSize === 'number' && node.options.cellSize > 0)
                    ? node.options.cellSize : 32;
                var thickness = (node.options && typeof node.options.portalThickness === 'number' && node.options.portalThickness > 0)
                    ? node.options.portalThickness : 6;
                // Gap between adjacent cells: each cell is inset by gap/2 on
                // every side, so the space between two neighbors is `gap`.
                var cellGap = (node.options && typeof node.options.cellGap === 'number' && node.options.cellGap > 0)
                    ? node.options.cellGap : 0;
                if (cellGap >= cellSize) cellGap = cellSize;
                var cellInset = cellGap / 2;
                var grid = (typeof gridId === 'string') ? grids[gridId] : null;
                var render = sectorGridRenders[name];
                var itemIds = [];
                if (render && grid) {
                    // One item per footprint cell: the render returns a node id
                    // (the module sets its content/background) and the engine
                    // stamps its geometry from (x, y) * cellSize.
                    var cells = grid.cells || [];
                    // Map of "x,y" -> container so each cell can tell whether an
                    // adjacent square belongs to the same container.
                    var containerByXY = Object.create(null);
                    for (var ck = 0; ck < cells.length; ck++)
                        containerByXY[cells[ck].x + ',' + cells[ck].y] = cells[ck].container;
                    for (var ci = 0; ci < cells.length; ci++) {
                        var cell = cells[ci];
                        var pid = render({
                            id: name + '-cell-' + cell.x + '-' + cell.y,
                            index: ci,
                            sector: 'cell',
                            x: cell.x,
                            y: cell.y,
                            container: cell.container
                        });
                        var itemId = Array.isArray(pid) ? pid[0] : pid;
                        var gid = childRefId(itemId);
                        if (gid == null) continue;
                        itemIds.push(gid);
                        var in1 = nodes[gid];
                        if (in1) {
                            if (!in1.options || typeof in1.options !== 'object') in1.options = {};
                            // Extend toward a same-container neighbour (no inset, so
                            // same-container cells read as one continuous region) and
                            // inset toward a different/absent neighbour (gap boundary).
                            var sameL = containerByXY[(cell.x - 1) + ',' + cell.y] === cell.container;
                            var sameR = containerByXY[(cell.x + 1) + ',' + cell.y] === cell.container;
                            var sameT = containerByXY[cell.x + ',' + (cell.y - 1)] === cell.container;
                            var sameB = containerByXY[cell.x + ',' + (cell.y + 1)] === cell.container;
                            var left = sameL ? cell.x * cellSize : cell.x * cellSize + cellInset;
                            var right = sameR ? (cell.x + 1) * cellSize : (cell.x + 1) * cellSize - cellInset;
                            var top = sameT ? cell.y * cellSize : cell.y * cellSize + cellInset;
                            var bottom = sameB ? (cell.y + 1) * cellSize : (cell.y + 1) * cellSize - cellInset;
                            if (!in1.options.panel || typeof in1.options.panel !== 'object') in1.options.panel = {};
                            in1.options.panel.x = left;
                            in1.options.panel.y = top;
                            in1.options.panel.width = right - left;
                            in1.options.panel.height = bottom - top;
                            in1.options.cell = cell.x + ',' + cell.y;
                            in1.options.sector = 'cell';
                            in1.options.container = cell.container;
                        }
                    }
                    // One node per portal. Facing portals are a single edge-to-edge
                    // line; non-facing (diagonal) portals become a Manhattan path of a
                    // few axis-aligned segments that travel along the GAPS between cells
                    // (the "streets"), turning only at street intersections. Each segment
                    // is a headless filled rect of width `thickness`.
                    var portals = grid.portals || [];
                    // Street center of an E/W door: the gap boundary it faces (a multiple
                    // of cellSize). The visible building edge sits inset from it.
                    function streetX(side, cell) {
                        return side === 'E' ? (cell[0] + 1) * cellSize : cell[0] * cellSize;
                    }
                    function streetY(side, cell) {
                        return side === 'S' ? (cell[1] + 1) * cellSize : cell[1] * cellSize;
                    }
                    // Position along an E/W door's street (the opening's span center, y).
                    function doorY(side, cell, span, len) {
                        return (cell[1] + span + len / 2) * cellSize;
                    }
                    // Position along an N/S door's street (the opening's span center, x).
                    function doorX(side, cell, span, len) {
                        return (cell[0] + span + len / 2) * cellSize;
                    }
                    // Nearest street line (a multiple of cellSize) to a coordinate.
                    function nearestStreet(v) {
                        var k = v / cellSize;
                        var fl = k - (k % 1);
                        var fr = fl + 1;
                        return (k - fl <= fr - k) ? fl * cellSize : fr * cellSize;
                    }
                    for (var pi = 0; pi < portals.length; pi++) {
                        var p = portals[pi];
                        var a = p.a || {};
                        var b = p.b || {};
                        var acell = a.cell || [0, 0];
                        var bcell = b.cell || [0, 0];
                        var aspan = typeof a.span === 'number' ? a.span : 0;
                        var alen = (typeof a.length === 'number' && a.length > 0) ? a.length : 1;
                        var bspan = typeof b.span === 'number' ? b.span : 0;
                        var blen = (typeof b.length === 'number' && b.length > 0) ? b.length : 1;
                        // A "facing" portal joins two openings on opposing sides that line
                        // up on the same axis — directly adjacent or across one or more blank
                        // squares. Render one solid line that starts on a's visible cell edge
                        // and ends on b's, so there is neither a gap nor an inset at either end.
                        var facing = b.cell && b.side &&
                            ((a.side === 'E' && b.side === 'W' && acell[1] === bcell[1] && bcell[0] > acell[0]) ||
                             (a.side === 'W' && b.side === 'E' && acell[1] === bcell[1] && acell[0] > bcell[0]) ||
                             (a.side === 'S' && b.side === 'N' && acell[0] === bcell[0] && bcell[1] > acell[1]) ||
                             (a.side === 'N' && b.side === 'S' && acell[0] === bcell[0] && acell[1] > bcell[1]));
                        if (facing) {
                            var lr;
                            if (a.side === 'E' || a.side === 'W') {
                                var lcell = a.side === 'E' ? acell : bcell;
                                var rcell = a.side === 'E' ? bcell : acell;
                                var hsp = a.side === 'E' ? aspan : bspan;
                                var hln = a.side === 'E' ? alen : blen;
                                var x0 = (lcell[0] + 1) * cellSize - cellInset;
                                var x1 = rcell[0] * cellSize + cellInset;
                                var cym = (lcell[1] + hsp + hln / 2) * cellSize;
                                lr = { x: x0, y: cym - thickness / 2, w: x1 - x0, h: thickness };
                            } else {
                                var tcell = a.side === 'S' ? acell : bcell;
                                var ucell = a.side === 'S' ? bcell : acell;
                                var vsp = a.side === 'S' ? aspan : bspan;
                                var vln = a.side === 'S' ? alen : blen;
                                var y0 = (tcell[1] + 1) * cellSize - cellInset;
                                var y1 = ucell[1] * cellSize + cellInset;
                                var cxm = (tcell[0] + vsp + vln / 2) * cellSize;
                                lr = { x: cxm - thickness / 2, y: y0, w: thickness, h: y1 - y0 };
                            }
                            itemIds.push(register({
                                id: name + '-portal-' + pi,
                                kind: 'window',
                                options: {
                                    panel: { x: lr.x, y: lr.y, width: lr.w, height: lr.h },
                                    portalArrow: true,
                                    portalLine: true,
                                    sector: 'portal',
                                    portal: p.id
                                },
                                children: []
                            }));
                        } else {
                            // A non-facing portal (e.g. a diagonal link) joins two openings
                            // on different boundary edges. Treat the cells as buildings and
                            // the gaps between them as streets: build an axis-aligned
                            // polyline that only runs along street lines (multiples of
                            // cellSize), turning at street intersections, from a's door to
                            // b's door. Stroke it as one rect per segment plus a
                            // thickness x thickness square at each internal corner so the
                            // joints read as smooth rectangles rather than notches.
                            var vertA = a.side === 'E' || a.side === 'W';
                            var vertB = b.side === 'E' || b.side === 'W';
                            var inX = function (side, cell) {
                                return side === 'E' ? (cell[0] + 1) * cellSize - cellInset : cell[0] * cellSize + cellInset;
                            };
                            var inY = function (side, cell) {
                                return side === 'S' ? (cell[1] + 1) * cellSize - cellInset : cell[1] * cellSize + cellInset;
                            };
                            var pts = [];
                            if (vertA && vertB) {
                                // Both doors face a vertical street: A stub, up/down A's
                                // street to a cross-street, across it, up/down B's street, B stub.
                                var ax = streetX(a.side, acell), ay = doorY(a.side, acell, aspan, alen);
                                var bx = streetX(b.side, bcell), by = doorY(b.side, bcell, bspan, blen);
                                var cross = nearestStreet((ay + by) / 2);
                                pts = [
                                    { x: inX(a.side, acell), y: ay },
                                    { x: ax, y: ay },
                                    { x: ax, y: cross },
                                    { x: bx, y: cross },
                                    { x: bx, y: by },
                                    { x: inX(b.side, bcell), y: by }
                                ];
                            } else if (!vertA && !vertB) {
                                // Both doors face a horizontal street: mirror of the above.
                                var aax = doorX(a.side, acell, aspan, alen), aay = streetY(a.side, acell);
                                var bax = doorX(b.side, bcell, bspan, blen), bay = streetY(b.side, bcell);
                                var crossX = nearestStreet((aax + bax) / 2);
                                pts = [
                                    { x: aax, y: inY(a.side, acell) },
                                    { x: aax, y: aay },
                                    { x: crossX, y: aay },
                                    { x: crossX, y: bay },
                                    { x: bax, y: bay },
                                    { x: bax, y: inY(b.side, bcell) }
                                ];
                            } else if (vertA) {
                                // A faces a vertical street, B a horizontal one: L at their
                                // intersection (A's street-x, B's street-y).
                                var ax2 = streetX(a.side, acell), ay2 = doorY(a.side, acell, aspan, alen);
                                var bax2 = doorX(b.side, bcell, bspan, blen), bay2 = streetY(b.side, bcell);
                                pts = [
                                    { x: inX(a.side, acell), y: ay2 },
                                    { x: ax2, y: ay2 },
                                    { x: ax2, y: bay2 },
                                    { x: bax2, y: bay2 },
                                    { x: bax2, y: inY(b.side, bcell) }
                                ];
                            } else {
                                // A faces a horizontal street, B a vertical one: L at their
                                // intersection (B's street-x, A's street-y).
                                var aax3 = doorX(a.side, acell, aspan, alen), aay3 = streetY(a.side, acell);
                                var bax3 = streetX(b.side, bcell), bay3 = doorY(b.side, bcell, bspan, blen);
                                pts = [
                                    { x: aax3, y: inY(a.side, acell) },
                                    { x: aax3, y: aay3 },
                                    { x: bax3, y: aay3 },
                                    { x: bax3, y: bay3 },
                                    { x: inX(b.side, bcell), y: bay3 }
                                ];
                            }
                            var half = thickness / 2;
                            for (var si = 0; si < pts.length - 1; si++) {
                                var p1 = pts[si], p2 = pts[si + 1];
                                var sx, sy, sw, sh;
                                if (p1.y === p2.y) {
                                    sx = p1.x < p2.x ? p1.x : p2.x; sw = p2.x - p1.x; if (sw < 0) sw = -sw;
                                    sy = p1.y - half; sh = thickness;
                                } else {
                                    sx = p1.x - half; sw = thickness;
                                    sy = p1.y < p2.y ? p1.y : p2.y; sh = p2.y - p1.y; if (sh < 0) sh = -sh;
                                }
                                if (sw <= 0 && sh <= 0) continue;
                                itemIds.push(register({
                                    id: name + '-portal-' + pi + (si === 0 ? '' : '-s' + si),
                                    kind: 'window',
                                    options: {
                                        panel: { x: sx, y: sy, width: sw, height: sh },
                                        portalArrow: true,
                                        portalLine: true,
                                        sector: 'portal',
                                        portal: p.id
                                    },
                                    children: []
                                }));
                            }
                            for (var ci = 1; ci < pts.length - 1; ci++) {
                                var cp = pts[ci];
                                itemIds.push(register({
                                    id: name + '-portal-' + pi + '-c' + ci,
                                    kind: 'window',
                                    options: {
                                        panel: { x: cp.x - half, y: cp.y - half, width: thickness, height: thickness },
                                        portalArrow: true,
                                        portalLine: true,
                                        sector: 'portal',
                                        portal: p.id
                                    },
                                    children: []
                                }));
                            }
                        }
                    }
                    // Unlinked openings: declared openings whose (cell, side) is not
                    // covered by a linked portal (no facing opening on the adjacent
                    // square). Rendered as red headless shafts on the boundary edge
                    // so a lone sector's dead-end openings stay visible.
                    var linkedSide = Object.create(null);
                    for (var li = 0; li < portals.length; li++) {
                        var la = portals[li].a || {}, lb = portals[li].b || {};
                        var lc = la.cell || [0, 0], lb2 = lb.cell || [0, 0];
                        linkedSide[lc[0] + ',' + lc[1] + ':' + la.side] = true;
                        linkedSide[lb2[0] + ',' + lb2[1] + ':' + lb.side] = true;
                    }
                    var unlinkedSeq = 0;
                    for (var uci = 0; uci < cells.length; uci++) {
                        var uopen = cells[uci].openings || [];
                        for (var uoi = 0; uoi < uopen.length; uoi++) {
                            var o = uopen[uoi];
                            var uc = o.cell || [0, 0];
                            var ux = uc[0], uy = uc[1], uside = o.side;
                            if (linkedSide[ux + ',' + uy + ':' + uside]) continue;
                            var useq = unlinkedSeq++;
                            var ustart = typeof o.start === 'number' ? o.start : 0;
                            var ulen = (typeof o.length === 'number' && o.length > 0) ? o.length : 1;
                            var upx, upy, upw, uph;
                            if (uside === 'N') {
                                upx = ux * cellSize + ustart * cellSize;
                                upy = uy * cellSize - thickness / 2;
                                upw = ulen * cellSize; uph = thickness;
                            } else if (uside === 'S') {
                                upx = ux * cellSize + ustart * cellSize;
                                upy = (uy + 1) * cellSize - thickness / 2;
                                upw = ulen * cellSize; uph = thickness;
                            } else if (uside === 'W') {
                                upx = ux * cellSize - thickness / 2;
                                upy = uy * cellSize + ustart * cellSize;
                                upw = thickness; uph = ulen * cellSize;
                            } else {
                                upx = (ux + 1) * cellSize - thickness / 2;
                                upy = uy * cellSize + ustart * cellSize;
                                upw = thickness; uph = ulen * cellSize;
                            }
                            var uitemId = register({
                                id: name + '-unlinked-' + useq,
                                kind: 'window',
                                options: {
                                    panel: { x: upx, y: upy, width: upw, height: uph },
                                    portalArrow: true,
                                    unlinked: true,
                                    sector: 'portal',
                                    portal: ''
                                },
                                children: []
                            });
                            itemIds.push(uitemId);
                        }
                    }
                }
                sectorGridItems[name] = itemIds;
                for (var m = itemIds.length - 1; m >= 0; m--) {
                    node.children.splice(j, 0, itemIds[m]);
                }
                node.children.splice(j + itemIds.length, 1);
                changed = true;
                break;
            }
            if (changed) i--;
        }
    }

    /// Drops the node with `id` and every node in its subtree from the
    /// registries (used to undo a container list's materialized items).
    function removeSubtree(id) {
        var node = nodes[id];
        if (!node) return;
        if (Array.isArray(node.children)) {
            for (var i = 0; i < node.children.length; i++) {
                removeSubtree(node.children[i]);
            }
        }
        var hover = hoverWindows[id];
        if (hover) {
            hover.active = false;
            // Keep pinned state while the source is absent so a replacement
            // with the same ID can resume the retained declaration.
            if (!hover.pinned) {
                delete hoverWindows[id];
                removeSubtree(id + ':hover-window');
            }
        }
        delete nodes[id];
        var idx = order.indexOf(id);
        if (idx >= 0) order.splice(idx, 1);
    }

    /// Undoes the last expansion: drops every materialized container item and
    /// restores each list node's `$$entityList:` marker, so the engine can
    /// re-expand against a fresh entity list on the next tick.
    function expandTrackViews(entitiesFor, readEntity) {
        for (var i = 0; i < order.length; i++) {
            var node = nodes[order[i]];
            if (!node || !Array.isArray(node.children)) continue;
            var marker = '$$trackView:' + node.id;
            var pos = node.children.indexOf(marker);
            var render = trackViewRenders[node.id];
            if (pos < 0 || !render) continue;
            var ids = [];
            var ctx = { numberValue: function (entity, key, fallback) {
                var data = typeof readEntity === 'function' ? readEntity(resolveId(entity)) : null;
                var map = data && data.numberMap;
                return map && typeof map[key] === 'number' ? map[key] : fallback;
            }, add: function (entity, position, panel) {
                if (entity == null || (typeof entity !== 'string' && typeof entity !== 'object')) throw new Error('ui: track entity must be an id or expression');
                var entityId = resolveId(entity);
                if (typeof entityId !== 'string' || !entityId.length || entityId === '[object Object]') throw new Error('ui: track entity must have a valid id');
                var id = node.id + ':item:' + entityId;
                if (!position || typeof position.x !== 'function' || typeof position.y !== 'function') throw new Error('ui: track position requires x and y');
                var captured = {};
                ['x', 'y', 'spanX', 'spanY'].forEach(function (key) {
                    if (position[key] != null) captured[key] = progressFieldRef(position[key], entityId, key);
                });
                var options = { entity: entityId, trackPos: captured, panel: normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(panel || {})))) };
                // Items are registered directly, bypassing the wrapped ui.window
                // factory whose prewire stashes JS onInputWhileHovered handlers
                // behind the "__jsHandler" marker; prep the item's handler here
                // so input routes through runtime_ui_js_input like every other
                // handler.
                if (options.panel && typeof options.panel.onInputWhileHovered === 'function') {
                    if (root.__uiInputHandlers) {
                        root.__uiInputHandlers[id] = options.panel.onInputWhileHovered;
                        options.panel = Object.assign({}, options.panel, { onInputWhileHovered: '__jsHandler' });
                    }
                }
                var item = nodes[id];
                if (item) item.options = Object.assign({}, item.options, options);
                else item = register({ id: id, kind: 'window', options: options, children: [] });
                ids.push(id);
                return nodeHandle(id);
            } };
            var returned = render(ctx);
            var children = (Array.isArray(returned) ? returned : []).map(childRefId).filter(function (id) { return id != null; });
            var emptyIds = [], emptyRender = trackViewEmptyRender[node.id];
            var config = node.options.trackView;
            var headerRenders = trackViewHeaderRenders[node.id] || {};
            ['columns', 'rows'].forEach(function (axis) {
                if (!config[axis]) return;
                var fn = headerRenders[axis], singular = axis === 'columns' ? 'column' : 'row';
                var edge = axis === 'columns' ? 'top' : 'left';
                config[axis].keys.forEach(function (key) {
                    var entry = config[axis].entries[key], name = entry.name, length = entry.length;
                    var ctx = { name: name ? (name.const != null ? name.const : name.fallback) : String(key),
                        length: length ? (length.const != null ? length.const : length.fallback) : (config.defaultTrackLength == null ? 40 : config.defaultTrackLength) };
                    ctx[singular] = key;
                    var value;
                    try { value = fn ? fn(ctx) : null; }
                    catch (e) { throw new Error('ui: trackView override' + (axis === 'columns' ? 'Column' : 'Row') + 'Headers threw: ' + (e && e.message)); }
                    var header = nodes['$$trackViewHeader:' + node.id + ':' + edge + ':' + key];
                    header.options.panel.background = value && value.background ? normalizeOptions({ background: value.background }).background : config.headerBackground;
                    header.options.trackViewHeader.labelOverride = value && value.label != null ? value.label : null;
                });
            });
            if (emptyRender && config.columns && config.rows) {
                var cols = config.columns.keys.slice().sort(function (a, b) { return a - b; });
                var rows = config.rows.keys.slice().sort(function (a, b) { return a - b; });
                var occupied = new Set();
                ids.forEach(function (id) {
                    var options = nodes[id].options, p = options.trackPos;
                    function value(key, fallback) {
                        var ref = p[key];
                        return Math.floor(ref ? (ref.key ? ctx.numberValue(options.entity, ref.key, ref.fallback) : ref.fallback) : fallback);
                    }
                    var ci = cols.indexOf(value('x', 0)), ri = rows.indexOf(value('y', 0));
                    if (ci < 0 || ri < 0) return;
                    var sx = value('spanX', 1), sy = value('spanY', 1);
                    for (var x = ci; x < Math.min(cols.length, ci + sx); x++)
                        for (var y = ri; y < Math.min(rows.length, ri + sy); y++) occupied.add(cols[x] + ',' + rows[y]);
                });
                cols.forEach(function (col) { rows.forEach(function (row) {
                    if (occupied.has(col + ',' + row)) return;
                    var texture = emptyRender({ column: col, row: row });
                    if (texture == null) return;
                    var id = '$$trackViewEmpty:' + node.id + ':' + col + ':' + row;
                    var options = { trackPos: { x: { key: null, fallback: col }, y: { key: null, fallback: row } }, panel: normalizeOptions({ background: texture }) };
                    if (nodes[id]) nodes[id].options = options;
                    else register({ id: id, kind: 'window', options: options, children: [] });
                    emptyIds.push(id);
                }); });
            }
            (trackViewEmptyCells[node.id] || []).forEach(function (id) { if (emptyIds.indexOf(id) < 0) removeSubtree(id); });
            trackViewEmptyCells[node.id] = emptyIds;
            children = emptyIds.concat(children, trackViewHeaderIds[node.id] || []); // Background cells draw under items.
            (trackViewItems[node.id] || []).forEach(function (id) { if (ids.indexOf(id) < 0) removeSubtree(id); });
            trackViewItems[node.id] = ids;
            node.children.splice.apply(node.children, [pos, 1].concat(children));
            i--;
        }
    }

    function resetEntityViews() {
        for (var tname in trackViewRenders) {
            var titems = trackViewItems[tname] || [];
            // Keep stable items until the next render determines which disappeared.
            if (nodes[tname] && Array.isArray(nodes[tname].children))
                nodes[tname].children = ['$$trackView:' + tname];
        }
        for (var name in entityListRenders) {
            var items = entityListItems[name];
            if (items) {
                for (var i = 0; i < items.length; i++) removeSubtree(items[i]);
            }
            entityListItems[name] = [];
            var list = nodes[name];
            if (list && Array.isArray(list.children)) {
                list.children = [entityListMarker(name)];
            }
        }
        for (var sname in sectorGridItems) {
            var sitems = sectorGridItems[sname];
            if (sitems) {
                for (var si = 0; si < sitems.length; si++) removeSubtree(sitems[si]);
            }
            sectorGridItems[sname] = [];
            var sgrid = nodes[sname];
            if (sgrid && Array.isArray(sgrid.children)) {
                sgrid.children = [sectorGridMarker(sname)];
            }
        }
        for (var ename in entityViewRenders) {
            // An entity view has no node of its own: its items live in host
            // nodes' children. Rebuild the item set, restore one marker per
            // item run in each host, then drop the items (clones included).
            var bySite = entityViewItems[ename] || {};
            var itemSet = Object.create(null);
            Object.keys(bySite).forEach(function (s) {
                Object.keys(bySite[s]).forEach(function (eid) {
                    bySite[s][eid].forEach(function (id) { itemSet[id] = true; });
                });
            });
            for (var ri = 0; ri < order.length; ri++) {
                var rnode = nodes[order[ri]];
                if (!rnode || !Array.isArray(rnode.children)) continue;
                var out = [], dirty = false, pending = false;
                for (var rj = 0; rj < rnode.children.length; rj++) {
                    var rc = rnode.children[rj];
                    if (itemSet[rc]) {
                        dirty = true;
                        if (!pending) { out.push(entityViewMarker(ename)); pending = true; }
                    } else {
                        out.push(rc);
                        pending = false;
                    }
                }
                if (dirty) rnode.children = out;
            }
            Object.keys(itemSet).forEach(function (id) { removeSubtree(id); });
            entityViewItems[ename] = {};
            entityViewSites[ename] = 0;
        }
        for (var aname in areaOutlineViewRenders) {
            // An area-outline view is a real window node; drop the items its
            // last expansion spliced in and restore the marker child.
            var aitems = areaOutlineViewItems[aname];
            if (aitems) {
                for (var ai = 0; ai < aitems.length; ai++) removeSubtree(aitems[ai]);
            }
            areaOutlineViewItems[aname] = [];
            var aview = nodes[aname];
            if (aview && Array.isArray(aview.children)) {
                aview.children = [areaOutlineViewMarker(aname)];
            }
        }
    }

    // Keep the live declaration intact so callbacks added or removed by an
    // action are reflected in subsequent snapshots as well as registration.
    function prepareHover(node) {
        var panel = node.options && node.options.panel;
        var hover = panel && panel.onHover;
        if (hover && typeof hover.window === 'function') {
            var copy = {};
            for (var key in hover) {
                if (Object.prototype.hasOwnProperty.call(hover, key) && key !== 'window') copy[key] = hover[key];
            }
            copy.__jsHandler = 'hoverWindow';
            var state = hoverWindows[node.id];
            if (state) state.callback = hover.window;
            else hoverWindows[node.id] = { callback: hover.window, active: false, pending: false, pinned: false };
            panel = Object.assign({}, panel, { onHover: copy });
            return Object.assign({}, node, { options: Object.assign({}, node.options, { panel: panel }) });
        }
        var previous = hoverWindows[node.id];
        if (previous) {
            previous.active = false;
            if (!previous.pinned) {
                delete hoverWindows[node.id];
                removeSubtree(node.id + ':hover-window');
            } else {
                previous.valid = false;
            }
        }
        return node;
    }

    function register(node) {
        requireId(node.id, node.kind);
        if (!nodes[node.id]) order.push(node.id);
        nodes[node.id] = node;
        var prepared = prepareHover(node);
        try {
            transport().registerNode(JSON.parse(JSON.stringify(prepared)));
        } catch (e) {
            // Transport is optional at declaration time in tests; the
            // persistent engine reads the snapshot directly.
        }
        return node.id;
    }

    // The UiNodeExpression handle a factory returns for a registered node:
    // it carries the id on .id/.value and stringifies back to it
    // (toString/toJSON), so it flows into any id-accepting slot (a parent's
    // children, binding.entity, args.group) or where a plain id string
    // is expected.
    function nodeHandle(id) {
        return {
            id: id,
            value: id,
            toString: function () { return id; },
            toJSON: function () { return id; }
        };
    }

    // The UiParentExpression handle the child-hosting factories return: the
    // node handle plus addChild, which appends a child (raw id or another
    // node handle) to the node's children list after creation and returns
    // the same handle so calls chain. The per-tick snapshot serializes the
    // live children list, so the engine sees the append on its next tick.
    function parentHandle(id) {
        var h = nodeHandle(id);
        h.addChild = function (child) {
            var node = nodes[id];
            var cid = childRefId(child);
            if (!node || cid == null) {
                throw new Error('ui: addChild requires a registered parent node and a child id or handle');
            }
            if (!Array.isArray(node.children)) node.children = [];
            node.children.push(cid);
            return h;
        };
        return h;
    }

    var api = {
        // Register a drag type by name; returns a handle that carries the
        // name on .name/.value and serializes (toJSON) to the plain name
        // string, so it can flow into a panel's `draggable.type` or a
        // drop-off's `droppable.accepts`. Idempotent: the same name always
        // yields the same handle object (stored in globalThis.__uiDragTypes).
        dragAndDropChannel: function (args) {
            if (!args || typeof args !== 'object') {
                throw new Error('ui: dragAndDropChannel args must be an object with name');
            }
            if (typeof args.name !== 'string' || args.name.length === 0) {
                throw new Error('ui: dragAndDropChannel args.name must be a non-empty string');
            }
            var name = args.name;
            if (globalThis.__uiDragTypes && globalThis.__uiDragTypes[name]) {
                return globalThis.__uiDragTypes[name];
            }
            if (!globalThis.__uiDragTypes) globalThis.__uiDragTypes = {};
            // `feedback` is required on the drag type; each state (onDrag /
            // onHover) carries its OWN required centered `text` label (value +
            // font). Fail fast at registration so a malformed module reports a
            // clear error instead of a blank overlay later. `text.value` is a
            // StringExpression (an object carrying a concrete string, or a raw
            // string); `text.font` is a setFont handle.
            var feedback = (args.feedback != null) ? args.feedback : null;
            if (feedback == null || typeof feedback !== 'object') {
                throw new Error('ui: dragAndDropChannel("' + name + '") requires a feedback { onDrag, onHover } (each a UiTexture + text)');
            }
            ['onDrag', 'onHover'].forEach(function (stName) {
                var st = feedback[stName];
                if (st == null || typeof st !== 'object') {
                    throw new Error('ui: dragAndDropChannel("' + name + '").feedback.' + stName + ' is required ({ animation, fill, text })');
                }
                var t = st.text;
                if (t == null || typeof t !== 'object') {
                    throw new Error('ui: dragAndDropChannel("' + name + '").feedback.' + stName + '.text is required ({ value, font })');
                }
                if (stringExprToString(t.value).length === 0) {
                    throw new Error('ui: dragAndDropChannel("' + name + '").feedback.' + stName + '.text.value must be a non-empty StringExpression');
                }
                if (t.font == null || typeof t.font !== 'object') {
                    throw new Error('ui: dragAndDropChannel("' + name + '").feedback.' + stName + '.text.font is required (a ui.setFont reference)');
                }
            });
            var handle = {
                __dragType: name,
                name: name,
                value: name,
                // Drop semantics owned by the drag type: the onDrop callback
                // (fired when an item of this type is dropped on a compatible
                // target) and the hover feedback texture. __prepDragDrop
                // resolves these for each accepting target — stashing onDrop
                // behind the "__jsHandler" marker and forwarding feedback to the
                // renderer. They live on the handle object only (toJSON returns
                // the bare name), so they never leak into the serialized panel
                // options.
                onDrop: (typeof args.onDrop === 'function') ? args.onDrop : null,
                feedback: feedback,
                // Ready-made config factories that pass straight to the panel.
                //
                // draggable({ payload, ...options }) -> { type: <handle>, payload, ...options }
                //   A drag SOURCE of this type. The single config object carries the
                //   required `payload` (per-source identity: which entity is being
                //   dragged) plus any per-source extras (ghost, requireHold,
                //   onDragStart, onDragEnd, onCancel). `type` is set after copying
                //   the config so it always wins; it serializes (toJSON) to the bare
                //   name for the renderer.
                draggable: function (config) {
                    var cfg = {};
                    if (config != null) {
                        for (var k in config) {
                            if (Object.prototype.hasOwnProperty.call(config, k)) cfg[k] = config[k];
                        }
                    }
                    cfg.type = handle;
                    return cfg;
                },
                // droppable() -> { accepts: [<handle>] }
                //   A drop TARGET accepting this type. Takes no arguments — the
                //   type's onDrop/feedback are authoritative for any drop onto
                //   this target (the type's onDrop identifies the target via
                //   ctx.targetId). __prepDragDrop resolves the onDrop/feedback
                //   from this handle for the target.
                droppable: function () {
                    return { accepts: [handle] };
                },
                toString: function () { return name; },
                toJSON: function () { return name; }
            };
            globalThis.__uiDragTypes[name] = handle;
            return handle;
        },
        // Register a font file from the archive; returns a reference handle
        // that text/field nodes accept as their fontRef. The handle
        // stringifies back to its name, so the name string also works.
        setFont: function (config) {
            if (!config || typeof config !== 'object') {
                throw new Error('ui: setFont config must be an object with file');
            }
            if (typeof config.file !== 'string' || config.file.length === 0) {
                throw new Error('ui: setFont config.file must be a non-empty archive path string');
            }
            var entry = { file: config.file };
            entry.size = (typeof config.size === 'number' && config.size > 0) ? config.size : 16;
            entry.color = (typeof config.color === 'string' && config.color.length > 0) ? config.color : '#FFFFFF';
            if (Array.isArray(config.style) && config.style.length > 0) entry.style = config.style.slice();
            var name = '__ui-font-' + (++fontCounter);
            fontRegistry[name] = entry;
            return {
                name: name,
                value: name,
                __font: entry,
                toString: function () { return name; },
                toJSON: function () { return name; }
            };
        },
        div: function (id, options, children) {
            var panel = (options && typeof options.panel === 'object' && options.panel) ? options.panel : {};
            capturePanelPositionAxes(panel, id);
            return parentHandle(register({
                id: id,
                kind: 'division',
                options: { panel: normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(panel)))) },
                children: childIds(children)
            }));
        },
        window: function (id, options, children) {
            var panel = (options && typeof options.panel === 'object') ? options.panel : {};
            // options.title is declared at the window level (outside the panel
            // block); the renderer reads panel.title, so stamp it onto the panel
            // options in place. The stamp mutates the caller's panel object on
            // purpose: modules may keep a live reference to their panel options
            // and mutate it across ticks (the runtime re-serializes it), so a
            // defensive copy here would drop later mutations.
            if (options && options.title !== undefined && options.title !== null
                && panel.title !== options.title) {
                panel.title = options.title;
            }
            panel = normalizeOptions(panel);
            validateWindowTitle(panel, id);
            // Strict border validation is window-only; other UI nodes remain permissive.
            validateWindowBorder(panel, id);
            var camera = (options && options.camera && typeof options.camera === 'object' && !Array.isArray(options.camera)) ? options.camera : undefined;
            capturePanelPositionAxes(panel, id);
            return parentHandle(register({
                id: id,
                kind: 'window',
                options: { panel: normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(panel))), ...(camera ? { camera: JSON.parse(JSON.stringify(camera)) } : {}) },
                children: childIds(children)
            }));
        },
        // The global full-screen screen hosts exactly one window; each call
        // replaces the previous screen and its subtree.
        setScreen: function (options, window) {
            if (!options || typeof options !== 'object' || Array.isArray(options)) {
                throw new Error('ui: setScreen options must be an object');
            }
            if (window == null || Array.isArray(window)) throw new Error('ui: setScreen takes a window as its second argument');
            var windowId = childRefId(window);
            if (windowId == null) throw new Error('ui: setScreen takes a window as its second argument');
            var windowNode = nodes[windowId];
            if (!windowNode || windowNode.kind !== 'window') throw new Error('ui: setScreen ' + windowId + ' is not a window');
            if (currentScreen != null) {
                removeSubtree(currentScreen);
            }
            var screen = (options.screen && typeof options.screen === 'object')
                ? options.screen
                : options;
            var opts = {};
            for (var k in options) {
                if (Object.prototype.hasOwnProperty.call(options, k)) opts[k] = options[k];
            }
            opts.screen = normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(screen))));
            var id = '__ui-screen-' + (++screenCounter);
            currentScreen = id;
            return parentHandle(register({
                id: id,
                kind: 'screen',
                options: opts,
                children: [windowId]
            }));
        },
        text: function (id, value, fontRef) {
            var node = {
                id: id,
                kind: 'text',
                value: typeof value === 'string' ? value : String(value),
                children: []
            };
            var font = resolveFontRef(fontRef);
            if (font) node.font = font;
            return nodeHandle(register(node));
        },
        image: function (id, src) {
            requireId(id, 'image');
            if (typeof src !== 'string' || src.length === 0) {
                throw new Error('ui: image src must be a non-empty archive path string');
            }
            return nodeHandle(register({
                id: id,
                kind: 'image',
                src: src,
                children: []
            }));
        },
        entityList: function (name, args, render) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new Error('ui: entityList mandatory name missing');
            }
            if (!args || typeof args !== 'object') {
                throw new Error('ui: entityList args must be an object with group and list');
            }
            var entityListGroup = resolveId(args.group);
            if (typeof entityListGroup !== 'string' || entityListGroup.length === 0) {
                throw new Error('ui: entityList args.group must be a non-empty group id');
            }
            if (typeof args.list !== 'string' || !args.list) throw new Error('ui: entityList requires a named list');
            if (typeof render !== 'function') {
                throw new Error('ui: entityList render must be a function(entity) => nodeIds');
            }
            entityListRenders[name] = render;
            // The list's flow direction. `vertical` (default true) maps to the
            // `panel.layout` the renderer actually consumes: true -> column
            // (top to bottom), false -> row (left to right).
            var listVertical = (args.vertical === undefined) ? true : args.vertical;
            var listPanel = {};
            listPanel.layout = listVertical ? "column" : "row";
            return parentHandle(register({
                id: name,
                kind: 'division',
                options: { group: entityListGroup, list: args.list, panel: listPanel },
                children: [entityListMarker(name)]
            }));
        },
        // A filter-sourced view: not a node itself. The returned handle
        // stringifies to the `$$entityView:` marker a host node (window/panel)
        // stores in its children; expansion evaluates the filter over every
        // entity and splices the render's items in at each marker (a site),
        // cloning the item subtrees for sites beyond the first. The render
        // receives the entity proxy and MUST return a list of node ids.
        entityView: function (name, args, render) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new Error('ui: entityView mandatory name missing');
            }
            if (!args || typeof args !== 'object' || Array.isArray(args)) {
                throw new Error('ui: entityView args must be an object with a filter');
            }
            if (args.filter == null) {
                throw new Error('ui: entityView requires args.filter');
            }
            if (typeof render !== 'function') {
                throw new Error('ui: entityView render must be a function(entity) => id[]');
            }
            entityViewRenders[name] = { filter: args.filter, render: render };
            entityViewItems[name] = {};
            entityViewSites[name] = 0;
            return nodeHandle(entityViewMarker(name));
        },
        // An area-outline view: a real window node that hosts one item window
        // per container entity. The engine stamps each
        // item's cell geometry from the group's sizeX/sizeY and the view's
        // width/height; the render lambda supplies each item's `panel.areaOutline`
        // (a list of { polygon, color, bodyColor, thickness }), where `polygon`
        // is an `entity.polygon(name)` handle the engine resolves to view-local
        // points. The render returns a LIST of node ids per entity.
        areaOutlineView: function (name, args, render) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new Error('ui: areaOutlineView mandatory name missing');
            }
            if (!args || typeof args !== 'object') {
                throw new Error('ui: areaOutlineView args must be an object with group and list and panel');
            }
            var aovGroup = resolveId(args.group);
            if (typeof aovGroup !== 'string' || aovGroup.length === 0) {
                throw new Error('ui: areaOutlineView args.group must be a non-empty group id');
            }
            var aovPanel = (args.panel && typeof args.panel === 'object') ? args.panel : {};
            if (typeof aovPanel.width !== 'number' || !(aovPanel.width > 0)) {
                throw new Error('ui: areaOutlineView panel.width must be a positive number (view width)');
            }
            if (typeof aovPanel.height !== 'number' || !(aovPanel.height > 0)) {
                throw new Error('ui: areaOutlineView panel.height must be a positive number (view height)');
            }
            if (typeof args.list !== 'string' || !args.list) throw new Error('ui: areaOutlineView requires a named list');
            if (typeof render !== 'function') {
                throw new Error('ui: areaOutlineView render must be a function(entity) => id[]');
            }
            areaOutlineViewRenders[name] = render;
            // The view node is a window carrying `group`, `viewWidth` and
            // `viewHeight` (top-level, for the per-tick geometry pass) plus the
            // resolved `panel` config. Children start as the expansion marker.
            var aovOpts = {
                group: aovGroup,
                list: args.list,
                viewWidth: aovPanel.width,
                viewHeight: aovPanel.height
            };
            aovOpts.panel = normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(aovPanel))));
            return parentHandle(register({
                id: name,
                kind: 'window',
                options: aovOpts,
                children: [areaOutlineViewMarker(name)]
            }));
        },
        trackView: function (name, args, render) {
            if (typeof name !== 'string' || !name || !args || typeof args !== 'object')
                throw new Error('ui: trackView requires a name and options');
            if (!args.panel || !Number.isFinite(args.panel.width) || args.panel.width <= 0 ||
                !Number.isFinite(args.panel.height) || args.panel.height <= 0)
                throw new Error('ui: trackView requires positive panel width and height');
            if (typeof render !== 'function') throw new Error('ui: trackView requires a render function');
            if (args.panel.resize !== undefined && typeof args.panel.resize !== 'boolean')
                throw new Error('ui: trackView panel.resize must be a boolean');
            var tv = args.trackView || {};
            // The internal node options retain their existing trackView config shape.
            var config = { resize: args.panel.resize === true, defaultTrackLength: tv.defaultTrackLength };
            if (tv.emptyCell != null && typeof tv.emptyCell !== 'function')
                throw new Error('ui: trackView emptyCell must be a function (ctx:{column,row}) => UiTexture|null');
            ['columns', 'rows'].forEach(function (axis) {
                if (tv[axis] != null) {
                    if (typeof tv[axis] !== 'function') throw new Error('ui: track axis must be a function');
                    config[axis] = captureTrackAxis(tv[axis]);
                }
            });
            ['overrideColumnHeaders', 'overrideRowHeaders'].forEach(function (key) {
                if (tv[key] != null && typeof tv[key] !== 'function') throw new Error('ui: trackView ' + key + ' must be a function');
            });
            if (tv.columns != null || tv.rows != null) {
                if (!Number.isFinite(tv.headerLength) || tv.headerLength <= 0) throw new Error('ui: trackView headerLength is required and must be a positive number');
                var bg = tv.headerBackground;
                if (!(typeof bg === 'string' && bg.trim()) && !(bg && typeof bg === 'object' && !Array.isArray(bg) && bg.animation))
                    throw new Error('ui: trackView headerBackground is required and must be a non-empty texture');
                config.headerLength = tv.headerLength;
                config.headerBackground = normalizeOptions({ background: bg }).background;
            }
            if (tv.defaultTrackLength !== undefined && (!Number.isFinite(tv.defaultTrackLength) || tv.defaultTrackLength <= 0)) throw new Error('ui: invalid defaultTrackLength');
            var panel = Object.assign({}, args.panel);
            // A track view is a layout division, not an independently positioned window.
            ['x', 'y', 'anchor', 'position', 'pinnable', 'anchorChild', 'resize'].forEach(function (key) { delete panel[key]; });
            var opts = { trackView: config, panel: normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(panel)))) };
            var result = parentHandle(register({ id: name, kind: 'division', options: opts, children: ['$$trackView:' + name] }));
            trackViewRenders[name] = render;
            trackViewEmptyRender[name] = tv.emptyCell;
            trackViewHeaderRenders[name] = { columns: tv.overrideColumnHeaders, rows: tv.overrideRowHeaders };
            var headerIds = trackViewHeaderIds[name] = [];
            ['columns', 'rows'].forEach(function (axis) {
                if (!config[axis]) return;
                config[axis].keys.forEach(function (key) {
                    var id = '$$trackViewHeader:' + name + ':' + (axis === 'columns' ? 'top' : 'left') + ':' + key;
                    register({ id: id, kind: 'window', options: { panel: { background: config.headerBackground }, trackViewHeader: { view: name, axis: axis === 'columns' ? 'column' : 'row', index: key, resize: config.resize } }, children: [] });
                    headerIds.push(id);
                });
            });
            return result;
        },
        sectorGrid: function (name, args, render) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new Error('ui: sectorGrid mandatory name missing');
            }
            if (!args || typeof args !== 'object') {
                throw new Error('ui: sectorGrid args must be an object with grid');
            }
            var sectorGridId = resolveId(args.grid);
            if (typeof sectorGridId !== 'string' || sectorGridId.length === 0) {
                throw new Error('ui: sectorGrid args.grid must be a non-empty grid id');
            }
            if (typeof render !== 'function') {
                throw new Error('ui: sectorGrid render must be a function(item) => nodeId');
            }
            // The view node is a window (it extends panel: the size/position/
            // background live in `panel`). It carries `grid` (the runtime grid
            // id) plus optional `cellSize`/`cellGap`/`portalThickness`
            // (top-level, read by the expansion pass); the engine invokes
            // `render` once per cell + portal each tick and positions the node
            // it returns from the grid geometry.
            sectorGridRenders[name] = render;
            var panel = (args.panel && typeof args.panel === 'object') ? args.panel : {};
            var opts = {
                grid: sectorGridId,
                panel: normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(panel))))
            };
            opts.cellSize = (typeof args.cellSize === 'number' && args.cellSize > 0) ? args.cellSize : 32;
            if (args.cellGap != null) opts.cellGap = args.cellGap;
            if (args.portalThickness != null) opts.portalThickness = args.portalThickness;
            return parentHandle(register({
                id: name,
                kind: 'window',
                options: opts,
                children: [sectorGridMarker(name)]
            }));
        },
        field: function (id, binding, fontRef) {
            if (!binding || typeof binding !== 'object') {
                throw new Error('ui: field binding must be an object with entity, map, name');
            }
            if ('value' in binding) {
                var value = binding.value;
                if (!stateLeafType(value) || binding.entity != null) {
                    throw new Error('ui.field: value must be a concrete expression and the only source');
                }
                var valueNode = {
                    id: id,
                    kind: 'field',
                    // A condition leaf serializes through the branch protocol
                    // (condBool); other leaf types keep the .value read.
                    value: { toJSON: function () {
                        if (typeof value !== 'object') return String(value);
                        return String(stateLeafType(value) === 'condition' ? condBool(value) : value.value);
                    } },
                    children: []
                };
                var valueFont = resolveFontRef(fontRef);
                if (valueFont) valueNode.font = valueFont;
                return nodeHandle(register(valueNode));
            }
            var fieldEntity = resolveId(binding.entity);
            if (typeof fieldEntity !== 'string' || fieldEntity.length === 0) {
                throw new Error('ui: field binding.entity must be a non-empty entity id');
            }
            if (binding.map !== 'number' && binding.map !== 'text') {
                throw new Error('ui: field binding.map must be "number" or "text"');
            }
            if (typeof binding.name !== 'string' || binding.name.length === 0) {
                throw new Error('ui: field binding.name must be a non-empty field name');
            }
            var fallback = typeof binding.fallback === 'string' ? binding.fallback : '';
            var node = {
                id: id,
                kind: 'field',
                binding: {
                    entity: fieldEntity,
                    map: binding.map,
                    name: binding.name,
                    fallback: fallback
                },
                value: fallback,
                children: []
            };
            var font = resolveFontRef(fontRef);
            if (font) node.font = font;
            return nodeHandle(register(node));
        },
        setSlot: function (name, declaration) {
            requireId(name, 'state');
            if (stateNames.has(name)) throw new Error('ui.setSlot: duplicate name ' + name);
            if (!declaration || !stateRecord(declaration.initial) || !stateRecord(declaration.setters)) {
                throw new Error('ui.setSlot: initial and setters must be records');
            }
            var tree = declareStateTree(declaration.initial, name);
            var setters = Object.create(null);
            Object.keys(declaration.setters).forEach(function (key) {
                var reducer = declaration.setters[key];
                if (typeof reducer !== 'function') throw new Error('ui.setSlot: invalid setter ' + key);
                var handle = Object.freeze({});
                setters[key] = handle;
                stateSetters.set(handle, function (args) {
                    var changes = [];
                    collectStatePatch(tree, reducer.apply(undefined, [tree.live].concat(args)), name, changes);
                    changes.forEach(function (change) { change[0].current = change[1]; });
                });
            });
            stateNames.add(name);
            return Object.freeze({ state: tree.live, setters: Object.freeze(setters) });
        },
        emitSetter: function (handle) {
            var setter = stateSetters.get(handle);
            if (!setter) throw new Error('ui.emitSetter: unknown setter');
            setter(Array.prototype.slice.call(arguments, 1));
        },
        progress: function (id, options) {
            if (!options || typeof options !== 'object') {
                throw new Error('ui: progress options must be an object');
            }
            var progress = options.progress;
            if (!progress || typeof progress !== 'object') {
                throw new Error('ui: progress options.progress is required (an object)');
            }
            var fill = backgroundRef(progress.fill);
            if (!validProgressTexRef(fill)) {
                throw new Error('ui: progress options.progress.fill must be a non-empty archive path or animation');
            }
            var track = null;
            if (progress.track != null) {
                track = backgroundRef(progress.track);
                if (!validProgressTexRef(track)) {
                    throw new Error('ui: progress options.progress.track must be a non-empty archive path or animation');
                }
            }
            var orientation = progress.orientation == null ? 'horizontal' : progress.orientation;
            if (orientation !== 'horizontal' && orientation !== 'vertical') {
                throw new Error('ui: progress options.progress.orientation must be "horizontal" or "vertical"');
            }
            // steps quantizes the fill into an integer number of steps
            // (default 100); the engine stores round(fraction * steps) and the
            // renderer divides back by steps.
            var steps = progress.steps == null ? 100 : progress.steps;
            if (typeof steps !== 'number' || !isFinite(steps) || steps < 1 || Math.floor(steps) !== steps) {
                throw new Error('ui: progress options.progress.steps must be a positive integer');
            }
            // The progress is always bound: entity, value, and max are required.
            var entity = resolveId(progress.entity);
            if (typeof entity !== 'string' || entity.length === 0) {
                throw new Error('ui: progress options.progress.entity is required (a non-empty entity id)');
            }
            if (typeof progress.value !== 'function') {
                throw new Error('ui: progress options.progress.value is required (a lambda (entity) => NumberExpression)');
            }
            if (typeof progress.max !== 'function') {
                throw new Error('ui: progress options.progress.max is required (a lambda (entity) => NumberExpression)');
            }
            // value is a lambda: (entity: EntityExpression) => NumberExpression.
            // It uses the entity's number_map api to select the field; we
            // capture the field name and the .orElse default (the engine
            // re-reads the field from the entity's number data every tick and
            // uses the default when the field is absent on the entity).
            var valueRef;
            try {
                valueRef = progressFieldRef(progress.value, progress.entity, 'value');
            } catch (e) {
                throw new Error('ui: progress options.progress.value lambda threw: ' + (e && e.message));
            }
            // max is a required lambda; min is an optional lambda (default 0).
            // The captured .orElse defaults are the raw-value fallbacks used
            // when a field is absent on the entity.
            var maxRef;
            try {
                maxRef = progressFieldRef(progress.max, progress.entity, 'max');
            } catch (e) {
                throw new Error('ui: progress options.progress.max lambda threw: ' + (e && e.message));
            }
            var minR = progressRange(progress.min, progress.entity, 'min', 0);
            // Constant lambdas carry their value only as the fallback; the
            // per-tick key is omitted so the engine keeps the static value.
            var binding = {
                entity: entity,
                map: 'number',
                fallback: valueRef.fallback,
                maxFallback: maxRef.fallback,
                minFallback: minR.fallback
            };
            if (valueRef.key != null) binding.name = valueRef.key;
            if (maxRef.key != null) binding.maxName = maxRef.key;
            if (minR.key != null) binding.minName = minR.key;
            // The panel config (size/position/background/border/anchor) lives in
            // `options.panel`; the progress presentation (fill/track/orientation/
            // steps) stays top-level for the renderer.
            var panel = (options.panel && typeof options.panel === 'object') ? options.panel : {};
            var opts = {
                panel: normalizeOverflowOptions(resolveBorderOptions(resolveHoverOptions(normalizeOptions(panel)))),
                fill: fill,
                orientation: orientation,
                steps: steps
            };
            if (track != null) opts.track = track;
            return nodeHandle(register({
                id: id,
                kind: 'progress',
                value: 0,
                binding: binding,
                options: opts,
                children: []
            }));
        },
        trackViewMutation: function (action, args) {
            if (!args || typeof args.view !== 'string' || !Number.isSafeInteger(args.index)) return false;
            var node = nodes[args.view], axis = args.axis === 'column' ? 'columns' : args.axis === 'row' ? 'rows' : null;
            if (!node || !axis || !node.options.trackView || !node.options.trackView[axis] || !node.options.trackView[axis].entries[String(args.index)]) return false;
            var field = action === 'rename' || action === 'ui:trackView:rename' ? 'name' : action === 'resize' || action === 'ui:trackView:resize' ? 'length' : null;
            if (!field || (field === 'name' ? typeof args.name !== 'string' : !Number.isFinite(args.length) || args.length <= 0)) return false;
            var view = trackViewOverlays[args.view] || (trackViewOverlays[args.view] = {});
            var entries = view[axis] || (view[axis] = {});
            var entry = entries[args.index] || (entries[args.index] = {});
            entry[field] = args[field];
            return true;
        },
        // Pin notifications are serialized with hover events and snapshot ticks.
        hoverWindowPinned: function (args) {
            if (!args || typeof args.node !== 'string' || args.window !== args.node + ':hover-window') return;
            var state = hoverWindows[args.node];
            if (!state) {
                // A pinned declaration can outlive its removed source.
                if (!args.pinned) removeSubtree(args.window);
                return;
            }
            state.pinned = !!args.pinned;
            if (!state.pinned && !nodes[args.node]) {
                delete hoverWindows[args.node];
                removeSubtree(args.window);
                return;
            }
            if (!state.pinned && (!state.active || state.valid === false) && state.created) {
                state.created = false;
                removeSubtree(args.window);
            }
        },
        // Native action routing must call this with parsed action arguments.
        hoverWindowEvent: function (action, args) {
            if (!args || typeof args.node !== 'string' || typeof args.window !== 'string' || !args.window) return;
            var state = hoverWindows[args.node];
            if (!state || !nodes[args.node]) return;
            var id = args.node + ':hover-window';
            if (action === 'ui:hover-window:exit') {
                state.active = false;
                if (state.created && !state.pinned) { state.created = false; removeSubtree(id); }
                return;
            }
            if (action === 'ui:hover-window:enter') {
                if (state.active) return;
                state.active = true;
            } else if (action !== 'ui:hover-window:move' || !state.active) return;
            if (state.pending) return;
            state.pending = true;
            var previousReplacementIds = hoverReplacementIds;
            hoverReplacementIds = Object.create(null);
            function allowExisting(nodeId) {
                var existing = nodes[nodeId];
                if (!existing || hoverReplacementIds[nodeId]) return;
                hoverReplacementIds[nodeId] = true;
                (existing.children || []).forEach(allowExisting);
            }
            if (state.created) allowExisting(id);
            try {
                var declaration = state.callback({ window: { id: args.window }, node: { id: args.node }, cursor: args.cursor, rect: args.rect, cell: args.cell });
                state.valid = declaration != null;
                if (declaration != null && state.active && hoverWindows[args.node] === state) {
                    api.window(id, declaration.options, declaration.children);
                    // Drop nodes from the old declaration that are no longer reachable.
                    // Detach retained descendants before removing an obsolete parent.
                    var retained = Object.create(null);
                    function markRetained(nodeId) {
                        if (retained[nodeId] || !nodes[nodeId]) return;
                        retained[nodeId] = true;
                        (nodes[nodeId].children || []).forEach(markRetained);
                    }
                    markRetained(id);
                    Object.keys(hoverReplacementIds).forEach(function (oldId) {
                        var oldNode = nodes[oldId];
                        if (!retained[oldId] && oldNode) {
                            if (Array.isArray(oldNode.children)) oldNode.children = oldNode.children.filter(function (child) { return !retained[child]; });
                            removeSubtree(oldId);
                        }
                    });
                    state.created = true;
                } else if (declaration == null && state.created && !state.pinned && hoverWindows[args.node] === state) {
                    state.created = false;
                    removeSubtree(id);
                }
            } finally {
                hoverReplacementIds = previousReplacementIds;
                state.pending = false;
            }
        },
        // debug/test accessor: the live node object the per-tick snapshot serializes; snapshot() returns copies
        liveNode: function (id) { return nodes[id]; },
        snapshot: function () {
            var out = [];
            // Preparation can remove a derived subtree; iterate a stable list.
            var ids = order.slice();
            for (var i = 0; i < ids.length; i++) {
                if (nodes[ids[i]]) {
                    var copy = JSON.parse(JSON.stringify(prepareHover(nodes[ids[i]])));
                    var overlays = trackViewOverlays[copy.id] || {};
                    ['columns', 'rows'].forEach(function (axis) {
                        var entries = copy.options && copy.options.trackView && copy.options.trackView[axis] && copy.options.trackView[axis].entries;
                        if (!entries || !overlays[axis]) return;
                        Object.keys(overlays[axis]).forEach(function (key) {
                            if (!entries[key]) return;
                            var overlay = overlays[axis][key];
                            if (overlay.name !== undefined) entries[key].nameOverride = overlay.name;
                            if (overlay.length !== undefined) entries[key].lengthOverride = overlay.length;
                        });
                    });
                    out.push(copy);
                }
            }
            return out;
        },
        clear: function () {
            stateNames.clear();
            stateSetters = new WeakMap();
            stateLeaves = new WeakMap();
            hoverWindows = Object.create(null);
            nodes = Object.create(null);
            order = [];
            entityListRenders = Object.create(null);
            entityListItems = Object.create(null);
            entityViewRenders = Object.create(null);
            entityViewItems = Object.create(null);
            entityViewSites = Object.create(null);
            areaOutlineViewRenders = Object.create(null);
            areaOutlineViewItems = Object.create(null);
            trackViewRenders = Object.create(null);
            trackViewEmptyRender = Object.create(null);
            trackViewHeaderRenders = Object.create(null);
            trackViewHeaderIds = Object.create(null);
            trackViewItems = Object.create(null);
            trackViewEmptyCells = Object.create(null);
            trackViewOverlays = Object.create(null);
            sectorGridRenders = Object.create(null);
            sectorGridItems = Object.create(null);
            screenCounter = 0;
            currentScreen = null;
            fontRegistry = Object.create(null);
            fontCounter = 0;
        },
        loadSnapshot: function (arr) {
            hoverWindows = Object.create(null);
            nodes = Object.create(null);
            order = [];
            entityListItems = Object.create(null);
            panelPosExprs = Object.create(null);
            entityViewItems = Object.create(null);
            entityViewSites = Object.create(null);
            areaOutlineViewItems = Object.create(null);
            trackViewItems = Object.create(null);
            trackViewEmptyCells = Object.create(null);
            sectorGridItems = Object.create(null);
            (arr || []).forEach(function (n) {
                requireId(n.id, n.kind);
                nodes[n.id] = n;
                order.push(n.id);
            });
        },
        expandEntityLists: function (entitiesFor, entityFor) {
            expandEntityLists(entitiesFor, entityFor);
        },
        evalAllPanelPos: function () {
            return evalAllPanelPos();
        },
        expandEntityViews: function () {
            expandEntityViews();
        },
        expandAreaOutlineViews: function (entitiesFor) {
            expandAreaOutlineViews(entitiesFor);
        },
        expandTrackViews: function (entitiesFor, readEntity) {
            expandTrackViews(entitiesFor, readEntity);
        },
        expandSectorGrids: function () {
            expandSectorGrids();
        },
        resetEntityViews: function () {
            resetEntityViews();
        }
    };
    return api;
});
