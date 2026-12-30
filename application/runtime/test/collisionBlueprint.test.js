'use strict';
// Engine-agnostic tests for the COLLISION extension blueprint factory
// (feature/collision-extension — plans/collision-extension-spec.md).
// Run with: node --test test/collisionBlueprint.test.js
const assert = require('node:assert');

// The embedded runtime registers this as a globalThis factory; in Node the
// UMD wrapper exports it via module.exports.
const colFactory = require('../src/js_host_api/collisionBlueprint.js');

// The same tiny local harness the sibling test files use (node --test runs
// each file directly).
let passed = 0;
let failed = 0;
function test(name, fn) {
  try {
    fn();
    passed++;
    console.log('ok - ' + name);
  } catch (e) {
    failed++;
    console.error('FAIL - ' + name);
    console.error('  ' + (e && e.message ? e.message : e));
  }
}
process.on('exit', () => {
  console.log(passed + ' passed, ' + failed + ' failed');
  if (failed) process.exitCode = 1;
});

function error(fn, expected) {
  try {
    fn();
  } catch (e) {
    assert.strictEqual(e.message, expected);
    return;
  }
  throw new Error('expected ' + expected);
}

const entities = { filters: [] };
const getArea = function () {};

test('the key is required and unique per factory instance', () => {
  const a = colFactory.create();
  const keyError = 'runtime.extensions: collision requires a non-empty string key';
  [undefined, {}, { key: '' }, { key: 42 }].forEach((c) => {
    error(() => a.collision(c), keyError);
  });
  const bp = a.collision({ key: 'w', entities: entities, getArea: getArea });
  assert.strictEqual(bp.key, 'w');
  error(() => a.collision({ key: 'w', entities: entities, getArea: getArea }),
    'runtime.extensions: duplicate collision key "w"');
  // Separate factory instances: separate key scopes AND discriminators.
  const b = colFactory.create();
  const w2 = b.collision({ key: 'w', entities: entities, getArea: getArea });
  assert.strictEqual(w2.key, 'w');
  assert.notStrictEqual(w2.__instance, bp.__instance);
});

test('the entities filter and the getArea lambda are required', () => {
  const a = colFactory.create();
  const entitiesError = 'runtime.extensions: collision "w" requires an entities filter expression';
  [undefined, null, 'grid', 5, [], {}, { filters: 'x' }, { filters: [], and: [] }].forEach((v) => {
    error(() => a.collision({ key: 'w', entities: v, getArea: getArea }), entitiesError);
  });
  const getAreaError = 'runtime.extensions: collision "w" requires a getArea lambda';
  [undefined, null, 1, 'x', {}].forEach((v) => {
    error(() => a.collision({ key: 'w', entities: entities, getArea: v }), getAreaError);
  });
  // The four valid filter variants pass.
  const bp = a.collision({ key: 'w', entities: { or: [{ filters: [] }] }, getArea: getArea });
  assert.strictEqual(bp.entities.or.length, 1);
});

test('isStatic and resolve are optional but shape-checked', () => {
  const a = colFactory.create();
  const base = { key: 'w', entities: entities, getArea: getArea };
  error(() => a.collision({ ...base, isStatic: 'x' }),
    'runtime.extensions: collision "w" isStatic must be a function');
  error(() => a.collision({ ...base, resolve: 5 }),
    'runtime.extensions: collision "w" resolve must be { maxPasses?, headOn? }');
  error(() => a.collision({ ...base, resolve: { maxPasses: 0 } }),
    'runtime.extensions: collision "w" resolve.maxPasses must be an integer >= 1');
  error(() => a.collision({ ...base, resolve: { maxPasses: 1.5 } }),
    'runtime.extensions: collision "w" resolve.maxPasses must be an integer >= 1');
  error(() => a.collision({ ...base, resolve: { maxPasses: 'x' } }),
    'runtime.extensions: collision "w" resolve.maxPasses must be an integer >= 1');
  error(() => a.collision({ ...base, resolve: { headOn: 'yield' } }),
    "runtime.extensions: collision \"w\" resolve.headOn must be 'hold'");
  // Absent optionals: the defaults (maxPasses 4; the other members absent).
  const bare = a.collision(base);
  assert.strictEqual(bare.__maxPasses, 4);
  assert.strictEqual(bare.isStatic, undefined);
  assert.strictEqual(bare.resolve, undefined);
});

test('the knobs resolve to __maxPasses (expressions unwrap)', () => {
  const a = colFactory.create();
  const base = { key: 'w', entities: entities, getArea: getArea };
  const isStatic = function () {};
  const bp = a.collision({ ...base, isStatic: isStatic, resolve: { maxPasses: 2, headOn: 'hold' } });
  assert.strictEqual(bp.__maxPasses, 2);
  assert.strictEqual(bp.isStatic, isStatic);
  // A numeric expression maxPasses unwraps (_raw / value).
  const wrapped = a.collision({ key: 'x', entities: entities, getArea: getArea, resolve: { maxPasses: { _raw: 3 } } });
  assert.strictEqual(wrapped.__maxPasses, 3);
  const valued = a.collision({ key: 'y', entities: entities, getArea: getArea, resolve: { maxPasses: { value: 5 } } });
  assert.strictEqual(valued.__maxPasses, 5);
});

test('the factory stamps __family and a per-instance discriminator', () => {
  const a = colFactory.create();
  const bp = a.collision({ key: 'w', entities: entities, getArea: getArea });
  assert.strictEqual(bp.__family, 'collision');
  assert.strictEqual(typeof bp.__instance, 'string');
  assert.ok(bp.__instance.length > 0);
  // The pathfinding family accepts the stamped object as its REQUIRED
  // collision reference (the family handshake between the two factories).
  const pfFactory = require('../src/js_host_api/pathfindingBlueprint.js');
  const pf = pfFactory.create();
  const pfBp = pf.pathfinding({
    key: 'route', initial: { x: 0, y: 0 }, entities: entities,
    speed: function () {}, collision: bp,
  });
  assert.strictEqual(pfBp.collision, bp);
  assert.strictEqual(pfBp.__family, 'pathfinding');
});
