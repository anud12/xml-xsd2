use anyhow::{anyhow, Result};
use crate::js_runtime::{create_runtime, create_context};
use crate::js_host_api::{extract_declarations, install_host_api, Declarations};
use super::strip_export::strip_export_prefix;
use super::import_resolver::resolve_and_fetch;

fn create_rt_ctx() -> Result<(rquickjs::Runtime, rquickjs::Context)> {
    let rt = create_runtime()?;
    let ctx = create_context(&rt)?;
    Ok((rt, ctx))
}

pub(crate) fn bundle_imports(source: &str) -> String {
    let mut result = String::new();
    let mut pending = vec![("index.js".to_string(), source.to_string())];
    let mut visited = std::collections::HashSet::new();
    visited.insert("index.js".to_string());
    while let Some((path, src)) = pending.pop() {
        let dir = path.rfind('/').map(|s| path[..s].to_string())
            .unwrap_or_default();
        for line in src.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("import ") {
                if let Some((target, content)) = resolve_and_fetch(&dir, trimmed) {
                    if visited.insert(target.clone()) {
                        pending.push((target, content));
                    }
                }
                continue;
            }
            result.push_str(&strip_export_prefix(line));
            result.push('\n');
        }
    }
    result
}

fn transform_source(source: &str) -> String {
    if source.contains("export default") {
        source.replace("export default", "var __module_default =")
    } else { source.to_string() }
}

pub fn extract_from_source(source: &str) -> Result<Declarations> {
    let (_rt, ctx) = create_rt_ctx()?;
    // Seed the LXM PRNG for the extraction context so the module's
    // number.random is governed by the host seed (matching the persistent
    // install). Must run before the host script, whose __lxmNext IIFE reads
    // __lxmSeed when it is defined.
    if let Some(seed) = crate::state::lxm_seed() {
        ctx.with(|c| c.eval::<(), _>(format!("globalThis.__lxmSeed = {seed};")))
            .map_err(|e| anyhow!("lxm seed (extract) failed: {:?}", e))?;
    }
    let bundled = bundle_imports(source);
    let transformed = transform_source(&bundled);
    install_host_api(&ctx)?;
    ctx.with(|c| c.eval::<(), _>(include_str!("../../../ui/ui/host.js")))
        .map_err(|e| anyhow!("UI host eval failed: {}", e))?;
    ctx.with(|c| {
        c.eval::<(), _>(transformed.clone())
    }).map_err(|e| anyhow!("module eval failed: {}", e))?;
    let invoke_js = super::extract_invoke::get_invoke_js();
    let wrapped = format!("try{{\n{}\n}}catch(e){{globalThis.__extractErr=String(e&&(e.message+' || '+e.stack)||e);}}", invoke_js);
    ctx.with(|c| {
        c.eval::<(), _>(wrapped)
    }).map_err(|e| anyhow!("invoke eval failed: {}", e))?;
    // Surface a module-entry throw (e.g. behavior validation rejecting a
    // definition) as a log line so it reaches `dec.logs` and the C# test
    // assertions, while the partial declarations already captured still parse.
    let err = ctx.with(|c| c.eval::<Option<String>, _>("globalThis.__extractErr")).unwrap_or(None);
    if let Some(e) = err {
        if !e.is_empty() {
            // Serialize the error to JSON so quoting is handled correctly, then
            // push it into __logs so it reaches dec.logs.
            let err_json = serde_json::to_string(&e).unwrap_or_else(|_| "\"\"".to_string());
            let _ = ctx.with(|c| c.eval::<(), _>(
                format!(
                    "globalThis.__logs = globalThis.__logs || []; globalThis.__logs.push({});",
                    err_json
                )));
        }
    }
    extract_declarations(&ctx)
}

#[cfg(test)]
mod tests {
    #[test]
    fn extract_number_random_rejection_draws_at_entry() {
        let _guard = crate::state::test_lock();
        crate::state::set_lxm_seed(0x12345);
        let dec = crate::js_executor::extract_from_source(r#"
          export default function(api) {
            // Rejection draw over [0,20] avoiding {3,7,11}. In the extract
            // context number.of is the identity, so the candidate reaches
            // the predicate as a raw number and the predicate uses plain
            // membership + condition.of.
            var m = api.runtime.number.random(api.runtime.number.of(0), api.runtime.number.of(20), function (c) {
              return api.runtime.condition.of([3, 7, 11].indexOf(c) < 0);
            });
            api.runtime.log("EX:" + m.orElse(api.runtime.number.of(-1)));
          }
        "#).unwrap();
        crate::state::set_lxm_seed(0x7FFFFFFF);
        // Golden: seed 0x12345, first acceptance over [0,20] avoiding
        // {3,7,11} is 19 — the same stream model the LxmSeed goldens pin
        // (every rejected trial consumes exactly one LXM draw). The FIRST
        // "EX:" line must equal the golden exactly (a later match cannot
        // mask a regression).
        let first_ex = dec.logs.iter().find(|s| s.starts_with("EX:"));
        assert_eq!(first_ex.map(String::as_str), Some("EX:19"), "{:?}", dec.logs);
    }
}
