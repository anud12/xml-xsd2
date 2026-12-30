'use strict';
// Engine-agnostic tests for the pathfinding blueprint's validation and the
// area/list factories (feature/collision; the collision extension family
// extraction per plans/collision-extension-spec.md).
// Run with: node --test test/pathfindingBlueprint.test.js
const assert = require('node:assert');

// The embedded runtime registers these as globalThis factories; in Node the
// UMD wrappers export them via module.exports.
const pfFactory = require('../src/js_host_api/pathfindingBlueprint.js');
const colFactory = require('../src/js_host_api/collisionBlueprint.js');
const areaFactory = require('../src/js_host_api/areaBlueprint.js');
const listFactory = require('../src/js_host_api/listFactory.js');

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

const entities = { filters: [] };
const speed = function () {};
const area = areaFactory.create();
const list = listFactory.create();
// The shared collision world: pathfinding's `collision` is REQUIRED and
// accepts only a family-stamped collision blueprint (decision 1).
const world = colFactory.create().collision({ key: 'world', entities: entities, getArea: function () {} });

// --- blueprint validation: the required collision surface -------------------

test('the config carries NO entities field — a declared field is ignored (decision 9)', () => {
  const a = pfFactory.create();
  // The participant set lives EXCLUSIVELY on the collision world
  // (collision.entities); the pathfinding config no longer validates or
  // stamps `entities` — a declared field is simply ignored.
  const bp = a.pathfinding({ key: 'p', initial: { x: 0, y: 0 }, entities: { or: [{ filters: [] }] }, speed: speed, collision: world });
  assert.strictEqual(bp.entities, undefined);
  // A config WITHOUT the field builds identically.
  const bare = a.pathfinding({ key: 'bare', initial: { x: 0, y: 0 }, speed: speed, collision: world });
  assert.strictEqual(bare.key, 'bare');
});

test('speed lambda is required', () => {
  const a = pfFactory.create();
  const expected = 'runtime.extensions: pathfinding "p" requires a speed lambda';
  [undefined, null, 1, 'fast', {}].forEach((v) => {
    assert.throws(() => a.pathfinding({ key: 'p', initial: { x: 0, y: 0 }, speed: v, collision: world }),
      { message: expected });
  });
});

test('the collision reference is REQUIRED and family-stamped (no inline sugar)', () => {
  const a = pfFactory.create();
  const base = { key: 'p', initial: { x: 0, y: 0 }, speed: speed };
  const expected = 'runtime.extensions: pathfinding "p" requires a collision extension (declare it with runtime.extensions.collision)';
  // Absent / inline { getArea, isStatic } sugar / un-stamped shapes: rejected.
  [undefined, null, 5, 'world', [], { getArea: function () {}, isStatic: function () {} },
   { __family: 'collision' }, { __instance: 'col1' }, { __family: 'pathfinding', __instance: 'pf1' },
   { __family: 'collision', __instance: '' }].forEach((v) => {
    assert.throws(() => a.pathfinding({ ...base, collision: v }), { message: expected });
  });
  // The family-stamped world passes and is carried verbatim.
  const bp = a.pathfinding({ ...base, collision: world });
  assert.strictEqual(bp.collision, world);
  // state stays optional; state.isMoving shape-checked.
  assert.throws(() => a.pathfinding({ ...base, state: { isMoving: 5 }, collision: world }),
    { message: 'runtime.extensions: pathfinding "p" state.isMoving must be a function' });
  const bare = a.pathfinding({ ...base, key: 'bare', collision: world });
  assert.strictEqual(bare.state, undefined);
});

test('the factory stamps __family and a per-instance discriminator', () => {
  const a = pfFactory.create();
  const b = pfFactory.create();
  const bp1 = a.pathfinding({ key: 'p', initial: { x: 0, y: 0 }, speed: speed, collision: world });
  const bp2 = a.pathfinding({ key: 'q', initial: { x: 0, y: 0 }, speed: speed, collision: world });
  const bp3 = b.pathfinding({ key: 'p', initial: { x: 0, y: 0 }, speed: speed, collision: world });
  assert.strictEqual(bp1.__family, 'pathfinding');
  assert.notStrictEqual(bp1.__instance, bp2.__instance);
  assert.notStrictEqual(bp1.__instance, bp3.__instance);
  // Duplicate keys stay rejected per factory instance.
  assert.throws(() => a.pathfinding({ key: 'p', initial: { x: 0, y: 0 }, speed: speed, collision: world }),
    { message: 'runtime.extensions: duplicate pathfinding key "p"' });
  // TWO declarations sharing ONE world keep the same collision reference
  // (decision 2: one shared contact table).
  assert.strictEqual(bp2.collision, world);
});

// --- the area factory ---------------------------------------------------------

test('fromRectangle emits the centred 4-corner polygon', () => {
  const rect = area.fromRectangle(2, 4);
  // Centred around (0, 0): the corners span [-1, 1] x [-2, 2].
  const pts = rect.__points;
  assert.deepStrictEqual(pts, [[-1, -2], [1, -2], [1, 2], [-1, 2]]);
  const { width, height } = rect.getSize();
  assert.strictEqual(width.value, 2);
  assert.strictEqual(height.value, 4);
});

test('fromBoundingPoints validates points and reports the bounding span', () => {
  assert.throws(() => area.fromBoundingPoints([[-0.5, 1], [0.5, 1]]),
    { message: 'runtime.area: fromBoundingPoints requires at least 3 points' });
  assert.throws(() => area.fromBoundingPoints([[0, 0], [1, 'x'], [2, 3]]),
    { message: 'runtime.area: points must be finite numbers' });
  assert.throws(() => area.fromBoundingPoints([[0, 0], [1, 1, 1], [2, 3]]),
    { message: 'runtime.area: point must be [x, y]' });
  const shape = area.fromBoundingPoints([[-0.5, 1], [0.5, 1], [0, 2.5]]);
  const { width, height } = shape.getSize();
  assert.strictEqual(width.value, 1);   // x span [-0.5, 0.5]
  assert.strictEqual(height.value, 1.5); // y span [1, 2.5]
});

test('fromRectangle rejects non-positive or non-finite extents', () => {
  assert.throws(() => area.fromRectangle(0, 2),
    { message: 'runtime.area: fromRectangle requires finite positive width and height' });
  assert.throws(() => area.fromRectangle(2, -1),
    { message: 'runtime.area: fromRectangle requires finite positive width and height' });
  assert.throws(() => area.fromRectangle(Infinity, 2),
    { message: 'runtime.area: fromRectangle requires finite positive width and height' });
});

// --- the list factory ----------------------------------------------------------

test('list.of builds an iterable literal list', () => {
  const l = list.of(1, 2, 3);
  const seen = [];
  l.forEach((v, i) => seen.push([v, i]));
  assert.deepStrictEqual(seen, [[1, 0], [2, 1], [3, 2]]);
  assert.strictEqual(l.size(), 3);
  assert.strictEqual(l.count(), 3);
  assert.strictEqual(l.get(1), 2);
  assert.strictEqual(l.get(5), undefined);
  // The pathfinding driver accepts a plain array OR a __list object.
  assert.strictEqual(l.__list, true);
});

console.log(`\n${passed} passed, ${failed} failed`);
if (failed > 0) process.exitCode = 1;
