use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex};

pub type EntityMap = HashMap<String, Entity>;

/// Pathfinding extension route state, stored per (entity, extension key)
/// alongside `vector2_extensions`. Presence-as-presence: `goal: None` means
/// no intent (no goal, no route); `(0, 0)` is a valid goal — no sentinel.
///
/// FIXED-POINT INTEGER UNITS (decision 21): the goal and the polyline are
/// i64 integer world units (the raw declaration scale is the precision
/// knob); exact in f64 up to 2^53, so the number_map/JSON boundary carries
/// them losslessly. `speed` stays Q16.16 fixed point (1<<16 per world unit
/// per tick, the `active_plans.rs` convention — the driver converts the f64
/// speed expression to i64 Q16 units by ROUNDING) and `progress` is
/// Q16 arc length along `polyline` (waypoints INCLUDING start and goal).
/// `has_route` marks a resolved visibility-graph polyline; a goal with
/// `has_route: false` re-resolves lazily on the next `advance()`. `gen` is
/// the world generation the polyline was resolved at: a mismatch forces a
/// re-resolve on the next advance (decision 19).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RouteState {
    /// The active goal in i64 integer world units, or `None` when cleared
    /// (arrival / clearGoal / unreachable-clear). Retained after arrival so
    /// `arrived()` can report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<(i64, i64)>,
    /// The group label addressing the goal (route-local; the walk world's
    /// extent comes from the declared areas).
    pub group: String,
    /// Q16.16 integer world units per tick (the driver rounds the f64 speed
    /// expression into this domain). `<= 0` means "try, then stop". Written
    /// only when the `setGoal` target carries a speed override; otherwise the
    /// blueprint's required `speed` lambda supplies the per-tick rate.
    pub speed: i64,
    /// True when `speed` is a per-order override from `setGoal` (the config
    /// `speed` lambda is the source when absent).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub speed_override: bool,
    /// Resolved visibility-graph waypoints (i64 integer world units), start
    /// first, goal last. Empty until resolved.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub polyline: Vec<(i64, i64)>,
    /// Q16 arc length travelled along `polyline` (sub-GTU residue pooled
    /// here, so landings on waypoints and on the goal are exact).
    pub progress: i64,
    /// True once the planner has resolved a polyline for the current goal.
    pub has_route: bool,
    /// The world generation at which `polyline` was resolved; a mismatch
    /// with the live generation force-re-resolves on the next advance.
    #[serde(default)]
    pub gen: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entity {
    pub id: String,
    pub number_map: HashMap<String, f64>,
    /// Extension state is separate from published fields and survives JSON round trips.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub(crate) vector2_extensions: HashMap<String, HashMap<String, (i64, i64)>>,
    /// Pathfinding route state per declaring module and extension key; same
    /// round-trip discipline as `vector2_extensions` (omitted when empty).
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub(crate) pathfinding_routes: HashMap<String, HashMap<String, RouteState>>,
    pub string_map: HashMap<String, String>,
    pub polygons: BTreeMap<String, Vec<(f64, f64)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_list_map: Option<BTreeMap<String, Vec<String>>>,
}

static ENTITIES: LazyLock<Mutex<EntityMap>> = LazyLock::new(Mutex::default);

pub fn entity_map() -> &'static Mutex<EntityMap> {
    &ENTITIES
}

pub fn ensure_entity<'a>(entities: &'a mut EntityMap, id: &str) -> &'a mut Entity {
    entities.entry(id.to_owned()).or_insert_with(|| Entity {
        id: id.to_owned(),
        ..Entity::default()
    })
}

#[cfg(test)]
pub fn seed_group(id: &str, list: &str, members: &[(&str, f64, f64)]) {
    let mut entities = entity_map().lock().unwrap();
    for (member, x, y) in members {
        ensure_entity(&mut entities, member).number_map.extend([
            ("x".into(), *x), ("y".into(), *y),
        ]);
    }
    ensure_entity(&mut entities, id).entity_list_map.get_or_insert_with(BTreeMap::new)
        .insert(list.into(), members.iter().map(|(id, _, _)| id.to_string()).collect());
}

impl Entity {
    /// Read without materializing the initial value in the store.
    pub(crate) fn vector2_get(&self, module: &str, key: &str, initial: (i64, i64)) -> (i64, i64) {
        self.vector2_extensions.get(module).and_then(|values| values.get(key)).copied().unwrap_or(initial)
    }

    pub(crate) fn vector2_set(&mut self, module: &str, key: &str, value: (i64, i64)) {
        self.vector2_extensions.entry(module.to_owned()).or_default().insert(key.to_owned(), value);
    }

    /// Read the route state for (module, key), or `None` when absent. Lazy:
    /// reading never materializes an entry.
    pub(crate) fn route_get(&self, module: &str, key: &str) -> Option<&RouteState> {
        self.pathfinding_routes.get(module).and_then(|values| values.get(key))
    }

    /// Mutable borrow, materializing an empty entry on first write.
    pub(crate) fn route_get_mut(&mut self, module: &str, key: &str) -> &mut RouteState {
        self.pathfinding_routes.entry(module.to_owned()).or_default()
            .entry(key.to_owned()).or_default()
    }

    /// Drop the entry entirely once neither a goal nor a route remains, so
    /// the store (and the serialized JSON) stays empty when idle.
    pub(crate) fn route_release_if_idle(&mut self, module: &str, key: &str) {
        let idle = self.pathfinding_routes.get(module)
            .and_then(|values| values.get(key))
            .map_or(true, |route| route.goal.is_none() && !route.has_route);
        if idle {
            if let Some(values) = self.pathfinding_routes.get_mut(module) {
                values.remove(key);
                if values.is_empty() {
                    self.pathfinding_routes.remove(module);
                }
            }
        }
    }

    pub fn normalize(&mut self) {
        if let Some(lists) = &mut self.entity_list_map {
            for members in lists.values_mut() {
                let mut seen = std::collections::HashSet::new();
                members.retain(|id| !id.is_empty() && seen.insert(id.clone()));
            }
        }
        self.polygons.retain(|_, points| points.len() >= 3);
    }

    pub fn log_dangling(&self, entities: &EntityMap) {
        if let Some(lists) = &self.entity_list_map {
            for (list, members) in lists {
                for id in members {
                    if id != &self.id && !entities.contains_key(id) {
                        runtime_log!("group {:?} list {:?}: dangling member {:?}", self.id, list, id);
                    }
                }
            }
        }
    }

    pub fn position_keys(&self) -> (&str, &str) {
        let key = |name, default| self.string_map.get(name)
            .map(String::as_str).filter(|key| !key.is_empty()).unwrap_or(default);
        (key("xKey", "x"), key("yKey", "y"))
    }

    pub fn position(&self) -> (f64, f64) {
        let (x, y) = self.position_keys();
        (self.number_map.get(x).copied().unwrap_or(0.0),
         self.number_map.get(y).copied().unwrap_or(0.0))
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.number_map.get(key).copied()
    }

    pub fn members(&self, list: &str) -> Option<&[String]> {
        self.entity_list_map.as_ref()?.get(list).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod vector2_tests {
    use super::Entity;

    #[test]
    fn lazy_read_and_first_write() {
        let mut entity = Entity::default();
        assert_eq!(entity.vector2_get("module", "position", (2, 3)), (2, 3));
        assert!(entity.vector2_extensions.is_empty());
        entity.vector2_set("module", "position", (6, 2));
        assert_eq!(entity.vector2_get("module", "position", (0, 0)), (6, 2));
    }

    #[test]
    fn set_and_published_fields_are_independent() {
        let mut entity = Entity::default();
        entity.vector2_set("module", "position", (4, 5));
        entity.number_map.insert("worldX".into(), 999.0);
        assert_eq!(entity.vector2_get("module", "position", (0, 0)), (4, 5));
        assert_eq!(entity.number_map["worldX"], 999.0);
        entity.vector2_set("module", "position", (8, 9));
        assert_eq!(entity.vector2_get("module", "position", (0, 0)), (8, 9));
    }

    #[test]
    fn extension_state_survives_json_round_trip() {
        let mut entity = Entity::default();
        entity.vector2_set("module", "position", (4, 5));
        let json = serde_json::to_string(&entity).unwrap();
        let restored: Entity = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.vector2_get("module", "position", (0, 0)), (4, 5));
        let old: Entity = serde_json::from_str(r#"{"id":"old"}"#).unwrap();
        assert!(old.vector2_extensions.is_empty());
    }

    #[test]
    fn route_store_lazy_init_and_release() {
        let mut entity = Entity::default();
        // Reading never materializes an entry.
        assert!(entity.route_get("module", "route").is_none());
        assert!(entity.pathfinding_routes.is_empty());
        // First write materializes; release-if-idle cleans back up.
        entity.route_get_mut("module", "route").goal = Some((1, 2));
        assert_eq!(entity.route_get("module", "route").unwrap().goal, Some((1, 2)));
        entity.route_release_if_idle("module", "route");
        assert!(!entity.pathfinding_routes.is_empty(), "goal present => kept");
        // Clearing goal + route releases the entry.
        entity.route_get_mut("module", "route").has_route = true;
        entity.route_release_if_idle("module", "route");
        assert!(entity.pathfinding_routes.get("module").unwrap().contains_key("route"));
        let route = entity.pathfinding_routes.get_mut("module").unwrap().get_mut("route").unwrap();
        route.has_route = false;
        route.goal = None;
        entity.route_release_if_idle("module", "route");
        assert!(entity.pathfinding_routes.is_empty());
    }

    #[test]
    fn route_state_survives_json_round_trip() {
        let mut entity = Entity::default();
        {
            let route = entity.route_get_mut("module", "route");
            route.goal = Some((7, 8));
            route.group = "grid".into();
            route.speed = 3 << 16;
            route.polyline = vec![(0, 0), (3, 4), (7, 8)];
            route.progress = 5 << 16;
            route.gen = 7;
            route.has_route = true;
        }
        let json = serde_json::to_string(&entity).unwrap();
        let restored: Entity = serde_json::from_str(&json).unwrap();
        let route = restored.route_get("module", "route").unwrap();
        assert_eq!(route.goal, Some((7, 8)));
        assert_eq!(route.group, "grid");
        assert_eq!(route.speed, 3 << 16);
        assert_eq!(route.polyline, vec![(0, 0), (3, 4), (7, 8)]);
        assert_eq!(route.progress, 5 << 16);
        assert_eq!(route.gen, 7);
        assert!(route.has_route);
        // Archives written before the route store existed still deserialize.
        let old: Entity = serde_json::from_str(r#"{"id":"old"}"#).unwrap();
        assert!(old.pathfinding_routes.is_empty());
    }

    #[test]
    fn route_store_is_omitted_from_json_when_empty() {
        let entity = Entity::default();
        let json = serde_json::to_string(&entity).unwrap();
        assert!(!json.contains("pathfindingRoutes"), "empty store must not serialize: {json}");
        let mut entity = Entity::default();
        entity.route_get_mut("module", "route").goal = Some((0, 0));
        let json = serde_json::to_string(&entity).unwrap();
        assert!(json.contains("pathfindingRoutes"));
    }

    #[test]
    fn entities_and_declaring_modules_are_independent() {
        let mut first = Entity::default();
        let second = Entity::default();
        first.vector2_set("a", "position", (1, 2));
        assert_eq!(first.vector2_get("b", "position", (3, 4)), (3, 4));
        assert_eq!(second.vector2_get("a", "position", (3, 4)), (3, 4));
    }
}
