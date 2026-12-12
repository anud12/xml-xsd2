use rquickjs::Context;

const PREPARE_JS: &str = r#"(function(){
    globalThis.__dbg = { step: 'start' };
    if (globalThis.__foundEffect &&
        typeof globalThis.__foundEffect.prepare === 'function') {
        globalThis.__dbg.step = 'found-prepare';
        try { globalThis.__prepared =
            globalThis.__foundEffect.prepare(globalThis.__prepareContext,
              globalThis.__decodeEntityReferences(globalThis.__effectInputs && globalThis.__effectInputs[globalThis.__foundEffect.name]));
        globalThis.__dbg.step = 'prepare-ok';
        } catch(e) { globalThis.__dbg.err = String(e); }
    } else {
        globalThis.__dbg.step = 'no-prepare';
    }
})()"#;

const APPLY_JS: &str = r#"(function(){
    globalThis.__dbg = globalThis.__dbg || { step: 'start' };
    globalThis.__dbg.applyStep = 'start';
    if (globalThis.__foundEffect &&
        typeof globalThis.__foundEffect.apply === 'function') {
        globalThis.__dbg.applyStep = 'found-apply';
        try {
            globalThis.__dbg.applyStep = 'calling';
            globalThis.__foundEffect.apply(
                globalThis.__applyContext, globalThis.__prepared);
            globalThis.__dbg.applyStep = 'apply-ok';
        } catch(e) { globalThis.__dbg.applyErr = String(e); }
    } else {
        globalThis.__dbg.applyStep = 'no-apply';
    }
})()"#;

// Reoccur hook signature (module_types/dataExpression/Effect.d.ts):
//   reoccurAfterMs(context, executionCount, input, output)
// - executionCount: threaded into globalThis.__executionCount by the caller
//   from the ScheduledEffect row (0 on the first pending fire).
// - input: the emit payload stashed by the emit path in __effectInputs[name]
//   (decoded the same way as for prepare, so entity references arrive as
//   proxies), re-passed from the schedule entry's cached payload on re-fires.
// - output: __prepared, stashed by PREPARE_JS (undefined on the pre-gate,
//   which evaluates before prepare).
const REOCCUR_JS: &str = r#"(function() {
    if (globalThis.__foundEffect &&
        typeof globalThis.__foundEffect.reoccurAfterMs === 'function') {
        try {
            var r = globalThis.__foundEffect.reoccurAfterMs(
                globalThis.__prepareContext,
                globalThis.__executionCount || 0,
                globalThis.__decodeEntityReferences(globalThis.__effectInputs && globalThis.__effectInputs[globalThis.__foundEffect.name]),
                globalThis.__prepared);
            if (r && typeof r === 'object') {
                if (typeof r.value === 'number') return r.value;
                if (r.value === undefined) return -1;
                if (typeof r.value === 'object' && r.value !== null) {
                    if (typeof r.value._raw === 'number') return r.value._raw;
                    if (typeof r.value.value === 'number') return r.value.value;
                }
            }
            if (typeof r === 'number') return r;
        } catch(e) {}
    }
    return -1;
})()"#;

pub fn call_effect_prepare(ctx: &Context) {
    let _ = crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(PREPARE_JS));
}

pub fn call_effect_apply(ctx: &Context) {
    let _ = crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(APPLY_JS));
}

pub fn eval_reoccur_interval(ctx: &Context) -> f64 {
    crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<f64, _>(REOCCUR_JS)).unwrap_or(-1.0)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    /// Install a module whose "trace" effect records every reoccurAfterMs
    /// invocation, then drive REOCCUR_JS directly and assert the hook saw
    /// (context, executionCount, input, output) per the declared signature.
    #[test]
    fn reoccur_hook_receives_context_count_input_and_output() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        super::super::sim_ctx::reset();

        let module = r#"
export default (hostApi) => {
  const { number, maybe, string } = hostApi.runtime;
  hostApi.runtime.setEffect({
    name: string.of("trace"),
    prepare: (ctx, input) => ({ tag: "prepared" }),
    apply: (ctx, output) => {},
    reoccurAfterMs: (ctx, n, input, output) => {
      globalThis.hookJson = JSON.stringify({
        n: n,
        input: input,
        output: output,
        hasCtx: !!ctx && typeof ctx.getEntityBy === "function",
      });
      return maybe.of(number.of(10));
    },
  });
};
"#;
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), module.to_string());
        files.insert("manifest.json".to_string(), r#"{"entry":"index.js"}"#.to_string());

        crate::module::process_module(&files, &mut Vec::new());
        super::super::sim_ctx::install(&files).unwrap();
        let ctx = super::super::sim_ctx::ctx().unwrap();

        // Build the effect context (installs __prepareContext / __applyContext)
        // the way the effect runner does before firing.
        super::super::context_builders::build_effect_context_pending(ctx);

        // Stash the emit input and the prepared output the way the runtime
        // does, set the execution count from a hypothetical ScheduledEffect
        // row, and resolve __foundEffect before evaluating REOCCUR_JS.
        super::super::sim_ctx::stash_effect_input(
            "trace", serde_json::json!({"entityId": "u9", "x": 7}));
        super::super::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(r#"
            globalThis.__prepared = { tag: "prepared" };
            globalThis.__executionCount = 3;
        "#)).unwrap();
        assert!(super::super::effect_helpers::lookup_effect(ctx, "trace"));

        let interval = eval_reoccur_interval(ctx);
        assert_eq!(interval, 10.0, "maybe.of(number.of(10)) should unwrap to 10");

        let hook: serde_json::Value = super::super::sim_ctx::sim_with(ctx, |c| {
            c.eval::<String, _>("globalThis.hookJson").unwrap().parse::<serde_json::Value>().unwrap()
        });
        assert_eq!(hook["n"], 3, "executionCount must reach the hook");
        assert_eq!(hook["input"], serde_json::json!({"entityId": "u9", "x": 7}),
            "the emit input must reach the hook");
        assert_eq!(hook["output"], serde_json::json!({"tag": "prepared"}),
            "__prepared (prepare's output) must reach the hook");
        assert_eq!(hook["hasCtx"], true, "the prepare context must reach the hook");

        super::super::sim_ctx::reset();
    }

    use super::eval_reoccur_interval;
}
