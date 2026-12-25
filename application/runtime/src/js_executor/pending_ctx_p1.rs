// PENDING_CTX_JS Part 1: opening + entity getter (getEntityBy delegates to
// the shared FilterArg evaluator installed by the host API).

const PENDING_CTX_JS_P1: &str = r#"(function() {
    // Read a ConditionExpression through the ifTrue/ifFalse branch protocol
    // (the raw boolean is not a property of the condition object).
    // __condToBool (the host-api entity filter's reader) is the canonical
    // shared reader; prefer it when installed, else the local fallback (the
    // standalone node tests and install-order edge cases must keep working).
    globalThis.__pendingCondBool = function (c) {
        // One contract everywhere (canonical reader: __condToBool): a plain
        // boolean passes through; an object reads only through its
        // ifTrue/ifFalse branch surface; anything else false.
        if (typeof c === 'boolean') return c;
        if (typeof globalThis.__condToBool === 'function' && c && typeof c === 'object' && typeof c.ifTrue === 'function') {
            return globalThis.__condToBool(c);
        }
        var out;
        try { c.ifTrue(function () { out = true; }); } catch (e) { }
        if (out === undefined) { try { c.ifFalse(function () { out = false; }); } catch (e) { } }
        return out === true;
    };
    globalThis.__prepareContext = {
        getEntityBy: function(filter) {
            return globalThis.__evalEntityFilter(filter);
        },
        emitEvent: function(name, payload) {
            if(name && typeof name==='object'){
                name=(typeof name.name==='string')?name.name
                    :((typeof name.value==='string')?name.value:String(name));
            }
            globalThis.__pendingEffects=globalThis.__pendingEffects||[];
            globalThis.__pendingEffects.push(name);
            var target=null,evs=globalThis.__registeredEvents||[];
            for(var i=0;i<evs.length;i++){
                if(evs[i]&&evs[i].name===name){target=evs[i];break;}
            }
            var cm=false;
            if(target){try{
                var prepared=null;
                if(typeof target.prepare==='function')
                    prepared=target.prepare(globalThis.__prepareContext);
                var isCond=prepared&&typeof prepared==='object'&&typeof prepared.ifTrue==='function';
                var hasVal=prepared&&typeof prepared==='object'&&(isCond||('value' in prepared));
                if(hasVal){
                    cm=isCond?globalThis.__pendingCondBool(prepared):!!prepared.value;
                    if(typeof target.apply==='function')
                        target.apply(globalThis.__applyContext,prepared);
                }
            }catch(e){}}
            var _s=[cm];
            return{
                ifTrue:function(cb){if(_s[0]&&typeof cb==='function'){cb();_s[0]=false;}},
                ifFalse:function(cb){if(!_s[0]&&typeof cb==='function')cb();}
            };
        }
    };
    globalThis.__applyContext = {
        createEntity: function(o) {
            globalThis.__createdEntities = globalThis.__createdEntities || [];
            globalThis.__entityStore = globalThis.__entityStore || [];
            if (o && typeof o === 'object' && typeof o.firstName === 'string') {
                var e = {}; e[o.firstName]=o.firstName; globalThis.__entityStore.push(e);
                globalThis.__createdEntities.push(o.firstName);
            } else if (o && typeof o === 'object') {
                globalThis.__entityStore.push(o);
                globalThis.__createdEntities.push(JSON.stringify(o));
            } else {
                globalThis.__entityStore.push({textMap_name: String(o)});
                globalThis.__createdEntities.push(String(o));
            }
            return this;
        },
        getMutableEntityBy: function(filter) {
            return globalThis.__evalEntityFilter(filter, true);
        }
    };
})()"#;

pub fn get_part1() -> &'static str { PENDING_CTX_JS_P1 }
pub fn get_part2() -> &'static str { "" }
pub fn get_part3() -> &'static str { "" }

#[cfg(test)]
mod tests {
    use super::get_part1;

    /// `__pendingCondBool` shares one contract with `__condToBool`: a plain
    /// boolean passes through; an object is read ONLY through its
    /// ifTrue/ifFalse branch surface; anything else (bare object, number,
    /// string, null) reads as false, never by truthiness.
    #[test]
    fn pending_cond_bool_shares_the_strict_contract() {
        let rt = crate::js_runtime::create_runtime().unwrap();
        let ctx = crate::js_runtime::create_context(&rt).unwrap();
        let out = ctx.with(|c| {
            c.eval::<(), _>(get_part1()).unwrap();
            c.eval::<String, _>(r#"
              (function () {
                var condTrue = { ifTrue: function (cb) { cb(); return { or: function () {} }; } };
                var condFalse = { ifFalse: function (cb) { cb(); return { or: function () {} }; } };
                return JSON.stringify([
                  globalThis.__pendingCondBool(true),
                  globalThis.__pendingCondBool(false),
                  globalThis.__pendingCondBool(condTrue),
                  globalThis.__pendingCondBool(condFalse),
                  globalThis.__pendingCondBool({}),
                  globalThis.__pendingCondBool(null),
                  globalThis.__pendingCondBool(1)
                ]);
              })()
            "#).unwrap()
        });
        assert_eq!(out, r#"[true,false,true,false,false,false,false]"#);
    }
}
