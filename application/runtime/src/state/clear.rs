use std::collections::HashMap;
use std::sync::atomic::Ordering;

#[allow(dead_code)]
pub fn clear_state() {
    *super::last_file_rows().lock().unwrap() = Vec::new();
    *super::last_entity_rows().lock().unwrap() = Vec::new();
    *super::last_action_rows().lock().unwrap() = Vec::new();
    *super::last_event_rows().lock().unwrap() = Vec::new();
    *super::last_module_rows().lock().unwrap() = Vec::new();
    *super::last_entity_patterns().lock().unwrap() = Vec::new();
    *super::last_panels().lock().unwrap() = Vec::new();
    super::clear_pending_effects();
    super::action_messages().lock().unwrap().clear();
    *super::scheduled_effects().lock().unwrap() = Vec::new();
    *super::last_created_by().lock().unwrap() = HashMap::new();
    *super::last_archive_path().lock().unwrap() = String::new();
    *super::active_plans().lock().unwrap() = Vec::new();
    super::sector_grids().lock().unwrap().clear();
    super::entity_map().lock().unwrap().clear();
    super::collision::clear_world_tables();
    // The JS-side per-static verdict registry (globalThis.__pfCollisionConfigs,
    // stamped at view build, keyed by entity id) outlives the Rust state: a
    // recycled entity id must not inherit the pre-clear verdict until the
    // next view rebuild. Drop it in the persistent context (when one exists;
    // a reinstall/reload builds a fresh context and needs no hook).
    if let Some(ctx) = crate::js_executor::sim_ctx::ctx() {
        let _ = crate::js_executor::sim_ctx::sim_with(ctx, |c| {
            let _ = c.eval::<(), _>("delete globalThis.__pfCollisionConfigs;");
        });
    }
    super::elapsed_time_units().store(0, Ordering::SeqCst);
    super::persisted_flag().store(false, Ordering::SeqCst);
}
