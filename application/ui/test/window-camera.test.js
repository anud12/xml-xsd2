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
test('title object requires a UiTexture background while legacy strings remain valid', () => {
  host.clear(); registered = [];
  assert.throws(() => host.window('missing-bg', { panel: { title: { name: 'X' } } }),
    /ui: window "missing-bg" title\.background is required \(UiTexture\)/);
  host.clear(); registered = [];
  host.window('plain-title', { panel: { title: 'Plain' } });
  assert.strictEqual(registered[0].options.panel.title, 'Plain');
});
test('panel title object and background survive window normalization', () => {
  const title = { name: 't', background: { animation: { name: 'some-anim' }, fill: { width: 'stretch', height: 'stretch' } } };
  const node = registerWindow(null, { panel: { title } });
  assert.strictEqual(node.options.panel.title.name, 't');
  assert.deepStrictEqual(node.options.panel.title.background, title.background);
});
test('title animation handle is normalized before transport', () => {
  host.clear(); registered = [];
  const animation = { name: 'title-still', toJSON() { return this.name; } };
  globalThis.__registeredAnimations = { 'title-still': { frames: ['still.png'], duration: 2, loop: true } };
  const node = registerWindow(null, { panel: { title: { name: 'Title', background: { animation, fill: { width: 'stretch', height: 'stretch' } } } } });
  assert.deepStrictEqual(node.options.panel.title.background.animation, { name: 'title-still', duration: 2, loop: true });
  assert.strictEqual(Object.getPrototypeOf(node.options.panel.title.background.animation), Object.prototype);
});
test('window border resolves texture in place and validates required fields', () => {
  host.clear(); registered = [];
  const panel = { border: { texture: { animation: { name: 'border-anim' }, fill: { width: 'stretch', height: 'stretch' } }, width: 3, resize: { horizontal: true, vertical: true }, placement: 'outside' } };
  globalThis.__registeredAnimations = { 'border-anim': { frames: ['border.png'], duration: 2, loop: true } };
  host.window('bordered', { panel }, []);
  const live = host.liveNode('bordered');
  assert.strictEqual(live.options.panel, panel);
  assert.strictEqual(panel.border.texture.animation, 'border.png');
  assert.deepStrictEqual(panel.border.texture.fill, { width: 'stretch', height: 'stretch' });
  assert.deepStrictEqual(live.options.panel.border.resize, { horizontal: true, vertical: true });
  assert.strictEqual(host.snapshot().find(n => n.id === 'bordered').options.panel.border.placement, 'outside');
  panel.width = 42;
  assert.strictEqual(live.options.panel.width, 42);
  assert.strictEqual(host.snapshot().find(n => n.id === 'bordered').options.panel.width, 42);
  host.clear(); registered = [];
  assert.throws(() => host.window('x', { panel: { border: { width: 3 } } }, []), /border requires/);
  host.clear(); registered = [];
  assert.throws(() => host.window('y', { panel: { border: { texture: 'valid' } } }, []), /border requires/);
  host.clear(); registered = [];
  assert.throws(() => host.window('z', { panel: { border: { texture: 'valid', width: 3, placement: 'sideways' } } }, []), /ui: window "z" border\.placement must be "inside" or "outside"/);
  assert.throws(() => host.window('missing-placement', { panel: { border: { texture: 'valid', width: 3 } } }, []), /ui: window "missing-placement" border\.placement must be "inside" or "outside"/);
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
