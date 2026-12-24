use anyhow::Result;
use super::context_builders::{
    build_effect_context_pending,
    eval_reoccur_interval, collect_logs, lookup_effect,
    call_effect_prepare, call_effect_apply,
    set_effect_execution_count, get_effect_input,
};

pub fn process_pending_effects(
    _files: &std::collections::HashMap<String, String>,
    current_elapsed: i64,
) -> Result<()> {
    let effects = crate::state::pending_effects().lock().unwrap().clone();
    if effects.is_empty() { return Ok(()); }
    crate::state::clear_pending_effects();

    // Prefer the persistent sim context: the module is already installed
    // there with its registered effects and a live hostApi, so firing an
    // effect does not require re-evaluating the module entry (which would
    // re-run UI node declarations and can throw in a bare context).
    if let Some(ctx) = super::sim_ctx::ctx() {
        return run_pending_effects_in_sim(ctx, &effects, current_elapsed);
    }

    // Fallback: no sim context installed — build a fresh one and re-evaluate
    // the module entry (the legacy extraction path).
    let (_rt, ctx) = crate::js_executor::simulate::prepare_runtime_and_ctx()?;
    crate::js_host_api::install_host_api(&ctx)?;
    let source = crate::js_executor::simulate::select_entry_source(_files);
    let _ = crate::js_executor::simulate::eval_entry_in_ctx(&ctx, &source);
    crate::js_host_api::entity_access::install(&ctx)?;
    run_pending_effects_in_sim(&ctx, &effects, current_elapsed)
}

/// Fire a batch of pending effects in the given context. Looks each effect up
/// in `__registeredEvents`, builds the effect ctx, runs prepare/apply, and
/// surfaces the effect's log lines. Returns after the batch (the caller owns
/// context lifecycle).
fn run_pending_effects_in_sim(
    ctx: &rquickjs::Context,
    effects: &[String],
    current_elapsed: i64,
) -> Result<()> {
    // Rebuild the effect context against the context's live entity data.

    for effect_name in effects.iter() {
        let found = lookup_effect(ctx, effect_name);
        if !found { continue; }

        build_effect_context_pending(ctx);
        // First fire of the effect: no ScheduledEffect row exists yet, so the
        // reoccur hook sees executionCount 0.
        set_effect_execution_count(ctx, 0);
        call_effect_prepare(ctx);
        call_effect_apply(ctx);

        let ri = eval_reoccur_interval(ctx);
        if ri > 0.0 {
            let iv = ri as i64;
            let next = ((current_elapsed / iv) + 1) * iv;
            // Cache the effect's emit input payload (stashed by the emit path
            // in __effectInputs[name]) in the schedule entry, so re-fires can
            // replay it into prepare/reoccurAfterMs instead of an empty object.
            let mut payload = get_effect_input(ctx, effect_name);
            if payload.is_null() {
                payload = serde_json::Value::Object(serde_json::Map::new());
            }
            crate::state::add_scheduled_effect(
                effect_name.clone(),
                payload,
                next, iv,
            );
        }

        collect_logs(ctx);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lock_test() -> std::sync::MutexGuard<'static, ()> {
        crate::state::test_lock()
    }

    #[test]
    fn effect_vector2_write_preserves_entity_key_and_publish() {
        let _g = lock_test();
        crate::state::clear_state();
        super::super::sim_ctx::reset();
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), r#"export default (hostApi) => {
          const r = hostApi.runtime; globalThis.r = r;
          r.setEntity({id:r.string.of('actor')}); r.setEntity({id:r.string.of('button')});
          globalThis.a = r.extensions.vector2({key:'a', initial:{x:1,y:2}, state:{
            x:(e,n)=>e.number_map.put('published',()=>r.maybe.of(n)),
            y:()=>{globalThis.calls=(globalThis.calls||0)+1;}
          }});
          globalThis.b = r.extensions.vector2({key:'b', initial:{x:20,y:30}});
          globalThis.bump = r.setEffect({name:r.string.of('bump'), apply:(ctx)=>
            ctx.getMutableEntityBy({filters:[(e)=>e.id.isContainingExactly(r.string.of('actor'))]}).map((e)=>
              e.withEffectExtensions(ctx,[a]).extensions.a.setCoordinates({x:r.number.of(7),y:r.number.of(10)}))});
        };"#.to_string());
        files.insert("manifest.json".to_string(), r#"{"entry":"index.js"}"#.to_string());
        crate::module::process_module(&files, &mut Vec::new());
        super::super::sim_ctx::install(&files).unwrap();
        let ctx = super::super::sim_ctx::ctx().unwrap();
        super::super::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(r#"
          r.emitEvent(bump, {});
          var latest = __entityProxy('actor').withReadOnlyExtensions([a,b]);
          if (latest.extensions.a.get().x.value !== 1 || globalThis.calls) throw Error('immediate');
        "#)).unwrap();
        // emitEvent queues on the JS side (__pendingEffects); process_module
        // extracts it into Rust state in the real flow. Mirror that here.
        crate::state::set_pending_effects(vec!["bump".to_string()]);
        assert_eq!(crate::state::pending_effects().lock().unwrap().len(), 1);
        // Advance one GTU and process the queue, mirroring the tick pipeline
        // that runtime_run_iteration drives. (The FFI wrapper itself lives in
        // the ffi_mod module, which the binary crate's module tree does not
        // include, so calling it here broke the bin test target's compile.)
        crate::state::add_elapsed_time_units(1);
        let total = crate::state::get_elapsed_time_units();
        let _ = crate::js_executor::process_pending_effects(&files, total);
        let _ = crate::js_executor::process_scheduled_effects(&files, total);
        super::super::sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(r#"
          var latest = __entityProxy('actor').withReadOnlyExtensions([a,b]);
          if (latest.extensions.a.get().x.value !== 7 || latest.extensions.a.get().y.value !== 10 || calls !== 1) throw Error('queue');
          if (latest.extensions.b.get().x.value !== 20) throw Error('key');
          var second = __entityProxy('button',true).withEffectExtensions({}, [a]);
          if (second.extensions.a.get().x.value !== 1) throw Error('entity');
          second.extensions.a.setCoordinates({x:11,y:2});
          if (latest.extensions.a.get().x.value !== 7 || second.extensions.a.get().x.value !== 11) throw Error('independence');
          if (__entityProxy('actor').number_map.get('published').orElse(null).value !== 7) throw Error('publish');
          __entityProxy('actor',true).number_map.put('published',()=>({value:99}));
          if (latest.extensions.a.get().x.value !== 7) throw Error('authority');
        "#)).unwrap();
        super::super::sim_ctx::reset();
    }

    /// The declared emit path end to end: the module entry emits `tick` —
    /// process_module's extraction fills the pending queue from that emit —
    /// one interval fires it once, and the schedule re-fires it. Everything
    /// is observed through the entity's counter, never by staging the
    /// pending queue or the scheduling table by hand.
    #[test]
    fn reoccurring_effect_schedules_and_refires() {
        let _g = lock_test();
        crate::state::clear_state();
        super::super::sim_ctx::reset();

        let module = r#"
export default (hostApi) => {
  const { number, string } = hostApi.runtime;
  hostApi.runtime.setEntity({ id: string.of("game"), numberMap: { count: number.of(0) } });
  hostApi.runtime.setEntity({
    id: string.of("inv"),
    entityListMap: { members: [] },
  });
  const eff = hostApi.runtime.setEffect({
    name: string.of("tick"),
    reoccurAfterMs: () => hostApi.runtime.maybe.of(number.of(10)),
    apply: (context) => {
      context.getMutableEntityBy({
        filters: [(e) => e.id.isContainingExactly(string.of("game"))],
      }).map((g) => {
        const c = g.number_map.get("count").orElse(number.of(0));
        const n = c.sum(number.of(1));
        g.number_map.put("count", () => hostApi.runtime.maybe.of(n));
      });
    },
  });
  hostApi.runtime.emitEvent(eff, {});
};
"#;
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), module.to_string());
        files.insert("manifest.json".to_string(), r#"{"entry":"index.js"}"#.to_string());

        crate::module::process_module(&files, &mut Vec::new());
        super::super::sim_ctx::install(&files).unwrap();

        // The entry's emitEvent must have queued the effect through the
        // extraction pipeline (process_module), not by hand.
        assert!(!crate::state::pending_effects().lock().unwrap().is_empty(),
            "the entry's emitEvent must reach the pending queue via extraction");

        crate::state::add_elapsed_time_units(10);
        let elapsed = crate::state::get_elapsed_time_units();

        process_pending_effects(&HashMap::new(), elapsed).unwrap();

        // First application: the entity counter proves the pending fire.
        let count1 = crate::state::entity_map().lock().unwrap()
            .get("game").and_then(|m| m.number_map.get("count")).copied().unwrap_or(-1.0);
        assert_eq!(count1, 1.0);

        crate::state::add_elapsed_time_units(10);
        let elapsed2 = crate::state::get_elapsed_time_units();

        super::super::scheduled_effects::process_scheduled_effects(&HashMap::new(), elapsed2).unwrap();

        let count2 = crate::state::entity_map().lock().unwrap()
            .get("game").and_then(|m| m.number_map.get("count")).copied().unwrap_or(-1.0);
        assert_eq!(count2, 2.0, "reoccurring effect should have fired again");

        super::super::sim_ctx::reset();
    }

    /// The cached emit payload must be replayed into reoccurAfterMs on
    /// re-fires — observed through the entity: the first (pending) fire sees
    /// executionCount 0 and the emitted payload, and the scheduled re-fire
    /// sees the row's incremented execution count and the SAME payload.
    /// The test neither stages `__effectInputs` nor reads the schedule rows.
    #[test]
    fn refire_replays_emit_input_with_incremented_execution_count() {
        let _g = lock_test();
        crate::state::clear_state();
        super::super::sim_ctx::reset();

        fn game_numbers() -> HashMap<String, f64> {
            crate::state::entity_map().lock().unwrap()
                .get("game").map(|e| e.number_map.clone())
                .unwrap_or_default()
        }

        let module = r#"
export default (hostApi) => {
  const { number, maybe, string } = hostApi.runtime;
  hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: {
      preparedInputX: number.of(-1),
      hookCount: number.of(-1),
      hookInputX: number.of(-1),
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
          g.number_map.put("hookInputX",
            () => maybe.of(number.of(output.hookInputX)));
        };
      });
    },
    reoccurAfterMs: (ctx, n, input, output) => {
      output.hookCount = n;
      output.hookInputX =
        (input && typeof input.x === "number") ? input.x : -1;
      if (typeof output.commit === "function") output.commit();
      return maybe.of(number.of(10));
    },
  });
  hostApi.runtime.emitEvent(trace, { entityId: "u9", x: 3 });
};
"#;
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), module.to_string());
        files.insert("manifest.json".to_string(), r#"{"entry":"index.js"}"#.to_string());

        // Emit through the declared pipeline: the entry's emitEvent carries
        // the payload, process_module extracts the effect into the pending
        // queue, and the runtime caches the payload in the schedule entry.
        crate::module::process_module(&files, &mut Vec::new());
        super::super::sim_ctx::install(&files).unwrap();

        crate::state::add_elapsed_time_units(10);
        let elapsed = crate::state::get_elapsed_time_units();
        process_pending_effects(&HashMap::new(), elapsed).unwrap();

        // First fire: executionCount 0, the emitted payload.
        let nums = game_numbers();
        assert_eq!(nums["preparedInputX"], 3.0,
            "the schedule entry must cache the emit input payload");
        assert_eq!(nums["hookCount"], 0.0);
        assert_eq!(nums["hookInputX"], 3.0);

        // Re-fire from the schedule: the cached payload is replayed and the
        // row's execution count (1 after the first due increment) reaches
        // the hook — through the entity, not a globalThis accumulator.
        crate::state::add_elapsed_time_units(10);
        let elapsed2 = crate::state::get_elapsed_time_units();
        super::super::scheduled_effects::process_scheduled_effects(&HashMap::new(), elapsed2).unwrap();

        let nums = game_numbers();
        assert_eq!(nums["hookCount"], 1.0, "executionCount from the ScheduledEffect row");
        assert_eq!(nums["hookInputX"], 3.0, "re-fire must replay the cached input");

        super::super::sim_ctx::reset();
    }
}
