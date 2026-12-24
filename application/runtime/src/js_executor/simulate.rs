use anyhow::Result;
use rquickjs::{Context, Runtime};
use crate::js_runtime::{create_runtime, create_context};
use crate::js_host_api::install_host_api;

// Re-exports for backward compatibility
pub use super::sim_entry::{select_entry_source, eval_entry_in_ctx};
pub use super::sim_store::convert_store_values;

pub fn prepare_runtime_and_ctx() -> Result<(Runtime, Context)> {
    let rt = create_runtime()?;
    let ctx = create_context(&rt)?;
    Ok((rt, ctx))
}

fn run_sim_collect(ctx: &Context, script: &str) -> Result<(String, String)> {
    let rj = ctx.with(|ctx| {
        let result = ctx.eval::<String, _>(script);
        super::sim_ctx::drain_ui_messages(&ctx);
        result
    })?;
    let lj = ctx.with(|ctx| ctx.eval::<String, _>(
        "JSON.stringify(globalThis.__logs || [])"))
        .unwrap_or_else(|_| "[]".into());
    Ok((rj, lj))
}

pub fn simulate_action(
    files: &std::collections::HashMap<String, String>,
    action_name: &str,
    initial_store: &[Vec<String>],
) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let (_rt, ctx) = prepare_runtime_and_ctx()?;
    install_host_api(&ctx)?;
    let source = select_entry_source(files);
    let _transformed = eval_entry_in_ctx(&ctx, &source)?;
    let sj = super::sim_store::build_initial_store_json(initial_store)?;
    let aj = serde_json::to_string(action_name)?;
    let template = super::sim_template::sim_template_js();
    let script = template
        .replace("ACTION_PLACEHOLDER", &aj)
        .replace("STORE_PLACEHOLDER", &sj);
    let (rj, lj) = run_sim_collect(&ctx, &script)?;
    if let Ok(lv) = serde_json::from_str::<Vec<String>>(&lj) {
        for l in lv.iter() { runtime_log!("{}", l); }
    }
    let sim: Sr = serde_json::from_str(&rj)?;
    if !sim.pending_effects.is_empty() {
        crate::state::set_pending_effects(sim.pending_effects.iter()
            .map(|e| e.name.clone()).collect());
    }
    persist_planned_moves(action_name, &sim);
    Ok((sim.created, convert_store_values(&sim.store)))
}

/// Park any move/teleport the action recorded (via `ctx.moveTo`/`teleportTo`)
/// as a `crate::state` active plan so the per-tick walker can advance it. The
/// actor is the moved entity id; a teleport is an immediate position write.
fn persist_planned_moves(action_name: &str, sim: &Sr) {
    if sim.planned_moves.is_empty() {
        return;
    }
    let total = crate::state::get_elapsed_time_units();
    for m in sim.planned_moves.iter() {
        let actor = m.entity_id.clone();
        let step = serde_json::json!({
            "move": {
                "groupId": m.group_id,
                "entityId": m.entity_id,
                "x": m.x,
                "y": m.y,
                "speed": m.speed
            }
        });
        let steps = vec![step];
        crate::state::set_active_plan(
            action_name.to_string(),
            actor,
            steps,
            total,
            sim.interruptible,
        );
    }
}

#[cfg(test)]
mod ui_message_tests {
    /// UI messages must travel from a module action's declared hostApi.ui
    /// surface into the process-wide queue exactly once: a re-drain of the
    /// same fresh context must not duplicate them, and a malformed
    /// (non-string) emit must never enter the queue.
    #[test]
    fn module_actions_deliver_ui_messages_exactly_once() {
        // clear_state and other stateful fixtures share this process-wide queue.
        let _guard = crate::state::test_lock();
        let queue = crate::state::action_messages();
        queue.lock().unwrap().clear();

        // Fresh context: install a module whose 'fresh' action emits through
        // the declared hostApi.ui surface (one malformed non-string emit
        // included), drive the action through the sim template — the same
        // drive simulate_action uses — then drain the queue twice.
        let mut files = std::collections::HashMap::new();
        files.insert("index.js".to_string(), "export default (hostApi) => { hostApi.runtime.setAction({ name: hostApi.runtime.string.of('fresh'), apply: () => { hostApi.ui.appendErrorMessage('first'); hostApi.ui.appendErrorMessage(42); hostApi.ui.appendErrorMessage('second'); } }); };".to_string());
        let (_rt, ctx) = super::prepare_runtime_and_ctx().unwrap();
        crate::js_host_api::install_host_api(&ctx).unwrap();
        let source = super::select_entry_source(&files);
        let _ = super::eval_entry_in_ctx(&ctx, &source);
        let script = super::super::sim_template::sim_template_js()
            .replace("ACTION_PLACEHOLDER",
                &serde_json::to_string("fresh").unwrap())
            .replace("STORE_PLACEHOLDER",
                &super::super::sim_store::build_initial_store_json(&[]).unwrap());
        ctx.with(|c| {
            // Registration-time drain (nothing queued yet for this module).
            super::super::sim_ctx::drain_ui_messages(&c);
            let _ = c.eval::<String, _>(script.as_str());
            super::super::sim_ctx::drain_ui_messages(&c);
            // The second drain must be a no-op: the queue was taken.
            super::super::sim_ctx::drain_ui_messages(&c);
        });
        assert_eq!(*queue.lock().unwrap(), vec![
            serde_json::json!({"message": "first"}),
            serde_json::json!({"message": "second"})],
            "the action's ui messages must reach the queue exactly once, minus the malformed emit");
        queue.lock().unwrap().clear();

        // The offline action delivers its message the same way, through
        // simulate_action's full pipeline.
        let mut files = std::collections::HashMap::new();
        files.insert("index.js".to_string(), "export default (hostApi) => { hostApi.runtime.setAction({ name: hostApi.runtime.string.of('offline'), apply: ctx => { hostApi.ui.appendErrorMessage('offline-message'); } }); };".to_string());
        super::simulate_action(&files, "offline", &[]).unwrap();
        assert_eq!(*queue.lock().unwrap(), vec![serde_json::json!({"message":"offline-message"})]);
        queue.lock().unwrap().clear();
    }
}

#[derive(serde::Deserialize)]
struct Pe { name: String, #[allow(dead_code)] payload: serde_json::Value }

#[derive(serde::Deserialize)]
struct PlannedMove {
    #[serde(rename = "groupId")]
    group_id: String,
    #[serde(rename = "entityId")]
    entity_id: String,
    x: f64,
    y: f64,
    speed: f64,
}

#[derive(serde::Deserialize)]
struct Sr {
    created: Vec<String>,
    store: Vec<serde_json::Value>,
    #[serde(default)]
    #[serde(rename = "pendingEffects")]
    pending_effects: Vec<Pe>,
    #[serde(default)]
    #[serde(rename = "plannedMoves")]
    planned_moves: Vec<PlannedMove>,
    #[serde(default)]
    interruptible: bool,
}
