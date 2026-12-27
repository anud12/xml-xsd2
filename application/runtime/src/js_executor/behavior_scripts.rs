use anyhow::Result;
use super::sim_ctx;

/// Drives attached behavior step scripts in the persistent sim context.
/// The module install already populated `__behaviorDefinitions`,
/// `__behaviors` (setEntity attachments) and `__registeredActions`; the
/// per-entity step machine (`__behaviorScripts`) persists across ticks in
/// the same context and is reset when a new archive is installed.
const BEHAVIOR_MACHINE_JS: &str = r#"(function(total){
  globalThis.__logs = [];
  globalThis.__behaviorScripts =
      globalThis.__behaviorScripts || {};
  const defs = globalThis.__behaviorDefinitions || {};
  const atts = globalThis.__behaviors || {};
  const acts = globalThis.__registeredActions || [];
  function findAction(name) {
    for (let i = 0; i < acts.length; i++) {
      const a = acts[i];
      if (a && typeof a === 'object'
          && typeof a.name === 'string' && a.name === name) return a;
    }
    return null;
  }
  for (const entityId in atts) {
    const handle = atts[entityId];
    if (!handle) continue;
    const handleName = typeof handle.name === 'object'
      ? handle.name.value : handle.name;
    const def = handleName && defs[handleName];
    if (!def) continue;
    const branch = def.priority && def.priority[0];
    const rule = branch && branch.utility && branch.utility[0];
    if (!rule || !Array.isArray(rule.steps)) continue;
    const st = globalThis.__behaviorScripts[entityId]
      || (globalThis.__behaviorScripts[entityId]
         = { stepIdx: 0, waitUntil: null });
    const steps = rule.steps;
    while (st.stepIdx < steps.length) {
      const step = steps[st.stepIdx];
      if (step && step.wait !== undefined) {
        if (st.waitUntil === null) {
          st.waitUntil = total + Number(step.wait);
        }
        if (total < st.waitUntil) break;
        st.waitUntil = null;
        st.stepIdx++;
      } else if (step && step.action !== undefined) {
        const act = findAction(step.action);
        if (act && typeof act.apply === 'function') {
          try { act.apply({}); } catch (e) {}
        }
        st.stepIdx++;
      } else {
        st.stepIdx++;
      }
    }
  }
  globalThis.__behaviorResult = {
    logs: globalThis.__logs || []
  };
  return globalThis.__behaviorResult;
})"#;

pub fn process_behavior_machine(total: i64) -> Result<()> {
    let Some(ctx) = sim_ctx::ctx() else { return Ok(()); };
    let invoke = format!("({})({})", BEHAVIOR_MACHINE_JS, total);
    if let Err(e) = sim_ctx::sim_with(ctx, |c| c.eval::<(), _>(invoke)) {
        runtime_log!("behavior machine failed: {:?}", e);
        return Ok(());
    }
    let raw = sim_ctx::sim_with(ctx, |c| c.eval::<String, _>(
            "JSON.stringify(globalThis.__behaviorResult \
             || { logs: [] })"))
        .unwrap_or_else(|_| "{\"logs\":[]}".to_string());
    let res: serde_json::Value =
        serde_json::from_str(&raw).unwrap_or_default();
    if let Some(logs) = res.get("logs").and_then(|l| l.as_array()) {
        for l in logs {
            if let Some(s) = l.as_str() {
                runtime_log!("{}", s);
            }
        }
    }
    Ok(())
}

/// Dispatch a registered action in the PERSISTENT sim context (the module is
/// already installed there), collecting any teleport plan it parks and
/// persisting it to `crate::state` so the per-tick walker can advance it.
/// Unlike the fresh-context `simulate_action`, this does not re-evaluate the
/// module entry (which would re-declare the same UI node ids and throw), and
/// the entity-store writes it makes are synced back to the shared state the
/// .ui layer reads.
pub fn dispatch_action_in_sim(action_name: &str) -> Result<()> {
    dispatch_action_in_sim_for(action_name, "")
}

/// Dispatch a registered action in the persistent sim context, binding the
/// resulting plan (teleports, wait/emit step sequences) to `actor` so
/// the per-actor busy/interruptible state keys on it.
pub fn dispatch_action_in_sim_for(action_name: &str, actor: &str) -> Result<()> {
    let Some(ctx) = sim_ctx::ctx() else { return Ok(()); };
    let name_json = serde_json::to_string(action_name)
        .unwrap_or_else(|_| "\"\"".to_string());
    let actor_json = serde_json::to_string(actor)
        .unwrap_or_else(|_| "\"\"".to_string());
    let script = format!(
        "(function(name){{\
          globalThis.__plannedMoves = [];\
          globalThis.__interruptible = false;\
          globalThis.__pendingEffects = [];\
          globalThis.__planSteps = [];\
          var acts = globalThis.__registeredActions || [];\
          var actionObj = null;\
          var denial = null;\
          for (var i = 0; i < acts.length; i++) {{\
            var a = acts[i];\
            if (a && typeof a === 'object'\
                && typeof a.name === 'string' && a.name === name) {{ actionObj = a; break; }}\
            if (a && typeof a === 'function' && a.name === name) {{ actionObj = a; break; }}\
          }}\
          if (actionObj) {{\
            var ctx = {{\
              emitEffect: function(n,p){{\
                if(n&&typeof n==='object'){{n=(typeof n.name==='string')?n.name:((typeof n.value==='string')?n.value:String(n));}}\
                globalThis.__planSteps.push({{emit:{{name:n,payload:p||{{}}}}}});\
              }},\
              emitEvent: function(n,p){{\
                if(n&&typeof n==='object'){{n=(typeof n.name==='string')?n.name:((typeof n.value==='string')?n.value:String(n));}}\
                globalThis.__planSteps.push({{emit:{{name:n,payload:p||{{}}}}}});\
              }},\
              wait: function(d){{\
                var v;\
                if (typeof d === 'object' && d !== null) {{\
                  v = (d.ticks !== undefined) ? d.ticks\
                    : (d.frames !== undefined) ? d.frames\
                    : (d.seconds !== undefined) ? d.seconds * 60\
                    : (d.value !== undefined) ? d.value : 0;\
                }} else {{ v = d; }}\
                globalThis.__planSteps.push({{wait: Number(v) || 0}});\
              }},\
              createEntity: function(o){{\
                globalThis.__createdEntities = globalThis.__createdEntities || [];\
                if (o && typeof o === 'object' && typeof o.firstName === 'string') {{\
                  globalThis.__entityStore = globalThis.__entityStore || [];\
                  var e = {{}}; e[o.firstName]=o.firstName; globalThis.__entityStore.push(e);\
                  globalThis.__createdEntities.push(o.firstName);\
                }} else if (o && typeof o === 'object') {{\
                  globalThis.__entityStore = globalThis.__entityStore || [];\
                  globalThis.__entityStore.push(o);\
                  globalThis.__createdEntities.push(JSON.stringify(o));\
                }} else {{\
                  globalThis.__entityStore = globalThis.__entityStore || [];\
                  globalThis.__entityStore.push({{textMap_name: String(o)}});\
                  globalThis.__createdEntities.push(String(o));\
                }}\
              }},\
              entity: {{ create: function(){{ return {{ withTextMap: function(tm){{ return tm; }} }}; }} }},\
              textMap: {{ create: function(){{ return {{ put: function(k,v){{ var o={{}}; o[k]=v; return o; }} }}; }} }},\
               string: {{ of: function(s){{ return s; }} }},\
               args: globalThis.__decodeEntityReferences(globalThis.__actionArgs || {{}}),\
               actor: globalThis.__entityProxy({actor_json}),\
               getEntityBy: function(f){{ return globalThis.__evalEntityFilter(f, false); }},\
              teleportTo: function(spec){{\
                var s = spec || {{}};\
                var c = globalThis.__entityId(s.groupId);\
                var e = globalThis.__entityId(s.entityId);\
                globalThis.__plannedMoves.push({{ groupId: c, entityId: e,\
                  x: Number(s.x), y: Number(s.y), speed: Infinity, teleport: true }});\
              }},\
              allowInterrupt: function(){{\
                globalThis.__interruptible = true;\
                globalThis.__planSteps.push({{interruptible: true}});\
              }},\
              denyInterrupt: function(){{\
                globalThis.__interruptible = false;\
                globalThis.__planSteps.push({{interruptible: false}});\
              }}\
            }};\
            try {{\
              var target = ctx.args.target;\
              var allowed = true;\
              if (typeof actionObj.guard === 'function') {{\
                var runtime = globalThis.hostApi.runtime;\
                var numberOf = runtime.number.of, stringOf = runtime.string.of;\
                var result;\
                try {{\
                  runtime.number.of = globalThis.host.number.of;\
                  runtime.string.of = globalThis.host.string.of;\
                  result = actionObj.guard(ctx, target);\
                }} catch (e) {{\
                  denial = name + ' guard error: ' + String(e);\
                  globalThis.__logs = globalThis.__logs || [];\
                  globalThis.__logs.push(denial);\
                  allowed = false;\
                }} finally {{\
                  runtime.number.of = numberOf; runtime.string.of = stringOf;\
                }}\
                var structured = result && typeof result === 'object' && 'condition' in result;\
                if (denial === null) allowed = globalThis.__condToBool(structured ? result.condition : result);\

                if (!allowed) {{\
                  var msg = structured ? result.message : '';\
                  if (denial === null) denial = typeof msg === 'string' ? msg : (msg && typeof msg.value === 'string' ? msg.value : '');\
                }}\
              }}\
              if (allowed && typeof actionObj === 'object' && typeof actionObj.apply === 'function') actionObj.apply(ctx, target);\
              else if (allowed && typeof actionObj === 'function') actionObj(ctx);\
            }} catch(e) {{}}\
          }}\
          return JSON.stringify({{ plannedMoves: globalThis.__plannedMoves || [],\
            planSteps: globalThis.__planSteps || [],\
            interruptible: !!globalThis.__interruptible,\
            pendingEffects: globalThis.__pendingEffects || [], denial: denial }}, globalThis.__encodeEntityReferences);\
        }})({name_json})"
    );
    let raw = match sim_ctx::sim_with(ctx, |c| c.eval::<String, _>(script.as_str())) {
        Ok(s) => s,
        Err(e) => {
            runtime_log!("dispatch_action_in_sim eval failed: {:?}", e);
            return Ok(());
        }
    };
    // Surface + drain any logs the action's `apply` pushed (the module's
    // `hostApi.runtime.log` writes `globalThis.__logs` in this same context).
    // Draining keeps install-time logs from leaking into later dispatches.
    if let Ok(logs_raw) = sim_ctx::sim_with(ctx, |c| c.eval::<String, _>("JSON.stringify(globalThis.__logs||[])")) {
        if let Some(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&logs_raw).ok() {
            for l in arr {
                if let Some(s) = l.as_str() {
                    runtime_log!("{}", s);
                }
            }
        }
        let _ = sim_ctx::sim_with(ctx, |c| c.eval::<(), _>("globalThis.__logs = []"));
    }
    let v: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return Ok(()),
    };

    if let Some(message) = v.get("denial").and_then(|v| v.as_str()) {
        crate::state::action_messages().lock().unwrap().push(serde_json::json!({"actionName": action_name, "actor": actor, "message": message}));
    }

    // Persist pending effects (so the effect path can run them this tick).
    if let Some(pe) = v.get("pendingEffects").and_then(|p| p.as_array()) {
        let names: Vec<String> = pe.iter()
            .filter_map(|e| e.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
            .collect();
        if !names.is_empty() {
            let mut cur = crate::state::pending_effects().lock().unwrap();
            cur.extend(names);
        }
    }

    // Park any plan the action recorded, keyed on the actor:
    //  - teleports are applied synchronously (an immediate position write,
    //    clamped to the container bounds), never walked;
    //  - moves park as a single-step plan the per-tick walker advances;
    //  - emit/wait/interrupt step sequences park as a multi-step plan the
    //    walker runs over successive ticks.
    // resume_at = now: the plan is due this tick so the walker processes any
    // leading emit/interrupt steps in the same RunIteration. A `wait` step
    // re-parks with resume_at = now + wait so the next segment runs later.
    let total = crate::state::get_elapsed_time_units();
    let interruptible = v.get("interruptible").and_then(|b| b.as_bool()).unwrap_or(false);
    let moves = v.get("plannedMoves").and_then(|m| m.as_array()).cloned();
    let plan_steps = v.get("planSteps").and_then(|m| m.as_array()).cloned();
    let actor = actor.trim().to_string();

    if let Some(moves) = moves {
        for m in moves {
            let cid = m.get("groupId").and_then(|c| c.as_str()).unwrap_or("").to_string();
            let eid = m.get("entityId").and_then(|c| c.as_str()).unwrap_or("").to_string();
            let x = m.get("x").and_then(|n| n.as_f64()).unwrap_or(0.0);
            let y = m.get("y").and_then(|n| n.as_f64()).unwrap_or(0.0);
            let is_teleport = m.get("teleport").and_then(|t| t.as_bool()).unwrap_or(false)
                || m.get("speed").and_then(|s| s.as_str()).map(|s| s == "Infinity").unwrap_or(false);
            if is_teleport {
                // clamp: true is the teleport default in the fixtures.
                super::active_plans::apply_teleport(&cid, &eid, x, y, true);
            } else {
                let speed = m.get("speed").and_then(|n| n.as_f64()).unwrap_or(0.0);
                let step = serde_json::json!({
                    "move": { "groupId": cid, "entityId": eid, "x": x, "y": y, "speed": speed }
                });
                // The actor (if bound) owns the plan; the moved entity is the
                // position target. A bound actor is the busy/interruptible key.
                let who = if !actor.is_empty() { actor.clone() } else { eid.clone() };
                crate::state::set_active_plan(
                    action_name.to_string(),
                    who,
                    vec![step],
                    total,
                    interruptible,
                );
            }
        }
    }

    // Park a wait/emit/interrupt step sequence for the walker. Only when the
    // action is not purely a move/teleport (those already parked a plan).
    if let Some(steps) = plan_steps {
        // An "instant" action records only interrupt markers (no emit/wait):
        // it runs without parking, so it discards the actor's parked plan
        // (the active action becomes none). A real step sequence parks.
        let has_step = steps.iter().any(|s| {
            s.get("emit").is_some() || s.get("wait").is_some()
        });
        if has_step {
            crate::state::set_active_plan(
                action_name.to_string(),
                actor.clone(),
                steps,
                total,
                interruptible,
            );
        } else if !actor.is_empty() {
            crate::state::active_plans().lock().unwrap()
                .retain(|p| p.actor != actor);
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Stage_34 cargo pin — the threaded-dispatch race (the r34 hunt's outcome).
// ---------------------------------------------------------------------------
#[cfg(test)]
mod threaded_dispatch_tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};

    static PIN_FILES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

    fn toggle_module() -> HashMap<String, String> {
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), r#"
export default (hostApi) => {
  const { string, number } = hostApi.runtime;
  hostApi.runtime.setEntity({ id: string.of("unit-1"), numberMap: { selected: number.of(0) } });
  const toggle = hostApi.runtime.setEffect({
    name: string.of("toggle-selected"),
    prepare: (ctx, input) => input,
    apply: (ctx) => {
      ctx.getMutableEntityBy({ filters: [(e) => e.id.isContainingExactly(string.of("unit-1"))] }).forEach((entity) => {
        entity.number_map.put("selected", (current) => current.map((v) => v.sum(number.of(1))));
      });
    },
  });
  hostApi.runtime.setAction({
    name: string.of("toggle-select"),
    apply: (ctx) => { ctx.emitEffect(toggle, {}); },
  });
};
"#.to_string());
        files.insert("manifest.json".to_string(),
            r#"{"entry":"index.js","name":"r34-pin","version":"1.0.0","id":"r34-pin"}"#.to_string());
        files
    }

    fn selected() -> f64 {
        crate::state::entity_map().lock().unwrap()
            .get("unit-1").and_then(|e| e.number_map.get("selected"))
            .copied().unwrap_or(-1.0)
    }

    /// One loop-thread iteration: the RunIteration js stages (behavior
    /// machine, plan walker, pending effects).
    fn iterate(total: i64) {
        let f = PIN_FILES.lock().unwrap().clone().unwrap_or_default();
        let _ = super::process_behavior_machine(total);
        crate::js_executor::active_plans::process_active_plans(total);
        let _ = crate::js_executor::process_pending_effects(&f, total);
    }

    /// Approximate the current thread's stack pointer (the quickjs sentinel
    /// uses `_AddressOfReturnAddress` / the frame address; a black-boxed
    /// local's address tracks it within a few hundred bytes).
    fn sp_now() -> usize {
        let x = std::hint::black_box(0u8);
        std::hint::black_box(&x) as *const u8 as usize
    }

    /// Descend the CALLING thread's stack in ~512-byte frames until the sp
    /// drops below `limit` (or the depth cap runs out), then run `f` at the
    /// DEEPEST frame — the eval must happen at the descended sp, not after
    /// the descent unwinds.
    #[inline(never)]
    fn descend_below<R>(depth: usize, limit: usize, f: impl Fn() -> R) -> R {
        let chunk = std::hint::black_box([0u8; 512]);
        if sp_now() < limit || depth == 0 {
            return f();
        }
        let r = descend_below(depth - 1, limit, f);
        // Touch this frame's chunk AFTER the recursive call so the frame
        // (and its 512-byte chunk) stays alive across the whole descent.
        std::hint::black_box(chunk[0]);
        r
    }

    /// DISCOVERED ISSUE (Stage_34): emitAction from a non-loop thread while
    /// the game-style loop thread runs could SWALLOW the emitted effect. The
    /// hunt's diagnosis ("the emitter thread's dispatch eval threw an
    /// Exception under concurrency with the running loop") was right about
    /// the symptom but not the cause: the failure was QuickJS's "Maximum
    /// call stack size exceeded". rquickjs was built WITHOUT the "parallel"
    /// feature, so `update_stack_top()` (feature-gated) was a no-op and the
    /// runtime's stack-limit sentinel (`stack_top` - 1 MiB) stayed pinned to
    /// the runtime-CREATING thread: every eval on a thread whose stack sits
    /// more than 1 MiB below it threw — the loop's dispatch/walk/fire evals
    /// died mid-tick and the plan's effect was never applied (the live
    /// "toggle never lands" flake). FIXED by the rquickjs "parallel" feature
    /// (Cargo.toml): the inner lock becomes a real Mutex and every
    /// `Context::with` refreshes the sentinel to the calling thread.
    ///
    /// PIN: the loader places consecutive thread stack regions ~2 MB apart
    /// (measured, stable in-process), so the loop thread (64 MB stack,
    /// spawned first) sits ~2 MB BELOW the installer/dispatcher thread (2
    /// MB stack, spawned second) — while the sentinel is pinned to the
    /// installer pre-fix. The loop thread descends below the sentinel
    /// estimate (measured from the installer's post-install sp) before
    /// driving the iterations, so pre-fix every loop eval throws and the
    /// parked plan's effect is swallowed (`selected` stuck at 0); post-fix
    /// the sentinel follows the calling thread and the effect applies
    /// exactly once.
    #[test]
    fn threaded_dispatch_from_a_non_loop_thread_lands_the_effect() {
        let _g = crate::state::test_lock();
        crate::state::clear_state();
        crate::state::elapsed_time_units().store(0, Ordering::SeqCst);
        crate::js_executor::sim_ctx::reset();
        let f = toggle_module();
        *PIN_FILES.lock().unwrap() = Some(f.clone());

        let installed = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));

        // The game-style loop thread (Scenes/GameScene/Game.cs shape):
        // spawned FIRST (64 MB stack). It waits for the installer's
        // sentinel estimate, descends below it, then drives the
        // RunIteration js stages once the install flips the flag.
        let (tx_a, rx_a) = mpsc::channel();
        let (tx_sent, rx_sent) = mpsc::channel();
        let (i_flag, s_flag) = (installed.clone(), stop.clone());
        let loop_handle = std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || {
                let _ = tx_a.send(sp_now());
                let limit = rx_sent.recv().unwrap();
                // Measure this thread's frame size (same function shape),
                // then cap the descent so it fits the 64 MB stack with a
                // 20% margin.
                let a = sp_now();
                let b = descend_below(64, 0, sp_now);
                let frame = ((a - b) / 64).max(1);
                let cap = ((64usize << 20) * 8 / 10) / frame;
                descend_below(cap, limit, || {
                    while !s_flag.load(Ordering::SeqCst) {
                        if i_flag.load(Ordering::SeqCst) {
                            crate::state::add_elapsed_time_units(1);
                            let total = crate::state::get_elapsed_time_units();
                            iterate(total);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                })
            })
            .unwrap();
        let _loop_sp = rx_a.recv().unwrap();

        // The installer/dispatcher: spawned SECOND (2 MB stack — the loader
        // places it ~2 MB above the loop thread's region). It installs the
        // module (becoming the runtime creator — the sentinel anchor
        // pre-fix), reports its post-install sp, then dispatches the action
        // from outside the loop.
        let (tx_d, rx_d) = mpsc::channel();
        let (tx_go, rx_go) = mpsc::channel();
        let dispatcher = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                crate::module::process_module(&f, &mut Vec::new());
                crate::js_executor::sim_ctx::install(&f).unwrap();
                installed.store(true, Ordering::SeqCst);
                let _ = tx_d.send(sp_now());
                let _ = rx_go.recv();
                super::dispatch_action_in_sim_for("toggle-select", "")
            })
            .unwrap();
        let d_sp = rx_d.recv().unwrap();

        // The sentinel estimate: d_sp - JS_DEFAULT_STACK_SIZE (1 MiB) with
        // a 256 KiB margin. d_sp is measured after the install unwound
        // (shallower than the runtime's stack_top), so the estimate stays
        // at or below the real limit — the loop's descent below it is
        // below the real sentinel too.
        let limit = d_sp - (1 << 20) - (256 << 10);
        let _ = tx_sent.send(limit);
        let _ = tx_go.send(());
        let dispatched = dispatcher.join().unwrap();
        assert!(dispatched.is_ok(), "the dispatch must not fail");

        // Let the loop drain, then stop it.
        std::thread::sleep(std::time::Duration::from_millis(120));
        stop.store(true, Ordering::SeqCst);
        loop_handle.join().unwrap();

        // The harness workaround's flush: one single-threaded iteration.
        crate::state::add_elapsed_time_units(1);
        let total = crate::state::get_elapsed_time_units();
        iterate(total);

        assert_eq!(selected(), 1.0,
            "the emitted effect was swallowed: 'selected' never landed after \
             the threaded emit (the rquickjs stack-sentinel race)");

        // The effect fires once: further iterations are no-ops.
        for _ in 0..3 {
            crate::state::add_elapsed_time_units(1);
            let total = crate::state::get_elapsed_time_units();
            iterate(total);
        }
        assert_eq!(selected(), 1.0, "the effect must fire exactly once");

        crate::js_executor::sim_ctx::reset();
    }
}