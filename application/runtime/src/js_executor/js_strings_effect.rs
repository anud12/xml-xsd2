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

    /// Read the "game" entity's number map back from the state store.
    fn game_numbers() -> HashMap<String, f64> {
        crate::state::entity_map().lock().unwrap()
            .get("game").map(|e| e.number_map.clone())
            .unwrap_or_default()
    }

    /// The reoccur hook's declared arguments — (context, executionCount,
    /// input, output), per module_types/dataExpression/Effect.d.ts — must be
    /// observable through ENTITY state after a real emit plus a scheduled
    /// time advance: no globalThis accumulator, no hand-driven pipeline.
    ///
    /// Drive: the module entry emits `trace` once with a payload; the pending
    /// queue (filled by process_module's extraction of that emit) fires it;
    /// elapsed time is advanced so the schedule re-fires it. Observation:
    /// `prepare` captures the emit payload into its output, `apply` commits
    /// it to the "game" entity, and the hook records its own four arguments
    /// onto the same output object — the declared data channel from the
    /// commit-time body back into the entity write.
    #[test]
    fn reoccur_hook_receives_context_count_input_and_output() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        super::super::sim_ctx::reset();

        let module = r#"
export default (hostApi) => {
  const { number, maybe, string } = hostApi.runtime;
  hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: {
      preparedInputX: number.of(-1),
      hookCount: number.of(-1),
      hookHasCtx: number.of(-1),
      hookInputX: number.of(-1),
      hookOutputTagged: number.of(-1),
    },
  });
  const trace = hostApi.runtime.setEffect({
    name: string.of("trace"),
    prepare: (ctx, input) => ({
      tag: "prepared",
      inputX: (input && typeof input.x === "number") ? input.x : -1,
      commit: null,
    }),
    apply: (ctx, output) => {
      ctx.getMutableEntityBy({
        filters: [(e) => e.id.isContainingExactly(string.of("game"))],
      }).map((g) => {
        g.number_map.put("preparedInputX",
          () => maybe.of(number.of(output.inputX)));
        output.commit = () => {
          g.number_map.put("hookCount",
            () => maybe.of(number.of(output.hookCount)));
          g.number_map.put("hookHasCtx",
            () => maybe.of(number.of(output.hookHasCtx)));
          g.number_map.put("hookInputX",
            () => maybe.of(number.of(output.hookInputX)));
          g.number_map.put("hookOutputTagged",
            () => maybe.of(number.of(output.tag === "prepared" ? 1 : 0)));
        };
      });
    },
    reoccurAfterMs: (ctx, n, input, output) => {
      output.hookCount = n;
      output.hookHasCtx =
        (ctx && typeof ctx.getEntityBy === "function") ? 1 : 0;
      output.hookInputX =
        (input && typeof input.x === "number") ? input.x : -1;
      if (typeof output.commit === "function") output.commit();
      return maybe.of(number.of(10));
    },
  });
  hostApi.runtime.emitEvent(trace, { entityId: "u9", x: 7 });
};
"#;
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), module.to_string());
        files.insert("manifest.json".to_string(), r#"{"entry":"index.js"}"#.to_string());

        // Install through the declared pipeline: process_module extracts the
        // entry's emitEvent into the pending queue, and sim_ctx::install
        // keeps the module live with its emit payload stashed.
        crate::module::process_module(&files, &mut Vec::new());
        assert_eq!(*crate::state::pending_effects().lock().unwrap(),
            vec!["trace".to_string()],
            "the entry's emitEvent must reach the pending queue via extraction");
        super::super::sim_ctx::install(&files).unwrap();

        // First fire: the pending queue is processed at elapsed 10; the hook
        // sees executionCount 0, the emitted payload, and prepare's output.
        crate::state::add_elapsed_time_units(10);
        let elapsed = crate::state::get_elapsed_time_units();
        super::super::process_pending_effects(&files, elapsed).unwrap();

        let nums = game_numbers();
        assert_eq!(nums["preparedInputX"], 7.0,
            "the emit payload must reach prepare as its input");
        assert_eq!(nums["hookCount"], 0.0,
            "the first (pending) fire must pass executionCount 0 to the hook");
        assert_eq!(nums["hookHasCtx"], 1.0,
            "the hook's context must expose the declared entity query");
        assert_eq!(nums["hookInputX"], 7.0,
            "the emit payload must reach the hook as its input");
        assert_eq!(nums["hookOutputTagged"], 1.0,
            "prepare's output must reach the hook as its output");

        // Re-fire from the schedule at elapsed 20: the row's incremented
        // execution count and the cached emit payload must reach the hook.
        crate::state::add_elapsed_time_units(10);
        let elapsed2 = crate::state::get_elapsed_time_units();
        super::super::process_scheduled_effects(&files, elapsed2).unwrap();

        let nums = game_numbers();
        assert_eq!(nums["hookCount"], 1.0,
            "the scheduled row's execution count must reach the hook");
        assert_eq!(nums["hookInputX"], 7.0,
            "the cached emit payload must be replayed into the hook");

        super::super::sim_ctx::reset();
    }
}
