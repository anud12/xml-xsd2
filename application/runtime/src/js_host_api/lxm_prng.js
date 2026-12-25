/**
 * The shared LXM PRNG — the runtime's single seeded randomness stream.
 *
 * The embedded runtime (js_host_api::install_host_api) evaluates this file as
 * a script: it reads the declared seed seam `globalThis.__lxmSeed` (a 32-bit
 * value the host sets at install time, falling back to 0x7FFFFFFF) and
 * installs `globalThis.__lxmNext() -> [0,1)`. Every module-API random entry
 * point (number.random, randomElement, blueprint generateValue, ...) draws
 * from this one stream, so the seed governs all module randomness and the
 * sequence is reproducible.
 *
 * Node tests (test/*.test.js) reuse the exact same stream through the same
 * declared seam: set `globalThis.__lxmSeed` and (re)install via the exported
 * `reseed(seed)` helper, instead of clobbering `__lxmNext` with a private
 * generator. In QuickJS `module` is undefined, so the UMD tail is inert.
 *
 * The file also installs `globalThis.__lxmRejectDraw` — the shared rejection
 * sampler behind number.random's third argument (accept predicate). Every
 * module context (host script, sim entry, sim invoke, extract) delegates to
 * it, so the four number.random implementations stay thin and the sampling
 * semantics live in exactly one place.
 */
(function () {
  function makeNext() {
    var s = (typeof globalThis.__lxmSeed === 'number') ? (globalThis.__lxmSeed >>> 0) : 0x7FFFFFFF;
    return function () {
      s = (Math.imul(s, 1664525) + 1013904223) & 0xFFFFFFFF;
      var x = s;
      x ^= x << 13; x &= 0xFFFFFFFF;
      x ^= x >>> 17;
      x ^= x << 5; x &= 0xFFFFFFFF;
      x ^= x >>> 16;
      x = Math.imul(x, 0x85ebca6b);
      x ^= x >>> 13;
      x = Math.imul(x, 0xc2b2ae35);
      x ^= x >>> 16;
      return (x >>> 0) / 4294967296;
    };
  }
  globalThis.__lxmNext = makeNext();

  /**
   * Shared rejection sampler for number.random's optional `accept` argument:
   * draws candidates uniformly from [f, t] (inclusive) until
   * `accept(candidate)` yields a truthy condition, capped at 1024 trials.
   * Every trial consumes exactly one draw from the shared stream, so the
   * accepted value stays reproducible for a fixed seed and predicate.
   *
   * Returns a Maybe-shaped result: present carries the wrapped candidate;
   * absent (the domain was effectively fully excluded within the cap) carries
   * undefined. `wrap` turns a raw integer into the calling context's number
   * expression; `condOf` builds the presence conditions.
   */
  globalThis.__lxmRejectDraw = function (f, t, accept, wrap, condOf) {
    // Normalize the domain: [from, to] behaves as an inclusive range
    // regardless of argument order (an inverted f > t would otherwise draw
    // from the biased half-open (t, f] span).
    if (f > t) { var s = f; f = t; t = s; }
    function draw() { return f + Math.floor(globalThis.__lxmNext() * (t - f + 1)); }
    if (typeof accept !== 'function') return wrap(draw());

    // Debug seam: the sampler is otherwise silent about rejected trials,
    // predicate throws, and cap exhaustion — push the notable events onto
    // the shared __logs array (the same convention as the entity filter's
    // filterLog) so module authors can observe them.
    function samplerLog(msg) {
      try {
        globalThis.__logs = globalThis.__logs || [];
        globalThis.__logs.push(String(msg));
      } catch (e) { }
    }

    // Read a ConditionExpression as a boolean: prefer the installed entity
    // filter reader (__condToBool is the canonical shared reader — same
    // contract as the fallback below), else the ifTrue-ifFalse branch
    // protocol. Contract: a plain boolean passes through; an object is read
    // ONLY through its ifTrue/ifFalse branch surface; anything else — a bare
    // object (e.g. a Maybe), numbers, strings, null — reads as false, never
    // by object truthiness, so a predicate cannot accept a candidate by
    // returning a truthy non-condition. The fallback stays local on purpose:
    // lxm_prng installs BEFORE __condToBool exists (chicken-and-egg), so the
    // capture below binds the LOCAL fallback — it is the active reader at
    // runtime, and __condToBool mirrors this contract exactly.
    var condBool = globalThis.__condToBool || function (c) {
      if (typeof c === 'boolean') return c;
      if (c && typeof c === 'object') {
        var out = null;
        try { c.ifTrue(function () { out = true; }); } catch (e) { }
        try { c.ifFalse(function () { out = false; }); } catch (e) { }
        if (out !== null) return out === true;
      }
      return false;
    };

    // Maybe-shaped result carrying the module context's branching surface
    // (the sim contexts' hostApi.runtime.maybe is minimal: {of, none}).
    function randMaybe(v) {
      var absent = v === undefined;
      return {
        value: v,
        of: function (x) { return randMaybe(x); },
        none: function () { return randMaybe(undefined); },
        isPresent: function () { return condOf(!absent); },
        isEmpty: function () { return condOf(absent); },
        orElse: function (d) { return absent ? d : v; },
        ifPresent: function (cb) { if (!absent && typeof cb === 'function') cb(v); },
        map: function (fn) { return absent ? randMaybe(undefined) : randMaybe(fn(v)); },
        flatMap: function (fn) { return absent ? randMaybe(undefined) : fn(v); },
        filter: function (pred) {
          return (absent || condBool(pred(v))) ? randMaybe(v) : randMaybe(undefined);
        }
      };
    }

    for (var i = 0; i < 1024; i++) {
      var cand = wrap(draw());
      var ok = false;
      try { ok = condBool(accept(cand)); } catch (e) {
        samplerLog('number.random: predicate threw');
        ok = false;
      }
      if (ok) return randMaybe(cand);
    }
    samplerLog('number.random: exhausted after 1024 trials');
    return randMaybe(undefined);
  };

  if (typeof module === 'object' && typeof module.exports === 'object') {
    module.exports = {
      /** Re-seed the declared __lxmSeed seam and reinstall the stream. */
      reseed: function (seed) {
        globalThis.__lxmSeed = seed >>> 0;
        globalThis.__lxmNext = makeNext();
      }
    };
  }
})();