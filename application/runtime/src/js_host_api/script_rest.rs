pub fn host_api_script_log() -> &'static str {
    r#"log(msg) {
        try {
            globalThis.__logs =
                globalThis.__logs || [];
            globalThis.__logs.push(String(msg));
        } catch(e) { }
    }, number: (function() {
        function numOf(o) { return Number(typeof o === 'object' && o !== null ? (o._raw !== undefined ? o._raw : o.value) : o); }
        function wrap(x) {
            x = Number(x);
            return {
                _raw: x,
                value: x,
                of: function(y) { return wrap(y); },
                sum: function(o) { return wrap(x + numOf(o)); },
                subtract: function(o) { return wrap(x - numOf(o)); },
                multiply: function(o) { return wrap(x * numOf(o)); },
                divide: function(o) { return wrap(x / numOf(o)); },
                modulo: function(o) { return wrap(x % numOf(o)); },
                toString: function() { return String(x); },
                toJSON: function() { return x; },
                isGreaterThan: function(o) { var t = numOf(o); return globalThis.host.condition.of(x > t); },
                isLessThan: function(o) { var t = numOf(o); return globalThis.host.condition.of(x < t); },
                isGreaterOrEqualTo: function(o) { var t = numOf(o); return globalThis.host.condition.of(x >= t); },
                isLessOrEqualTo: function(o) { var t = numOf(o); return globalThis.host.condition.of(x <= t); },
                isEqualTo: function(o) { var t = numOf(o); return globalThis.host.condition.of(x === t); },
                isNotEqualTo: function(o) { var t = numOf(o); return globalThis.host.condition.of(x !== t); },
                toStringExpression: function() { return globalThis.host.string.of(String(x)); }
            };
        }
        // number.random draws from the shared seeded LXM stream
        // (globalThis.__lxmNext), so it is governed by the module seed. The
        // optional third argument (an accept predicate over the candidate)
        // delegates to the shared rejection sampler __lxmRejectDraw: draws
        // repeat until the predicate allows one (capped), returning a
        // Maybe-shaped result (absent when the domain is fully excluded).
        return {
            of: function(n) { return wrap(Number(n)); },
            random: function(from, to, accept) {
                return globalThis.__lxmRejectDraw(
                    Math.floor(numOf(from)), Math.floor(numOf(to)), accept,
                    wrap, function(v) { return globalThis.host.condition.of(v); });
            }
        };
    })(),
    string: { of: function(s) {
        var v = String(s);
        return {
            _raw: v,
            value: v,
            of: function(x) { return globalThis.host.string.of(x); },
            map: function(x) { return globalThis.host.string.of(typeof x === 'object' ? x._raw || x.value : x); },
            concat: function(o) { return globalThis.host.string.of(v + String(o)); },
            join: function(parts, separator) { return globalThis.host.string.of(parts.map(function(p) { return String(p); }).join(separator == null ? '' : String(separator))); },
            prefix: function(s) { return globalThis.host.string.of(String(s) + v); },
            suffix: function(s) { return globalThis.host.string.of(v + String(s)); },
            toString: function() { return v; },
            toJSON: function() { return v; },
            isContaining: function(o) { var t = String(typeof o === 'object' ? o._raw || o.value : o); return globalThis.host.condition.of(v.indexOf(t) >= 0); },
            isContainingExactly: function(o) { var t = String(typeof o === 'object' ? o._raw || o.value : o); return globalThis.host.condition.of(v === t); }
        };
    } },
    texture: {
        of: function(t) { return t; }
    },"#
}

pub fn host_api_script_animation() -> &'static str {
    r#"setAnimation(name, args) {
        globalThis.__registeredAnimations =
            globalThis.__registeredAnimations || {};
        globalThis.__animationHandles =
            globalThis.__animationHandles || {};
        var resolvedName = typeof name === 'object' ? name.value : name;
        if (typeof resolvedName === 'string') {
            var handle = {
                name: resolvedName,
                value: resolvedName,
                toString: function() { return resolvedName; },
                toJSON: function() { return resolvedName; }
            };
            globalThis.__registeredAnimations[resolvedName] = args;
            globalThis.__animationHandles[resolvedName] = handle;
            return handle;
        }
    },
    getAnimation(name) {
        var resolvedName = typeof name === 'object' ? name.value : name;
        if (globalThis.__animationHandles
            && globalThis.__animationHandles[resolvedName]) {
            return globalThis.__animationHandles[resolvedName];
        }
        return null;
    },"#
}

fn host_api_script_behavior() -> &'static str {
    super::script_behavior::host_api_script_behavior()
}

fn host_api_script_condition() -> &'static str {
    r#"condition:{
        of:function(v){
          return globalThis.__conditionOf(v);
        }
      },"#
}

pub fn host_api_script_rest() -> String {
    use super::script_register::host_api_script_register_block;
    use super::script_panel_entity::{
        host_api_script_panel,
        host_api_script_create_entity,
        host_api_script_set_entity,
    };
    let mut parts: Vec<String> = Vec::new();
    parts.push(
        host_api_script_register_block("setEvent"));
    parts.push(
        host_api_script_register_block("setAction"));
    parts.push(
        host_api_script_register_block("setEffect"));
    parts.push(host_api_script_panel().to_string());
    parts.push(
        host_api_script_create_entity().to_string());
        parts.push(
        host_api_script_set_entity().to_string());
    parts.push(host_api_script_behavior().to_string());
    parts.push(host_api_script_condition().to_string());
    parts.push(host_api_script_log().to_string());
    parts.push(host_api_script_animation().to_string());
    let mut s = parts.join("");
    s.push_str(" }");
    s
}

pub fn host_api_script_tail() -> String {
    host_api_script_convenience().to_string()
}

fn host_api_script_convenience() -> &'static str {
    r#"globalThis.createEntity = function(o) {
        return globalThis.host.createEntity(o);
    };
    globalThis.entity = globalThis.entity || {};
    globalThis.entity.create = function(o) {
        return globalThis.host.createEntity(o);
    };
    function string_of(s) { return s; }
"#
}

#[cfg(test)]
mod tests {
    use crate::js_host_api::install_host_api;

    /// A fresh context with the host API installed, seeded through the
    /// declared `globalThis.__lxmSeed` seam (read at LXM install time).
    fn seeded_ctx(seed: u32) -> rquickjs::Context {
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        ctx.with(|ctx| ctx.eval::<(), _>(format!("globalThis.__lxmSeed = {seed};"))).unwrap();
        install_host_api(&ctx).unwrap();
        ctx
    }

    /// Draws 25 rejection samples over [0, 20] avoiding {3, 7, 11} (the
    /// predicate rejects the banned values structurally), then asserts the
    /// exhaustion case (single-value domain, predicate never allows =>
    /// absent) and that the 2-arg surface still works. Returns the accepted
    /// sequence as a comma-joined string.
    const DRAW_SEQ: &str = r#" {
        var banned = [3, 7, 11];
        var seq = [];
        for (var i = 0; i < 25; i++) {
            var m = host.number.random(host.number.of(0), host.number.of(20), function (c) {
                return banned.reduce(function (acc, b) {
                    return acc.and(c.isNotEqualTo(host.number.of(b)));
                }, host.condition.of(true));
            });
            if (globalThis.__condToBool(m.isPresent()) !== true) throw Error('absent within cap at ' + i);
            var v = m.orElse(null);
            if (banned.indexOf(v.value) >= 0) throw Error('excluded value drawn: ' + v.value);
            if (v.value < 0 || v.value > 20) throw Error('out of range: ' + v.value);
            seq.push(v.value);
        }
        // Exhaustion: the domain has one value and the predicate never
        // allows it => the draw comes back absent, orElse pins the default.
        var stuck = host.number.random(host.number.of(5), host.number.of(5), function () {
            return host.condition.of(false);
        });
        if (globalThis.__condToBool(stuck.isPresent()) !== false) throw Error('exhausted draw present');
        if (stuck.orElse(-1) !== -1) throw Error('orElse default');
        // The 2-arg surface is unchanged: a plain in-range integer.
        var plain = host.number.random(host.number.of(-5), host.number.of(5));
        if (!(plain.value >= -5 && plain.value <= 5)) throw Error('plain range');
        seq.join(',')
    } "#;

    #[test]
    fn number_random_rejection_skips_excluded_values() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        let seq = ctx.with(|ctx| ctx.eval::<String, _>(DRAW_SEQ)).unwrap();
        assert_eq!(seq.split(',').count(), 25);
    }

    #[test]
    fn number_random_rejection_is_reproducible_per_seed() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let a = {
            let ctx = seeded_ctx(0x12345);
            ctx.with(|ctx| ctx.eval::<String, _>(DRAW_SEQ)).unwrap()
        };
        let b = {
            let ctx = seeded_ctx(0x12345);
            ctx.with(|ctx| ctx.eval::<String, _>(DRAW_SEQ)).unwrap()
        };
        assert_eq!(a, b, "same seed => same rejection sequence");
        let c = {
            let ctx = seeded_ctx(0x54321);
            ctx.with(|ctx| ctx.eval::<String, _>(DRAW_SEQ)).unwrap()
        };
        assert_ne!(a, c, "different seed => different rejection sequence");
    }

    #[test]
    fn number_random_normalizes_inverted_ranges() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        // [from, to] is an inclusive range regardless of argument order: an
        // inverted f > t must not draw from the biased half-open (t, f] span.
        let bad = ctx.with(|ctx| ctx.eval::<String, _>(r#" {
            var bad = 0;
            for (var i = 0; i < 50; i++) {
                var v = host.number.random(host.number.of(10), host.number.of(0));
                if (v.value < 0 || v.value > 10) bad++;
            }
            // The 3-arg form sees the same normalized domain.
            var m = host.number.random(host.number.of(10), host.number.of(0), function (c) {
                return c.isLessOrEqualTo(host.number.of(5));
            });
            if (globalThis.__condToBool(m.isPresent()) && m.orElse(null).value > 5) bad++;
            String(bad)
        } "#)).unwrap();
        assert_eq!(bad, "0", "inverted range drew outside [0,10]");
    }

    #[test]
    fn number_random_exhaustion_consumes_exactly_1024_draws() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        let out = ctx.with(|ctx| ctx.eval::<String, _>(r#" {
            // Count the stream draws the stuck draw consumes: exactly the
            // trial cap, one draw per trial.
            var real = globalThis.__lxmNext;
            var n = 0;
            globalThis.__lxmNext = function () { n++; return real(); };
            var m = host.number.random(host.number.of(5), host.number.of(5), function () {
                return host.condition.of(false);
            });
            globalThis.__lxmNext = real;
            if (globalThis.__condToBool(m.isPresent()) !== false) throw Error('exhausted draw present');
            if (n !== 1024) throw Error('draw count ' + n);
            // The sampler logs the exhaustion onto the shared __logs seam.
            var logs = JSON.stringify(globalThis.__logs || []);
            if (logs.indexOf('number.random: exhausted after 1024 trials') < 0) throw Error('no exhaustion log: ' + logs);
            String(n)
        } "#)).unwrap();
        assert_eq!(out, "1024");
    }

    #[test]
    fn number_random_predicate_throws_are_rejected_and_logged() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        let out = ctx.with(|ctx| ctx.eval::<String, _>(r#" {
            // A predicate that throws on odd candidates: every accepted
            // value must be even, and each throw is logged.
            var m = host.number.random(host.number.of(0), host.number.of(20), function (c) {
                if (c.value % 2 === 1) throw Error('odd');
                return host.condition.of(true);
            });
            if (globalThis.__condToBool(m.isPresent()) !== true) throw Error('absent');
            var v = m.orElse(null).value;
            if (v % 2 !== 0) throw Error('odd accepted: ' + v);
            var logs = JSON.stringify(globalThis.__logs || []);
            if (logs.indexOf('number.random: predicate threw') < 0) throw Error('no throw log: ' + logs);
            String(v)
        } "#)).unwrap();
        let v: i32 = out.parse().unwrap();
        assert_eq!(v % 2, 0, "accepted value must satisfy the predicate");
    }

    #[test]
    fn number_random_stateful_predicate_runs_once_per_trial() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        // The predicate contract: it runs once per trial, up to the cap. A
        // counting predicate over a never-allowing domain pins exactly the
        // 1024 invocations.
        let out = ctx.with(|ctx| ctx.eval::<String, _>(r#" {
            var calls = 0;
            host.number.random(host.number.of(5), host.number.of(5), function (c) {
                calls++;
                return host.condition.of(false);
            });
            String(calls)
        } "#)).unwrap();
        assert_eq!(out, "1024");
    }

    #[test]
    fn number_random_predicate_non_conditions_reject_the_candidate() {
        let _guard = crate::state::test_lock();
        crate::state::clear_state();
        let ctx = seeded_ctx(0x12345);
        // The accept-predicate contract: the predicate must return a
        // ConditionExpression (boolean or ifTrue/ifFalse branch surface);
        // any other result reads as false and rejects the candidate — a bare
        // truthy object (e.g. Maybe(false)), a number, or a string never
        // accepts by object truthiness. Here only the odd candidates get a
        // real condition, so the accepted value must be odd.
        let v = ctx.with(|ctx| ctx.eval::<String, _>(r#" {
            var m = host.number.random(host.number.of(0), host.number.of(20), function (c) {
                if (c.value % 2 === 1) return host.condition.of(true);
                // Non-condition results for even candidates: a bare object,
                // a truthy number, and a string all read as false.
                return { value: true };
            });
            if (globalThis.__condToBool(m.isPresent()) !== true) throw Error('absent');
            var v = m.orElse(null).value;
            if (v % 2 !== 1) throw Error('non-condition accepted: ' + v);
            String(v)
        } "#)).unwrap();
        let v: i32 = v.parse().unwrap();
        assert_eq!(v % 2, 1, "a bare-object predicate result must reject");
        // A predicate that only ever returns non-conditions exhausts the
        // domain (every trial rejected) rather than accepting by truthiness.
        let ctx2 = seeded_ctx(0x12345);
        let out = ctx2.with(|ctx| ctx.eval::<String, _>(r#" {
            var m = host.number.random(host.number.of(5), host.number.of(5), function () {
                return { value: false };
            });
            if (globalThis.__condToBool(m.isPresent()) !== false) throw Error('bare object accepted');
            'absent'
        } "#)).unwrap();
        assert_eq!(out, "absent");
    }
}
