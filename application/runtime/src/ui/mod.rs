//! UI state store + id-diff over the persistent sim context.
//!
//! The .ui layer (application/ui/ui/*.js) lives in the module's persistent
//! QuickJS context (crate::js_executor::sim_ctx): the module entry declares
//! nodes once through the live `globalThis.host.ui` factories, and each tick
//! re-expands container lists against the current runtime containers,
//! snapshots the result, and reconciles it into the id-keyed node store
//! (`UI_NODES`) that renderers fetch. This module owns the Rust side of that
//! seam:
//!
//! - the id-keyed UI node store (`UI_NODES`) that renderers fetch;
//! - the id-diff producing a `UiDelta` (add/update/remove).

#![allow(dead_code)]
pub mod abi;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};

use anyhow::Result;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Node / delta model
// ---------------------------------------------------------------------------

/// A UI node. The delta format carries the full node state so a renderer can
/// rebuild any node from a single add/update message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum UiNode {
    #[serde(rename = "division")]
    Division {
        id: String,
        #[serde(default)]
        options: serde_json::Value,
        #[serde(default)]
        children: Vec<String>,
    },
    #[serde(rename = "text")]
    Text {
        id: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        font: Option<UiFont>,
        #[serde(default)]
        children: Vec<String>,
    },
    #[serde(rename = "field")]
    Field {
        id: String,
        #[serde(default)]
        binding: serde_json::Value,
        #[serde(default)]
        value: String,
        #[serde(default)]
        font: Option<UiFont>,
        #[serde(default)]
        children: Vec<String>,
    },
    #[serde(rename = "window")]
    Window {
        id: String,
        #[serde(default)]
        options: serde_json::Value,
        #[serde(default)]
        children: Vec<String>,
    },
    #[serde(rename = "screen")]
    Screen {
        id: String,
        #[serde(default)]
        options: serde_json::Value,
        #[serde(default)]
        children: Vec<String>,
    },
    #[serde(rename = "image")]
    Image {
        id: String,
        #[serde(default)]
        src: String,
        #[serde(default)]
        children: Vec<String>,
    },
    #[serde(rename = "progress")]
    Progress {
        id: String,
        /// Resolved 0..1 fill fraction (bound nodes are re-resolved per tick).
        #[serde(default)]
        value: f64,
        /// Optional entity number binding `{ entity, map, name, fallback }`.
        #[serde(default)]
        binding: serde_json::Value,
        /// Panel options plus `fill`/`track`/`orientation`/`min`/`max`.
        #[serde(default)]
        options: serde_json::Value,
        #[serde(default)]
        children: Vec<String>,
    },
}

/// Font configuration for text/field nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiFont {
    /// Archive path to the .ttf/.otf file.
    pub file: String,
    /// Font size in pixels.
    #[serde(default = "default_font_size")]
    pub size: f64,
    /// Color as hex string (#RRGGBB or #RRGGBBAA).
    #[serde(default = "default_font_color")]
    pub color: String,
    /// Style flags: "bold", "italic", "underline", "line-through".
    #[serde(default)]
    pub style: Vec<String>,
}

fn default_font_size() -> f64 { 16.0 }
fn default_font_color() -> String { "#FFFFFF".to_string() }

impl UiNode {
    pub fn id(&self) -> &str {
        match self {
            UiNode::Division { id, .. } => id,
            UiNode::Text { id, .. } => id,
            UiNode::Field { id, .. } => id,
            UiNode::Window { id, .. } => id,
            UiNode::Screen { id, .. } => id,
            UiNode::Image { id, .. } => id,
            UiNode::Progress { id, .. } => id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiDelta {
    pub ops: Vec<UiDeltaOp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum UiDeltaOp {
    #[serde(rename = "add")]
    Add { node: UiNode },
    #[serde(rename = "update")]
    Update { node: UiNode },
    #[serde(rename = "remove")]
    Remove { id: String },
}

// ---------------------------------------------------------------------------
// Globals
// ---------------------------------------------------------------------------

static INIT: Once = Once::new();
static mut UI_NODES: Option<&'static Mutex<Vec<UiNode>>> = None;
static mut UI_DIRTY: Option<&'static AtomicBool> = None;
static mut UI_DELTA: Option<&'static Mutex<Option<UiDelta>>> = None;
static mut PREV_STORE_IDS: Option<&'static Mutex<Vec<String>>> = None;
static mut UI_MODULE_OWNERS:
    Option<&'static Mutex<HashMap<String, Vec<String>>>> = None;
static mut UI_ANIMATIONS:
    Option<&'static Mutex<HashMap<String, serde_json::Value>>> = None;

fn init() {
    INIT.call_once(|| unsafe {
        UI_NODES = Some(Box::leak(Box::new(Mutex::new(Vec::new()))));
        UI_DIRTY = Some(Box::leak(Box::new(AtomicBool::new(false))));
        UI_DELTA = Some(Box::leak(Box::new(Mutex::new(None))));
        PREV_STORE_IDS = Some(Box::leak(Box::new(Mutex::new(Vec::new()))));
        UI_MODULE_OWNERS = Some(Box::leak(Box::new(Mutex::new(HashMap::new()))));
        UI_ANIMATIONS = Some(Box::leak(Box::new(Mutex::new(HashMap::new()))));
    });
}

pub fn ui_nodes() -> &'static Mutex<Vec<UiNode>> {
    init();
    unsafe { UI_NODES.expect("ui nodes initialized") }
}
pub fn ui_dirty() -> &'static AtomicBool {
    init();
    unsafe { UI_DIRTY.expect("ui dirty initialized") }
}
pub fn ui_delta() -> &'static Mutex<Option<UiDelta>> {
    init();
    unsafe { UI_DELTA.expect("ui delta initialized") }
}
fn prev_store_ids() -> &'static Mutex<Vec<String>> {
    init();
    unsafe { PREV_STORE_IDS.expect("prev store ids initialized") }
}
pub fn module_owners() -> &'static Mutex<HashMap<String, Vec<String>>> {
    init();
    unsafe { UI_MODULE_OWNERS.expect("module owners initialized") }
}
pub fn animations() -> &'static Mutex<HashMap<String, serde_json::Value>> {
    init();
    unsafe { UI_ANIMATIONS.expect("ui animations initialized") }
}
/// Clear all UI state (called from `runtime_clear_state`).
pub fn clear() {
    init();
    ui_nodes().lock().unwrap().clear();
    prev_store_ids().lock().unwrap().clear();
    module_owners().lock().unwrap().clear();
    animations().lock().unwrap().clear();
    *ui_delta().lock().unwrap() = None;
    ui_dirty().store(false, Ordering::SeqCst);
}

// ---------------------------------------------------------------------------
// Tick (runs in the persistent sim context)
// ---------------------------------------------------------------------------

fn eval_string(ctx: &rquickjs::Context, script: &str) -> Result<String> {
    crate::js_executor::sim_ctx::sim_with(ctx, |c| c.eval::<String, _>(script.to_string()))
        .map_err(|e| anyhow::anyhow!("ui eval failed: {:?}", e))
}

/// Re-expand the module's container lists against the current runtime
/// containers, snapshot the .ui layer from the persistent sim context, and
/// reconcile the result into the node store, emitting an id-keyed delta when
/// it changed.
pub fn tick() {
    if let Err(e) = tick_inner() {
        runtime_log!("ui: tick failed: {:?}", e);
    }
}

fn tick_inner() -> Result<()> {
    let Some(ctx) = crate::js_executor::sim_ctx::ctx() else {
        return Ok(());
    };
    // The static nodes were declared once at install time; only the
    // container-list materialization is per-tick. Expansion is destructive
    // (markers are replaced by item ids), so reset first — the reset drops
    // the last tick's items and restores each list's marker. The entity
    // lookup (`__uiEntitiesFor`) is stable from install; only the container
    // list it reads is refreshed here.
    let sector_grids_json = crate::state::fetch_sector_grids_json();
    let script = format!(
        "__uiHost.resetEntityViews();\n\
         globalThis.__uiSectorGrids = {};\n\
         __uiHost.expandEntityLists(globalThis.__uiEntitiesFor, globalThis.__entityProxy);\n\
         __uiHost.expandGroupViews(globalThis.__uiEntitiesFor);\n\
         __uiHost.expandEntityViews();\n\
         __uiHost.expandTrackViews(globalThis.__uiEntitiesFor, globalThis.__readEntity);\n\
         __uiHost.expandSectorGrids();\n\
         JSON.stringify(__uiHost.snapshot())",
        sector_grids_json
    );
    let snapshot_json = eval_string(&ctx, &script)?;
    let mut snapshot: Vec<UiNode> = serde_json::from_str(&snapshot_json)?;
    resolve_field_values(&mut snapshot);
    resolve_progress_values(&mut snapshot);
    resolve_panel_positions(&mut snapshot);
    resolve_group_view_positions(&mut snapshot);
    resolve_track_view_geometry_v2(&mut snapshot);
    add_empty_group_cells(&mut snapshot);
    let snapshot = visible_nodes(&snapshot);

    // Keep the animation-definition store in sync for the fetch FFI (the
    // module's setAnimation calls filled __registeredAnimations at
    // install time).
    match eval_string(
        &ctx,
        "JSON.stringify(globalThis.__registeredAnimations || {})",
    ) {
        Ok(anim_json) => {
            if let Ok(map) = serde_json::from_str::<
                HashMap<String, serde_json::Value>
            >(&anim_json)
            {
                *animations().lock().unwrap() = map;
            }
        }
        Err(_) => {}
    }

    apply_diff(&snapshot)
}

/// Re-resolve every field node's `value` from the current entity store so
/// the id-diff sees live changes as updates (the node id is stable).
fn resolve_field_values(snapshot: &mut [UiNode]) {
    let entities = crate::state::entity_map().lock().unwrap();
    for node in snapshot.iter_mut() {
        if let UiNode::Field { binding, value, .. } = node {
            if binding.is_null() {
                continue;
            }
            let (entity, map, name, fallback) = (
                binding.get("entity").and_then(|v| v.as_str()),
                binding.get("map").and_then(|v| v.as_str()),
                binding.get("name").and_then(|v| v.as_str()),
                binding.get("fallback").and_then(|v| v.as_str()).unwrap_or(""),
            );
            if let (Some(entity), Some(map), Some(name)) = (entity, map, name) {
                let mut resolved: Option<String> = None;
                match map {
                    "text" => {
                        if let Some(s) = entities.get(entity)
                            .and_then(|e| e.string_map.get(name))
                        {
                            resolved = Some(s.clone());
                        }
                    }
                    "number" => {
                        if let Some(n) = entities.get(entity)
                            .and_then(|e| e.number(name))
                        {
                            resolved = Some(n.to_string());
                        }
                    }
                    _ => {}
                }
                match resolved {
                    Some(v) if !v.is_empty() => *value = v,
                    _ => *value = fallback.to_string(),
                }
            } else {
                *value = fallback.to_string();
            }
        }
    }
}

/// Re-resolve every progress node's `value` from the current entity store so
/// the id-diff sees live changes as updates. A bound node reads its entity's
/// number field (`name`) and stores the fill quantized into `steps` (default
/// 100): `round(((value - min) / (max - min)).clamp(0, 1) * steps)` — an
/// integer 0..steps. Each of `name`/`min`/`max` is a field key re-read from
/// the entity's number data every tick; when a key is absent on the entity the
/// binding's captured `.orElse` default (`fallback`/`minFallback`/`maxFallback`)
/// is used. An omitted `min` falls back to the static default 0.
fn resolve_progress_values(snapshot: &mut [UiNode]) {
    let entities = crate::state::entity_map().lock().unwrap();
    for node in snapshot.iter_mut() {
        let UiNode::Progress { value, binding, options, .. } = node else {
            continue;
        };
        let Some(b) = binding.as_object() else {
            continue;
        };
        let (entity, name) = (
            b.get("entity").and_then(|v| v.as_str()),
            b.get("name").and_then(|v| v.as_str()),
        );
        let Some(entity) = entity else {
            continue; // unbound: keep the declared value
        };
        // Each bound field is re-read from the entity's number data; a missing
        // key falls back to the captured .orElse default (min omits to a
        // static 0).
        let num = |key: Option<&str>, default: f64| -> Option<f64> {
            match key {
                Some(k) => entities.get(entity).and_then(|e| e.number(k)).or(Some(default)),
                None => Some(default),
            }
        };
        let name_default = b.get("fallback").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let value_raw = num(name, name_default);
        let min_default = b.get("minFallback").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let min = num(b.get("minName").and_then(|v| v.as_str()), min_default);
        let max_default = b.get("maxFallback").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let max = num(b.get("maxName").and_then(|v| v.as_str()), max_default);
        let (value_raw, min, max) = match (value_raw, min, max) {
            (Some(v), Some(mi), Some(ma)) => (v, mi, ma),
            _ => continue,
        };
        let span = max - min;
        let fraction = if span > 0.0 { ((value_raw - min) / span).clamp(0.0, 1.0) } else { 0.0 };
        // Quantize the fraction into an integer number of steps (default 100);
        // the renderer divides by steps to recover the fill fraction.
        let steps = options.get("steps").and_then(|v| v.as_f64()).unwrap_or(100.0).max(1.0);
        *value = (fraction * steps).round();
    }
}

/// Resolve expression-driven panel positions. The JS host registers each
/// declared `panel.x`/`panel.y` NumberReadOnlyExpression at declaration time
/// (host.js `panelPosExprs`) and keeps the declaration-time number in the
/// serialized panel as the fallback geometry. Every tick the engine asks the
/// host to re-evaluate the registered expressions against live entity state
/// (`__uiHost.evalAllPanelPos`) and stamps the resolved numbers into
/// `panel.x`/`panel.y`, so the C# host reads plain numbers (`UiWindow.
/// PositionWithin` unchanged). Nodes without a registered expression keep
/// their declared geometry; a throwing or non-finite expression is omitted by
/// the host, leaving the declared value in place. Container-view resolution
/// runs after this pass and overwrites item geometry as before.
fn resolve_panel_positions(snapshot: &mut [UiNode]) {
    let Some(ctx) = crate::js_executor::sim_ctx::ctx() else {
        return;
    };
    let json = match eval_string(&ctx, "JSON.stringify(__uiHost.evalAllPanelPos())") {
        Ok(j) => j,
        Err(_) => return,
    };
    let Ok(map) = serde_json::from_str::<HashMap<String, serde_json::Value>>(&json) else {
        return;
    };
    if map.is_empty() {
        return;
    }
    for node in snapshot.iter_mut() {
        let (id, options) = match node {
            UiNode::Window { id, options, .. } => (id, options),
            UiNode::Division { id, options, .. } => (id, options),
            _ => continue,
        };
        let Some(res) = map.get(id) else {
            continue;
        };
        let Some(obj) = options.as_object_mut() else {
            continue;
        };
        let Some(panel) = obj.get_mut("panel").and_then(|p| p.as_object_mut()) else {
            continue;
        };
        for key in ["x", "y"] {
            if let Some(v) = res.get(key).and_then(|v| v.as_f64()) {
                panel.insert(key.into(), num_json(v));
            }
        }
    }
}

/// A per-area outline style parsed from a container-view's `area` option
/// entry. Every field is required: the named area to draw plus its outline
/// line color, body fill color, and outline thickness.
struct AreaStyle {
    name: String,
    color: [f64; 4],
    body_color: [f64; 4],
    thickness: f64,
}

/// Read an `rgba` JSON array `[r, g, b, a]` into a `[f64; 4]`, defaulting any
/// missing/non-numeric component to 1.0.
fn rgba(v: Option<&serde_json::Value>) -> [f64; 4] {
    let mut out = [1.0f64; 4];
    if let Some(arr) = v.and_then(|x| x.as_array()) {
        for (i, c) in arr.iter().take(4).enumerate() {
            if let Some(n) = c.as_f64() {
                out[i] = n;
            }
        }
    }
    out
}

/// Re-resolve every container-view item's geometry (x/y/width/height) from
/// its entity's container position, so the id-diff sees live moves as updates
/// and the C# `ApplyWindow` re-positions the panel. A view node carries
/// `options.group`, `options.viewWidth`, `options.viewHeight`; each item
/// child carries `options.entity` (stamped by the JS expansion). The cell
/// size is `view / group size`, and the item sits at
/// `(getX * cellW, getY * cellH)` with span `(getSpanX * cellW, getSpanY * cellH)`.
fn resolve_group_view_positions(snapshot: &mut [UiNode]) {
    let entities = crate::state::entity_map().lock().unwrap();
    let mut views: Vec<
        (f64, f64, bool, Vec<String>, Vec<AreaStyle>),
    > = Vec::new();
    for node in snapshot.iter() {
        // A container view is a division (it must live under a window); the
        // window arm is kept for safety. Both carry options + children.
        let (UiNode::Window { options, children, .. }
            | UiNode::Division { options, children, .. }) =
            node else
        {
            continue;
        };
        let Some(opts_obj) = options.as_object() else {
            continue;
        };
        let Some(cid) = opts_obj.get("group").and_then(|c| c.as_str()) else {
            continue;
        };
        let Some(view_w) = opts_obj.get("viewWidth").and_then(|n| n.as_f64()) else {
            continue;
        };
        let Some(view_h) = opts_obj.get("viewHeight").and_then(|n| n.as_f64()) else {
            continue;
        };
        let Some(group) = entities.get(cid) else { continue };
        let (Some(sx), Some(sy)) = (group.number("sizeX"), group.number("sizeY")) else { continue };
        if sx <= 0.0 || sy <= 0.0 { continue; }
        let center = group.string_map.get("alignment").is_some_and(|a| a == "center");
        // `area` (optional) selects which of each entity's named areas the
        // outline renders and the outline style for each. It is an array of
        // entries, every field required:
        //   { name, color: [r,g,b,a], bodyColor: [r,g,b,a], thickness: number }
        // When omitted, the entity's first declared area (id ascending) is
        // drawn with the renderer's default red/green/thickness.
        let mut area_styles: Vec<AreaStyle> = Vec::new();
        if let Some(arr) = opts_obj.get("area").and_then(|a| a.as_array()) {
            for entry in arr {
                let Some(obj) = entry.as_object() else {
                    continue;
                };
                let Some(name) = obj.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let color = rgba(obj.get("color"));
                let body_color = rgba(obj.get("bodyColor"));
                let thickness = obj.get("thickness").and_then(|v| v.as_f64()).unwrap_or(0.0);
                area_styles.push(AreaStyle {
                    name: name.to_string(),
                    color,
                    body_color,
                    thickness,
                });
            }
        }
        views.push((
            view_w / sx,
            view_h / sy,
            center,
            children.clone(),
            area_styles,
        ));
    }

    // Second pass (mutable): index snapshot positions by id (owned keys),
    // then write each item's cell geometry via `get_mut(position)`.
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, node) in snapshot.iter().enumerate() {
        index.insert(node.id().to_string(), i);
    }

    for (cell_w, cell_h, center, children, area_styles) in views {
        for child_id in children {
            let Some(pos) = index.get(child_id.as_str()).copied() else {
                continue;
            };
            let Some(item) = snapshot.get_mut(pos) else {
                continue;
            };
            let UiNode::Window { options: item_opts, .. } = item else {
                continue;
            };
            let Some(item_obj) = item_opts.as_object_mut() else {
                continue;
            };
            let Some(entity) = item_obj.get("entity").and_then(|e| e.as_str())
                .map(|s| s.to_string())
            else {
                continue;
            };
            let Some(member) = entities.get(&entity) else { continue };
            let (world_x, world_y) = member.position();
            let span_x = member.number("spanX").unwrap_or(1.0).max(1.0) * cell_w;
            let span_y = member.number("spanY").unwrap_or(1.0).max(1.0) * cell_h;
            // With `alignment: "center"`, the marker is centered on the span
            // midpoint: the declared (x, y) is the top-left, so shift the
            // marker by half its span. Otherwise (the "top-left" default), the
            // marker pins its top-left corner to (x, y).
            let (ox, oy) = if center {
                (span_x / 2.0, span_y / 2.0)
            } else {
                (0.0, 0.0)
            };
            let x = world_x * cell_w - ox;
            let y = world_y * cell_h - oy;
            // Position/size/area live in `options.panel` (the canonical node
            // shape); `entity` stays top-level metadata on the item.
            if !item_obj.contains_key("panel") {
                item_obj.insert("panel".into(), serde_json::json!({}));
            }
            let panel = item_obj.get_mut("panel").unwrap().as_object_mut().unwrap();
            panel.insert("x".into(), num_json(x));
            panel.insert("y".into(), num_json(y));
            panel.insert("width".into(), num_json(span_x));
            panel.insert("height".into(), num_json(span_y));
            // Stamp the entity's area polygons into the item's `panel` options
            // so the C# renderer can draw them over the sprite. Each polygon is
            // in view-local logical units (same space as x/y/width/height): the
            // entity's world position is (getX, getY), so view-local is
            // (getX * cell_w, getY * cell_h) relative to the view origin. The
            // view's `area` selects which named areas to draw and the outline
            // style for each (first declared area with defaults when omitted).
            stamp_area_outline(
                panel,
                member,
                world_x,
                world_y,
                cell_w,
                cell_h,
                ox,
                oy,
                &area_styles,
            );
        }
    }
}

/// Resolve sparse signed track IDs in ascending order; missing IDs occupy no
/// space. An absent start has zero extent at its insertion offset.
fn resolve_track_view_geometry_v2(snapshot: &mut Vec<UiNode>) {
    fn tracks(axis: &serde_json::Value, entity: &crate::state::Entity, fallback: f64) -> Vec<(i64, f64, String)> {
        let mut result = Vec::new();
        for index in axis["keys"].as_array().into_iter().flatten().filter_map(|v| v.as_i64()) {
            let entry = &axis["entries"][index.to_string()];
            let length = &entry["length"];
            let value = if let Some(v) = length.get("const").and_then(|v| v.as_f64()) { Some(v) }
                else if let Some(k) = length.get("key").and_then(|v| v.as_str()) { entity.number(k) }
                else if length.is_null() { Some(fallback) } else { None };
            let Some(value) = value else { continue };
            let value = entry.get("lengthOverride").and_then(|v| v.as_f64()).unwrap_or(value);
            let name = &entry["name"];
            let label = name.get("const").and_then(|v| v.as_str())
                .or_else(|| name.get("key").and_then(|v| v.as_str()).and_then(|k| entity.string_map.get(k).map(String::as_str)))
                .or_else(|| name.get("fallback").and_then(|v| v.as_str()))
                .map(str::to_owned).unwrap_or_else(|| index.to_string());
            result.push((index, value, label));
        }
        result.sort_by_key(|t| t.0);
        result
    }
    fn rect(axis: &[(i64, f64, String)], start: i64, span: i64) -> (f64, f64) {
        let offset = axis.iter().filter(|t| t.0 < start).map(|t| t.1).sum();
        if !axis.iter().any(|t| t.0 == start) || span <= 0 { return (offset, 0.0); }
        let end = start.saturating_add(span - 1);
        (offset, axis.iter().filter(|t| t.0 >= start && t.0 <= end).map(|t| t.1).sum())
    }
    let entities = crate::state::entity_map().lock().unwrap();
    let views: Vec<_> = snapshot.iter().filter_map(|n| match n {
        UiNode::Window { id, options, children } | UiNode::Division { id, options, children } => options.get("trackView").map(|v| (id.clone(), options.clone(), v.clone(), children.clone())),
        _ => None,
    }).collect();
    let mut added = Vec::new();
    for (view, options, config, children) in views {
        let fallback = options.get("defaultTrackLength").or_else(|| config.get("defaultTrackLength")).and_then(|v| v.as_f64()).unwrap_or(40.0);
        let size = options.get("headerLength").or_else(|| config.get("headerLength")).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let offset_x = if config.get("rows").is_some_and(|v| !v.is_null()) { size } else { 0.0 };
        let offset_y = if config.get("columns").is_some_and(|v| !v.is_null()) { size } else { 0.0 };
        let mut columns = std::collections::BTreeMap::new();
        let mut rows = std::collections::BTreeMap::new();
        let default_entity = crate::state::Entity::default();
        let track_entity = children.iter().filter_map(|id| snapshot.iter().find(|n| n.id() == id)).find_map(|n| match n { UiNode::Window { options, .. } => options.get("entity").and_then(|v| v.as_str()).and_then(|id| entities.get(id)), _ => None }).unwrap_or(&default_entity);
        for child in &children {
            let Some(UiNode::Window { options, .. }) = snapshot.iter_mut().find(|n| n.id() == child) else { continue };
            if options.get("trackPos").is_none() { continue; }
            let entity = if let Some(id) = options.get("entity").and_then(|v| v.as_str()) {
                let Some(entity) = entities.get(id) else { continue }; entity
            } else { track_entity };
            let number = |key: &str, default: f64| {
                let binding = &options["trackPos"][key];
                binding.get("key").and_then(|v| v.as_str()).and_then(|k| entity.number(k))
                    .or_else(|| binding.get("fallback").and_then(|v| v.as_f64())).unwrap_or(default).floor() as i64
            };
            let axis = |key: &str, start: i64, span: i64, union: &mut std::collections::BTreeMap<i64, (f64, String)>| {
                let Some(def) = config.get(key).filter(|v| !v.is_null()) else { return (start as f64, span as f64) };
                let present = tracks(def, entity, fallback);
                let result = rect(&present, start, span);
                for (index, size, name) in present { union.entry(index).or_insert((size, name)); }
                result
            };
            let (cx, cy, sx, sy) = (number("x", 0.0), number("y", 0.0), number("spanX", 1.0), number("spanY", 1.0));
            let (x, w) = axis("columns", cx, sx, &mut columns);
            let (y, h) = axis("rows", cy, sy, &mut rows);
            if let Some(obj) = options.as_object_mut() {
                let panel = obj.entry("panel").or_insert_with(|| serde_json::json!({}));
                if let Some(p) = panel.as_object_mut() { for (k, v) in [("x", x + offset_x), ("y", y + offset_y), ("width", w), ("height", h)] { p.insert(k.into(), num_json(v)); } }
            }
        }
        let columns: Vec<_> = columns.into_iter().map(|(i,(s,n))| (i,s,n)).collect();
        let rows: Vec<_> = rows.into_iter().map(|(i,(s,n))| (i,s,n)).collect();
        // Export the same union and leading insets used for item geometry.
        if let Some(UiNode::Window { options, .. } | UiNode::Division { options, .. }) = snapshot.iter_mut().find(|n| n.id() == view) {
            if let Some(obj) = options.as_object_mut() {
                obj.insert("resolvedTrackAxes".into(), serde_json::json!({
                    "columns": columns.iter().map(|(i, s, _)| (i, s)).collect::<Vec<_>>(),
                    "rows": rows.iter().map(|(i, s, _)| (i, s)).collect::<Vec<_>>(),
                    "offsetX": offset_x, "offsetY": offset_y
                }));
            }
        }
        for child in &children {
            let Some(UiNode::Window { id, options, children }) = snapshot.iter_mut().find(|n| n.id() == child) else { continue };
            let Some(header) = options.get("trackViewHeader") else { continue };
            if header.get("view").and_then(|v| v.as_str()) != Some(&view) { continue; }
            let Some(index) = header.get("index").and_then(|v| v.as_i64()) else { continue };
            let (axis, key, top) = match header.get("axis").and_then(|v| v.as_str()) { Some("column") => (&columns, "columns", true), Some("row") => (&rows, "rows", false), _ => continue };
            let (offset, length) = rect(axis, index, 1);
            let present = axis.iter().find(|t| t.0 == index);
            let label = config[key]["entries"][index.to_string()]["nameOverride"].as_str()
                .or_else(|| header.get("labelOverride").and_then(|v| v.as_str()))
                .or_else(|| present.map(|t| t.2.as_str()))
                .map(str::to_owned).unwrap_or_else(|| index.to_string());
            let (x, y, w, h) = if present.is_none() { (0.0, 0.0, 0.0, 0.0) } else if top { (offset_x + offset, 0.0, length, size) } else { (0.0, offset_y + offset, size, length) };
            if let Some(panel) = options.get_mut("panel").and_then(|v| v.as_object_mut()) {
                for (k, v) in [("x", x), ("y", y), ("width", w), ("height", h)] { panel.insert(k.into(), num_json(v)); }
            }
            let text_id = format!("{}:text", id);
            children.push(text_id.clone());
            added.push(UiNode::Text { id: text_id, value: label, font: None, children: vec![] });
        }
    }
    snapshot.extend(added);
}

/// Add transient, stable-id background nodes after JS expansion. They are not
/// registered in the host, so its reset/marker restoration remains unchanged.
fn add_empty_group_cells(snapshot: &mut Vec<UiNode>) {
    let entities = crate::state::entity_map().lock().unwrap();
    let mut added = Vec::new();
    for node in snapshot.iter_mut() {
        let (id, options, children) = match node {
            UiNode::Window { id, options, children } | UiNode::Division { id, options, children } => (id, options, children),
            _ => continue,
        };
        let Some(texture) = options.get("emptyCell").cloned() else { continue };
        let Some(group) = options.get("group").and_then(|v| v.as_str()).and_then(|id| entities.get(id)) else { continue };
        let (Some(sx), Some(sy), Some(w), Some(h)) = (group.number("sizeX"), group.number("sizeY"), options.get("viewWidth").and_then(|v| v.as_f64()), options.get("viewHeight").and_then(|v| v.as_f64())) else { continue };
        // A grid has integral, positive dimensions; avoid unbounded allocations.
        if !sx.is_finite() || !sy.is_finite() || sx < 1.0 || sy < 1.0 || sx.fract() != 0.0 || sy.fract() != 0.0 || sx * sy > 1_000_000.0 { continue; }
        let (nx, ny) = (sx as usize, sy as usize);
        let (cw, ch) = (w / sx, h / sy);
        let center = group.string_map.get("alignment").is_some_and(|a| a == "center");
        let mut occupied = vec![false; nx * ny];
        if let Some(members) = options.get("emptyCellMembers").and_then(|v| v.as_array()) {
            for member in members.iter().filter_map(|v| v.as_str()).filter_map(|id| entities.get(id)) {
                let (x, y) = member.position();
                let (sw, sh) = (member.number("spanX").unwrap_or(1.0).max(1.0), member.number("spanY").unwrap_or(1.0).max(1.0));
                let (left, top) = if center { (x - sw / 2.0, y - sh / 2.0) } else { (x, y) };
                if !left.is_finite() || !top.is_finite() || !sw.is_finite() || !sh.is_finite() { continue; }
                let (x0, y0) = (left.floor().max(0.0).min(sx) as usize, top.floor().max(0.0).min(sy) as usize);
                let (x1, y1) = ((left + sw).ceil().max(0.0).min(sx) as usize, (top + sh).ceil().max(0.0).min(sy) as usize);
                for cy in y0..y1 { for cx in x0..x1 { occupied[cy * nx + cx] = true; } }
            }
        }
        let mut tile_ids = Vec::new();
        for cy in 0..ny { for cx in 0..nx {
            if occupied[cy * nx + cx] { continue; }
            let tile_id = format!("$$groupViewEmpty:{}:{}:{}:{}", id.len(), id, cx, cy);
            let mut background = texture.clone();
            if let Some(obj) = background.as_object_mut() {
                obj.insert("fill".into(), serde_json::json!({"width":"stretch","height":"stretch","keepAspectRatio":false}));
            }
            added.push(UiNode::Window { id: tile_id.clone(), options: serde_json::json!({"containerView": true, "panel": {"x": cx as f64 * cw, "y": cy as f64 * ch, "width": cw, "height": ch, "background": background}}), children: vec![] });
            tile_ids.push(tile_id);
        }}
        tile_ids.append(children);
        *children = tile_ids;
    }
    snapshot.extend(added);
}

/// Stamp the entity's declared areas (translated to view-local logical units)
/// into the item's `options.panel.areaOutline`. `area_styles` selects which named
/// areas to draw and the outline style for each (every field required on each
/// entry). When `area_styles` is empty (the view omitted `area`), the
/// entity's first declared area (id ascending) is drawn with the renderer's
/// default red/green/thickness. The result is a list of polygons, each with
/// its own `points`, `color`, `bodyColor` and `thickness`:
///   { polygons: [ { points, color, bodyColor, thickness }, ... ] }
/// An entity with no matching area gets a 1x1 pixel/rectangle fallback polygon
/// at its view-local position. `cell_w`/`cell_h` are the per-unit view scale;
/// `ox`/`oy` are the alignment offsets already applied to x/y so each polygon
/// tracks the marker.
fn stamp_area_outline(
    panel: &mut serde_json::Map<String, serde_json::Value>,
    entity: &crate::state::Entity,
    ent_x: f64,
    ent_y: f64,
    cell_w: f64,
    cell_h: f64,
    ox: f64,
    oy: f64,
    area_styles: &[AreaStyle],
) {
    // The entity's view-local top-left (matches the x/y stamp above).
    let vx = ent_x * cell_w - ox;
    let vy = ent_y * cell_h - oy;

    // The per-area styles to render (owned names so the borrow of
    // `area_styles` ends before the mutable `panel` writes below). When the
    // view omitted `area`, draw the entity's first declared area (id
    // ascending) with default styling.
    let styled: Vec<(String, [f64; 4], [f64; 4], f64)> = if area_styles.is_empty() {
        let first = entity.polygons.keys().next().cloned();
        match first {
            Some(name) => vec![(name, [1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0], 2.0)],
            None => Vec::new(),
        }
    } else {
        area_styles
            .iter()
            .map(|s| (s.name.clone(), s.color, s.body_color, s.thickness))
            .collect()
    };

    let fallback_points = || {
        // No area: a 1x1 pixel/rectangle fallback at the view-local origin.
        vec![
            serde_json::json!([vx, vy]),
            serde_json::json!([vx + 1.0, vy]),
            serde_json::json!([vx + 1.0, vy + 1.0]),
            serde_json::json!([vx, vy + 1.0]),
        ]
    };

    let mut polys: Vec<serde_json::Value> = Vec::new();
    for (name, color, body_color, thickness) in &styled {
        let points = match entity.polygons.get(name) {
            Some(poly) => poly
                .into_iter()
                .map(|(px, py)| {
                    serde_json::json!([
                        (px * cell_w + vx) as f64,
                        (py * cell_h + vy) as f64,
                    ])
                })
                .collect(),
            None => fallback_points(),
        };
        polys.push(serde_json::json!({
            "points": points,
            "color": [color[0], color[1], color[2], color[3]],
            "bodyColor": [body_color[0], body_color[1], body_color[2], body_color[3]],
            "thickness": thickness,
        }));
    }

    if polys.is_empty() {
        // The entity declares no areas at all: a single 1x1 fallback polygon.
        polys.push(serde_json::json!({
            "points": fallback_points(),
            "color": [1.0, 0.0, 0.0, 1.0],
            "bodyColor": [0.0, 1.0, 0.0, 1.0],
            "thickness": 2.0,
        }));
    }

    let outline = serde_json::json!({ "polygons": polys });
    panel.insert("areaOutline".into(), outline);
}

/// Merge a container row's per-entity position maps (getX/getY/getSpanX/
/// getSpanY, each `entityId -> number`) into one `entityId -> { x, y, spanX,
/// spanY }` map, layered over any earlier row for the same container id.
fn num_json(n: f64) -> serde_json::Value {
    serde_json::Number::from_f64(n)
        .map(serde_json::Value::Number)
        .unwrap_or(serde_json::Value::Null)
}

fn node_children_ids(n: &UiNode) -> &[String] {
    match n {
        UiNode::Division { children, .. }
        | UiNode::Text { children, .. }
        | UiNode::Field { children, .. }
        | UiNode::Window { children, .. }
        | UiNode::Screen { children, .. }
        | UiNode::Image { children, .. }
        | UiNode::Progress { children, .. } => children,
    }
}

/// A top-level surface is a window or a screen; a node enters the view only
/// when it is a surface or reachable from one through `children`. Standalone
/// nodes (and their subtrees) register but never reach the store.
fn visible_nodes(snapshot: &[UiNode]) -> Vec<UiNode> {
    let children_of: HashMap<&str, &[String]> = snapshot
        .iter()
        .map(|n| (n.id(), node_children_ids(n)))
        .collect();
    let mut keep: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut stack: Vec<&str> = snapshot
        .iter()
        .filter(|n| matches!(n, UiNode::Window { .. } | UiNode::Screen { .. }))
        .map(|n| n.id())
        .collect();
    while let Some(id) = stack.pop() {
        if !keep.insert(id) {
            continue;
        }
        if let Some(children) = children_of.get(id) {
            for c in *children {
                stack.push(c);
            }
        }
    }
    snapshot.iter().filter(|n| keep.contains(n.id())).cloned().collect()
}

fn apply_diff(snapshot: &[UiNode]) -> Result<()> {
    let mut store = ui_nodes().lock().unwrap();
    let mut ops: Vec<UiDeltaOp> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for node in snapshot.iter() {
        seen.insert(node.id().to_string());
        match store.iter_mut().find(|n| n.id() == node.id()) {
            Some(existing) => {
                if existing != node {
                    *existing = node.clone();
                    ops.push(UiDeltaOp::Update { node: node.clone() });
                }
            }
            None => {
                store.push(node.clone());
                ops.push(UiDeltaOp::Add { node: node.clone() });
            }
        }
    }
    store.retain(|n| seen.contains(n.id()));
    let removed: Vec<String> = prev_store_ids().lock().unwrap().iter()
        .filter(|id| !seen.contains(id.as_str()))
        .cloned()
        .collect();
    for id in removed {
        ops.push(UiDeltaOp::Remove { id });
    }
    *prev_store_ids().lock().unwrap() =
        store.iter().map(|n| n.id().to_string()).collect();

    if !ops.is_empty() {
        *ui_delta().lock().unwrap() = Some(UiDelta { ops });
        ui_dirty().store(true, Ordering::SeqCst);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Fetch API (consumed by the FFI seam)
// ---------------------------------------------------------------------------

/// Full UI tree as JSON: `{"nodes":[...],"moduleOwners":{...},
/// "animations":{...}}`. Animations are the module-registered animation
/// definitions (name -> {frames:[{sprite}], ...}) that object backgrounds
/// reference by name.
pub fn fetch_ui_state_json() -> String {
    let nodes = ui_nodes().lock().unwrap().clone();
    let owners = module_owners().lock().unwrap().clone();
    let animations = animations().lock().unwrap().clone();
    serde_json::json!({ "nodes": nodes, "moduleOwners": owners,
        "animations": animations })
        .to_string()
}

/// Pending delta as JSON, if any (does not clear the dirty flag).
pub fn fetch_ui_delta_json() -> Option<String> {
    ui_delta().lock().unwrap()
        .as_ref()
        .map(|d| serde_json::to_string(d).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    // All UI state is process-global; serialize via the shared state lock.
    fn lock() -> std::sync::MutexGuard<'static, ()> {
        crate::state::test_lock()
    }

    fn node_json(json: &str) -> UiNode {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn track_view_droppable_is_prepared_in_snapshot() {
        let _guard = lock();
        crate::state::clear_state();
        install_module(r#"export default ({ui}) => {
          const font = ui.setFont({file:'f.ttf'});
          const ch = ui.dragAndDropChannel({name:'probe',onDrop:()=>{},feedback:{onDrag:{text:{value:'a',font}},onHover:{text:{value:'b',font}}}});
          ui.window('host',{panel:{width:100,height:100}},[ui.trackView('tv',{panel:{width:100,height:100,droppable:ch.droppable()}},()=>[])]);
        };"#);
        tick();
        let state: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let view = state["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "tv").unwrap();
        let drop = &view["options"]["panel"]["droppable"];
        assert_eq!(view["kind"], "division");
        assert_eq!(drop["accepts"], serde_json::json!(["probe"]));
        assert_eq!(drop["onDrop"], "__jsHandler");
        assert_eq!(drop["feedback"]["onHover"]["text"]["font"]["file"], "f.ttf");
    }

    #[test]
    fn track_view_module_expands_and_attaches_headers() {
        let _guard = lock();
        crate::state::clear_state();
        set_entity_number("member", "x", -1.0);
        install_module(r#"export default ({ui}) => {
          ui.window('host', {panel:{width:100,height:100}}, [ui.trackView('tv', {panel:{width:100,height:100},
            trackView:{columns:e=>({'-1':{length:30,name:'Old'}}), rows:e=>({'0':25}),
            headerLength:10,headerBackground:'item.png'}}, ctx => [ctx.add('member', {x:e=>e.number_map.get('x').orElse(0), y:e=>0})])]);
        };"#);
        tick();
        let state: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let nodes = state["nodes"].as_array().unwrap();
        let view = nodes.iter().find(|n| n["id"] == "tv").unwrap();
        assert_eq!(view["kind"], "division");
        assert!(view["children"].as_array().unwrap().iter().any(|id| id == "tv:item:member"));
        assert!(view["children"].as_array().unwrap().iter().any(|id| id == "$$trackViewHeader:tv:top:-1"));
        assert_eq!(nodes.iter().find(|n| n["id"] == "tv:item:member").unwrap()["options"]["panel"]["width"], 30.0);
        tick();
        let state: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        assert!(state["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "$$trackViewHeader:tv:top:-1"));
    }

    fn host_header(nodes: &mut Vec<UiNode>, view: &str, axis: &str, index: i64, label: Option<&str>) {
        let edge = if axis == "column" { "top" } else { "left" };
        let id = format!("$$trackViewHeader:{view}:{edge}:{index}");
        let mut header = serde_json::json!({"view":view,"axis":axis,"index":index,"resize":false});
        if let Some(label) = label { header["labelOverride"] = label.into(); }
        let node = node_json(&serde_json::json!({"kind":"window","id":id,"options":{"panel":{"background":"bg.png"},"trackViewHeader":header},"children":[]}).to_string());
        if let UiNode::Window { children, .. } = &mut nodes[0] { children.push(id); }
        nodes.push(node);
    }

    #[test]
    fn track_geometry_sparse_headers_and_stable_nodes() {
        let _guard = lock();
        crate::state::clear_state();
        {
            let mut entities = crate::state::entity_map().lock().unwrap();
            let a = crate::state::ensure_entity(&mut entities, "a");
            a.number_map.extend([("a".into(), 10.0), ("common".into(), 20.0), ("x".into(), -2.1)]);
            a.string_map.insert("label".into(), "first".into());
            let b = crate::state::ensure_entity(&mut entities, "b");
            b.number_map.extend([("common".into(), 50.0), ("b".into(), 30.0)]);
        }
        let view = node_json(r#"{"kind":"window","id":"tv","options":{"panel":{"width":200,"height":100},"trackView":{"columns":{"keys":[-2,0,3],"entries":{"-2":{"length":{"key":"a","fallback":99}},"0":{"length":{"key":"common","fallback":99},"name":{"key":"label","fallback":"fallback"}},"3":{"length":{"key":"b","fallback":99}}}},"rows":{"keys":[-1,1],"entries":{"-1":{"length":{"const":15}},"1":{"length":{"const":25}}}},"headerLength":5}},"children":["a-item","b-item"]}"#);
        let a = node_json(r#"{"kind":"window","id":"a-item","options":{"entity":"a","trackPos":{"x":{"key":"x","fallback":-2},"y":{"fallback":-1},"spanX":{"fallback":5}},"panel":{}},"children":[]}"#);
        let b = node_json(r#"{"kind":"window","id":"b-item","options":{"entity":"b","trackPos":{"x":{"fallback":0},"y":{"fallback":1},"spanX":{"fallback":4}},"panel":{}},"children":[]}"#);
        let build = |v: UiNode| { let mut nodes = vec![v, a.clone(), b.clone()]; host_header(&mut nodes, "tv", "column", 0, None); host_header(&mut nodes, "tv", "row", 1, None); resolve_track_view_geometry_v2(&mut nodes); nodes };
        let panel = |nodes: &Vec<UiNode>, id: &str| -> serde_json::Value { match nodes.iter().find(|n| n.id() == id).unwrap() { UiNode::Window { options, .. } => options["panel"].clone(), _ => panic!() } };
        let first = build(view.clone());
        assert_eq!(panel(&first, "a-item"), serde_json::json!({"x":5.0,"y":5.0,"width":0.0,"height":15.0}));
        assert_eq!(panel(&first, "b-item"), serde_json::json!({"x":5.0,"y":20.0,"width":80.0,"height":25.0}));
        for (edge, index, expected) in [("top",0,serde_json::json!({"x":15.0,"y":0.0,"width":20.0,"height":5.0})), ("left",1,serde_json::json!({"x":0.0,"y":20.0,"width":5.0,"height":25.0}))] {
            let mut actual = panel(&first, &format!("$$trackViewHeader:tv:{edge}:{index}")); actual.as_object_mut().unwrap().remove("background"); assert_eq!(actual, expected);
        }
        assert!(first.iter().any(|n| matches!(n, UiNode::Text { id, value, .. } if id == "$$trackViewHeader:tv:top:0:text" && value == "first")));
        assert_eq!(first, build(view.clone()));
        { let mut entities = crate::state::entity_map().lock().unwrap(); entities.get_mut("a").unwrap().number_map.insert("x".into(), -2.0); }
        assert_eq!(panel(&build(view.clone()), "a-item")["width"], 30.0);
        let mut logical = view;
        if let UiNode::Window { options, .. } = &mut logical { options["trackView"].as_object_mut().unwrap().remove("columns"); }
        let result = build(logical);
        assert_eq!(panel(&result, "a-item")["x"], 3.0);
        assert_eq!(panel(&result, "a-item")["width"], 5.0);
    }

    #[test]
    fn track_resize_override_preserves_field_presence() {
        let _guard = lock();
        crate::state::clear_state();
        {
            let mut entities = crate::state::entity_map().lock().unwrap();
            crate::state::ensure_entity(&mut entities, "present").number_map.insert("width".into(), 10.0);
            crate::state::ensure_entity(&mut entities, "absent");
        }
        let view = node_json(r#"{"kind":"window","id":"tv","options":{"trackView":{"columns":{"keys":[0],"entries":{"0":{"length":{"key":"width","fallback":99},"lengthOverride":45}}}}},"children":["present-item","absent-item"]}"#);
        let item = |id: &str| node_json(&format!(r#"{{"kind":"window","id":"{id}-item","options":{{"entity":"{id}","trackPos":{{"x":{{"fallback":0}}}},"panel":{{}}}},"children":[]}}"#));
        let mut nodes = vec![view, item("present"), item("absent")];
        resolve_track_view_geometry_v2(&mut nodes);
        for (id, width) in [("present-item", 45.0), ("absent-item", 0.0)] {
            let UiNode::Window { options, .. } = nodes.iter().find(|n| n.id() == id).unwrap() else { panic!() };
            assert_eq!(options["panel"]["width"], width);
        }
    }

    fn track_panel(nodes: &[UiNode], id: &str) -> serde_json::Value {
        let UiNode::Window { options, .. } = nodes.iter().find(|n| n.id() == id).unwrap() else { panic!() };
        options["panel"].clone()
    }

    #[test]
    fn track_empty_cells_geometry_and_background() {
        let _guard = lock();
        crate::state::clear_state();
        let view = node_json(r#"{"kind":"window","id":"tv","options":{"trackView":{"columns":{"keys":[-1,0],"entries":{"-1":{"length":{"const":10}},"0":{"length":{"const":20}}}},"rows":{"keys":[0,1],"entries":{"0":{"length":{"const":5}},"1":{"length":{"const":15}}}},"headerLength":3}},"children":["$$trackViewEmpty:tv:-1:1"]}"#);
        let cell = node_json(r#"{"kind":"window","id":"$$trackViewEmpty:tv:-1:1","options":{"trackPos":{"x":{"fallback":-1},"y":{"fallback":1}},"panel":{"background":{"animation":"special"}}},"children":[]}"#);
        let mut nodes = vec![view, cell];
        resolve_track_view_geometry_v2(&mut nodes);
        let p = track_panel(&nodes, "$$trackViewEmpty:tv:-1:1");
        assert_eq!((p["x"].as_f64(), p["y"].as_f64(), p["width"].as_f64(), p["height"].as_f64()), (Some(3.0), Some(8.0), Some(10.0), Some(15.0)));
        assert_eq!(p["background"]["animation"], "special");
    }

    #[test]
    fn track_lengths_drive_item_geometry() {
        let _guard = lock();
        crate::state::clear_state();
        set_entity_number("lengths-entity", "unused", 0.0);
        let view = node_json(r#"{"kind":"window","id":"lengths-view","options":{"trackView":{"columns":{"keys":[0,1,2],"entries":{"0":{"length":{"const":10}},"1":{"length":{"const":20}},"2":{"length":{"const":30}}}},"rows":{"keys":[0,1],"entries":{"0":{"length":{"const":5}},"1":{"length":{"const":15}}}}}},"children":["lengths-wide","lengths-offset"]}"#);
        let wide = node_json(r#"{"kind":"window","id":"lengths-wide","options":{"entity":"lengths-entity","trackPos":{"spanX":{"fallback":3},"spanY":{"fallback":2}},"panel":{}},"children":[]}"#);
        let offset = node_json(r#"{"kind":"window","id":"lengths-offset","options":{"entity":"lengths-entity","trackPos":{"x":{"fallback":1},"y":{"fallback":1}},"panel":{}},"children":[]}"#);
        let mut nodes = vec![view, wide, offset];
        resolve_track_view_geometry_v2(&mut nodes);
        assert_eq!(track_panel(&nodes, "lengths-wide"), serde_json::json!({"x":0.0,"y":0.0,"width":60.0,"height":20.0}));
        assert_eq!(track_panel(&nodes, "lengths-offset"), serde_json::json!({"x":10.0,"y":5.0,"width":20.0,"height":15.0}));
    }

    #[test]
    fn default_track_length_fallback_chain() {
        let _guard = lock();
        crate::state::clear_state();
        set_entity_number("fallback-entity", "unused", 0.0);
        for (default, entry, expected) in [(serde_json::Value::Null, serde_json::json!({}), 40.0), (serde_json::json!(7), serde_json::json!({}), 7.0), (serde_json::json!(7), serde_json::json!({"length":{"const":12}}), 12.0)] {
            let mut view = node_json(r#"{"kind":"window","id":"fallback-view","options":{"trackView":{"columns":{"keys":[0],"entries":{}}}},"children":["fallback-item"]}"#);
            if let UiNode::Window { options, .. } = &mut view {
                options["trackView"]["columns"]["entries"]["0"] = entry;
                if !default.is_null() { options["trackView"]["defaultTrackLength"] = default; }
            }
            let item = node_json(r#"{"kind":"window","id":"fallback-item","options":{"entity":"fallback-entity","trackPos":{},"panel":{}},"children":[]}"#);
            let mut nodes = vec![view, item];
            resolve_track_view_geometry_v2(&mut nodes);
            assert_eq!(track_panel(&nodes, "fallback-item")["width"], expected);
        }
    }

    #[test]
    fn header_length_is_cross_dimension_track_length_is_main() {
        let _guard = lock();
        crate::state::clear_state();
        set_entity_number("header-entity", "unused", 0.0);
        let view = node_json(r#"{"kind":"window","id":"header-view","options":{"trackView":{"columns":{"keys":[0,1],"entries":{"0":{"length":{"const":50}},"1":{"length":{"const":80}}}},"rows":{"keys":[0,1],"entries":{"0":{"length":{"const":40}},"1":{"length":{"const":60}}}},"headerLength":30}},"children":["header-item"]}"#);
        let item = node_json(r#"{"kind":"window","id":"header-item","options":{"entity":"header-entity","trackPos":{},"panel":{}},"children":[]}"#);
        let mut nodes = vec![view, item];
        for axis in ["column", "row"] { for index in 0..2 { host_header(&mut nodes, "header-view", axis, index, None); } }
        resolve_track_view_geometry_v2(&mut nodes);
        assert_eq!(track_panel(&nodes, "header-item"), serde_json::json!({"x":30.0,"y":30.0,"width":50.0,"height":40.0}));
        let UiNode::Window { options, .. } = &nodes[0] else { panic!() };
        assert_eq!(options["resolvedTrackAxes"]["offsetX"], 30.0);
        assert_eq!(options["resolvedTrackAxes"]["offsetY"], 30.0);
        assert!(options["resolvedTrackAxes"].get("insetRight").is_none());
        assert!(options["resolvedTrackAxes"].get("insetBottom").is_none());
        for (id, expected) in [("top:0", serde_json::json!({"x":30.0,"y":0.0,"width":50.0,"height":30.0})), ("top:1", serde_json::json!({"x":80.0,"y":0.0,"width":80.0,"height":30.0})), ("left:0", serde_json::json!({"x":0.0,"y":30.0,"width":30.0,"height":40.0})), ("left:1", serde_json::json!({"x":0.0,"y":70.0,"width":30.0,"height":60.0}))] {
            let mut actual = track_panel(&nodes, &format!("$$trackViewHeader:header-view:{id}")); actual.as_object_mut().unwrap().remove("background"); assert_eq!(actual, expected);
        }
    }

    #[test]
    fn host_header_label_priority_and_missing_track() {
        let _guard = lock();
        crate::state::clear_state();
        set_entity_number("labels-entity", "unused", 0.0);
        let view = node_json(r#"{"kind":"window","id":"labels","options":{"trackView":{"headerLength":7,"columns":{"keys":[0,1,2,3,4],"entries":{"0":{"length":{"const":10},"name":{"const":"track"},"nameOverride":"renamed"},"1":{"length":{"const":10},"name":{"const":"track"}},"2":{"length":{"const":10},"name":{"const":"track"}},"3":{"length":{"const":10}},"4":{"length":{"key":"missing"}}}}}},"children":["labels-item"]}"#);
        let item = node_json(r#"{"kind":"window","id":"labels-item","options":{"entity":"labels-entity","trackPos":{},"panel":{}},"children":[]}"#);
        let mut nodes = vec![view, item];
        for (index, label) in [(0, Some("override")), (1, Some("override")), (2, None), (3, None), (4, None)] {
            host_header(&mut nodes, "labels", "column", index, label);
        }
        resolve_track_view_geometry_v2(&mut nodes);
        for (index, expected) in [(0, "renamed"), (1, "override"), (2, "track"), (3, "3"), (4, "4")] {
            let id = format!("$$trackViewHeader:labels:top:{index}");
            let UiNode::Window { children, .. } = nodes.iter().find(|n| n.id() == id).unwrap() else { panic!() };
            assert_eq!(children, &vec![format!("{id}:text")]);
            assert!(nodes.iter().any(|n| matches!(n, UiNode::Text { id: text_id, value, .. } if text_id == &format!("{id}:text") && value == expected)));
        }
        let p = track_panel(&nodes, "$$trackViewHeader:labels:top:4");
        for key in ["x", "y", "width", "height"] { assert_eq!(p[key], 0.0); }
    }

    #[test]
    fn length_override_changes_geometry_and_headers() {
        let _guard = lock();
        crate::state::clear_state();
        set_entity_number("override-entity", "width", 10.0);
        let mut view = node_json(r#"{"kind":"window","id":"override-view","options":{"trackView":{"columns":{"keys":[0],"entries":{"0":{"length":{"key":"width"}}}},"headerLength":8}},"children":["override-item"]}"#);
        let item = node_json(r#"{"kind":"window","id":"override-item","options":{"entity":"override-entity","trackPos":{},"panel":{}},"children":[]}"#);
        let build = |view: UiNode| { let mut nodes = vec![view, item.clone()]; host_header(&mut nodes, "override-view", "column", 0, None); resolve_track_view_geometry_v2(&mut nodes); nodes };
        let before = build(view.clone());
        assert_eq!(track_panel(&before, "override-item")["width"], 10.0);
        assert_eq!(track_panel(&before, "$$trackViewHeader:override-view:top:0"), serde_json::json!({"background":"bg.png","x":0.0,"y":0.0,"width":10.0,"height":8.0}));
        if let UiNode::Window { options, .. } = &mut view { options["trackView"]["columns"]["entries"]["0"]["lengthOverride"] = serde_json::json!(45); }
        let after = build(view);
        assert_eq!(track_panel(&after, "override-item")["width"], 45.0);
        assert_eq!(track_panel(&after, "$$trackViewHeader:override-view:top:0"), serde_json::json!({"background":"bg.png","x":0.0,"y":0.0,"width":45.0,"height":8.0}));
    }

    #[test]
    fn empty_group_cells_follow_spans_and_order() {
        let _guard = lock();
        {
            let mut entities = crate::state::entity_map().lock().unwrap();
            let group = crate::state::ensure_entity(&mut entities, "empty-test-group");
            group.number_map.extend([("sizeX".into(), 3.0), ("sizeY".into(), 2.0)]);
            let member = crate::state::ensure_entity(&mut entities, "empty-test-member");
            member.number_map.extend([("x".into(), 0.0), ("y".into(), 0.0), ("spanX".into(), 2.0)]);
        }
        let view = node_json(r#"{"kind":"window","id":"empty-test-view","options":{"group":"empty-test-group","viewWidth":300,"viewHeight":100,"emptyCell":{"animation":{"name":"tile"},"fill":{}},"emptyCellMembers":["empty-test-member"]},"children":["member"]}"#);
        let mut snapshot = vec![view.clone()];
        add_empty_group_cells(&mut snapshot);
        assert_eq!(snapshot.len(), 5);
        let UiNode::Window { children, .. } = &snapshot[0] else { panic!() };
        assert_eq!(children.last().unwrap(), "member");
        let UiNode::Window { options, .. } = &snapshot[1] else { panic!() };
        assert_eq!(options["panel"]["x"], 200.0);
        assert_eq!(options["panel"]["y"], 0.0);
        assert_eq!(options["panel"]["width"], 100.0);
        assert_eq!(options["panel"]["height"], 50.0);
        let mut absent = vec![view];
        if let UiNode::Window { options, .. } = &mut absent[0] { options.as_object_mut().unwrap().remove("emptyCell"); }
        let original = absent.clone();
        add_empty_group_cells(&mut absent);
        assert_eq!(absent, original);
    }

    #[test]
    fn empty_group_cells_exact_geometry_and_abi_passthrough() {
        let _guard = lock();
        crate::state::clear_state();
        {
            let mut entities = crate::state::entity_map().lock().unwrap();
            let group = crate::state::ensure_entity(&mut entities, "tile-grid");
            group.number_map.extend([("sizeX".into(), 4.0), ("sizeY".into(), 2.0)]);
            let member = crate::state::ensure_entity(&mut entities, "tile-member");
            member.number_map.extend([("x".into(), 1.0), ("y".into(), 0.0), ("spanX".into(), 2.0), ("spanY".into(), 2.0)]);
        }
        let view = node_json(r#"{"kind":"window","id":"grid","options":{"group":"tile-grid","viewWidth":400,"viewHeight":100,"emptyCell":{"animation":{"name":"tile"}},"emptyCellMembers":["tile-member"]},"children":["member"]}"#);
        let mut snapshot = vec![view.clone()];
        add_empty_group_cells(&mut snapshot);
        let expected = [(0, 0), (3, 0), (0, 1), (3, 1)];
        assert_eq!(snapshot.len(), 5);
        let UiNode::Window { children, .. } = &snapshot[0] else { panic!() };
        let ids: Vec<String> = expected.iter().map(|(x, y)| format!("$$groupViewEmpty:4:grid:{x}:{y}")).collect();
        assert_eq!(&children[..4], ids.as_slice());
        assert_eq!(children[4], "member");
        for (node, ((x, y), id)) in snapshot[1..].iter().zip(expected.iter().zip(&ids)) {
            let UiNode::Window { id: actual, options, .. } = node else { panic!() };
            assert_eq!(actual, id);
            assert_eq!(options["panel"]["x"], (*x as f64) * 100.0);
            assert_eq!(options["panel"]["y"], (*y as f64) * 50.0);
            assert_eq!(options["panel"]["width"], 100.0);
            assert_eq!(options["panel"]["height"], 50.0);
            assert_eq!(options["containerView"], true);
        }
        let slab = abi::build_snapshot(&snapshot, &HashMap::new());
        unsafe {
            let s = &*slab;
            let nodes = std::slice::from_raw_parts(s.nodes, s.node_count as usize);
            assert_eq!(nodes[1].opt.container_view, 1);
            assert_eq!(nodes[1].opt.background.kind, abi::UI_BG_ANIMATION);
            assert_eq!(nodes[1].opt.background.paint.flags, 0);
            abi::free_snapshot(slab);
        }
        let mut absent = vec![view];
        if let UiNode::Window { options, .. } = &mut absent[0] { options.as_object_mut().unwrap().remove("emptyCell"); }
        let original = absent.clone();
        add_empty_group_cells(&mut absent);
        assert_eq!(absent, original);
    }

    #[test]
    fn empty_group_cells_clip_centered_members_and_guard_dimensions() {
        let _guard = lock();
        crate::state::clear_state();
        {
            let mut entities = crate::state::entity_map().lock().unwrap();
            let group = crate::state::ensure_entity(&mut entities, "clip-grid");
            group.number_map.extend([("sizeX".into(), 4.0), ("sizeY".into(), 2.0)]);
            group.string_map.insert("alignment".into(), "center".into());
            let member = crate::state::ensure_entity(&mut entities, "clip-member");
            member.number_map.extend([("x".into(), 0.0), ("y".into(), 1.0), ("spanX".into(), 2.0), ("spanY".into(), 2.0)]);
        }
        let view = node_json(r#"{"kind":"window","id":"clip","options":{"group":"clip-grid","viewWidth":400,"viewHeight":100,"emptyCell":{"animation":{"name":"tile"}},"emptyCellMembers":["clip-member"]},"children":[]}"#);
        let mut snapshot = vec![view.clone()];
        add_empty_group_cells(&mut snapshot);
        let UiNode::Window { children, .. } = &snapshot[0] else { panic!() };
        let expected: Vec<String> = (0..2).flat_map(|y| (1..4).map(move |x| format!("$$groupViewEmpty:4:clip:{x}:{y}"))).collect();
        assert_eq!(children, &expected);
        for (x, y) in [(1001.0, 1001.0), (4.5, 2.0), (0.0, 2.0)] {
            {
                let mut entities = crate::state::entity_map().lock().unwrap();
                let group = entities.get_mut("clip-grid").unwrap();
                group.number_map.insert("sizeX".into(), x);
                group.number_map.insert("sizeY".into(), y);
            }
            let mut guarded = vec![view.clone()];
            add_empty_group_cells(&mut guarded);
            assert_eq!(guarded, vec![view.clone()], "dimensions {x}x{y}");
        }
    }

    /// Install `source` as the module entry in the persistent sim context
    /// (the live UI declaration path).
    fn install_module(source: &str) {
        let mut files = HashMap::new();
        files.insert("index.js".to_string(), source.to_string());
        crate::js_executor::sim_ctx::install(&files).unwrap();
    }

    const SPINE_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.ui.window('spine-win', {}, [
    hostApi.ui.div('spine-div', {}, [
      hostApi.ui.text('spine-text', 'spine')
    ])
  ]);
};
"#;

    #[test]
    fn spine_div_and_text_flow_into_ui_state() {
        let _g = lock();
        crate::state::clear_state();
        install_module(SPINE_MODULE);
        tick();

        let json = fetch_ui_state_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 3);
        let win = nodes.iter().find(|n| n["id"] == "spine-win").unwrap();
        assert_eq!(win["kind"], "window");
        assert_eq!(win["children"][0], "spine-div");
        let div = nodes.iter().find(|n| n["id"] == "spine-div").unwrap();
        assert_eq!(div["kind"], "division");
        assert_eq!(div["children"][0], "spine-text");
        let text = nodes.iter().find(|n| n["id"] == "spine-text").unwrap();
        assert_eq!(text["kind"], "text");
        assert_eq!(text["value"], "spine");

        let delta: serde_json::Value = serde_json::from_str(
            &fetch_ui_delta_json().unwrap()).unwrap();
        let adds: Vec<&str> = delta["ops"].as_array().unwrap().iter()
            .filter(|o| o["op"] == "add")
            .map(|o| o["node"]["id"].as_str().unwrap())
            .collect();
        assert_eq!(adds.len(), 3);
        assert!(adds.contains(&"spine-win"));
        assert!(adds.contains(&"spine-div"));
        assert!(adds.contains(&"spine-text"));
    }

    const STANDALONE_MODULE: &str = r#"
export default (hostApi) => {
  // Standalone nodes: no window reaches them, so they are a no-op (never
  // added to the view), including their subtrees.
  hostApi.ui.text('orphan-text', 'orphan');
  hostApi.ui.div('orphan-div', {}, [
    hostApi.ui.text('orphan-nested', 'x')
  ]);
  // A window and its content make it to the view.
  hostApi.ui.window('real-win', {}, [
    hostApi.ui.text('win-text', 'in')
  ]);
};
"#;

    #[test]
    fn standalone_nodes_are_not_added_to_the_view() {
        let _g = lock();
        crate::state::clear_state();
        install_module(STANDALONE_MODULE);
        tick();

        let v: serde_json::Value =
            serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let ids: Vec<&str> = v["nodes"].as_array().unwrap().iter()
            .map(|n| n["id"].as_str().unwrap()).collect();
        assert!(!ids.contains(&"orphan-text"),
            "standalone text is a no-op: {:?}", ids);
        assert!(!ids.contains(&"orphan-div"),
            "standalone division is a no-op: {:?}", ids);
        assert!(!ids.contains(&"orphan-nested"),
            "subtree of a standalone node is a no-op: {:?}", ids);
        assert!(ids.contains(&"real-win"), "window missing: {:?}", ids);
        assert!(ids.contains(&"win-text"),
            "window content missing: {:?}", ids);
    }

    const SCREEN_MODULE: &str = r#"
export default (hostApi) => {
  const screenOptions = { screen: { background: 'art/screen.png' } };
  const initialWindow = hostApi.ui.window('screen-window', {}, [
    hostApi.ui.text('screen-text', 'game')
  ]);
  hostApi.ui.setScreen(screenOptions, initialWindow);
  for (const [options, second] of [
    [null, initialWindow], [{}, undefined], [{}, null], [{}, []],
    [{}, hostApi.ui.div('not-window', {}, [])], [[], initialWindow]
  ]) {
    let error = '';
    try { hostApi.ui.setScreen(options, second); }
    catch (e) { error = String(e && e.message || e); }
    if (!error.includes('ui:')) throw new Error('expected ui: validation error, got ' + error);
    const nodes = globalThis.__uiHost.snapshot();
    if (!nodes.some(n => n.id === 'screen-window'))
      throw new Error('previous screen removed after failed validation');
  }
  const secondWindow = hostApi.ui.window('second-window', {}, [hostApi.ui.text('second-text', 'again')]);
  hostApi.ui.setScreen(screenOptions, 'second-window');
  const screen = globalThis.__uiHost.snapshot().find(n => n.kind === 'screen');
  if (!screen || !screen.children.includes('second-window'))
    throw new Error('window id string was not hosted by screen');
};
"#;

    #[test]
    fn screen_node_flows_into_ui_state_as_top_level_surface() {
        let _g = lock();
        crate::state::clear_state();
        install_module(SCREEN_MODULE);
        tick();

        let v: serde_json::Value =
            serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        let screen = nodes
            .iter()
            .find(|n| n["kind"] == "screen")
            .expect("screen node missing");
        assert!(screen["id"].as_str().unwrap().starts_with("__ui-screen-"));
        assert_eq!(screen["options"]["screen"]["background"], "art/screen.png");
        assert!(screen["children"].as_array().unwrap().iter().any(|c| c == "second-window"));
        let window = nodes.iter().find(|n| n["id"] == "second-window")
            .expect("screen window missing");
        assert_eq!(window["kind"], "window");
        assert!(window["children"].as_array().unwrap().iter().any(|c| c == "second-text"));
        let text = nodes.iter().find(|n| n["id"] == "second-text")
            .expect("window child missing");
        assert_eq!(text["value"], "again");
        let delta: serde_json::Value = serde_json::from_str(
            &fetch_ui_delta_json().unwrap()).unwrap();
        let ops = delta["ops"].as_array().unwrap();
        assert!(ops.iter().any(|o| o["op"] == "add" && o["node"]["kind"] == "screen"));
        assert!(ops.iter().any(|o| o["op"] == "add" && o["node"]["id"] == "second-window"
            && o["node"]["kind"] == "window"));
    }

    #[test]
    fn one_iteration_keeps_spine_nodes_visible() {
        let _g = lock();
        crate::state::clear_state();
        install_module(SPINE_MODULE);
        crate::ffi_mod::runtime_run_iteration(1);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let ids: Vec<&str> = v["nodes"].as_array().unwrap().iter()
            .map(|n| n["id"].as_str().unwrap()).collect();
        assert!(ids.contains(&"spine-div"));
        assert!(ids.contains(&"spine-text"));
    }

    #[test]
    fn diff_produces_add_update_remove() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        ui_delta().lock().unwrap().take();
        let a = node_json(
            r#"{"kind":"division","id":"a","options":{},"children":[]}"#);
        let b1 = node_json(
            r#"{"kind":"text","id":"b","value":"one","children":[]}"#);
        apply_diff(&[a.clone(), b1.clone()]).unwrap();
        let delta = ui_delta().lock().unwrap().take().unwrap();
        assert_eq!(delta.ops.len(), 2);
        assert!(matches!(delta.ops[0], UiDeltaOp::Add { .. }));
        assert!(matches!(delta.ops[1], UiDeltaOp::Add { .. }));

        // update b, remove a
        let b2 = node_json(
            r#"{"kind":"text","id":"b","value":"two","children":[]}"#);
        apply_diff(&[b2.clone()]).unwrap();
        let delta = ui_delta().lock().unwrap().take().unwrap();
        assert_eq!(delta.ops.len(), 2);
        assert!(matches!(&delta.ops[0], UiDeltaOp::Update { .. }));
        assert!(matches!(&delta.ops[1], UiDeltaOp::Remove { id }
            if id == "a"));

        // unchanged -> no delta
        apply_diff(&[b2]).unwrap();
        assert!(ui_delta().lock().unwrap().is_none());
    }

    fn set_entity_number(entity: &str, name: &str, value: f64) {
        let mut data = crate::state::entity_map().lock().unwrap();
        crate::state::ensure_entity(&mut data, entity).number_map.insert(name.to_string(), value);
    }

    // --- Expression-driven panel position (panel.x/y NumberExpressions) ---

    /// End-to-end through the JS host: declared NumberReadOnlyExpression
    /// axes are re-evaluated every tick and stamped into panel.x/y. Static
    /// `number.of` positions stick; entity-bound reads track the entity's
    /// number map across ticks; a missing field falls back to the `.orElse`
    /// default.
    #[test]
    fn panel_positions_expressions_resolve_per_tick() {
        let _g = lock();
        crate::state::clear_state();
        install_module(r#"export default (hostApi) => {
          const { number, string } = hostApi.runtime;
          const hero = hostApi.runtime.setEntity({ id: string.of('hero'), numberMap: { px: number.of(10), py: number.of(20) } });
          hostApi.ui.window('static-win', { panel: { x: number.of(100), y: number.of(200), width: 10, height: 10 } }, []);
          hostApi.ui.window('bound-win', { panel: { x: hero.number_map.get('px').orElse(number.of(0)), y: hero.number_map.get('py').orElse(number.of(0)), width: 10, height: 10 } }, []);
        };"#);
        tick();
        let panel_of = |id: &str| -> serde_json::Value {
            let state: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
            state["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap()["options"]["panel"].clone()
        };
        // (a) static number.of position resolves and sticks.
        let stat = panel_of("static-win");
        assert_eq!(stat["x"], 100.0);
        assert_eq!(stat["y"], 200.0);
        // (b) entity-driven x/y track the entity's number fields.
        let bound = panel_of("bound-win");
        assert_eq!(bound["x"], 10.0);
        assert_eq!(bound["y"], 20.0);
        set_entity_number("hero", "px", 55.0);
        tick();
        let bound = panel_of("bound-win");
        assert_eq!(bound["x"], 55.0, "x tracks the entity field across ticks");
        assert_eq!(bound["y"], 20.0);
    }

    /// Throwing / non-expression axes fall back to the declared or default
    /// geometry; a missing entity field uses the `.orElse` default.
    #[test]
    fn panel_positions_throwing_expression_falls_back() {
        let _g = lock();
        crate::state::clear_state();
        install_module(r#"export default (hostApi) => {
          const { number, string } = hostApi.runtime;
          const hero = hostApi.runtime.setEntity({ id: string.of('hero'), numberMap: {} });
          hostApi.ui.window('throw-win', { panel: { x: { get _raw() { throw new Error('boom'); } }, y: hero.number_map.get('nope').orElse(number.of(7)), width: 10, height: 10 } }, []);
          hostApi.ui.window('lambda-win', { panel: { x: (e) => e.number_map.get('px').orElse(1), y: number.of(5), width: 10, height: 10 } }, []);
        };"#);
        tick();
        let panel_of = |id: &str| -> serde_json::Value {
            let state: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
            state["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap()["options"]["panel"].clone()
        };
        // (a) throwing x axis is dropped (declared/default geometry); the
        // missing y field falls back to the .orElse default.
        let thrown = panel_of("throw-win");
        assert!(thrown.get("x").is_none(), "throwing axis dropped: {thrown}");
        assert_eq!(thrown["y"], 7.0);
        // (b) a leftover lambda is not a NumberReadOnlyExpression: the axis
        // is dropped; the static y axis still resolves.
        let lambda = panel_of("lambda-win");
        assert!(lambda.get("x").is_none(), "lambda axis dropped: {lambda}");
        assert_eq!(lambda["y"], 5.0);
    }

    const FIELD_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.ui.window('field-win', {}, [
    hostApi.ui.field('hp-field', {
      entity: 'ent-a',
      map: 'number',
      name: 'hp',
      fallback: 'n/a'
    })
  ]);
};
"#;

    #[test]
    fn field_binds_entity_value_and_updates_live() {
        let _g = lock();
        crate::state::clear_state();
        install_module(FIELD_MODULE);
        set_entity_number("ent-a", "hp", 7.0);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        let field = nodes.iter().find(|n| n["id"] == "hp-field").unwrap();
        assert_eq!(field["kind"], "field");
        assert_eq!(field["value"], "7");
        assert_eq!(field["binding"]["entity"], "ent-a");
        assert_eq!(field["binding"]["map"], "number");
        assert_eq!(field["binding"]["name"], "hp");
        let delta: serde_json::Value = serde_json::from_str(
            &fetch_ui_delta_json().unwrap()).unwrap();
        assert!(delta["ops"].as_array().unwrap().iter().any(|o|
            o["op"] == "add" && o["node"]["id"] == "hp-field"));

        // mutate the entity value; the next tick must produce an update, not remove+add
        ui_delta().lock().unwrap().take();
        ui_dirty().store(false, Ordering::SeqCst);
        set_entity_number("ent-a", "hp", 42.0);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let field = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "hp-field").unwrap();
        assert_eq!(field["value"], "42");
        let delta: serde_json::Value = serde_json::from_str(
            &fetch_ui_delta_json().unwrap()).unwrap();
        let ops = delta["ops"].as_array().unwrap();
        assert!(ops.iter().any(|o| o["op"] == "update"
            && o["node"]["id"] == "hp-field"
            && o["node"]["value"] == "42"));
        assert!(!ops.iter().any(|o| o["op"] == "remove"));
    }

    #[test]
    fn fetch_ui_state_round_trips_nodes() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        apply_diff(&[
            node_json(
                r#"{"kind":"division","id":"d","options":{"panel":{"layout":"column"}},"children":["t"]}"#),
            node_json(
                r#"{"kind":"text","id":"t","value":"spine","children":[]}"#),
        ]).unwrap();
        let json = fetch_ui_state_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0]["id"], "d");
        assert_eq!(nodes[1]["value"], "spine");
    }

    #[test]
    fn window_node_with_options_round_trips_store_and_delta() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        ui_delta().lock().unwrap().take();
        let win = node_json(
            r#"{"kind":"window","id":"win-a","options":{"panel":{"x":10,"y":-20,"anchor":"top-left","align":"top-left","width":200,"height":100}},"children":["t"]}"#);
        assert!(matches!(&win, UiNode::Window { id, .. } if id == "win-a"));
        let text = node_json(
            r#"{"kind":"text","id":"t","value":"hi","children":[]}"#);
        apply_diff(&[win.clone(), text.clone()]).unwrap();

        // the add op carries the full options
        let delta = ui_delta().lock().unwrap().take().unwrap();
        let add = delta.ops.iter().find(|o| matches!(o, UiDeltaOp::Add { node }
            if node.id() == "win-a")).expect("add op for window");
        match add {
            UiDeltaOp::Add { node } => match node {
                UiNode::Window { id, options, children } => {
                    assert_eq!(id, "win-a");
                    assert_eq!(options["panel"]["x"], 10);
                    assert_eq!(options["panel"]["y"], -20);
                    assert_eq!(options["panel"]["anchor"], "top-left");
                    assert_eq!(options["panel"]["align"], "top-left");
                    assert_eq!(options["panel"]["width"], 200);
                    assert_eq!(options["panel"]["height"], 100);
                    assert_eq!(children, &vec!["t".to_string()]);
                }
                other => panic!("expected window node, got {:?}", other),
            },
            other => panic!("expected add, got {:?}", other),
        }

        // the store round-trips the node with options intact
        let json = fetch_ui_state_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let win_el = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "win-a").unwrap();
        assert_eq!(win_el["kind"], "window");
        assert_eq!(win_el["options"]["panel"]["anchor"], "top-left");
        assert_eq!(win_el["options"]["panel"]["align"], "top-left");
        assert_eq!(win_el["options"]["panel"]["x"], 10);
        assert_eq!(win_el["options"]["panel"]["y"], -20);
        assert_eq!(win_el["options"]["panel"]["width"], 200);
        assert_eq!(win_el["options"]["panel"]["height"], 100);
        assert_eq!(win_el["children"][0], "t");
    }

    #[test]
    fn div_options_carry_onclick_and_onhover() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        ui_delta().lock().unwrap().take();
        let div = node_json(
            r#"{"kind":"division","id":"btn","options":{"panel":{"layout":"column","onClick":"do-thing","onHover":{"background":"hover.png","emitAction":"btn-hover"}}},"children":[]}"#);
        apply_diff(&[div]).unwrap();

        let json = fetch_ui_state_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let el = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "btn").unwrap();
        assert_eq!(el["options"]["panel"]["onClick"], "do-thing");
        assert_eq!(el["options"]["panel"]["onHover"]["background"], "hover.png");
        assert_eq!(el["options"]["panel"]["onHover"]["emitAction"], "btn-hover");
    }

    #[test]
    fn image_node_round_trips_store_and_delta_with_src() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        ui_delta().lock().unwrap().take();
        let img = node_json(
            r#"{"kind":"image","id":"img-a","src":"art/hover.png","children":[]}"#);
        assert!(matches!(&img, UiNode::Image { id, src, .. }
            if id == "img-a" && src == "art/hover.png"));
        apply_diff(&[img.clone()]).unwrap();

        // the add op carries the full node with src
        let delta = ui_delta().lock().unwrap().take().unwrap();
        let add = delta.ops.iter().find(|o| matches!(o, UiDeltaOp::Add { node }
            if node.id() == "img-a")).expect("add op for image");
        match add {
            UiDeltaOp::Add { node } => match node {
                UiNode::Image { id, src, .. } => {
                    assert_eq!(id, "img-a");
                    assert_eq!(src, "art/hover.png");
                }
                other => panic!("expected image node, got {:?}", other),
            },
            other => panic!("expected add, got {:?}", other),
        }

        // the store round-trips the node with src intact
        let json = fetch_ui_state_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let img_el = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "img-a").unwrap();
        assert_eq!(img_el["kind"], "image");
        assert_eq!(img_el["src"], "art/hover.png");
        assert_eq!(img_el["children"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn progress_node_round_trips_store_and_delta() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        ui_delta().lock().unwrap().take();
        let prog = node_json(
            r#"{"kind":"progress","id":"prog-a","value":0.75,"binding":{},"options":{"fill":"art/fill.png","track":"art/track.png","orientation":"vertical","max":4},"children":[]}"#);
        assert!(matches!(&prog, UiNode::Progress { id, value, .. }
            if id == "prog-a" && *value == 0.75));
        apply_diff(&[prog.clone()]).unwrap();

        // the add op carries the full node with options
        let delta = ui_delta().lock().unwrap().take().unwrap();
        let add = delta.ops.iter().find(|o| matches!(o, UiDeltaOp::Add { node }
            if node.id() == "prog-a")).expect("add op for progress");
        match add {
            UiDeltaOp::Add { node } => match node {
                UiNode::Progress { id, value, options, .. } => {
                    assert_eq!(id, "prog-a");
                    assert_eq!(*value, 0.75);
                    assert_eq!(options["fill"], "art/fill.png");
                    assert_eq!(options["track"], "art/track.png");
                    assert_eq!(options["orientation"], "vertical");
                    assert_eq!(options["max"], 4);
                }
                other => panic!("expected progress node, got {:?}", other),
            },
            other => panic!("expected add, got {:?}", other),
        }

        // the store round-trips the node with options intact
        let json = fetch_ui_state_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let prog_el = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "prog-a").unwrap();
        assert_eq!(prog_el["kind"], "progress");
        assert_eq!(prog_el["value"], 0.75);
        assert_eq!(prog_el["options"]["fill"], "art/fill.png");
        assert_eq!(prog_el["options"]["orientation"], "vertical");
        assert_eq!(prog_el["options"]["max"], 4);
    }

    const PROGRESS_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.ui.window('prog-win', {}, [
    hostApi.ui.progress('hp-bar', {
      progress: {
        fill: 'art/fill.png',
        entity: 'ent-a',
        value: (entity) => entity.number_map.get('hp').orElse(hostApi.runtime.number.of(0)),
        max: (entity) => entity.number_map.get('max').orElse(hostApi.runtime.number.of(100))
      }
    })
  ]);
};
"#;

    #[test]
    fn progress_binds_entity_value_and_updates_live() {
        let _g = lock();
        crate::state::clear_state();
        install_module(PROGRESS_MODULE);
        // hp = 70 over [0, 100] -> (70 - 0) / 100 = 0.7 -> round(0.7 * 100) = 70
        set_entity_number("ent-a", "hp", 70.0);
        set_entity_number("ent-a", "max", 100.0);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        let prog = nodes.iter().find(|n| n["id"] == "hp-bar").unwrap();
        assert_eq!(prog["kind"], "progress");
        assert_eq!(prog["value"], 70.0);
        assert_eq!(prog["binding"]["entity"], "ent-a");
        assert_eq!(prog["binding"]["name"], "hp");
        // the .orElse(0) default is captured as the raw-value fallback
        assert_eq!(prog["binding"]["fallback"], 0.0);
        assert_eq!(prog["options"]["fill"], "art/fill.png");
        let delta: serde_json::Value = serde_json::from_str(
            &fetch_ui_delta_json().unwrap()).unwrap();
        assert!(delta["ops"].as_array().unwrap().iter().any(|o|
            o["op"] == "add" && o["node"]["id"] == "hp-bar"));

        // out-of-range clamps to steps (100); the next tick emits an update
        ui_delta().lock().unwrap().take();
        ui_dirty().store(false, Ordering::SeqCst);
        set_entity_number("ent-a", "hp", 200.0);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "hp-bar").unwrap();
        assert_eq!(prog["value"], 100.0);
        let delta: serde_json::Value = serde_json::from_str(
            &fetch_ui_delta_json().unwrap()).unwrap();
        let ops = delta["ops"].as_array().unwrap();
        assert!(ops.iter().any(|o| o["op"] == "update"
            && o["node"]["id"] == "hp-bar"
            && o["node"]["value"] == 100.0));
        assert!(!ops.iter().any(|o| o["op"] == "remove"));
    }

    #[test]
    fn progress_broken_binding_falls_back_to_orElse_default() {
        let _g = lock();
        crate::state::clear_state();
        install_module(PROGRESS_MODULE);
        // no entity value yet: value_raw falls back to the .orElse default (0),
        // max to its .orElse default (100) -> (0 - 0) / 100 = 0 -> 0 steps
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "hp-bar").unwrap();
        assert_eq!(prog["value"], 0.0);

        // then the value arrives: hp = 30 over [0, 100] -> 0.3 -> 30 steps
        set_entity_number("ent-a", "hp", 30.0);
        set_entity_number("ent-a", "max", 100.0);
        tick();
        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "hp-bar").unwrap();
        assert_eq!(prog["value"], 30.0);
    }

    const PROGRESS_CONSTANT_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('node-1'),
  });
  hostApi.ui.window('const-win', {}, [
    hostApi.ui.progress('const-bar', {
      panel: { x: 400, y: 400, width: 300, height: 100 },
      progress: {
        fill: 'art/fill.png',
        entity: hostApi.runtime.string.of('node-1'),
        value: (entity) => hostApi.runtime.number.of(3),
        max: (entity) => hostApi.runtime.number.of(10),
        min: (entity) => hostApi.runtime.number.of(0)
      }
    })
  ]);
};
"#;

    #[test]
    fn progress_constant_lambdas_bind_a_static_range() {
        let _g = lock();
        crate::state::clear_state();
        install_module(PROGRESS_CONSTANT_MODULE);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "const-bar").unwrap();
        assert_eq!(prog["kind"], "progress");
        // constant 3 over the constant [0, 10] range -> 0.3 -> 30 steps
        assert_eq!(prog["value"], 30.0);
        assert_eq!(prog["binding"]["entity"], "node-1");
        // constant fields carry their value as the fallback and omit the
        // per-tick keys
        assert!(prog["binding"].get("name").is_none());
        assert_eq!(prog["binding"]["fallback"], 3.0);
        assert!(prog["binding"].get("maxName").is_none());
        assert_eq!(prog["binding"]["maxFallback"], 10.0);
        assert!(prog["binding"].get("minName").is_none());
        assert_eq!(prog["binding"]["minFallback"], 0.0);
        // later ticks keep the value (no entity field to re-read)
        ui_delta().lock().unwrap().take();
        ui_dirty().store(false, Ordering::SeqCst);
        set_entity_number("node-1", "anything", 99.0);
        tick();
        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "const-bar").unwrap();
        assert_eq!(prog["value"], 30.0);
    }

    const PROGRESS_MIN_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.ui.window('temp-win', {}, [
    hostApi.ui.progress('temp-bar', {
      progress: {
        fill: 'art/fill.png',
        entity: 'ent-a',
        value: (entity) => entity.number_map.get('temp').orElse(hostApi.runtime.number.of(0)),
        min: (entity) => entity.number_map.get('min').orElse(hostApi.runtime.number.of(0)),
        max: (entity) => entity.number_map.get('max').orElse(hostApi.runtime.number.of(1))
      }
    })
  ]);
};
"#;

    #[test]
    fn progress_normalizes_entity_value_across_min_max_range() {
        let _g = lock();
        crate::state::clear_state();
        install_module(PROGRESS_MIN_MODULE);
        // temp = 10 over the entity-bound range min=-10..max=30 (span 40)
        // -> (10 - (-10)) / 40 = 0.5 -> round(0.5 * 100) = 50
        set_entity_number("ent-a", "temp", 10.0);
        set_entity_number("ent-a", "min", -10.0);
        set_entity_number("ent-a", "max", 30.0);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "temp-bar").unwrap();
        assert_eq!(prog["value"], 50.0);
        // the entity-bound min/max keys live in the binding
        assert_eq!(prog["binding"]["minName"], "min");
        assert_eq!(prog["binding"]["maxName"], "max");

        // below min clamps to 0; above max clamps to steps (100)
        ui_delta().lock().unwrap().take();
        ui_dirty().store(false, Ordering::SeqCst);
        set_entity_number("ent-a", "temp", -100.0);
        tick();
        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "temp-bar").unwrap();
        assert_eq!(prog["value"], 0.0);

        set_entity_number("ent-a", "temp", 100.0);
        tick();
        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "temp-bar").unwrap();
        assert_eq!(prog["value"], 100.0);

        // changing the bounds live re-resolves: min=0, max=10, temp=5
        // -> (5 - 0) / 10 = 0.5 -> 50
        set_entity_number("ent-a", "min", 0.0);
        set_entity_number("ent-a", "max", 10.0);
        set_entity_number("ent-a", "temp", 5.0);
        tick();
        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let prog = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "temp-bar").unwrap();
        assert_eq!(prog["value"], 50.0);
    }

    const CONTAINER_LIST_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('item-a'),
    numberMap: { 'value': hostApi.runtime.number.of(1) },
  });
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('item-b'),
    numberMap: { 'value': hostApi.runtime.number.of(2) },
  });
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('items'),
    entityListMap: { members: ['item-a', 'item-b'] },
  });
  hostApi.ui.window('list-panel', { panel: { width: 300, height: 300 } }, [
    hostApi.ui.entityList('items', { group: 'items', list: "members" },
      (entity) => [
        hostApi.ui.window(entity.id, { panel: { width: 100, height: 50 } }, [
          hostApi.ui.field(entity.id + ':value', {
            entity: entity.id,
            map: 'number',
            name: 'value',
            fallback: '0'
          })
        ])
      ])
  ]);
};
"#;

    fn seed_container_state() {
        set_entity_number("item-a", "value", 1.0);
        set_entity_number("item-b", "value", 2.0);
        set_members("items", &["item-a", "item-b"]);
    }

    fn set_members(group: &str, members: &[&str]) {
        let mut entities = crate::state::entity_map().lock().unwrap();
        crate::state::ensure_entity(&mut entities, group).entity_list_map.get_or_insert_with(Default::default)
            .insert("members".into(), members.iter().map(|id| id.to_string()).collect());
    }

    fn seed_grid1_container() {
        crate::state::seed_group("grid-1", "members", &[("room", 10.0, 10.0), ("crate", 40.0, 40.0)]);
        set_entity_number("grid-1", "sizeX", 100.0);
        set_entity_number("grid-1", "sizeY", 100.0);
    }

    #[test]
    fn container_list_expands_one_item_per_entity() {
        let _g = lock();
        crate::state::clear_state();

        seed_container_state();
        install_module(CONTAINER_LIST_MODULE);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        let ids: Vec<&str> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
        // The list node + one item window + one field per entity.
        assert!(ids.contains(&"items"), "list node missing: {:?}", ids);
        assert!(ids.contains(&"item-a"), "item-a window missing: {:?}", ids);
        assert!(ids.contains(&"item-b"), "item-b window missing: {:?}", ids);
        assert!(ids.contains(&"item-a:value"), "item-a field missing: {:?}", ids);
        assert!(ids.contains(&"item-b:value"), "item-b field missing: {:?}", ids);

        // The list node's children are the materialized item windows.
        let list = nodes.iter().find(|n| n["id"] == "items").unwrap();
        let children = list["children"].as_array().unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0], "item-a");
        assert_eq!(children[1], "item-b");

        // Field values resolved from the entity store.
        let fa = nodes.iter().find(|n| n["id"] == "item-a:value").unwrap();
        assert_eq!(fa["value"], "1");
        let fb = nodes.iter().find(|n| n["id"] == "item-b:value").unwrap();
        assert_eq!(fb["value"], "2");
    }

    #[test]
    fn container_list_reconciles_entity_additions_and_removals() {
        let _g = lock();
        crate::state::clear_state();

        seed_container_state();
        install_module(CONTAINER_LIST_MODULE);
        tick();
        ui_delta().lock().unwrap().take();

        // Add a third entity to the container; re-tick must materialize it.
        set_members("items", &["item-a", "item-b", "item-c"]);
        set_entity_number("item-c", "value", 3.0);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let ids: Vec<&str> = v["nodes"].as_array().unwrap().iter()
            .map(|n| n["id"].as_str().unwrap()).collect();
        assert!(ids.contains(&"item-c"), "item-c not materialized: {:?}", ids);
        let list = v["nodes"].as_array().unwrap().iter()
            .find(|n| n["id"] == "items").unwrap();
        let children = list["children"].as_array().unwrap();
        assert_eq!(children.len(), 3);

        // Remove item-b; re-tick must drop its nodes.
        set_members("items", &["item-a", "item-c"]);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let ids: Vec<&str> = v["nodes"].as_array().unwrap().iter()
            .map(|n| n["id"].as_str().unwrap()).collect();
        assert!(!ids.contains(&"item-b"), "item-b not removed: {:?}", ids);
        assert!(!ids.contains(&"item-b:value"), "item-b field not removed: {:?}", ids);
        assert!(ids.contains(&"item-a") && ids.contains(&"item-c"));
    }

    #[test]
    fn container_list_unknown_container_renders_zero_items() {
        let _g = lock();
        crate::state::clear_state();
        // A list whose target container was never registered.
        let module = CONTAINER_LIST_MODULE.replace(
            "{ container: 'items' }", "{ container: 'missing' }");
        install_module(&module);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let ids: Vec<&str> = v["nodes"].as_array().unwrap().iter()
            .map(|n| n["id"].as_str().unwrap()).collect();
        // The list node exists but no items were materialized.
        assert!(ids.contains(&"items"), "list node missing: {:?}", ids);
        assert!(!ids.iter().any(|id| id.starts_with("item-")),
            "expected zero items, got {:?}", ids);
    }

    const CONTAINER_VIEW_AREA_MODULE: &str = r#"
export default (hostApi) => {
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('room'),
    numberMap: { column: hostApi.runtime.number.of(10), row: hostApi.runtime.number.of(10) },
    stringMap: { xKey: "column", yKey: "row" },
    polygons: { floor: [[0, 0], [100, 0], [100, 100], [0, 100]] },
  });
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('crate'),
    numberMap: { column: hostApi.runtime.number.of(40), row: hostApi.runtime.number.of(40) },
    stringMap: { xKey: "column", yKey: "row" },
  });
  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of('grid-1'),
    entityListMap: { members: ['room', 'crate'] },
    numberMap: { sizeX: hostApi.runtime.number.of(100), sizeY: hostApi.runtime.number.of(100) },
    stringMap: { outOfBoundsX: 'clamp', outOfBoundsY: 'clamp' },
  });
  hostApi.ui.window('world-win', {}, [
    hostApi.ui.groupView('world', {
      group: 'grid-1', list: "members",
      panel: { width: 700, height: 500 },
      area: [
        { name: 'floor', color: [1, 0, 0, 1], bodyColor: [0, 1, 0, 1], thickness: 3 }
      ]
    }, (entity) => hostApi.ui.window(entity.id, {}, []))
  ]);
};
"#;

    #[test]
    fn container_view_item_gets_area_outline_stamped() {
        let _g = lock();
        crate::state::clear_state();
        seed_grid1_container();
        // Seed room's declared area directly (the JS module's setEntity area
        // goes through process_module; here we seed the Rust state store).
        crate::state::set_entity_area("room", "floor", vec![
            (0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0),
        ]);
        install_module(CONTAINER_VIEW_AREA_MODULE);
        tick();

        let v: serde_json::Value = serde_json::from_str(&fetch_ui_state_json()).unwrap();
        let nodes = v["nodes"].as_array().unwrap();
        // room declares a 100x100 local area; view is 700x500 over a 100x100
        // container, so cell_w = 7, cell_h = 5. room's world pos is (10, 10),
        // so view-local top-left is (70, 50). The area spans 100x100 local ->
        // 700x500 view units, so the outline spans (70,50)..(770,550).
        let room = nodes.iter().find(|n| n["id"] == "room").unwrap_or_else(|| {
            let dbg_ids: Vec<&str> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
            panic!("room node missing; ids: {dbg_ids:?}");
        });
        let outline = room["options"]["panel"]["areaOutline"].clone();
        assert!(outline.is_object(), "room should have areaOutline: {outline}");
        // The view's `area` selects room's "floor" area, so exactly one
        // polygon is stamped, carrying the view's per-area styling.
        let polys = outline["polygons"].as_array().unwrap();
        assert_eq!(polys.len(), 1, "room should stamp one polygon: {outline}");
        // Per-polygon styling from the view's `area` entry.
        let color = polys[0]["color"].as_array().unwrap();
        assert_eq!(
            (color[0].as_f64().unwrap(), color[1].as_f64().unwrap(), color[2].as_f64().unwrap(), color[3].as_f64().unwrap()),
            (1.0, 0.0, 0.0, 1.0),
            "room outline color: {polys:?}");
        let body = polys[0]["bodyColor"].as_array().unwrap();
        assert_eq!(
            (body[0].as_f64().unwrap(), body[1].as_f64().unwrap(), body[2].as_f64().unwrap(), body[3].as_f64().unwrap()),
            (0.0, 1.0, 0.0, 1.0),
            "room body color: {polys:?}");
        assert!((polys[0]["thickness"].as_f64().unwrap() - 3.0).abs() < 1e-9,
            "room thickness: {polys:?}");
        let pts = polys[0]["points"].as_array().unwrap();
        assert_eq!(pts.len(), 4, "room area has 4 corners: {pts:?}");
        // The four view-local corners of the 100x100 area at (70,50):
        // (70,50),(770,50),(770,550),(70,550). Collect the set of points and
        // compare against the expected set (winding order is normalized by
        // make_area, so we compare unordered).
        let corners: Vec<String> = pts.iter()
            .map(|p| {
                let a = p.as_array().unwrap();
                let x = a[0].as_f64().unwrap();
                let y = a[1].as_f64().unwrap();
                format!("{x:.0},{y:.0}")
            })
            .collect();
        let expected = vec![
            "70,50".to_string(),
            "770,50".to_string(),
            "770,550".to_string(),
            "70,550".to_string(),
        ];
        assert_eq!(corners.len(), 4, "room area has 4 corners: {corners:?}");
        for e in &expected {
            assert!(corners.contains(e), "missing corner {e}; got {corners:?}");
        }

        // crate has no declared area: a 1x1 fallback rect at its view-local
        // origin. crate's world pos is (40, 40) -> view-local (280, 200).
        let crate_node = nodes.iter().find(|n| n["id"] == "crate").unwrap();
        let c_outline = crate_node["options"]["panel"]["areaOutline"].clone();
        assert!(c_outline.is_object(), "crate should have 1x1 fallback: {c_outline}");
        // crate declares no areas: a single 1x1 fallback polygon.
        let c_polys = c_outline["polygons"].as_array().unwrap();
        assert_eq!(c_polys.len(), 1, "crate should stamp one fallback polygon: {c_outline}");
        // The view requested the "floor" style; crate declares no "floor"
        // area, so its 1x1 fallback carries that same requested style.
        let c_color = c_polys[0]["color"].as_array().unwrap();
        assert_eq!(
            (c_color[0].as_f64().unwrap(), c_color[1].as_f64().unwrap()),
            (1.0, 0.0),
            "crate fallback color: {c_polys:?}");
        assert!((c_polys[0]["thickness"].as_f64().unwrap() - 3.0).abs() < 1e-9,
            "crate fallback thickness: {c_polys:?}");
        let c_pts = c_polys[0]["points"].as_array().unwrap();
        assert_eq!(c_pts.len(), 4, "crate fallback is a 1x1 rect: {c_pts:?}");
        let c0 = c_pts[0].as_array().unwrap();
        assert!((c0[0].as_f64().unwrap() - 280.0).abs() < 1e-6, "crate x0: {}", c0[0]);
        assert!((c0[1].as_f64().unwrap() - 200.0).abs() < 1e-6, "crate y0: {}", c0[1]);
        let c1 = c_pts[1].as_array().unwrap();
        assert!((c1[0].as_f64().unwrap() - 281.0).abs() < 1e-6, "crate x1: {}", c1[0]);
        assert!((c1[1].as_f64().unwrap() - 200.0).abs() < 1e-6, "crate y1: {}", c1[1]);
    }

    #[test]
    fn store_round_trips_through_binary_slab() {
        let _g = lock();
        ui_nodes().lock().unwrap().clear();
        prev_store_ids().lock().unwrap().clear();
        ui_delta().lock().unwrap().take();
        apply_diff(&[
            node_json(
                r#"{"kind":"window","id":"win-a","options":{"panel":{"x":10,"y":-20,"anchor":"top-left","width":200,"height":100}},"children":["t"]}"#),
            node_json(
                r#"{"kind":"text","id":"t","value":"spine","children":[]}"#),
            node_json(
                r#"{"kind":"field","id":"hp","binding":{"entity":"ent-a","map":"number","name":"hp","fallback":"n/a"},"value":"7","children":[]}"#),
        ]).unwrap();
        let mut anims = HashMap::new();
        anims.insert(
            "blink".to_string(),
            serde_json::json!({"frames":[{"sprite":"a.png"},{"sprite":"b.png"}],"duration":1.5,"loop":true}),
        );
        *animations().lock().unwrap() = anims;

        // Snapshot: store -> slab -> back out the domain data.
        let nodes = ui_nodes().lock().unwrap().clone();
        let snap = crate::ui::abi::build_snapshot(
            &nodes, &animations().lock().unwrap().clone());
        unsafe {
            let s = &*snap;
            assert_eq!(s.version, crate::ui::abi::UI_ABI_VERSION);
            assert_eq!(s.node_count, 3);
            assert_eq!(s.anim_count, 1);
            let arena = s.strings;
            let cstr = |off: u32| -> String {
                std::ffi::CStr::from_ptr(
                    arena.add(off as usize) as *const i8)
                    .to_string_lossy().into_owned()
            };
            let ns = std::slice::from_raw_parts(s.nodes, 3);
            let win = ns.iter().find(|n| cstr(n.id) == "win-a").unwrap();
            assert_eq!(win.kind, crate::ui::abi::UI_KIND_WINDOW);
            assert!((win.opt.x - 10.0).abs() < f32::EPSILON);
            assert_eq!(cstr(win.opt.anchor), "top-left");
            assert!((win.opt.width - 200.0).abs() < f32::EPSILON);
            assert_eq!(win.child_count, 1);
            let text = ns.iter().find(|n| cstr(n.id) == "t").unwrap();
            assert_eq!(cstr(text.value), "spine");
            let hp = ns.iter().find(|n| cstr(n.id) == "hp").unwrap();
            assert_eq!(hp.kind, crate::ui::abi::UI_KIND_FIELD);
            assert_eq!(cstr(hp.binding.entity), "ent-a");
            assert_eq!(hp.binding.map, crate::ui::abi::UI_MAP_NUMBER);
            assert_eq!(cstr(hp.value), "7");
            let anims = std::slice::from_raw_parts(s.anims, 1);
            assert_eq!(cstr(anims[0].name), "blink");
            assert_eq!(anims[0].frame_count, 2);
            crate::ui::abi::free_snapshot(snap);
        }

        // Delta: pending ops -> slab -> ops intact, then consumed.
        let delta = crate::ui::abi::build_delta(
            &ui_delta().lock().unwrap().take().unwrap().ops);
        unsafe {
            let d = &*delta;
            assert_eq!(d.op_count, 3);
            let arena = d.strings;
            let cstr = |off: u32| -> String {
                std::ffi::CStr::from_ptr(
                    arena.add(off as usize) as *const i8)
                    .to_string_lossy().into_owned()
            };
            let ops = std::slice::from_raw_parts(d.ops, 3);
            assert!(ops.iter().all(|o| o.op == crate::ui::abi::UI_OP_ADD));
            assert!(ops.iter().any(|o| cstr(o.node.id) == "win-a"));
            crate::ui::abi::free_delta(delta);
        }

    }
}
