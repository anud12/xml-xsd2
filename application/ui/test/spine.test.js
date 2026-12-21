'use strict';
// Engine-agnostic tests for the .ui spine (host.js). Run with: node test/spine.test.js
const assert = require('node:assert');

let registered = [];
globalThis.__uiTransport = {
  registerNode: (n) => registered.push(n),
  emitDelta: () => {},
  readClientState: () => ({ clientId: 'local', actor: null, values: {} }),
  resolveResource: (name) => name,
};

const host = require('../ui/host.js');

let passed = 0;
function test(name, fn) {
  fn();
  passed++;
  console.log('ok - ' + name);
}

test('trackView v2 validates and captures axes', () => {
  host.clear();
  const args = { panel: { width: 100, height: 80 } };
  assert.throws(() => host.trackView('bad', { ...args, trackView: { columns: {} } }, () => []), /axis must be a function/);
  assert.throws(() => host.trackView('bad', { ...args, trackView: { rows: [] } }, () => []), /axis must be a function/);
  for (const defaultTrackLength of [0, -1, Infinity, '10'])
    assert.throws(() => host.trackView('bad', { ...args, trackView: { defaultTrackLength } }, () => []), /invalid defaultTrackLength/);
  host.trackView('length', { ...args, trackView: { defaultTrackLength: 12 } }, () => []);
  assert.strictEqual(host.snapshot().find(n => n.id === 'length').options.trackView.defaultTrackLength, 12);
  assert.throws(() => host.trackView('bad', { panel: { width: 0, height: 1 } }, () => []), /positive panel/);
  assert.throws(() => host.trackView('bad', { panel: { width: 1 } }, () => []), /positive panel/);
  assert.throws(() => host.trackView('bad', { ...args, trackView: { columns: () => ({ '1.5': 1 }), headerLength: 10, headerBackground: 'bg.png' } }, () => []), /invalid track index/);
  assert.throws(() => host.trackView('bad', args, null), /render/);
  host.trackView('tracks', { ...args, trackView: { headerLength: 10, headerBackground: 'bg.png', columns: e => ({ '-2': { length: e.number_map.get('width').orElse(12), name: e.text_map.get('label').orElse('fallback') }, 3: { length: 20 }, 4: {} }) } }, () => []);
  const axis = host.snapshot().find(n => n.id === 'tracks').options.trackView.columns;
  assert.deepStrictEqual(axis.keys.slice().sort((a,b) => a-b), [-2, 3, 4]);
  assert.deepStrictEqual(axis.entries['-2'], { length: { key: 'width', fallback: 12 }, name: { key: 'label', fallback: 'fallback' } });
  assert.deepStrictEqual(axis.entries['3'], { length: { const: 20 }, name: null });
  assert.deepStrictEqual(axis.entries['4'], { length: null, name: null }); // Rust defaults the name to the index.
});

test('trackView preserves a droppable through panel normalization', () => {
  host.clear();
  const font = host.setFont({ file: 'font.ttf' });
  const channel = host.dragAndDropChannel({ name: 'track-host-drop', onDrop: () => {}, feedback: {
    onDrag: { text: { value: 'drag', font } }, onHover: { text: { value: 'hover', font } }
  } });
  host.trackView('drop-view', { panel: { width: 100, height: 80, background: 'bg.png', droppable: channel.droppable() } }, () => []);
  const node = host.snapshot().find(n => n.id === 'drop-view');
  assert.strictEqual(node.kind, 'division');
  assert.strictEqual(node.options.panel.droppable.accepts[0], 'track-host-drop');
  assert.deepStrictEqual(JSON.parse(JSON.stringify(node.options.panel.droppable)), { accepts: ['track-host-drop'] });
});

test('trackView preserves panel overflow for its division', () => {
  host.clear();
  const texture = { animation: 'bar', fill: { width: 'stretch', height: 'stretch' } };
  host.trackView('scrolling', { panel: { width: 100, height: 80, overflow: {
    width: 'scroll', height: 'scroll', barSize: 8, texture: { track: texture, grabber: texture }
  } } }, () => []);
  const node = host.snapshot().find(n => n.id === 'scrolling');
  assert.strictEqual(node.kind, 'division');
  assert.strictEqual(node.options.panel.overflow.width, 'scroll');
  assert.strictEqual(node.options.panel.overflow.height, 'scroll');
});

test('trackView validates intrinsic headers and registers stable nodes', () => {
  host.clear(); registered = [];
  const args = { panel: { width: 100, height: 80, resize: true } };
  for (const headerLength of [undefined, 0, -1, Infinity, NaN, '10'])
    assert.throws(() => host.trackView('bad', { ...args, trackView: { columns: () => ({}), headerLength, headerBackground: 'bg.png' } }, () => []), /headerLength/);
  for (const headerBackground of [undefined, '', '  ', {}, null])
    assert.throws(() => host.trackView('bad', { ...args, trackView: { rows: () => ({}), headerLength: 10, headerBackground } }, () => []), /headerBackground/);
  for (const key of ['overrideColumnHeaders', 'overrideRowHeaders'])
    assert.throws(() => host.trackView('bad', { ...args, trackView: { [key]: {} } }, () => []), /must be a function/);
  assert.throws(() => host.trackView('bad', { panel: { ...args.panel, resize: 'yes' } }, () => []), /panel\.resize/);
  host.trackView('valid', { ...args, trackView: { columns: () => ({ '-2': 10, 3: 20 }), rows: () => ({ 4: 30 }), headerLength: 10, headerBackground: 'bg.png' } }, () => []);
  const headers = registered.filter(n => n.id.startsWith('$$trackViewHeader:valid:'));
  assert.deepStrictEqual(headers.map(n => n.id).sort(), ['$$trackViewHeader:valid:left:4', '$$trackViewHeader:valid:top:-2', '$$trackViewHeader:valid:top:3']);
  for (const n of headers) {
    const row = n.id.includes(':left:');
    assert.deepStrictEqual(n.options.trackViewHeader, { view: 'valid', axis: row ? 'row' : 'column', index: Number(n.id.split(':').pop()), resize: true });
    assert.deepStrictEqual(n.options.panel.background, host.snapshot().find(x => x.id === 'valid').options.trackView.headerBackground);
  }
  host.expandTrackViews(); host.resetEntityViews(); host.expandTrackViews();
  assert.strictEqual(registered.filter(n => n.id.startsWith('$$trackViewHeader:valid:')).length, 3);
});

test('trackView patches header overrides each tick and wraps errors', () => {
  host.clear();
  let value = { label: 'Label' };
  host.trackView('patch', { panel: { width: 100, height: 80 }, trackView: { columns: () => ({ 0: 10 }), rows: () => ({ 1: 20 }), headerLength: 5, headerBackground: 'default.png', overrideColumnHeaders: () => value, overrideRowHeaders: () => value } }, () => []);
  const check = (label, background) => {
    host.resetEntityViews(); host.expandTrackViews();
    for (const id of ['$$trackViewHeader:patch:top:0', '$$trackViewHeader:patch:left:1']) {
      const h = host.snapshot().find(n => n.id === id);
      assert.strictEqual(h.options.trackViewHeader.labelOverride, label);
      assert.deepStrictEqual(h.options.panel.background, background);
    }
  };
  const defaultBg = host.snapshot().find(n => n.id === 'patch').options.trackView.headerBackground;
  check('Label', defaultBg);
  value = { background: 'other.png' }; host.resetEntityViews(); host.expandTrackViews();
  const otherBg = host.snapshot().find(n => n.id === '$$trackViewHeader:patch:top:0').options.panel.background;
  assert.notDeepStrictEqual(otherBg, defaultBg); check(null, otherBg);
  value = { label: 'Both', background: 'other.png' }; check('Both', otherBg);
  value = null; check(null, defaultBg);
  value = null;
  host.clear();
  host.trackView('err', { panel: { width: 1, height: 1 }, trackView: { columns: () => ({ 0: 1 }), headerLength: 1, headerBackground: 'bg', overrideColumnHeaders: () => { throw new Error('boom'); } } }, () => []);
  assert.throws(() => host.expandTrackViews(), /overrideColumnHeaders threw: boom/);
});

test('trackView synthesizes and reconciles dynamic empty cells', () => {
  host.clear();
  const args = { panel: { width: 100, height: 80 }, trackView: { headerLength: 10, headerBackground: 'bg.png', columns: () => ({ '-2': 10, 3: 10, 9: 10 }), rows: () => ({ 0: 10, 4: 10 }) } };
  assert.throws(() => host.trackView('bad', { ...args, trackView: { ...args.trackView, emptyCell: {} } }, () => []), /emptyCell must be a function/);
  const data = { a: { numberMap: { col: -2, color: 1 } } };
  host.trackView('tiled', { ...args, trackView: { ...args.trackView, emptyCell: ({column, row}) => column === 9 && row === 4 ? null : { animation: { name: 'tile' + data.a.numberMap.color } } } }, ctx => [ctx.add('a', { x: e => e.number_map.get('col').orElse(-2), y: () => 0, spanX: () => 2 })]);
  const read = id => data[id];
  host.expandTrackViews(null, read);
  let snap = host.snapshot();
  assert(!snap.some(n => n.id === '$$trackViewEmpty:tiled:-2:0' || n.id === '$$trackViewEmpty:tiled:3:0' || n.id === '$$trackViewEmpty:tiled:9:4'));
  assert.strictEqual(snap.find(n => n.id === '$$trackViewEmpty:tiled:-2:4').options.panel.background.animation.name, 'tile1');
  assert(snap.find(n => n.id === 'tiled').children.indexOf('$$trackViewEmpty:tiled:-2:4') < snap.find(n => n.id === 'tiled').children.indexOf('tiled:item:a'));
  data.a.numberMap.col = 3; data.a.numberMap.color = 2;
  host.resetEntityViews(); host.expandTrackViews(null, read); snap = host.snapshot();
  assert.strictEqual(snap.find(n => n.id === '$$trackViewEmpty:tiled:-2:0').options.panel.background.animation.name, 'tile2');
  assert(!snap.some(n => n.id === '$$trackViewEmpty:tiled:9:0'));
});

test('trackView v2 expands stable items and retains position bindings', () => {
  host.clear();
  let members = ['a', 'b'], calls = 0;
  const position = { x: e => e.number_map.get('column').orElse(-2), y: () => 3, spanX: () => 2 };
  host.trackView('tracks', { panel: { width: 100, height: 80 } }, ctx => {
    calls++;
    return members.map(id => ctx.add(id, position, { width: calls }));
  });
  host.expandTrackViews();
  let snap = host.snapshot();
  assert.deepStrictEqual(snap.find(n => n.id === 'tracks').children, ['tracks:item:a', 'tracks:item:b']);
  assert.deepStrictEqual(snap.find(n => n.id === 'tracks:item:a').options.trackPos, { x: { key: 'column', fallback: -2 }, y: { key: null, fallback: 3 }, spanX: { key: null, fallback: 2 } });
  members = ['a'];
  host.resetEntityViews();
  host.expandTrackViews();
  snap = host.snapshot();
  assert.strictEqual(calls, 2);
  assert.strictEqual(snap.filter(n => n.id === 'tracks:item:a').length, 1);
  assert.strictEqual(snap.find(n => n.id === 'tracks:item:a').options.panel.width, 2);
  assert(!snap.some(n => n.id === 'tracks:item:b'));
});

test('trackView reads live numbers for membership on every expansion', () => {
  host.clear();
  const data = { a: { numberMap: { active: 1 } }, b: { numberMap: { active: 0 } } };
  host.trackView('live', { panel: { width: 100, height: 80, overflow: 'scroll' } }, ctx =>
    ['a', 'b', 'missing'].filter(id => ctx.numberValue(id, 'active', 0) === 1)
      .map(id => ctx.add(id, { x: () => 0, y: () => 0 })));
  const read = id => data[id];
  host.expandTrackViews(null, read);
  assert.deepStrictEqual(host.snapshot().find(n => n.id === 'live').children, ['live:item:a']);
  data.a.numberMap.active = 0; data.b.numberMap.active = 1;
  host.resetEntityViews(); host.expandTrackViews(null, read);
  assert.deepStrictEqual(host.snapshot().find(n => n.id === 'live').children, ['live:item:b']);
  assert(!host.snapshot().some(n => n.id === 'live:item:a'));
  data.b.numberMap.active = 0;
  host.resetEntityViews(); host.expandTrackViews(null, read);
  assert.deepStrictEqual(host.snapshot().find(n => n.id === 'live').children, []);
  assert(!host.snapshot().some(n => n.id === 'live:item:b'));
  data.a.numberMap.active = 1;
  host.resetEntityViews(); host.expandTrackViews(null, read);
  assert.deepStrictEqual(host.snapshot().find(n => n.id === 'live').children, ['live:item:a']);
  assert.strictEqual(host.snapshot().find(n => n.id === 'live').options.panel.overflow, 'scroll');
});

test('trackView v2 overlays survive ticks without changing ids', () => {
  host.clear();
  host.trackView('mut', { panel: { width: 100, height: 100 }, trackView: { headerLength: 10, headerBackground: 'bg.png', columns: e => ({ '-2': { length: e.number_map.get('width').orElse(10), name: 'old' } }) } }, ctx => [ctx.add('a', { x: () => -2, y: () => 0 })]);
  const act = (action, args) => host.trackViewMutation(action, { view: 'mut', axis: 'column', index: -2, ...args });
  assert(act('rename', { name: 'new' }));
  assert(act('resize', { length: 45 }));
  for (let i = 0; i < 2; i++) {
    if (i) host.resetEntityViews();
    host.expandTrackViews();
    const snap = host.snapshot();
    assert.deepStrictEqual(snap.find(n => n.id === 'mut').options.trackView.columns.entries['-2'], { length: { key: 'width', fallback: 10 }, name: { const: 'old' }, lengthOverride: 45, nameOverride: 'new' });
    assert.deepStrictEqual(snap.find(n => n.id === 'mut').children, ['mut:item:a', '$$trackViewHeader:mut:top:-2']);
  }
});

test('ui.text registers a text node with its id and value', () => {
  registered = [];
  host.clear();
  const id = host.text('spine-text', 'spine');
  assert.strictEqual(String(id), 'spine-text');
  assert.strictEqual(registered.length, 1);
  assert.deepStrictEqual(registered[0], {
    id: 'spine-text', kind: 'text', value: 'spine', children: [],
  });
});

test('ui.div registers a division node with children ids', () => {
  registered = [];
  host.clear();
  const t = host.text('spine-text', 'spine');
  const d = host.div('spine-div', {}, [t]);
  assert.strictEqual(String(d), 'spine-div');
  const snap = host.snapshot();
  assert.strictEqual(snap.length, 2);
  const div = snap.find((n) => n.id === 'spine-div');
  assert.deepStrictEqual(div.children, ['spine-text']);
  assert.strictEqual(div.kind, 'division');
});

test('id is mandatory: missing id throws', () => {
  assert.throws(() => host.text('', 'x'), /mandatory id/);
  assert.throws(() => host.div(undefined, {}, []), /mandatory id/);
});

test('duplicate id is rejected', () => {
  host.clear();
  host.text('dup', 'a');
  assert.throws(() => host.text('dup', 'b'), /duplicate id/);
  assert.throws(() => host.div('dup', {}, []), /duplicate id/);
});

test('children must be node ids', () => {
  host.clear();
  assert.throws(() => host.div('d', {}, [42]), /children must be node ids/);
});

test('ui.field registers a field node with its binding', () => {
  registered = [];
  host.clear();
  const id = host.field('hp-field', {
    entity: 'ent-a', map: 'number', name: 'hp', fallback: 'n/a',
  });
  assert.strictEqual(String(id), 'hp-field');
  assert.strictEqual(registered.length, 1);
  assert.deepStrictEqual(registered[0], {
    id: 'hp-field',
    kind: 'field',
    binding: { entity: 'ent-a', map: 'number', name: 'hp', fallback: 'n/a' },
    value: 'n/a',
    children: [],
  });
});

test('ui.image registers an image node with its src', () => {
  registered = [];
  host.clear();
  const id = host.image('spine-img', 'art/hover.png');
  assert.strictEqual(String(id), 'spine-img');
  assert.strictEqual(registered.length, 1);
  assert.deepStrictEqual(registered[0], {
    id: 'spine-img', kind: 'image', src: 'art/hover.png', children: [],
  });
});

test('ui.image rejects empty src and missing id', () => {
  host.clear();
  assert.throws(() => host.image('', 'art/a.png'), /mandatory id/);
  assert.throws(() => host.image('img', ''), /non-empty archive path/);
  assert.throws(() => host.image('img', 42), /non-empty archive path/);
});

test('ui.progress registers a bound progress node and carries steps in the options', () => {
  registered = [];
  host.clear();
  const id = host.progress('spine-prog', {
    progress: {
      fill: 'art/fill.png', track: 'art/track.png', orientation: 'vertical',
      entity: 'ent-a',
      value: (e) => e.number_map.get('hp').orElse(0),
      max: (e) => e.number_map.get('max').orElse(100),
      steps: 50,
    },
  });
  assert.strictEqual(String(id), 'spine-prog');
  assert.strictEqual(registered.length, 1);
  assert.deepStrictEqual(registered[0], {
    id: 'spine-prog',
    kind: 'progress',
    value: 0,
    binding: { entity: 'ent-a', map: 'number', name: 'hp', fallback: 0, maxName: 'max', maxFallback: 100, minFallback: 0 },
    options: { panel: {}, fill: 'art/fill.png', track: 'art/track.png', orientation: 'vertical', steps: 50 },
    children: [],
  });
});

test('ui.progress defaults steps to 100 and captures the orElse defaults as raw-value fallbacks', () => {
  registered = [];
  host.clear();
  const id = host.progress('hp-bar', {
    progress: {
      fill: 'art/fill.png', entity: 'ent-a',
      value: (e) => e.number_map.get('hp').orElse(0),
      max: (e) => e.number_map.get('max').orElse(100),
    },
  });
  assert.strictEqual(String(id), 'hp-bar');
  assert.deepStrictEqual(registered[0], {
    id: 'hp-bar',
    kind: 'progress',
    value: 0,
    binding: { entity: 'ent-a', map: 'number', name: 'hp', fallback: 0, maxName: 'max', maxFallback: 100, minFallback: 0 },
    options: { panel: {}, fill: 'art/fill.png', orientation: 'horizontal', steps: 100 },
    children: [],
  });
});

test('ui.progress resolves a value lambda via the entity number_map api', () => {
  registered = [];
  host.clear();
  let sawEntity = null;
  const id = host.progress('hp-lambda', {
    progress: {
      fill: 'art/fill.png', entity: 'ent-a',
      value: (entity) => { sawEntity = entity.id; return entity.number_map.get('hp').orElse(0); },
      max: (e) => e.number_map.get('max').orElse(100),
    },
  });
  assert.strictEqual(String(id), 'hp-lambda');
  assert.strictEqual(sawEntity, 'ent-a');
  assert.deepStrictEqual(registered[0].binding, { entity: 'ent-a', map: 'number', name: 'hp', fallback: 0, maxName: 'max', maxFallback: 100, minFallback: 0 });
});

test('ui.progress captures the value orElse default as the raw-value fallback', () => {
  registered = [];
  host.clear();
  const id = host.progress('hp-orElse', {
    progress: {
      fill: 'a.png', entity: 'ent-a',
      value: (entity) => entity.number_map.get('hp').orElse(0.5),
      max: (e) => e.number_map.get('max').orElse(100),
    },
  });
  assert.strictEqual(String(id), 'hp-orElse');
  assert.strictEqual(registered[0].binding.name, 'hp');
  assert.strictEqual(registered[0].binding.fallback, 0.5);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: () => 'oops', max: (e) => e.number_map.get('m').orElse(1) } }), /options.progress.value lambda/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: () => { throw new Error('boom'); }, max: (e) => e.number_map.get('m').orElse(1) } }), /lambda threw/);
});

test('ui.progress resolves min/max lambdas into binding keys and captures their orElse defaults', () => {
  registered = [];
  host.clear();
  const id = host.progress('range-lambda', {
    progress: {
      fill: 'a.png', entity: 'ent-a',
      value: (e) => e.number_map.get('hp').orElse(0),
      min: (e) => e.number_map.get('lo').orElse(2),
      max: (e) => e.number_map.get('hi').orElse(10),
    },
  });
  assert.strictEqual(String(id), 'range-lambda');
  assert.deepStrictEqual(registered[0].binding, {
    entity: 'ent-a', map: 'number', name: 'hp', fallback: 0,
    maxName: 'hi', maxFallback: 10, minName: 'lo', minFallback: 2,
  });
  assert.strictEqual(registered[0].options.min, undefined);
  assert.strictEqual(registered[0].options.max, undefined);
});

test('ui.progress requires entity, value, and max; min must be a lambda', () => {
  host.clear();
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png' } }), /options.progress.entity is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e' } }), /options.progress.value is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: (e) => e.number_map.get('hp').orElse(0) } }), /options.progress.max is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: (e) => e.number_map.get('hp').orElse(0), max: 'x' } }), /options.progress.max is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: (e) => e.number_map.get('hp').orElse(0), max: (e) => e.number_map.get('m').orElse(1), min: 5 } }), /options.progress.min must be a lambda/);
});

test('ui.progress passes an animation reference through for fill and track', () => {
  registered = [];
  host.clear();
  // A named animation reference (the panel-background shape) is carried
  // through intact so the renderer can advance its frames per tick.
  const id = host.progress('anim-prog', {
    progress: {
      fill: { name: 'fill-anim', duration: 2, loop: true },
      track: 'art/track.png',
      entity: 'ent-a',
      value: (e) => e.number_map.get('hp').orElse(0),
      max: (e) => e.number_map.get('max').orElse(100),
    },
  });
  assert.strictEqual(String(id), 'anim-prog');
  assert.deepStrictEqual(registered[0], {
    id: 'anim-prog',
    kind: 'progress',
    value: 0,
    binding: { entity: 'ent-a', map: 'number', name: 'hp', fallback: 0, maxName: 'max', maxFallback: 100, minFallback: 0 },
    options: {
      panel: {},
      fill: { name: 'fill-anim', duration: 2, loop: true },
      track: 'art/track.png',
      orientation: 'horizontal',
      steps: 100,
    },
    children: [],
  });
});

test('ui.progress rejects missing fill, bad orientation, bad steps, or missing entity/value/max', () => {
  host.clear();
  assert.throws(() => host.progress('p', {}), /options.progress is required/);
  assert.throws(() => host.progress('p', null), /options must be an object/);
  assert.throws(() => host.progress('p', { progress: {} }), /options.progress.fill/);
  assert.throws(() => host.progress('p', { progress: { fill: '' } }), /options.progress.fill/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', track: '' } }), /options.progress.track/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', orientation: 'z' } }), /options.progress.orientation/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png' } }), /options.progress.entity is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e' } }), /options.progress.value is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: (e) => e.number_map.get('hp').orElse(0) } }), /options.progress.max is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: 'hp' } }), /options.progress.value is required/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: (e) => e.number_map.get('hp').orElse(0), max: (e) => e.number_map.get('m').orElse(1), min: 0 } }), /options.progress.min must be a lambda/);
  assert.throws(() => host.progress('p', { progress: { fill: 'a.png', entity: 'e', value: (e) => e.number_map.get('hp').orElse(0), max: (e) => e.number_map.get('m').orElse(1), steps: 1.5 } }), /options.progress.steps/);
});

test('ui.entityList registers a division node with a container marker child', () => {
  registered = [];
  host.clear();
  const render = (entity) => [host.window(entity.id, {}, [
    host.field(entity.id + ':value', { entity: entity.id, map: 'number', name: 'value', fallback: '0' }),
  ])];
  const id = host.entityList('items', { group: 'items', list: "members" }, render);
  assert.strictEqual(String(id), 'items');
  const list = host.snapshot().find((n) => n.id === 'items');
  assert.strictEqual(list.kind, 'division');
  assert.strictEqual(list.options.group, 'items');
  assert.deepStrictEqual(list.children, ['$$entityList:items']);
});

test('ui.entityList rejects bad name, args, or render', () => {
  host.clear();
  assert.throws(() => host.entityList('', { group: 'c', list: "members" }, () => []), /mandatory name/);
  assert.throws(() => host.entityList('x', {}, () => []), /args.group/);
  assert.throws(() => host.entityList('x', { group: 'c', list: "members" }, null), /render must be a function/);
});

test('ui.entityList expands one item per entity via expandEntityLists', () => {
  registered = [];
  host.clear();
  const handles = new Map(['a', 'b', 'c'].map(id => [id, { value: id, read: () => id }]));
  const render = (entity) => {
    assert.strictEqual(entity.entity, handles.get(entity.id));
    assert.strictEqual(entity.entity.read(), entity.id);
    return [host.window(entity.id, { w: 1 }, [
      host.text(entity.id + '-t', 'v' + entity.index),
    ])];
  };
  host.entityList('items', { group: 'items', list: "members" }, render);
  host.expandEntityLists((name) => {
    assert.strictEqual(name, 'items');
    return ['a', 'b', 'c'];
  }, id => handles.get(id));
  const snap = host.snapshot();
  const list = snap.find((n) => n.id === 'items');
  assert.deepStrictEqual(list.children, ['a', 'b', 'c']);
  const winA = snap.find((n) => n.id === 'a');
  assert.strictEqual(winA.kind, 'window');
  assert.strictEqual(winA.children[0], 'a-t');
  const textC = snap.find((n) => n.id === 'c-t');
  assert.strictEqual(textC.value, 'v2');
  host.resetEntityViews();
  host.expandEntityLists(() => ['c', 'a'], id => handles.get(id));
  const reordered = host.snapshot();
  assert.deepStrictEqual(reordered.find(n => n.id === 'items').children, ['c', 'a']);
  assert.strictEqual(reordered.find(n => n.id === 'a').children[0], 'a-t');
});

test('ui.entityList with unknown container renders zero items', () => {
  host.clear();
  const render = (entity) => [host.window(entity.id, {}, [])];
  host.entityList('items', { group: 'items', list: "members" }, render);
  host.expandEntityLists(() => []);
  const list = host.snapshot().find((n) => n.id === 'items');
  assert.deepStrictEqual(list.children, []);
});

test('ui.groupView registers a window node with view options and a view marker', () => {
  host.clear();
  const id = host.groupView('world', { group: 'grid-1', list: "members", panel: { width: 700, height: 500, x: 10, y: 80 } },
    (entity) => host.window(entity.id, { background: 'tex' }, []));
  assert.strictEqual(String(id), 'world');
  const view = host.snapshot().find((n) => n.id === 'world');
  assert.strictEqual(view.kind, 'window');
  assert.strictEqual(view.options.group, 'grid-1');
  assert.strictEqual(view.options.viewWidth, 700);
  assert.strictEqual(view.options.viewHeight, 500);
  assert.strictEqual(view.options.panel.x, 10);
  assert.strictEqual(view.options.panel.y, 80);
  assert.deepStrictEqual(view.children, ['$$groupView:world']);
});

test('ui.groupView rejects bad name, args, or render', () => {
  host.clear();
  assert.throws(() => host.groupView('', { group: 'c', list: "members", width: 10, height: 10 }, () => 'x'), /mandatory name/);
  assert.throws(() => host.groupView('v', null, () => 'x'), /args must be an object/);
  assert.throws(() => host.groupView('v', { group: '', list: "members", width: 10, height: 10 }, () => 'x'), /args.group/);
  assert.throws(() => host.groupView('v', { group: 'c', list: "members", panel: { width: 0, height: 10 } }, () => 'x'), /panel.width/);
  assert.throws(() => host.groupView('v', { group: 'c', list: "members", panel: { width: 10, height: 0 } }, () => 'x'), /panel.height/);
  assert.throws(() => host.groupView('v', { group: 'c', list: "members", panel: { width: 10, height: 10 } }, null), /render must be a function/);
});

test('ui.groupView expands one item per entity and stamps options.entity', () => {
  host.clear();
  const render = (entity) => host.window(entity.id, { background: 'tex' }, []);
  host.groupView('world', { group: 'grid-1', list: "members", panel: { width: 700, height: 500 } }, render);
  host.expandGroupViews((cid, list) => {
    assert.strictEqual(cid, 'grid-1');
    assert.strictEqual(list, 'members');
    return ['a', 'b'];
  });
  const snap = host.snapshot();
  const view = snap.find((n) => n.id === 'world');
  assert.deepStrictEqual(view.children, ['a', 'b']);
  const itemA = snap.find((n) => n.id === 'a');
  assert.strictEqual(itemA.options.entity, 'a');
  const itemB = snap.find((n) => n.id === 'b');
  assert.strictEqual(itemB.options.entity, 'b');
});

test('ui.groupView validates and preserves emptyCell through expansion and reset', () => {
  host.clear();
  const base = { group: 'grid-1', list: 'members', panel: { width: 100, height: 100 } };
  assert.throws(() => host.groupView('bad', { ...base, emptyCell: {} }, () => null), /emptyCell/);
  assert.throws(() => host.groupView('bad-ref', { ...base, emptyCell: { animation: { frames: [] } } }, () => null), /emptyCell/);
  assert.throws(() => host.groupView('bad-name', { ...base, emptyCell: { animation: { name: '' } } }, () => null), /emptyCell/);
  const texture = { animation: { name: 'tile' }, fill: { width: 'stretch', height: 'stretch' } };
  host.groupView('world', { ...base, emptyCell: texture }, () => null);
  host.expandGroupViews(() => ['one']);
  let view = host.snapshot().find(n => n.id === 'world');
  assert.deepStrictEqual(view.options.emptyCell, texture);
  assert.deepStrictEqual(view.options.emptyCellMembers, ['one']);
  host.resetEntityViews();
  view = host.snapshot().find(n => n.id === 'world');
  assert.deepStrictEqual(view.children, ['$$groupView:world']);
  host.expandGroupViews(() => ['two']);
  view = host.snapshot().find(n => n.id === 'world');
  assert.deepStrictEqual(view.options.emptyCellMembers, ['two']);
});

test('ui.groupView snapshots occupancy only with emptyCell and reset removes only host members', () => {
  host.clear();
  const base = { group: 'grid', list: 'members', panel: { width: 100, height: 100 } };
  host.groupView('plain', base, () => null);
  host.groupView('tiled', { ...base, emptyCell: { animation: { name: 'tile' } } },
    e => e.id === 'hidden' ? null : host.window('item-' + e.id, {}, []));
  const members = ['visible', 'hidden'];
  host.expandGroupViews(() => members);
  members.push('later');
  let snap = host.snapshot();
  assert.strictEqual(Object.hasOwn(snap.find(n => n.id === 'plain').options, 'emptyCellMembers'), false);
  assert.deepStrictEqual(snap.find(n => n.id === 'tiled').options.emptyCellMembers, ['visible', 'hidden']);
  assert.deepStrictEqual(snap.find(n => n.id === 'tiled').children, ['item-visible']);
  assert.ok(!snap.some(n => n.id.startsWith('$$groupViewEmpty:')));
  host.resetEntityViews();
  snap = host.snapshot();
  assert.deepStrictEqual(snap.find(n => n.id === 'tiled').children, ['$$groupView:tiled']);
  assert.ok(!snap.some(n => n.id === 'item-visible' || n.id.startsWith('$$groupViewEmpty:')));
  host.expandGroupViews(() => ['next']);
  assert.deepStrictEqual(host.snapshot().find(n => n.id === 'tiled').children, ['item-next']);
});

test('ui.groupView with unknown container renders zero items', () => {
  host.clear();
  host.groupView('world', { group: 'grid-1', list: "members", panel: { width: 700, height: 500 } },
    (entity) => host.window(entity.id, {}, []));
  host.expandGroupViews(() => []);
  const view = host.snapshot().find((n) => n.id === 'world');
  assert.deepStrictEqual(view.children, []);
});

test('ui.groupView reset restores the view marker', () => {
  host.clear();
  host.groupView('world', { group: 'grid-1', list: "members", panel: { width: 700, height: 500 } },
    (entity) => host.window(entity.id, {}, []));
  host.expandGroupViews(() => ['a']);
  let view = host.snapshot().find((n) => n.id === 'world');
  assert.deepStrictEqual(view.children, ['a']);
  host.resetEntityViews();
  view = host.snapshot().find((n) => n.id === 'world');
  assert.deepStrictEqual(view.children, ['$$groupView:world']);
});

test('ui.entityView returns a marker handle and is not a node', () => {
  host.clear();
  const handle = host.entityView('roster', { filter: () => true }, (entity) => [host.window(entity.id, {}, [])]);
  assert.strictEqual(String(handle), '$$entityView:roster');
  host.window('field', { panel: {} }, [handle]);
  const snap = host.snapshot();
  assert.deepStrictEqual(snap.find((n) => n.id === 'field').children, ['$$entityView:roster']);
  assert.ok(!snap.some((n) => n.id === 'roster'), 'the view itself is not a node');
});

test('ui.entityView rejects bad name, args, or render', () => {
  host.clear();
  assert.throws(() => host.entityView('', { filter: () => true }, () => []), /mandatory name/);
  assert.throws(() => host.entityView('v', null, () => []), /args must be an object/);
  assert.throws(() => host.entityView('v', { filter: null }, () => []), /requires args\.filter/);
  assert.throws(() => host.entityView('v', { filter: () => true }, null), /render must be a function/);
});

test('ui.entityView expands filter matches in sorted order and stamps options.entity', () => {
  host.clear();
  globalThis.__entityIds = () => ['b', 'a', 'c'];
  globalThis.__entityProxy = (id) => ({ id: id });
  globalThis.__evalFilterArg = (filter, e) => filter(e);
  try {
    const handle = host.entityView('roster', { filter: (e) => e.id !== 'b' },
      (entity) => [host.window(entity.id, {}, [])]);
    host.window('field', { panel: {} }, [handle]);
    host.expandEntityViews();
    const snap = host.snapshot();
    assert.deepStrictEqual(snap.find((n) => n.id === 'field').children, ['a', 'c']);
    assert.strictEqual(snap.find((n) => n.id === 'a').options.entity, 'a');
    assert.strictEqual(snap.find((n) => n.id === 'c').options.entity, 'c');
  } finally {
    delete globalThis.__entityIds; delete globalThis.__entityProxy; delete globalThis.__evalFilterArg;
  }
});

test('ui.entityView render must return a list', () => {
  host.clear();
  globalThis.__entityIds = () => ['a'];
  globalThis.__entityProxy = (id) => ({ id: id });
  globalThis.__evalFilterArg = (filter, e) => filter(e);
  try {
    host.entityView('bad', { filter: () => true }, (entity) => host.window(entity.id, {}, []));
    host.window('hostA', { panel: {} }, ['$$entityView:bad']);
    assert.throws(() => host.expandEntityViews(), /render must return a list/);
  } finally {
    delete globalThis.__entityIds; delete globalThis.__entityProxy; delete globalThis.__evalFilterArg;
  }
});

test('ui.entityView per-site instances clone item subtrees', () => {
  host.clear();
  globalThis.__entityIds = () => ['unit'];
  globalThis.__entityProxy = (id) => ({ id: id });
  globalThis.__evalFilterArg = (filter, e) => filter(e);
  try {
    const handle = host.entityView('roster', { filter: () => true },
      (entity) => [host.window(entity.id + '-win', { panel: {} }, [host.text(entity.id + '-label', 'x')])]);
    host.window('left', { panel: {} }, [handle]);
    host.window('right', { panel: {} }, [handle]);
    host.expandEntityViews();
    let snap = host.snapshot();
    assert.deepStrictEqual(snap.find((n) => n.id === 'left').children, ['unit-win']);
    assert.deepStrictEqual(snap.find((n) => n.id === 'right').children, ['unit-win@1']);
    const clone = snap.find((n) => n.id === 'unit-win@1');
    assert.ok(clone, 'clone registered');
    assert.deepStrictEqual(clone.children, ['unit-label@1']);
    assert.strictEqual(clone.options.entity, 'unit');
    assert.ok(snap.some((n) => n.id === 'unit-label@1'));
    host.resetEntityViews();
    snap = host.snapshot();
    assert.deepStrictEqual(snap.find((n) => n.id === 'left').children, ['$$entityView:roster']);
    assert.deepStrictEqual(snap.find((n) => n.id === 'right').children, ['$$entityView:roster']);
    assert.ok(!snap.some((n) => n.id === 'unit-win' || n.id === 'unit-win@1'));
    host.expandEntityViews();
    snap = host.snapshot();
    assert.deepStrictEqual(snap.find((n) => n.id === 'left').children, ['unit-win']);
    assert.deepStrictEqual(snap.find((n) => n.id === 'right').children, ['unit-win@1']);
  } finally {
    delete globalThis.__entityIds; delete globalThis.__entityProxy; delete globalThis.__evalFilterArg;
  }
});

test('ui.entityView drops items the filter no longer matches', () => {
  host.clear();
  globalThis.__entityIds = () => ['a', 'b'];
  globalThis.__entityProxy = (id) => ({ id: id });
  globalThis.__evalFilterArg = (filter, e) => filter(e);
  try {
    const keep = { a: true };
    const handle = host.entityView('roster', { filter: (e) => keep[e.id] },
      (entity) => [host.window(entity.id, {}, [])]);
    host.window('field', { panel: {} }, [handle]);
    const tick = () => { host.resetEntityViews(); host.expandEntityViews(); };
    tick();
    assert.deepStrictEqual(host.snapshot().find((n) => n.id === 'field').children, ['a']);
    keep.b = true;
    tick();
    assert.deepStrictEqual(host.snapshot().find((n) => n.id === 'field').children, ['a', 'b']);
    keep.a = false;
    tick();
    assert.deepStrictEqual(host.snapshot().find((n) => n.id === 'field').children, ['b']);
    assert.ok(!host.snapshot().some((n) => n.id === 'a'), 'dropped item removed');
    keep.b = false;
    tick();
    assert.deepStrictEqual(host.snapshot().find((n) => n.id === 'field').children, []);
  } finally {
    delete globalThis.__entityIds; delete globalThis.__entityProxy; delete globalThis.__evalFilterArg;
  }
});

test('snapshot is ordered by declaration and deep-copied', () => {
  host.clear();
  host.text('a', '1');
  host.text('b', '2');
  const snap = host.snapshot();
  assert.deepStrictEqual(snap.map((n) => n.id), ['a', 'b']);
  snap[0].value = 'mutated';
  assert.strictEqual(host.snapshot()[0].value, '1');
});

console.log(`# ${passed} tests passed`);
