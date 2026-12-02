'use strict';
const assert = require('node:assert');
let registered = [];
globalThis.__uiTransport = {
  registerNode: node => registered.push(node), emitDelta: () => {},
  readClientState: () => ({ clientId: 'local', actor: null, values: {} }),
  resolveResource: name => name,
};
const host = require('../ui/host.js');
function test(name, fn) { fn(); console.log('ok - ' + name); }
function registerWindow(camera, extra) {
  host.clear(); registered = [];
  host.window('w', Object.assign({ panel: {} }, extra || {}, { camera }));
  return registered[0];
}
test('camera survives normalization and unrelated options are discarded', () => {
  const camera = { pan: true, zoom: 'pointerAnchor' };
  const node = registerWindow(camera, { unrelated: 'discard' });
  assert.deepStrictEqual(node.options.camera, camera);
  assert.notStrictEqual(node.options.camera, camera);
  assert.deepStrictEqual(Object.keys(node.options), ['panel', 'camera']);
});
test('non-object camera is dropped', () => {
  for (const camera of [true, false, null, [], 'camera']) {
    const node = registerWindow(camera);
    assert.strictEqual(Object.prototype.hasOwnProperty.call(node.options, 'camera'), false);
  }
});
test('hover window declaration carries camera', () => {
  host.clear(); registered = [];
  host.div('source', { panel: { onHover: { window: () => ({ options: { panel: {}, camera: { pan: true } } }) } } }, []);
  host.hoverWindowEvent('ui:hover-window:enter', { node: 'source', window: 'parent' });
  const hover = registered.find(node => node.kind === 'window');
  assert.deepStrictEqual(hover.options.camera, { pan: true });
});
