// Extraction and debug simulation use an isolated declaration map. Once the
// persistent context starts running, all reads/writes target Rust's entity map.
globalThis.__entityMap = Object.create(null);

globalThis.__entityId = function (ref) {
  if (typeof ref === "string") return ref;
  if (ref && typeof ref.value === "string") return ref.value;
  if (ref && typeof ref.id === "string") return ref.id;
  return undefined;
};

globalThis.__readEntity = function (id) {
  return globalThis.__nativeEntityRead
    ? JSON.parse(globalThis.__nativeEntityRead(id)) : globalThis.__entityMap[id];
};

globalThis.__entityIds = function () {
  return globalThis.__nativeEntityIds
    ? JSON.parse(globalThis.__nativeEntityIds()) : Object.keys(globalThis.__entityMap);
};

globalThis.__writeEntity = function (entity) {
  if (globalThis.__nativeEntityDeclare) globalThis.__nativeEntityDeclare(JSON.stringify(entity));
  else {
    const previous = globalThis.__entityMap[entity.id];
    if (previous) {
      entity.vector2Extensions = previous.vector2Extensions;
    }
    globalThis.__entityMap[entity.id] = entity;
  }
};

// Stable fixed module token: manifest identity is not available in a host.
globalThis.__vector2Access = function (id, blueprint, op, x, y) {
  const init = blueprint.__initial || blueprint.initial;
  const numberOf = value => {
    if (value && typeof value === 'object') value = value._raw !== undefined ? value._raw : value.value;
    return typeof value === 'number' && isFinite(value) && Math.abs(value) < 9223372036854775808 ? Math.trunc(value) : NaN;
  };
  const initial = { x: numberOf(init.x), y: numberOf(init.y) };
  if (globalThis.__nativeVector2)
    return JSON.parse(globalThis.__nativeVector2(id, blueprint.key, op, initial.x, initial.y, x || 0, y || 0));
  const entity = globalThis.__entityMap[id];
  const modules = entity && entity.vector2Extensions;
  const values = modules && modules.module;
  const current = values && Object.prototype.hasOwnProperty.call(values, blueprint.key)
    ? values[blueprint.key] : [initial.x, initial.y];
  if (op === 'get' || !entity) return current;
  // BigInt preserves two's-complement wrapping before returning JS numbers.
  const wrapAdd = (a, b) => Number(BigInt.asIntN(64, BigInt(a) + BigInt(b)));
  const next = op === 'add' ? [wrapAdd(current[0], x), wrapAdd(current[1], y)] : [Math.trunc(x), Math.trunc(y)];
  const store = entity.vector2Extensions || (entity.vector2Extensions = Object.create(null));
  const moduleStore = store.module || (store.module = Object.create(null));
  moduleStore[blueprint.key] = next;
  return next;
};

globalThis.__writeEntityField = function (id, map, key, value) {
  if (globalThis.__nativeEntityField) {
    globalThis.__nativeEntityField(id, map, key, JSON.stringify(value) || "null");
  } else {
    const entity = globalThis.__entityMap[id];
    if (!entity) return;
    if (value === undefined) delete entity[map][key];
    else entity[map][key] = value;
  }
};

globalThis.__changeMembership = function (id, list, ref, add) {
  const member = globalThis.__entityId(ref);
  if (!member) return;
  if (globalThis.__nativeMembership) {
    globalThis.__nativeMembership(id, list, member, add);
  } else {
    const group = globalThis.__entityMap[id];
    const ids = group && group.entityListMap && group.entityListMap[list];
    if (!ids) return;
    const pos = ids.indexOf(member);
    if (add && pos < 0) ids.push(member);
    if (!add && pos >= 0) ids.splice(pos, 1);
  }
};
