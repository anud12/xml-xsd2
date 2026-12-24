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