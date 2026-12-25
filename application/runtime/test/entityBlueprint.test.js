'use strict';

const assert = require('node:assert');
const eg = require('../src/js_host_api/entityBlueprint.js').create();
const sg = require('../src/js_host_api/stringBlueprint.js').create();

// Determinism seam: randomness draws from the single seeded LXM stream. The
// declared mechanism is globalThis.__lxmSeed — the same seam the embedded
// runtime seeds at install time — and the shared PRNG (lxm_prng.js, the exact
// stream the runtime installs as globalThis.__lxmNext) is (re)installed from
// it. Re-seeding before each generation makes every run of a seed draw the
// same members, without clobbering the internal __lxmNext hook.
const { reseed } = require('../src/js_host_api/lxm_prng.js');
const LXM_TEST_SEED = 0x5EED1234;

// Read a ConditionExpression through the ifTrue/ifFalse branch protocol
// (the raw boolean is not a property of the condition object).
const bool = (c) => c.ifTrue(() => true).or(() => false);

const names = sg.oneOf(() => ['alpha', 'beta']);
const blueprint = eg.oneOf(() => [{
  textMap: { name: names.generateValue() },
  numberMap: { hp: 10 },
}]);

reseed(LXM_TEST_SEED);
const entity = blueprint.generateValue();
const entityName = entity.string_map.get('name').orElse(null).value;
assert.ok(['alpha', 'beta'].indexOf(entityName) !== -1,
  'generated name must be a member of the declared language');
assert.strictEqual(String(entity.id), entity.__id);
assert.strictEqual(bool(blueprint.isGeneratedBy(entity)), true);

let registered;
const idExpression = { value: "hosted" };
globalThis.hostApi = { runtime: {
  string: { of: () => idExpression },
  setEntity: (declaration) => { registered = declaration; return entity; },
} };
// Same seed, freshly installed stream: the second generation must draw the
// identical member (single seeded stream is reproducible per seed).
reseed(LXM_TEST_SEED);
const hosted = blueprint.generateValue();
assert.strictEqual(hosted.string_map.get('name').orElse(null).value, entityName,
  'the seeded stream must be reproducible across generations');
assert.strictEqual(hosted.members('any').count().value, 0);
assert.strictEqual(registered.id, idExpression);
assert.strictEqual(registered.numberMap.hp, 10);
delete globalThis.hostApi;

let templates = [{}];
const dynamic = eg.oneOf(() => templates);
assert.ok(dynamic.generateValue().__id);
templates = [];
assert.throws(() => dynamic.generateValue(), /non-empty array/);
assert.throws(() => dynamic.isGeneratedBy({}), /non-empty array/);

const emptyField = eg.oneOf(() => [{ numberMap: { hp: { __numberBlueprint: true, pieces: () => [] } } }]);
assert.throws(() => emptyField.generateValue(), /empty language/);

console.log('entity blueprint tests passed');