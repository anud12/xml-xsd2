using System.IO.Compression;
using System.Runtime.InteropServices;
using System.Linq;
using NewGameProject.Module;

namespace NewGameProject.Runtime;

public static class RuntimeInterop
{
    private const string LIB_NAME = "libxml_xsd2";
    public static string ZIP_PATH = "";

    public static string ZipPath => ZIP_PATH;

    // Cache of the module archive's files. GetFileFromArchive is hot (every
    // textured apply and frame advance calls it) and used to decompress the
    // whole ZIP on each call; read it once and reuse, dropping it when the
    // archive is (re)processed. Accessed only on the main (Godot) thread.
    static Dictionary<string, byte[]>? _archiveCache;
    static string _archiveCachePath = "";

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_drain_action_messages();

    public static string[] DrainActionDenials()
    {
        var ptr = runtime_drain_action_messages();
        if (ptr == IntPtr.Zero) return Array.Empty<string>();
        try
        {
            using var doc = System.Text.Json.JsonDocument.Parse(Marshal.PtrToStringUTF8(ptr) ?? "[]");
            return doc.RootElement.EnumerateArray().Select(x => x.GetProperty("message").GetString() ?? "").ToArray();
        }
        finally { runtime_free_string(ptr); }
    }

    public static string[] GetPanelIds()
    {
        var ptr = runtime_fetch_panel_ids();
        if (ptr == IntPtr.Zero) return Array.Empty<string>();
        try
        {
            var json = Marshal.PtrToStringAnsi(ptr) ?? "[]";
            using var doc = System.Text.Json.JsonDocument.Parse(json);
            var ids = new List<string>();
            foreach (var id in doc.RootElement.EnumerateArray())
                ids.Add(id.GetString() ?? "");
            return ids.ToArray();
        }
        catch { return Array.Empty<string>(); }
        finally { runtime_free_string(ptr); }
    }

    public static Panel GetPanelById(string id)
    {
        var ptr = runtime_fetch_panel_json(id);
        if (ptr == IntPtr.Zero) return default;
        try
        {
            var json = Marshal.PtrToStringAnsi(ptr);
            if (json != null && PanelParser.TryParse(json, out var panel))
                return panel;
            return default;
        }
        finally { runtime_free_string(ptr); }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_fetch_panel_json([MarshalAs(UnmanagedType.LPStr)] string id);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_fetch_panel_ids();

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_fetch_action_ids();

    /// Registered action ids as a JSON array of strings, or an empty array.
    public static string[] GetActionIds()
    {
        var ptr = runtime_fetch_action_ids();
        if (ptr == IntPtr.Zero) return Array.Empty<string>();
        try
        {
            var json = Marshal.PtrToStringAnsi(ptr) ?? "[]";
            using var doc = System.Text.Json.JsonDocument.Parse(json);
            var ids = new List<string>();
            foreach (var id in doc.RootElement.EnumerateArray())
                ids.Add(id.GetString() ?? "");
            return ids.ToArray();
        }
        catch { return Array.Empty<string>(); }
        finally { runtime_free_string(ptr); }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_process_archive([MarshalAs(UnmanagedType.LPStr)] string path);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_free_string(IntPtr s);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern bool runtime_export_state([MarshalAs(UnmanagedType.LPStr)] string path);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_clear_state();

    public static void ClearState() => runtime_clear_state();

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_set_seed(uint seed);

    /// Sets the LXM PRNG seed (32-bit) used by number.random. It takes effect
    /// the next time the module is (re)installed; the host passes 0x7FFFFFFF
    /// to keep the default sequence.
    public static void SetSeed(uint seed) => runtime_set_seed(seed);

    [Obsolete("Kept for backward compatibility")]
    public static void TestFixedStructMarshaling() { }

    public static string ProcessArchive(string zipPath)
    {
        ZIP_PATH = zipPath;
        _archiveCache = null;
        IntPtr ptr = runtime_process_archive(zipPath);
        if (ptr == IntPtr.Zero) return null;
        DeltaPending = true;
        try
        {
            return Marshal.PtrToStringAnsi(ptr);
        }
        finally
        {
            runtime_free_string(ptr);
        }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_reload_archive([MarshalAs(UnmanagedType.LPStr)] string path);

    /// Hot reloads the module archive: the module is re-processed against the
    /// live runtime and the previous game state (entity values, elapsed time,
    /// in-flight action plans) is kept. Returns null when the reload is
    /// aborted (the previous module and state then stay live).
    public static string ReloadArchive(string zipPath)
    {
        ZIP_PATH = zipPath;
        _archiveCache = null;
        IntPtr ptr = runtime_reload_archive(zipPath);
        if (ptr == IntPtr.Zero) return null;
        DeltaPending = true;
        try
        {
            return Marshal.PtrToStringAnsi(ptr);
        }
        finally
        {
            runtime_free_string(ptr);
        }
    }

    public static Dictionary<string, byte[]> GetFileFromArchive()
    {
        var cached = _archiveCache;
        if (cached != null && _archiveCachePath == ZIP_PATH)
            return cached;

        var fileData = new Dictionary<string, byte[]>();
        if (!string.IsNullOrEmpty(ZIP_PATH))
        {
            using (ZipArchive archive = ZipFile.OpenRead(ZIP_PATH))
            {
                foreach (ZipArchiveEntry entry in archive.Entries)
                {
                    if (string.IsNullOrEmpty(entry.Name)) continue;

                    using (Stream entryStream = entry.Open())
                    using (MemoryStream ms = new MemoryStream())
                    {
                        entryStream.CopyTo(ms);
                        fileData.Add(entry.FullName, ms.ToArray());
                    }
                }
            }
        }
        _archiveCache = fileData;
        _archiveCachePath = ZIP_PATH;
        return fileData;
    }

    public static bool ExportState(string path) => runtime_export_state(path);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr get_entity_text_map_value(
        [MarshalAs(UnmanagedType.LPStr)] string entityId,
        [MarshalAs(UnmanagedType.LPStr)] string key);

    public static string GetEntityTextMapValue(string? entityId, string name)
    {
        if (entityId == null) return string.Empty;
        var ptr = get_entity_text_map_value(entityId, name);
        if (ptr == IntPtr.Zero) return string.Empty;
        try
        {
            var s = Marshal.PtrToStringAnsi(ptr) ?? string.Empty;
            var sanitized = new string(s.Where(c => !char.IsControl(c) || c == '\r' || c == '\n' || c == '\t').ToArray());
            return sanitized;
        }
        finally { runtime_free_string(ptr); }
    }

    public static string ReadEntityTextValue(string? entityId, string name)
    {
        if (entityId == null) return string.Empty;
        var ptr = get_entity_text_map_value(entityId, name);
        if (ptr == IntPtr.Zero) return string.Empty;
        try
        {
            var s = Marshal.PtrToStringAnsi(ptr) ?? string.Empty;
            var sanitized = new string(s.Where(c => !char.IsControl(c) || c == '\r' || c == '\n' || c == '\t').ToArray());
            return sanitized;
        }
        finally { runtime_free_string(ptr); }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr get_entity_number_map_value(
        [MarshalAs(UnmanagedType.LPStr)] string entityId,
        [MarshalAs(UnmanagedType.LPStr)] string key);

    public static string GetEntityNumberMapValue(string? entityId, string name)
    {
        if (entityId == null) return string.Empty;
        var ptr = get_entity_number_map_value(entityId, name);
        if (ptr == IntPtr.Zero) return string.Empty;
        try
        {
            var s = Marshal.PtrToStringAnsi(ptr) ?? string.Empty;
            var sanitized = new string(s.Where(c => !char.IsControl(c) || c == '\r' || c == '\n' || c == '\t').ToArray());
            return sanitized;
        }
        finally { runtime_free_string(ptr); }
    }

    public static string ReadEntityNumberValue(string? entityId, string name)
    {
        if (entityId == null) return string.Empty;
        var ptr = get_entity_number_map_value(entityId, name);
        if (ptr == IntPtr.Zero) return string.Empty;
        try
        {
            var s = Marshal.PtrToStringAnsi(ptr) ?? string.Empty;
            var sanitized = new string(s.Where(c => !char.IsControl(c) || c == '\r' || c == '\n' || c == '\t').ToArray());
            return sanitized;
        }
        finally { runtime_free_string(ptr); }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_set_entity_number_map_value(
        [MarshalAs(UnmanagedType.LPStr)] string entityId,
        [MarshalAs(UnmanagedType.LPStr)] string key,
        [MarshalAs(UnmanagedType.LPStr)] string value);

    public static void SetEntityNumberMapValue(string? entityId, string key, double value)
    {
        runtime_set_entity_number_map_value(entityId, key, value.ToString());
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_set_entity_text_map_value(
        [MarshalAs(UnmanagedType.LPStr)] string entityId,
        [MarshalAs(UnmanagedType.LPStr)] string key,
        [MarshalAs(UnmanagedType.LPStr)] string value);

    public static void SetEntityTextMapValue(string? entityId, string key, string? value)
    {
        runtime_set_entity_text_map_value(entityId, key, value ?? string.Empty);
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_emit_action([MarshalAs(UnmanagedType.LPStr)] string action);

    // Mirrors the Rust signature: (action, *count, *keys, *values) — the
    // count key strings (NUL-terminated, list of pointers) + count f64
    // values, parallel and deterministic by key order. NOTE: the fields are
    // passed as separate pointer arguments, NOT as a struct — the x64 calling
    // convention passes them in distinct registers (RDX/R8/R9), so a packed
    // struct ref would leave the keys/values registers unread.
    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_emit_action_args(
        [MarshalAs(UnmanagedType.LPStr)] string action,
        ref int count,
        IntPtr keys,
        IntPtr values);

    public static void emitAction(string action)
        => emitAction(action, "{}");

    /// Emits an action with an args payload (JSON object). The args are
    /// serialized into the native ActionArgs block and delivered to the
    /// action's ctx.args by the Rust runtime.
    public static void emitAction(string action, string argsJson)
    {
        var pairs = ParseArgsJson(argsJson);
        if (pairs.Count == 0)
        {
            runtime_emit_action(action);
            DeltaPending = true;
            return;
        }

        var keys = new IntPtr[pairs.Count];
        var values = new double[pairs.Count];
        var nativeKeys = new IntPtr[pairs.Count];
        try
        {
            for (var i = 0; i < pairs.Count; i++)
            {
                nativeKeys[i] = Marshal.StringToHGlobalAnsi(pairs[i].Key);
                keys[i] = nativeKeys[i];
                values[i] = pairs[i].Value;
            }
            var keyArr = GCHandle.Alloc(keys, GCHandleType.Pinned);
            var valArr = GCHandle.Alloc(values, GCHandleType.Pinned);
            try
            {
                var count = pairs.Count;
                runtime_emit_action_args(action, ref count,
                    keyArr.AddrOfPinnedObject(), valArr.AddrOfPinnedObject());
            }
            finally
            {
                keyArr.Free();
                valArr.Free();
            }
            DeltaPending = true;
        }
        finally
        {
            for (var i = 0; i < nativeKeys.Length; i++)
                if (nativeKeys[i] != IntPtr.Zero) Marshal.FreeHGlobal(nativeKeys[i]);
        }
    }

    static List<(string Key, double Value)> ParseArgsJson(string argsJson)
    {
        var list = new List<(string, double)>();
        if (string.IsNullOrWhiteSpace(argsJson)) return list;
        try
        {
            using var doc = System.Text.Json.JsonDocument.Parse(argsJson);
            if (doc.RootElement.ValueKind != System.Text.Json.JsonValueKind.Object)
                return list;
            foreach (var prop in doc.RootElement.EnumerateObject())
            {
                var v = prop.Value.ValueKind == System.Text.Json.JsonValueKind.Number
                    ? prop.Value.GetDouble()
                    : 0.0;
                list.Add((prop.Name, v));
            }
        }
        catch
        {
            // Unparseable args: emit the action with no args.
        }
        return list;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_publish_action_args_and_queue_effect(
        [MarshalAs(UnmanagedType.LPStr)] string action,
        [MarshalAs(UnmanagedType.LPStr)] string effect,
        ref int count,
        IntPtr keys,
        IntPtr values);

    /// Publishes `argsJson`'s key/value pairs into the persistent sim context
    /// (so the action's `ctx.args` / the effect's `__actionArgs` sees them) and
    /// queues `effect` to fire on the next {@link RunIteration}. This mirrors
    /// the real `.ui` click flow: `emitAction` publishes `__actionArgs`, the
    /// action's `emitEffect` enqueues the effect by name, and `RunIteration`'s
    /// `process_pending_effects` fires it against the persistent context (where
    /// `__actionArgs` live).
    public static void PublishActionArgsAndQueueEffect(string action, string effect, string argsJson)
    {
        var pairs = ParseArgsJson(argsJson);
        var count = pairs.Count;
        if (count == 0)
        {
            var zero = 0;
            runtime_publish_action_args_and_queue_effect(action, effect, ref zero, IntPtr.Zero, IntPtr.Zero);
            DeltaPending = true;
            return;
        }

        var keys = new IntPtr[count];
        var values = new double[count];
        var nativeKeys = new IntPtr[count];
        try
        {
            for (var i = 0; i < count; i++)
            {
                nativeKeys[i] = Marshal.StringToHGlobalAnsi(pairs[i].Key);
                keys[i] = nativeKeys[i];
                values[i] = pairs[i].Value;
            }
            var keyArr = GCHandle.Alloc(keys, GCHandleType.Pinned);
            var valArr = GCHandle.Alloc(values, GCHandleType.Pinned);
            try
            {
                runtime_publish_action_args_and_queue_effect(
                    action, effect, ref count,
                    keyArr.AddrOfPinnedObject(), valArr.AddrOfPinnedObject());
            }
            finally
            {
                keyArr.Free();
                valArr.Free();
            }
            DeltaPending = true;
        }
        finally
        {
            for (var i = 0; i < nativeKeys.Length; i++)
                if (nativeKeys[i] != IntPtr.Zero) Marshal.FreeHGlobal(nativeKeys[i]);
        }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_emit_action_for(
        [MarshalAs(UnmanagedType.LPStr)] string action,
        [MarshalAs(UnmanagedType.LPStr)] string actor);

    /// Emits an action bound to an actor (entity id). While that actor has a
    /// parked action plan, further actions for it are rejected by the native
    /// runtime: the plan is neither interrupted nor queued behind them.
    public static void emitActionFor(string action, string actor)
    {
        runtime_emit_action_for(action, actor);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_ui_hover_event(uint actionKind,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string nodeId,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string windowId, float x, float y, float left, float top, float width, float height, int hasCell, int col, int row);

    public static void EmitUiHoverEvent(uint kind, string nodeId, string windowId, Godot.Vector2 cursor, Godot.Rect2 rect, (int Col, int Row)? cell)
    {
        runtime_ui_hover_event(kind, nodeId, windowId, cursor.X, cursor.Y, rect.Position.X, rect.Position.Y, rect.Size.X, rect.Size.Y, cell.HasValue ? 1 : 0, cell?.Col ?? 0, cell?.Row ?? 0);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_ui_hover_pinned(uint pinned,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string nodeId,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string windowId);

    public static void EmitUiHoverPinned(bool pinned, string nodeId, string windowId)
    {
        runtime_ui_hover_pinned(pinned ? 1u : 0u, nodeId, windowId);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_ui_track_view_action(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string action,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string args);

    public static void UiTrackViewAction(string action, string args)
    {
        runtime_ui_track_view_action(action, args);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern bool runtime_ui_js_input(
        [MarshalAs(UnmanagedType.LPStr)] string id, int col, int row,
        [MarshalAs(UnmanagedType.LPStr)] string inputJson);

    /// Routes an input event to a node whose `onInputWhileHovered` handler is
    /// a JS function (the sim context keeps the handler; `col`/`row` are the
    /// resolved cursor cell the handler's `ctx.input.cursor` reports;
    /// `inputJson` describes the triggering input delivered as the handler's
    /// `ctx.input`). Returns whether the handler CONSUMED the event (at
    /// least one `onInput` combination matched) — the caller marks a Godot
    /// event handled only on a consumed dispatch, so rejected buttons keep
    /// bubbling up the native GUI walk.
    public static bool UiJsInput(string id, int col, int row, string inputJson)
    {
        DeltaPending = true;
        return runtime_ui_js_input(id, col, row, inputJson);
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_ui_js_drop(
        [MarshalAs(UnmanagedType.LPStr)] string id,
        [MarshalAs(UnmanagedType.LPStr)] string dropType,
        [MarshalAs(UnmanagedType.LPStr)] string entityId,
        [MarshalAs(UnmanagedType.LPStr)] string sourceContainerId,
        int hasCursor,
        int cursorX,
        int cursorY,
        int cellX,
        int cellY,
        int hasCell,
        [MarshalAs(UnmanagedType.LPStr)] string dataJson);

    /// Routes a drop to a node whose `droppable.onDrop` handler is a JS
    /// function (the sim context keeps the handler in `__uiDropHandlers`).
    /// `entityId`/`sourceContainerId` pass empty string when absent (Rust
    /// treats null/empty as omit). `dataJson` is the `DroppedItem.data` JSON
    /// object (pass `"{}"` when there is no extra data).
    public static void UiJsDrop(
        string nodeId, string dropType, string entityId, string sourceContainerId,
        bool hasCursor, int cursorX, int cursorY, int cellX, int cellY,
        string dataJson, bool hasCell)
    {
        runtime_ui_js_drop(
            nodeId, dropType,
            entityId ?? string.Empty, sourceContainerId ?? string.Empty,
            hasCursor ? 1 : 0, cursorX, cursorY, cellX, cellY, hasCell ? 1 : 0,
            dataJson ?? string.Empty);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_ui_js_drag_start(
        [MarshalAs(UnmanagedType.LPStr)] string id,
        [MarshalAs(UnmanagedType.LPStr)] string dragType,
        [MarshalAs(UnmanagedType.LPStr)] string payloadJson,
        int hasCursor,
        int cursorX,
        int cursorY);

    /// Routes a drag-start to a node whose `draggable.onDragStart` handler is a
    /// JS function (the sim context keeps the handler in
    /// `__uiDragHandlers[id].onDragStart`). `payloadJson` is the
    /// `DraggablePayload` JSON object (pass `"{}"` when there is no payload).
    public static void UiJsDragStart(
        string nodeId, string dragType, string payloadJson,
        bool hasCursor, int cursorX, int cursorY)
    {
        runtime_ui_js_drag_start(
            nodeId, dragType, payloadJson ?? string.Empty,
            hasCursor ? 1 : 0, cursorX, cursorY);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_ui_js_drag_end(
        [MarshalAs(UnmanagedType.LPStr)] string id,
        [MarshalAs(UnmanagedType.LPStr)] string dragType,
        int dropped,
        [MarshalAs(UnmanagedType.LPStr)] string targetId,
        [MarshalAs(UnmanagedType.LPStr)] string payloadJson,
        int hasCursor,
        int cursorX,
        int cursorY);

    /// Routes a drag-end to a node whose `draggable.onDragEnd` handler is a JS
    /// function (the sim context keeps the handler in
    /// `__uiDragHandlers[id].onDragEnd`). `targetId` is the drop-off node id
    /// when dropped, or empty string when cancelled.
    public static void UiJsDragEnd(
        string nodeId, string dragType, bool dropped, string targetId,
        string payloadJson, bool hasCursor, int cursorX, int cursorY)
    {
        runtime_ui_js_drag_end(
            nodeId, dragType, dropped ? 1 : 0,
            targetId ?? string.Empty, payloadJson ?? string.Empty,
            hasCursor ? 1 : 0, cursorX, cursorY);
        DeltaPending = true;
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern bool runtime_is_actor_interruptible(
        [MarshalAs(UnmanagedType.LPStr)] string actorId);

    /// True while the actor's parked action plan was marked interruptible via
    /// ctx.allowInterrupt(); a busy, interruptible actor accepts a new action,
    /// a busy, non-interruptible actor drops it.
    public static bool IsActorInterruptible(string actorId)
    {
        return runtime_is_actor_interruptible(actorId ?? string.Empty);
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern bool runtime_is_actor_busy(
        [MarshalAs(UnmanagedType.LPStr)] string actorId);

    /// True while the actor has a parked action plan. A free actor has
    /// nothing queued: it is not running or waiting on any action.
    public static bool IsActorBusy(string actorId)
    {
        return runtime_is_actor_busy(actorId ?? string.Empty);
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_get_actor_active_action(
        [MarshalAs(UnmanagedType.LPStr)] string actorId);

    /// The name of the action whose plan is currently parked for this actor, or
    /// an empty string while the actor is free.
    public static string GetActorActiveAction(string actorId)
    {
        var ptr = runtime_get_actor_active_action(actorId ?? string.Empty);
        if (ptr == IntPtr.Zero) return string.Empty;
        try { return Marshal.PtrToStringAnsi(ptr) ?? string.Empty; }
        finally { runtime_free_string(ptr); }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern long runtime_run_iteration(long elapsedUnits);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern long runtime_get_elapsed_time_units();

    private static volatile bool _paused = false;

    // Latched by RunIteration after a tick that may have produced a UI delta.
    // The main-thread paint fetches the delta only while this is set: the tick
    // runs at 8 Hz, so fetching at 60 Hz would pay the native call on empty
    // frames. Deltas are only ever produced by RunIteration (actions queue and
    // fire on the next tick), so gating on this never drops a delta.
    public static volatile bool DeltaPending = false;

    /// True while the runtime loop is paused. While paused, {@link RunIteration}
    /// is a no-op (elapsed time does not advance), regardless of which caller
    /// drives it (the game scene's background loop thread or a direct call).
    public static bool Paused => _paused;

    public static void Pause() => _paused = true;

    public static void Resume() => _paused = false;

    public static void TogglePause() => _paused = !_paused;

    public static long RunIteration(long elapsedUnits = 0)
    {
        if (_paused) return GetElapsedTimeUnits();
        var elapsed = runtime_get_elapsed_time_units() + elapsedUnits;
        NewGameProject.Module.BehaviorStore.Process(elapsed);
        var result = runtime_run_iteration(elapsedUnits);
        DeltaPending = true;
        return result;
    }

    public static long GetElapsedTimeUnits() => runtime_get_elapsed_time_units();

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_get_entities_inside_area(
        [MarshalAs(UnmanagedType.LPStr)] string entityId,
        [MarshalAs(UnmanagedType.LPStr)] string areaId);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_free_inside_area(IntPtr ptr);

    /// The ids of the entities inside one *named* area of the entity (id
    /// ascending, self excluded, deduped across containers). The area name is
    /// required: it is resolved first, then the containment/overlap test runs.
    /// An entity with no such area — or in no container — yields an empty array.
    public static string[] GetEntitiesInsideArea(string? entityId, string? areaId)
    {
        if (entityId == null || areaId == null) return Array.Empty<string>();
        var ptr = runtime_get_entities_inside_area(entityId, areaId);
        if (ptr == IntPtr.Zero) return Array.Empty<string>();
        return ReadInsideArea(ptr);
    }

    private static string[] ReadInsideArea(IntPtr ptr)
    {
        try
        {
            var json = Marshal.PtrToStringAnsi(ptr) ?? "[]";
            using var doc = System.Text.Json.JsonDocument.Parse(json);
            var ids = new List<string>();
            if (doc.RootElement.ValueKind == System.Text.Json.JsonValueKind.Array)
            {
                foreach (var id in doc.RootElement.EnumerateArray())
                    ids.Add(id.GetString() ?? "");
            }
            return ids.ToArray();
        }
        catch { return Array.Empty<string>(); }
        finally { runtime_free_inside_area(ptr); }
    }

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_fetch_ui_state();

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_free_ui_snapshot(IntPtr ptr);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_fetch_ui_delta();

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void runtime_free_ui_delta(IntPtr ptr);

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr runtime_fetch_ui_animations();

    /// Full UI tree as a binary slab (`UiAbi.UiSnapshot`); the returned
    /// pointer stays valid until <see cref="FreeUiState"/>.
    public static IntPtr FetchUiState()
    {
        return runtime_fetch_ui_state();
    }

    public static void FreeUiState(IntPtr ptr)
    {
        if (ptr != IntPtr.Zero) runtime_free_ui_snapshot(ptr);
    }

    /// Pending delta as a binary slab (`UiAbi.UiDelta`), or IntPtr.Zero when
    /// clean. Fetching consumes the pending delta; release with
    /// <see cref="FreeUiDelta"/>.
    public static IntPtr FetchUiDelta()
    {
        return runtime_fetch_ui_delta();
    }

    public static void FreeUiDelta(IntPtr ptr)
    {
        if (ptr != IntPtr.Zero) runtime_free_ui_delta(ptr);
    }

    public static string FetchUiAnimations()
    {
        var ptr = runtime_fetch_ui_animations();
        if (ptr == IntPtr.Zero) return string.Empty;
        try { return Marshal.PtrToStringAnsi(ptr) ?? string.Empty; }
        finally { runtime_free_string(ptr); }
    }

    private delegate void LogCallback([MarshalAs(UnmanagedType.LPStr)] string message);
    private static Action<string>? userLogCallback;
    private static LogCallback? nativeLogCallback;

    [DllImport(LIB_NAME, CallingConvention = CallingConvention.Cdecl)]
    private static extern void register_logger(IntPtr callback);

    public static bool HasLogger => userLogCallback != null;

    public static void Log(string message) => userLogCallback?.Invoke(message);

    public static void ClearLogger()
    {
        userLogCallback = null;
        nativeLogCallback = null;
    }

    public static void RegisterLogger(Action<string> callback)
    {
        if (userLogCallback != null)
            return;

        userLogCallback = callback;
        nativeLogCallback = (message) => userLogCallback?.Invoke(message);
        IntPtr funcPtr = Marshal.GetFunctionPointerForDelegate(nativeLogCallback);
        register_logger(funcPtr);
    }
}
