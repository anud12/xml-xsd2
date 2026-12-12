use rquickjs::Context;

pub fn lookup_effect(ctx: &Context, name: &str) -> bool {
    let lookup = format!(r#"(function(){{
        var evs = globalThis.__registeredEvents || [];
        for (var i = 0; i < evs.length; i++) {{
            if (evs[i] && evs[i].name === '{}') {{
                globalThis.__foundEffect = evs[i]; break;
            }}
        }}
    }})();"#, name);
    if crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(lookup)).is_err() { return false; }
    crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<bool, _>(
        "globalThis.__foundEffect !== undefined")).unwrap_or(false)
}

/// Thread a ScheduledEffect row's execution count into the JS globals before
/// evaluating REOCCUR_JS, so `reoccurAfterMs(context, executionCount, input,
/// output)` can observe it. The first (pending) fire passes 0.
pub fn set_effect_execution_count(ctx: &Context, count: u64) {
    let _ = crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(
        format!("globalThis.__executionCount = {};", count)));
}

/// Read an effect's emit input payload back out of the context's
/// `__effectInputs` map (stashed by the emit paths), so the scheduler can
/// cache it in the schedule entry and replay it to `__effectInputs[name]`
/// on re-fires. Returns Null when nothing was stashed.
pub fn get_effect_input(ctx: &Context, name: &str) -> serde_json::Value {
    let name_json = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".to_string());
    let js = format!(
        "JSON.stringify((globalThis.__effectInputs || {{}})[{name_json}] ?? null)");
    crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<String, _>(js))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(serde_json::Value::Null)
}

pub fn collect_logs(ctx: &Context) {
    let lj = crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<String, _>(
        "JSON.stringify(globalThis.__logs || [])"))
        .unwrap_or_else(|_| "[]".into());
    if let Ok(lv) = serde_json::from_str::<Vec<String>>(&lj) {
        for l in lv.iter() { runtime_log!("{}", l); }
    }
    let _ = crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>("globalThis.__logs = []"));
}
