use serde_json::Value;

/// Derive an instance identity from an effect's emit payload so that two
/// entities sharing the same effect name can coexist in the schedule.
///
/// Identity choice: prefer a stable, module-provided instance key — the
/// payload's `entityId` field, when present and a string. When the payload
/// carries no such key, fall back to a content hash of the payload JSON, so
/// distinct payloads under the same effect name still key apart (while equal
/// payloads collapse to a single entry). The `id:`/`h:` prefixes keep the two
/// schemes from colliding.
pub fn payload_identity(payload: &Value) -> String {
    if let Some(id) = payload.get("entityId").and_then(|v| v.as_str()) {
        return format!("id:{id}");
    }
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    payload.hash(&mut hasher);
    format!("h:{:016x}", hasher.finish())
}

pub fn add_scheduled_effect(
    name: String, payload: Value,
    next_exec_time: i64, reoccurrence_interval: i64,
) {
    // Keyed by (name, payload-identity): re-adding the same instance replaces
    // its row, while a different instance under the same effect name
    // coexists (e.g. two units walking on the same effect).
    let identity = payload_identity(&payload);
    let mut effects = super::scheduled_effects().lock().unwrap();
    effects.retain(|e| !(e.name == name && payload_identity(&e.payload) == identity));
    effects.push(super::ScheduledEffect {
        name, payload, next_exec_time, reoccurrence_interval,
        execution_count: 0,
    });
}

/// Remove the scheduled entry for one instance only. Stopping one unit must
/// not kill another instance's loop sharing the same effect name.
pub fn remove_scheduled_effect(name: &str, identity: &str) {
    let mut effects = super::scheduled_effects().lock().unwrap();
    effects.retain(|e| !(e.name == name && payload_identity(&e.payload) == identity));
}

pub fn get_due_scheduled_effects(current_elapsed: i64)
    -> Vec<super::ScheduledEffect>
{
    let mut effects = super::scheduled_effects().lock().unwrap();
    let mut due = Vec::new();
    for effect in effects.iter_mut() {
        while current_elapsed >= effect.next_exec_time
            && effect.reoccurrence_interval > 0
        {
            effect.execution_count += 1;
            due.push(effect.clone());
            effect.next_exec_time += effect.reoccurrence_interval;
        }
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn payload_identity_prefers_entity_id_then_hash() {
        // Explicit instance key wins, raw and unprefixed-free form.
        assert_eq!(payload_identity(&json!({"entityId": "unit-1", "x": 3})), "id:unit-1");
        // A non-string entityId falls through to the content hash.
        let hashed = payload_identity(&json!({"entityId": 7}));
        assert!(hashed.starts_with("h:"));
        // Equal payloads hash equal; distinct payloads hash apart.
        assert_eq!(hashed, payload_identity(&json!({"entityId": 7})));
        assert_ne!(hashed, payload_identity(&json!({"entityId": 8})));
        // Empty payloads are hash-keyed but stable.
        assert_eq!(
            payload_identity(&json!({})),
            payload_identity(&Value::Object(serde_json::Map::new()))
        );
    }

    #[test]
    fn same_name_different_instances_coexist() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u1"}), 10, 5);
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u2"}), 10, 5);
        assert_eq!(crate::state::scheduled_effects().lock().unwrap().len(), 2);

        // Re-adding the same (name, identity) replaces the row, not appends.
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u1"}), 20, 5);
        let effects = crate::state::scheduled_effects().lock().unwrap();
        assert_eq!(effects.len(), 2);
        assert!(effects.iter().all(|e| e.next_exec_time != 10 || e.payload["entityId"] != "u1"));
        assert_eq!(
            effects.iter().filter(|e| e.payload["entityId"] == "u1").count(),
            1
        );
    }

    #[test]
    fn removal_is_targeted_by_name_and_identity() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u1"}), 10, 5);
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u2"}), 10, 5);

        remove_scheduled_effect("move-entity", "id:u1");
        let effects = crate::state::scheduled_effects().lock().unwrap();
        assert_eq!(effects.len(), 1, "stopping one unit must not kill the other's loop");
        assert_eq!(effects[0].payload["entityId"], "u2");
    }

    #[test]
    fn retarget_same_instance_replaces_cached_payload() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        // Unit u1 walks to goal A; a retarget to goal B for the SAME instance
        // must replace the entry (and its cached replay payload), so no stale
        // entry can ever re-assert the superseded goal.
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u1", "x": 4, "y": 0}), 10, 1);
        add_scheduled_effect("move-entity".into(), json!({"entityId": "u1", "x": 2, "y": 4}), 12, 1);
        let effects = crate::state::scheduled_effects().lock().unwrap();
        assert_eq!(effects.len(), 1, "retarget must replace the instance's entry, not add a second");
        assert_eq!(effects[0].payload, json!({"entityId": "u1", "x": 2, "y": 4}),
            "re-add must update the cached replay payload to the newer command");
        assert_eq!(effects[0].next_exec_time, 12);
    }

    #[test]
    fn due_effect_carries_incremented_execution_count() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        add_scheduled_effect("tick".into(), json!({"entityId": "u1"}), 10, 5);
        assert!(crate::state::get_due_scheduled_effects(9).is_empty());
        let due = crate::state::get_due_scheduled_effects(10);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].execution_count, 1);
        assert_eq!(due[0].payload, json!({"entityId": "u1"}));
    }
}