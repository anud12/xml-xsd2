using Godot;
using NewGameProject.Runtime;
using NewGameProject.UI;
using System.Text.Json;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Input and hover interactivity: onInputWhileHovered action emission (the
/// triggering input rides the handler context), hover background swap, hover
/// outline, and hover enter/exit actions.
public partial class UiWindow
{
    /// True when the hover was wired with stopPropagation (the window consumes
    /// hover events so ancestors do not fire).
    public bool HoverStopsPropagation => _hoverStopPropagation;

    public string? HoverEmitAction => _hoverEmitAction;

    (int Key, double Length)[]? _trackColumns, _trackRows;
    float _trackOffsetX, _trackOffsetY;
    bool _guiInputWired;
    // Legacy onInputWhileHovered: the handler is a JS function kept by the sim
    // context; the node's options carry the "__jsHandler" marker instead of a
    // plan.
    bool _onInputJs;
    bool _hoverWindowJs;
    bool _hoverWindowEnterPending;
    // Resize drag state (resizable windows).
    bool _resizeWired;
    // Active resize edge flags (bitmask) during a drag: 1 = left, 2 = right,
    // 4 = top, 8 = bottom. A corner sets two bits.
    int _resizeEdge;
    Godot.Vector2 _resizeStartSize = Godot.Vector2.Zero;
    Godot.Vector2 _resizeStartPos = Godot.Vector2.Zero;
    Godot.Vector2 _resizeStartMouse = Godot.Vector2.Zero;
    bool _resizing;
    const int EdgeLeft = 1, EdgeRight = 2, EdgeTop = 4, EdgeBottom = 8;
    const float ResizeHitZone = 6f; // px edge/corner hit thickness
    int ResizeHitZoneNow => (int)Math.Max(_borderWidth, ResizeHitZone);
    // On-top edge grips: keep the 6px resize hit zones reachable even when
    // content (e.g. an entity list) fills the window to its edges.
    Godot.Control[] _resizeGrips;

    /// onInputWhileHovered: inputs that land on the window while the pointer
    /// hovers it — mouse button presses/releases, mouse motion, and key
    /// events. The legacy string / steps-plan forms emit the named action on
    /// PRESS only (the pre-rename onClick intent); the JS-handler form sees
    /// every event on ctx.input (the full Godot-modeled event; the resolved
    /// grid cell rides along as ctx.input.cursor) and filters via its own
    /// combination.
    /// onHover: while hovered the node's background is swapped (the hover
    /// animation's first frame) and/or a nine-patch outline is shown,
    /// reverting on exit; an optional emitAction fires enter/exit.
    void WireInteractivity(UiNodeData node, JsonElement opts)
    {
        _trackColumns = _trackRows = null;
        _trackOffsetX = _trackOffsetY = 0;
        if (opts.ValueKind == JsonValueKind.Undefined) return;
        if (opts.TryGetProperty("resolvedTrackAxes", out var axes))
        {
            static (int, double)[] ReadAxis(JsonElement axis)
            {
                var tracks = new System.Collections.Generic.List<(int, double)>();
                foreach (var entry in axis.EnumerateArray())
                    if (entry.GetArrayLength() == 2 && entry[0].TryGetInt32(out var key))
                        tracks.Add((key, entry[1].GetDouble()));
                return tracks.ToArray();
            }
            _trackColumns = ReadAxis(axes.GetProperty("columns"));
            _trackRows = ReadAxis(axes.GetProperty("rows"));
            if (axes.TryGetProperty("offsetX", out var offsetX)) _trackOffsetX = offsetX.GetSingle();
            if (axes.TryGetProperty("offsetY", out var offsetY)) _trackOffsetY = offsetY.GetSingle();
        }

        // A container view (entityList / areaOutlineView) fills its host window.
        // It must behave like a division for mouse input: pass through so the
        // host's edge/corner resize drags reach the host, and suppress its own
        // onInputWhileHovered over those zones (see OnGuiInput). The flag
        // distinguishes it from a board panel (whose container lives in the
        // layout spec and keeps Stop filtering). Setting Pass here (not only
        // when the handler is present) is what makes a host carrying an
        // entityList corner-resizable: the entityList is a division with no
        // handler, so without this it would keep Godot's default Stop filter
        // and swallow the host's corner press. Its interactive item children
        // carry their own filters and are unaffected.
        if (opts.TryGetProperty("containerView", out var cvFlag)
            && cvFlag.ValueKind == JsonValueKind.True)
        {
            _isDivision = true;
            MouseFilter = MouseFilterEnum.Pass;
        }

        // Generated empty track cells are decorative; let clicks bubble to
        // the view rather than swallowing them as ordinary windows do.
        if (_nodeId.StartsWith("$$trackViewEmpty:", StringComparison.Ordinal))
            MouseFilter = MouseFilterEnum.Pass;

        // Empty grid cells named $$gridEmpty: are decorative passive tiles;
        // let presses bubble up to the layers below rather than being
        // swallowed as ordinary windows do.
        if (_nodeId.StartsWith("$$gridEmpty:", StringComparison.Ordinal))
            MouseFilter = MouseFilterEnum.Pass;

        // A BARE decorative division (panel) — no input handler, no hover
        // window, no drag-and-drop role, not a container view or generated
        // cell — must not swallow presses meant for the layers below: a
        // large decorative panel would cover them with Godot's default Stop
        // filter. Interactive divisions keep their filters (the
        // onInputWhileHovered block below pins Pass/Stop; the drag-drop
        // wiring pins Stop; the branches above pin Pass).
        if (_isDivision
            && !opts.TryGetProperty("containerView", out _)
            && !_nodeId.StartsWith("$$", StringComparison.Ordinal)
            && !opts.TryGetProperty("onInputWhileHovered", out _)
            && !opts.TryGetProperty("onHover", out _))
            MouseFilter = MouseFilterEnum.Ignore;

        if (opts.TryGetProperty("onInputWhileHovered", out var onInput))
        {
            // A division (panel) inside a host window passes mouse input through
            // so the host's edge/corner resize drags reach the host; a division
            // suppresses its own onInputWhileHovered over those zones (see
            // OnGuiInput).
            MouseFilter = _isDivision ? MouseFilterEnum.Pass : MouseFilterEnum.Stop;
            if (!_guiInputWired)
            {
                _guiInputWired = true;
                GuiInput += OnGuiInput;
            }
            if (onInput.ValueKind == JsonValueKind.String)
            {
                var s = onInput.GetString();
                if (s == "__jsHandler")
                    _onInputJs = true;
                else
                    // Legacy string form: a single named action, no cursor args.
                    _onInputAction = s;
            }
            else if (onInput.ValueKind == JsonValueKind.Object
                && onInput.TryGetProperty("steps", out var st)
                && st.ValueKind == JsonValueKind.Array
                && st.GetArrayLength() > 0)
            {
                _onInputAction = null;
                _onInputStepsJson = onInput.GetRawText();
            }
        }

        // The container this panel represents; the cursor cell is resolved from
        // its sizeX/sizeY at click time (independent of the layout tracks).
        _spatialGroupId = null;
        if (opts.TryGetProperty("group", out var ctr)
            && ctr.ValueKind == JsonValueKind.String)
        {
            var cid = ctr.GetString();
            if (!string.IsNullOrEmpty(cid)) _spatialGroupId = cid;
        }

        _hoverWindowJs = false;
        if (!opts.TryGetProperty("onHover", out var hover)
            || hover.ValueKind != JsonValueKind.Object)
            return;

        _hoverWindowJs = hover.TryGetProperty("__jsHandler", out var handler)
            && handler.ValueKind == JsonValueKind.String && handler.GetString() == "hoverWindow";

        if (hover.TryGetProperty("emitAction", out var ea)
            && ea.ValueKind == JsonValueKind.String)
            _hoverEmitAction = ea.GetString();

        _hoverStopPropagation = hover.TryGetProperty("stopPropagation", out var sp)
            && sp.ValueKind == JsonValueKind.True;

        if (hover.TryGetProperty("background", out var hb))
        {
            ResolveHoverBackground(hb);
            _hoverBackgroundPaint = ParsePaintSpec(hover, "backgroundPaint", UiPaintSpec.Cover);
        }

        // Hover outline: { texture, thickness } — a nine-patch that appears on
        // mouse enter and hides on exit. The texture arrives as an archive
        // path (the first frame of the hover animation, aliased by the
        // node store).
        if (hover.TryGetProperty("texture", out var htx)
            && htx.ValueKind == JsonValueKind.String)
        {
            var thickness = hover.TryGetProperty("thickness", out var th)
                && th.ValueKind == JsonValueKind.Number
                ? (int)th.GetDouble()
                : 0;
            var outlinePaint = ParsePaintSpec(hover, "texturePaint", UiPaintSpec.FrameCentered(thickness));
            EnsureHoverOutline(htx.GetString(), thickness, outlinePaint);
        }

        if (!_hoverWired
            && (_hoverWindowJs || _hoverEmitAction != null
                || _hoverTexture != null
                || _hoverColor.HasValue
                || _hoverOutline != null))
        {
            _hoverWired = true;
            MouseEntered += OnMouseEntered;
            MouseExited += OnMouseExited;
        }
    }

    /// True when this window declares its own input handler (action name, click
    /// plan, or legacy JS handler).
    internal bool HasInputHandler => _onInputAction != null || _onInputStepsJson != null || _onInputJs;

    /// True when a descendant window with its own onInputWhileHovered covers
    /// the point — the input belongs to the top-most such node, not to this
    /// one. Mouse button events (any button, press and release) and motion
    /// land here while this window is under the cursor; key events are routed
    /// geometrically by RootNode.DispatchHoveredKeyInput (see
    /// DispatchKeyInput).
    void OnGuiInput(InputEvent evt)
    {
        // The event Position is viewport-relative; derive the node-local
        // position from the global one through the full transform chain so
        // offset/zoomed (camera) windows resolve click geometry exactly like
        // the layered pass-through router does.
        if (evt is InputEventMouseButton mb)
            EmitInputMouseButton(mb, GetGlobalTransformWithCanvas().AffineInverse() * mb.GlobalPosition, mb.GlobalPosition);
        else if (evt is InputEventMouseMotion mm)
            EmitInputMouseMotion(mm);
    }

    /// Dispatches this window's input handler for a mouse button event (any
    /// button, press or release) at the given window-local position. Returns
    /// true when the input was consumed (handled). Shared by the native
    /// GuiInput path and the layered click pass-through router
    /// (RootNode.RouteLayeredClick) so a routed dispatch reuses the exact
    /// same action/plan/traceability/handled logic; a routed press receives
    /// target-local coordinates computed by the router. The JS-handler form
    /// receives the full Godot-modeled event descriptor (see
    /// <see cref="UiInputEvent"/>) and reacts to every button state — its
    /// predicates decide; the legacy string / steps-plan forms fire on press
    /// only, keeping the pre-rename onClick intent. Traceability records
    /// button presses only.
    internal bool EmitInputMouseButton(InputEventMouseButton mb, Godot.Vector2 localPos, Godot.Vector2 globalPos)
    {
        if (!HasInputHandler)
            return false;
        // A division shares its host window's edges; a press inside the
        // host's resize hit zone is a resize drag, not a panel click, so let
        // it pass to the host untouched.
        if (_isDivision && ResizeEdgeAt(localPos) != 0)
            return false;
        // Each window emits its own action when clicked; the top-most
        // clicked node is the one under the cursor (a child window
        // covering the point consumes the event before the parent).
        var json = UiInputEvent.MouseButton(mb);
        if (_onInputJs)
        {
            var (col, row) = ResolveCursorCell(localPos);
            // The JS form's predicates decide consumption: only a consumed
            // dispatch stops the native GUI walk, so a rejected button (e.g.
            // a wheel press over a right-click-only map panel) keeps bubbling
            // to the ancestors — the camera clip's wheel zoom and host
            // handlers still receive it.
            bool consumed = RuntimeInterop.UiJsInput(_nodeId, col, row, json);
            if (mb.Pressed)
                UiTraceability.RecordClick(_nodeId, globalPos);
            if (consumed)
                GetViewport().SetInputAsHandled();
            return consumed;
        }
        else if (_onInputAction != null)
        {
            // Legacy string form: press-only — the release of the same click
            // must not re-fire the action (the pre-rename onClick intent).
            if (mb.Pressed)
            {
                RuntimeInterop.emitAction(_onInputAction);
                UiTraceability.RecordClick(_nodeId, globalPos);
            }
        }
        else if (mb.Pressed)
            // Legacy steps plan: same press-only gate as the string form.
            ExecuteInputPlan(localPos, globalPos, true);
        GetViewport().SetInputAsHandled();
        return true;
    }

    /// Dispatches this window's input handler for a mouse motion event while
    /// the pointer is over it. Motion reaches the JS-handler form only — the
    /// legacy string / steps-plan forms keep the press-only onClick intent and
    /// never see motion. Motion is not trace-recorded (traceability records
    /// clicks).
    internal void EmitInputMouseMotion(InputEventMouseMotion mm)
    {
        // JS-handler gate first: the legacy string / steps-plan forms
        // (subsumed by HasInputHandler) are press-only and never see motion,
        // so bail before any work. They also do not mark the event handled:
        // a legacy division (Pass filter) therefore lets the motion continue
        // up the tree to an ancestor window's handler, while a legacy window
        // (Stop filter) already stops the propagation natively. Only
        // JS-handler windows claim motion explicitly (see below).
        if (!_onInputJs)
            return;
        var localPos = mm.Position;
        if (_isDivision && ResizeEdgeAt(localPos) != 0)
            return;
        var (col, row) = ResolveCursorCell(localPos);
        RuntimeInterop.UiJsInput(_nodeId, col, row, UiInputEvent.MouseMotion(mm));
        // Mark handled: in Godot 4 a handled event stops ancestor GuiInput
        // delivery (Viewport::_gui_call_input breaks on the handled flag), so
        // the motion stays with this window instead of also firing a host
        // window's handler over this window's rect — the same top-most-owner
        // rule the button path follows. Camera gestures are unaffected: the
        // camera's Node._Input runs before GuiInput.
        GetViewport().SetInputAsHandled();
    }

    /// Dispatches this window's input handler for a key event routed by
    /// RootNode.DispatchHoveredKeyInput (the top-most handler window under
    /// the mouse owns it). Returns true when the window declares an input
    /// handler (HasInputHandler): the JS-handler form runs on every key
    /// event, while the legacy string / steps-plan forms run on press only —
    /// a legacy release still returns true without any handler running.
    /// False when the window declares no handler. The event is deliberately
    /// not consumed here so window-level bindings (pin keys, camera pan)
    /// keep receiving it.
    internal bool DispatchKeyInput(InputEventKey key, Godot.Vector2 globalMouse)
    {
        if (!HasInputHandler)
            return false;
        var localPos = GetGlobalTransformWithCanvas().AffineInverse() * globalMouse;
        if (_onInputJs)
        {
            var (col, row) = ResolveCursorCell(localPos);
            RuntimeInterop.UiJsInput(_nodeId, col, row, UiInputEvent.Key(key));
        }
        else if (_onInputAction != null)
        {
            // Legacy string form: press-only, like the button path.
            if (key.Pressed)
                RuntimeInterop.emitAction(_onInputAction);
        }
        else if (key.Pressed)
            // Legacy steps plan: same press-only gate.
            ExecuteInputPlan(localPos, globalMouse, false);
        return true;
    }

    // ─── Layered click pass-through ─────────────────────────────────────────

    const string HoverWindowIdSuffix = ":hover-window";
    // True once the GuiInput forwarder for the layered pass-through has been
    // subscribed (one-shot; event-time checks retire stale routing).
    bool _layerPassThroughWired;
    // True when THIS window flipped its MouseFilter to Pass for the layered
    // pass-through, plus the pre-flip value. The passive filter must never
    // stick: when the window stops being a click-less covering view (a delta
    // reparents it, adds an onInputWhileHovered, makes it resizable, wires
    // drag/drop…), EvaluateLayerPassThrough restores the recorded filter.
    bool _layerPassThroughFilterApplied;
    MouseFilterEnum _layerPassThroughPrevFilter;
    // True when this window's flow container (box/grid) was flipped to Ignore
    // to mirror the window's own passive filter (see EvaluateLayerPassThrough).
    bool _boxPassThroughApplied;

    /// Decides (called by RootNode.LayoutPasses every frame, after reparenting
    /// has settled the tree) whether this window is an explicitly-placed
    /// covering view without an input handler of its own: a DIRECT child of a
    /// host window (the layered placement a panel x/y produces) — not a
    /// flow/positioned item cell — with no interactive chrome of its own. Such
    /// a view must stay passive (Pass) so a press on it is not swallowed, and
    /// its GuiInput forwarder routes such presses to the click-capable branch
    /// painted below it inside the same authored host (see
    /// RootNode.RouteLayeredClick). Scoped deliberately: item cells (flow /
    /// positioned children), windows with their own handler, resize chrome,
    /// title bar, drag/drop role, camera, or transient hover windows keep
    /// today's behaviour untouched. The forwarder re-checks every condition at
    /// event time, so a delta update that adds a handler or resizability
    /// retires the routing immediately.
    ///
    /// Filter handling is deliberately minimal (no sticky passive filter):
    /// the window's MouseFilter is only flipped when it would actually swallow
    /// the press — a window that is already passive (e.g. a container-view
    /// window) is left untouched, and a native Stop control keeps receiving
    /// its own GuiInput as usual. The flip is recorded and restored when the
    /// window later becomes ineligible.
    internal void EvaluateLayerPassThrough()
    {
        // A window's flow container (box/grid) covers the FULL window rect
        // (FullRect anchors) and would re-admit — via the native bubble to
        // its parent — a press the window itself skipped with MouseFilter
        // Ignore (an empty container spanning the whole decorative panel
        // would re-route its presses into the panel's ancestors). Mirror
        // the passive filter onto the containers, and restore them when the
        // window becomes interactive again (a delta rewire adding a handler).
        if (MouseFilter == MouseFilterEnum.Ignore)
        {
            foreach (var container in new[] { GetNodeOrNull<Godot.Control>("box"), GetNodeOrNull<Godot.Control>("grid") })
            {
                if (container != null && container.MouseFilter != MouseFilterEnum.Ignore)
                {
                    _boxPassThroughApplied = true;
                    container.MouseFilter = MouseFilterEnum.Ignore;
                }
            }
        }
        else if (_boxPassThroughApplied)
        {
            foreach (var container in new[] { GetNodeOrNull<Godot.Control>("box"), GetNodeOrNull<Godot.Control>("grid") })
            {
                if (container != null && container.MouseFilter == MouseFilterEnum.Ignore)
                    container.MouseFilter = MouseFilterEnum.Pass;
            }
            _boxPassThroughApplied = false;
        }

        bool eligible = HasWindowXY
            // An explicitly passive window (MouseFilter Ignore — e.g. a bare
            // decorative division) stays passive: Godot's hit test skips it
            // entirely, so the press lands on the control actually painted
            // below (any branch, not just the same host) — strictly better
            // than the Pass + route dance below, which only reaches
            // candidates inside the covering's own host and lets the press
            // bubble to the host's own handler when no candidate exists.
            && MouseFilter != MouseFilterEnum.Ignore
            && !HasInputHandler
            && !_resizable
            && _titleBar == null
            && !_dragSource
            && !_dropTarget
            && !CameraActive
            && !_nodeId.EndsWith(HoverWindowIdSuffix, StringComparison.Ordinal)
            // Layered placement: a direct child of a host window. Item cells
            // and other generated content live in the parent's flow container
            // (box/grid/positioned) and must keep their consuming filters.
            && GetParent() is UiWindow;
        if (!eligible)
        {
            // Restore the filter this window flipped, so a stale Pass cannot
            // stick after eligibility is lost. Only restore while nothing
            // else has changed the filter since (an external rewire — resize,
            // drag/drop, camera — replaces the value outright).
            if (_layerPassThroughFilterApplied
                && MouseFilter == MouseFilterEnum.Pass)
                MouseFilter = _layerPassThroughPrevFilter;
            _layerPassThroughFilterApplied = false;
            return;
        }
        // Flip the filter ONLY when it would actually swallow the press:
        // already-passive windows need no change (and keep whatever made them
        // passive); native Stop controls that receive their own GuiInput are
        // excluded from eligibility by construction.
        if (MouseFilter != MouseFilterEnum.Pass)
        {
            _layerPassThroughPrevFilter = MouseFilter;
            _layerPassThroughFilterApplied = true;
            MouseFilter = MouseFilterEnum.Pass;
        }
        if (_layerPassThroughWired)
            return;
        _layerPassThroughWired = true;
        GuiInput += OnLayerPassThroughGuiInput;
    }

    void OnLayerPassThroughGuiInput(InputEvent evt)
    {
        // Event-time eligibility re-check (see EvaluateLayerPassThrough).
        if (!HasWindowXY || HasInputHandler || _resizable || _titleBar != null
            || _dragSource || _dropTarget || CameraActive
            || _nodeId.EndsWith(HoverWindowIdSuffix, StringComparison.Ordinal)
            || !IsVisibleInTree())
            return;
        if (evt is not InputEventMouseButton mb
            || mb.ButtonIndex == MouseButton.None)
            return;
        // The covering must sit directly under a window host: the router only
        // considers branches inside that same authored host.
        if (GetParent() is not UiWindow)
            return;
        // A press inside a resizable ancestor's edge/corner hit zone is a
        // resize gesture on that ancestor, not a click: leave it to bubble.
        for (Node? n = GetParent(); n != null; n = n.GetParent())
            if (n is UiWindow ancestor && ancestor.IsResizable
                && ancestor.ResizeEdgeAtGlobal(mb.GlobalPosition) != 0)
                return;
        for (Node? n = this; n != null; n = n.GetParent())
            if (n is RootNode root) { root.RouteLayeredClick(this, mb); break; }
    }

    /// The resize-edge bitmask at a global point (used by the layered click
    /// router to keep a candidate window's resize chrome out of click routing).
    internal int ResizeEdgeAtGlobal(Godot.Vector2 global)
        => ResizeEdgeAt(GetGlobalTransformWithCanvas().AffineInverse() * global);

    /// Wires resize drag input for a resizable window. The window consumes
    /// mouse input (MouseFilter.Stop) so edge/corner hit zones receive
    /// GuiInput even when the window also has an onInputWhileHovered.
    public void WireResizeInput()
    {
        if (_resizeWired) return;
        _resizeWired = true;
        MouseFilter = MouseFilterEnum.Stop;
        GuiInput += OnResizeGuiInput;
    }

    /// Resize drag handler: on left-press inside an edge/corner hit zone, begin
    /// resizing; while resizing, follow the mouse to grow/shrink the window on
    /// the active edge(s) (shifting position when the top/left edge moves, so
    /// the opposite edge stays put); on release, persist the new size. All four
    /// edges and corners are active.
    public bool IsResizable => _resizable;
    public bool IsResizing => _resizing;

    void OnResizeGuiInput(InputEvent evt)
    {
        if (!_resizable) return;
        // While a compatible drag is in flight over this drop target, the corner
        // hit zones stay inert (no resize, no resize cursor) so a drag can never
        // be mistaken for a corner-resize; normal use (no drag in flight) keeps
        // the window fully resizable.
        if (_dropFeedbackState != DropFeedbackState.None) return;
        if (evt is InputEventMouseButton mb && mb.ButtonIndex == MouseButton.Left)
        {
            if (mb.Pressed)
                BeginResizeAtLocal(mb.Position, mb.GlobalPosition);
            else if (_resizing)
                EndResizeAtLocal(mb.Position);
        }
        else if (evt is InputEventMouseMotion mm)
        {
            if (_resizing)
                UpdateResizeMotion(mm.GlobalPosition);
            else
                // Hover feedback: show the resize cursor over an edge/corner
                // hit zone, restore the default arrow elsewhere.
                ApplyResizeCursor(ResizeEdgeAt(mm.Position));
        }
    }

    /// Begins a resize drag from a window-local press point (no-op when the
    /// point is outside every edge/corner hit zone). Shared with the title
    /// bar, which forwards presses that land in the window's resize zones.
    void BeginResizeAtLocal(Godot.Vector2 localPos, Godot.Vector2 globalMouse)
    {
        var edge = ResizeEdgeAt(localPos);
        if (edge == 0) return;
        _resizing = true;
        _resizeEdge = edge;
        _resizeStartSize = Size;
        _resizeStartPos = Position;
        _resizeStartMouse = globalMouse;
        ApplyResizeCursor(_resizeEdge);
        GetViewport().SetInputAsHandled();
    }

    /// One motion step of an active resize drag: grows/shrinks the window on
    /// the active edge(s) toward the global mouse point, shifting position so
    /// the opposite edge stays put.
    void UpdateResizeMotion(Godot.Vector2 globalMouse)
    {
        var delta = globalMouse - _resizeStartMouse;
        var newSize = _resizeStartSize;
        var newPos = _resizeStartPos;
        // keepAspectRatio only takes effect when BOTH axes are enabled (a
        // single-axis resize has no ratio to lock); otherwise the enabled
        // edges resize freely (the disabled axis stays fixed via edge masking).
        if (_resizableKeepAspect && _resizableHorizontal && _resizableVertical)
            KeepAspectResize(delta, _resizeEdge, ref newSize, ref newPos);
        else
        {
            if ((_resizeEdge & EdgeRight) != 0)
                newSize.X = Math.Max(1f, _resizeStartSize.X + delta.X);
            if ((_resizeEdge & EdgeLeft) != 0)
            {
                var w = _resizeStartSize.X - delta.X;
                if (w < 1f) w = 1f;
                newPos.X = _resizeStartPos.X + (_resizeStartSize.X - w);
                newSize.X = w;
            }
            if ((_resizeEdge & EdgeBottom) != 0)
                newSize.Y = Math.Max(1f, _resizeStartSize.Y + delta.Y);
            if ((_resizeEdge & EdgeTop) != 0)
            {
                var h = _resizeStartSize.Y - delta.Y;
                if (h < 1f) h = 1f;
                newPos.Y = _resizeStartPos.Y + (_resizeStartSize.Y - h);
                newSize.Y = h;
            }
        }
        Position = newPos;
        Size = newSize;
        _userSize = newSize;
        if (newPos != _resizeStartPos)
        {
            _hasUserPosition = true;
            _userPosition = newPos;
        }
        CustomMinimumSize = newSize;
        GetViewport().SetInputAsHandled();
    }

    /// Ends an active resize drag, restoring the cursor to whatever edge the
    /// window-local release point sits on (0 = default arrow).
    void EndResizeAtLocal(Godot.Vector2 localPos)
    {
        _resizing = false;
        _resizeEdge = 0;
        ApplyResizeCursor(ResizeEdgeAt(localPos));
        GetViewport().SetInputAsHandled();
    }

    /// Aspect-ratio-preserving resize: the width:height ratio is locked to the
    /// declared starting size. The dominant axis delta (the one that produces
    /// the larger proportional change) drives the scale, so the opposite edge
    /// lags by a sub-pixel amount that is rounded to zero — the window stays
    /// proportional to within a pixel.
    void KeepAspectResize(
        Godot.Vector2 delta, int edge,
        ref Godot.Vector2 newSize, ref Godot.Vector2 newPos)
    {
        var startAspect = _resizeStartSize.X / Mathf.Max(1f, _resizeStartSize.Y);

        // Candidate scale factors from each active edge. The dominant edge
        // (largest |proportional delta|) wins; the other axis follows.
        float scale = 1f;
        float dominant = 0f;
        if ((edge & EdgeRight) != 0)
        {
            var s = (_resizeStartSize.X + delta.X) / _resizeStartSize.X;
            if (Math.Abs(s - 1f) > Math.Abs(dominant)) { dominant = s - 1f; scale = s; }
        }
        if ((edge & EdgeLeft) != 0)
        {
            var w = _resizeStartSize.X - delta.X;
            var s = w / _resizeStartSize.X;
            if (Math.Abs(s - 1f) > Math.Abs(dominant)) { dominant = s - 1f; scale = s; }
        }
        if ((edge & EdgeBottom) != 0)
        {
            var s = (_resizeStartSize.Y + delta.Y) / _resizeStartSize.Y;
            if (Math.Abs(s - 1f) > Math.Abs(dominant)) { dominant = s - 1f; scale = s; }
        }
        if ((edge & EdgeTop) != 0)
        {
            var h = _resizeStartSize.Y - delta.Y;
            var s = h / _resizeStartSize.Y;
            if (Math.Abs(s - 1f) > Math.Abs(dominant)) { dominant = s - 1f; scale = s; }
        }

        var nw = Math.Max(1f, _resizeStartSize.X * scale);
        var nh = Math.Max(1f, nw / startAspect);
        newSize = new Godot.Vector2(nw, nh);

        // Shift position so the opposite edge/corner stays put.
        if ((edge & EdgeLeft) != 0)
            newPos.X = _resizeStartPos.X + (_resizeStartSize.X - nw);
        if ((edge & EdgeTop) != 0)
            newPos.Y = _resizeStartPos.Y + (_resizeStartSize.Y - nh);
    }

    /// Maps the active edge bitmask to the matching Godot resize cursor
    /// (arrow when 0 = not over a hit zone) and applies it to the viewport.
    Godot.Control.CursorShape CursorShapeForEdge(int edge)
    {
        var left = (edge & EdgeLeft) != 0;
        var right = (edge & EdgeRight) != 0;
        var top = (edge & EdgeTop) != 0;
        var bottom = (edge & EdgeBottom) != 0;
        if (left && right) return Godot.Control.CursorShape.Hsize;
        if (top && bottom) return Godot.Control.CursorShape.Vsize;
        // Diagonals: the resize arrow runs from the top-left to the bottom-
        // right (NW-SE) for the top-left / bottom-right corners, and from the
        // top-right to the bottom-left (NE-SW) for the top-right / bottom-left
        // corners. Godot names these by the first two letters of the diagonal
        // direction.
        if (top && left) return Godot.Control.CursorShape.Fdiagsize;
        if (bottom && right) return Godot.Control.CursorShape.Fdiagsize;
        if (top && right) return Godot.Control.CursorShape.Bdiagsize;
        if (bottom && left) return Godot.Control.CursorShape.Bdiagsize;
        if (left || right) return Godot.Control.CursorShape.Hsize;
        if (top || bottom) return Godot.Control.CursorShape.Vsize;
        return Godot.Control.CursorShape.Arrow;
    }

    void ApplyResizeCursor(int edge)
    {
        var shape = CursorShapeForEdge(edge);
        // The window's own control cursor: Godot applies the hovered control's
        // shape to the display server each frame, so this is authoritative for
        // the area the window covers.
        MouseDefaultCursorShape = shape;
    }

    /// The active resize edge bitmask at a local point: left/right/top/bottom
    /// edges and their corners; 0 when not over any hit zone.
    int ResizeEdgeAt(Godot.Vector2 local)
    {
        var w = Size.X;
        var h = Size.Y;
        int edge = 0;
        // Keep the host hit test aligned with the grips and configured border.
        var hitZone = ResizeHitZoneNow;
        if (local.X <= hitZone) edge |= EdgeLeft;
        if (local.X >= w - hitZone) edge |= EdgeRight;
        if (local.Y <= hitZone) edge |= EdgeTop;
        if (local.Y >= h - hitZone) edge |= EdgeBottom;
        // Mask out disabled axes (opt-in per axis): a disabled axis contributes
        // no edges, so a corner over a disabled axis degrades to the single
        // enabled edge (or nothing when neither axis is enabled there).
        if (!_resizableHorizontal) edge &= ~(EdgeLeft | EdgeRight);
        if (!_resizableVertical) edge &= ~(EdgeTop | EdgeBottom);
        return edge;
    }

    /// Creates the four invisible, on-top edge grips for a resizable window.
    /// Each sits in a 6px resize hit zone above all content (scroll container,
    /// entity list, overlay bars), so an edge/corner press lands on the grip
    /// (Stop) instead of a content window underneath (which is Stop by default
    /// and would otherwise consume the press before it reached the host's
    /// resize path). The grip forwards the press to the host's resize state
    /// machine; the edge is re-derived from the host-local point, so a corner
    /// press on either overlapping edge grip still resolves to the corner.
    void EnsureResizeGrips()
    {
        if (!_resizable || _resizeGrips != null) return;
        // Only create grips for the enabled axes (opt-in per axis): horizontal
        // adds the left/right grips, vertical the top/bottom grips.
        var grips = new List<Godot.Control>();
        if (_resizableHorizontal)
        {
            grips.Add(CreateResizeGrip("__resizeGripLeft",   0f, 0f, 0f, 1f,  0f,           0f,           ResizeHitZoneNow, 0f));
            grips.Add(CreateResizeGrip("__resizeGripRight",  1f, 0f, 1f, 1f, -ResizeHitZoneNow, 0f,           0f,           0f));
        }
        if (_resizableVertical)
        {
            grips.Add(CreateResizeGrip("__resizeGripTop",    0f, 0f, 1f, 0f,  0f,           0f,           0f,           ResizeHitZoneNow));
            grips.Add(CreateResizeGrip("__resizeGripBottom", 0f, 1f, 1f, 1f,  0f,          -ResizeHitZoneNow, 0f,           0f));
        }
        _resizeGrips = grips.ToArray();
    }

    Godot.Control CreateResizeGrip(
        string name,
        float anchorL, float anchorT, float anchorR, float anchorB,
        float offL, float offT, float offR, float offB)
    {
        var grip = new ColorRect
        {
            Name = name,
            Color = Colors.Transparent,
            MouseFilter = MouseFilterEnum.Stop,
            AnchorLeft = anchorL, AnchorTop = anchorT,
            AnchorRight = anchorR, AnchorBottom = anchorB,
            OffsetLeft = offL, OffsetTop = offT,
            OffsetRight = offR, OffsetBottom = offB,
        };
        AddChild(grip);
        // Capture this grip so the shared handler can set its hover cursor:
        // Godot applies the hovered control's shape, not the host's, so the
        // resize cursor must be set on the grip itself.
        grip.GuiInput += evt => OnResizeGripGuiInput(grip, evt);
        return grip;
    }

    void OnResizeGripGuiInput(Godot.Control grip, InputEvent evt)
    {
        if (!_resizable) return;
        // A drop-drag in flight over this window keeps the grips inert (no
        // resize, no resize cursor), mirroring the host's own resize path.
        if (_dropFeedbackState != DropFeedbackState.None) return;
        if (evt is InputEventMouseButton mb && mb.ButtonIndex == MouseButton.Left)
        {
            var local = GetGlobalTransform().AffineInverse() * mb.GlobalPosition;
            if (mb.Pressed)
            {
                // The grip is the hovered control Godot applies, so set its
                // shape too (BeginResizeAtLocal sets the host's own shape).
                grip.MouseDefaultCursorShape = CursorShapeForEdge(ResizeEdgeAt(local));
                BeginResizeAtLocal(local, mb.GlobalPosition);
            }
            else if (_resizing)
            {
                EndResizeAtLocal(local);
            }
            GetViewport().SetInputAsHandled();
        }
        else if (evt is InputEventMouseMotion mm)
        {
            if (_resizing)
            {
                UpdateResizeMotion(mm.GlobalPosition);
                GetViewport().SetInputAsHandled();
            }
            else
            {
                // Hover feedback: set the resize cursor on the grip (the
                // hovered control) and the host (the window's own cursor
                // property, as the direct resize path does).
                var local = GetGlobalTransform().AffineInverse() * mm.GlobalPosition;
                var edge = ResizeEdgeAt(local);
                grip.MouseDefaultCursorShape = CursorShapeForEdge(edge);
                ApplyResizeCursor(edge);
            }
        }
    }

    /// Resolves the input plan captured at panel-definition time: each
    /// cursor symbol in a step's args is replaced by the local grid cell
    /// (col, row) of the click; non-grid panels resolve to (0, 0). The
    /// concrete action + args are then emitted on the C# side.
    void ExecuteInputPlan(Godot.Vector2 localPos, Godot.Vector2 pointer, bool recordTrace = true)
    {
        try
        {
            using var doc = JsonDocument.Parse(_onInputStepsJson);
            var (col, row) = ResolveCursorCell(localPos);
            foreach (var step in doc.RootElement.GetProperty("steps").EnumerateArray())
            {
                var action = step.GetProperty("action").GetString() ?? "";
                string argsJson = "{}";
                if (step.TryGetProperty("args", out var argsEl)
                    && argsEl.ValueKind == JsonValueKind.Object)
                {
                    var sb = new System.Text.StringBuilder("{");
                    bool first = true;
                    foreach (var prop in argsEl.EnumerateObject())
                    {
                        if (!first) sb.Append(',');
                        first = false;
                        sb.Append('"').Append(prop.Name).Append("\":");
                        if (prop.Value.ValueKind == JsonValueKind.Object
                            && prop.Value.TryGetProperty("__cursor", out var cur))
                        {
                            var axis = cur.GetString();
                            sb.Append(axis == "y" ? row : col);
                        }
                        else
                        {
                            sb.Append(prop.Value.GetRawText());
                        }
                    }
                    sb.Append('}');
                    argsJson = sb.ToString();
                }
                RuntimeInterop.emitAction(action, argsJson);
                if (recordTrace)
                    UiTraceability.RecordClick(_nodeId, pointer);
            }
        }
        catch (Exception ex)
        {
            RuntimeInterop.Log($"ui: onInputWhileHovered plan error: {ex.Message}");
        }
    }

    /// The cell (col, row) for a click position. When this panel represents a
    /// container, the cell is resolved from the container's sizeX/sizeY by
    /// proportion of the click within the window (independent of the declared
    /// layout tracks). Otherwise it falls back to the window's grid child; a
    /// window with neither resolves to (0, 0).
    (int Col, int Row) ResolveCursorCell(Godot.Vector2 localPos)
    {
        if (CameraActive)
        {
            var screen = GetGlobalTransformWithCanvas() * localPos;
            var clipLocal = CameraClip!.GetGlobalTransformWithCanvas().AffineInverse() * screen;
            if (!CameraClip.GetRect().HasPoint(clipLocal)) return (0, 0);
            localPos = ScreenToContent(screen);
        }
        if (TryResolveTrackCell(localPos) is { } trackCell) return trackCell;
        if (TryResolveGroupCell(localPos) is { } cell) return cell;
        var grid = GetNodeOrNull<UiGrid>("grid")
            ?? GetNodeOrNull<ScrollContainer>("scroll")?.GetNodeOrNull<UiGrid>("grid");
        if (grid == null)
            return (0, 0);
        return grid.CellAt(localPos);
    }

    // Track axes begin after the leading header strips.
    // Outside the extent clamp to the first/last key; an empty axis yields 0.
    (int Col, int Row)? TryResolveTrackCell(Godot.Vector2 local)
    {
        if (_trackColumns == null || _trackRows == null) return null;
        static int At((int Key, double Length)[] tracks, float position)
        {
            if (tracks.Length == 0) return 0;
            if (position < 0) return tracks[0].Key;
            double end = 0;
            foreach (var track in tracks)
            {
                end += track.Length;
                if (position < end) return track.Key;
            }
            return tracks[^1].Key;
        }
        return (At(_trackColumns, local.X - _trackOffsetX), At(_trackRows, local.Y - _trackOffsetY));
    }

    // Clicks and drops share the same view extent and group geometry.
    (int Col, int Row)? TryResolveGroupCell(Godot.Vector2 localPos)
    {
        if (_spatialGroupId == null || EntityInterop.GetEntityById(_spatialGroupId) is not { } group)
            return null;
        if (!group.NumberMap.TryGetValue("sizeX", out var sx) ||
            !group.NumberMap.TryGetValue("sizeY", out var sy) || sx < 1 || sy < 1)
            return null;
        // Use the declared extent, which is also used to lay out the markers.
        var view = _windowExplicitSize != Godot.Vector2.Zero ? _windowExplicitSize : Size;
        if (view.X <= 0 || view.Y <= 0) return null;
        // The event-local position carries sub-pixel float noise (the canvas
        // transform chain runs on 32-bit reals), so a click exactly on a cell
        // boundary can arrive a hair below it (e.g. 139.999997) and truncate
        // to the previous cell. The epsilon absorbs that noise; it is far
        // below any real sub-cell movement (1e-4 cells).
        int col = (int)((localPos.X / view.X) * sx + 1e-4);
        int row = (int)((localPos.Y / view.Y) * sy + 1e-4);
        return (Math.Clamp(col, 0, (int)sx - 1), Math.Clamp(row, 0, (int)sy - 1));
    }

    /// The hover background-swap texture: the node store passes the first
    /// frame of the hover animation as an archive path.
    void ResolveHoverBackground(JsonElement hb)
    {
        if (hb.ValueKind != JsonValueKind.String) return;
        var path = hb.GetString();
        if (!string.IsNullOrEmpty(path)
            && RuntimeInterop.GetFileFromArchive().TryGetValue(path, out var data))
        {
            var img = new Image();
            img.LoadPngFromBuffer(data);
            _hoverTexture = ImageTexture.CreateFromImage(img);
        }
    }

    void EnsureHoverOutline(string? texturePath, int thickness, UiPaintSpec? paint = null)
    {
        if (_hoverOutline != null || string.IsNullOrEmpty(texturePath)) return;
        _hoverOutline = new HoverOutline(
            new Hover
            {
                Texture = texturePath,
                Thickness = thickness
            },
            paint);
        _hoverOutline.Visible = false;
        AddChild(_hoverOutline);
        _hoverOutline.Resize();
        Resized += () => _hoverOutline?.Resize();
    }

    void OnMouseEntered()
    {
        // RootNode owns hover transitions; Godot signals can arrive out of order
        // relative to its polling and must not mutate the hover state.
        // A resizable window restores the default arrow on entry (the cursor
        // switches to the resize shape only once over an edge hit zone).
        if (_resizable) ApplyResizeCursor(0);
    }

    void OnMouseExited()
    {
        // RootNode owns hover transitions (see OnMouseEntered).
        // Leaving the window clears any resize cursor we applied so it does
        // not stick when the mouse is now over a non-resizable area.
        if (_resizable && !_resizing) ApplyResizeCursor(0);
    }

    /// True when this window owns a hover (an emit action, a hover
    /// background, or a hover outline) — used by <see
    /// cref="RootNode.UpdateHoverTracking"/> to decide which window under
    /// the mouse owns the hover.
    public bool HasHoverWindow() => _hoverWindowJs;

    public bool IsHoverCapable()
        => _hoverWindowJs || _hoverEmitAction != null
            || _hoverTexture != null
            || _hoverColor.HasValue
            || _hoverOutline != null;

    /// Hover-enter transition (idempotent): shows the hover outline/overlay
    /// and emits the enter action. No bubbling — RootNode drives enter/exit
    /// per window; a window is only entered when no descendant with its own
    /// hover covers the mouse (stopPropagation is therefore implicit).
    string HoverContainingWindowId()
    {
        for (Node? current = this; current != null; current = current.GetParent())
            if (current is UiWindow window && window._isWindow) return window._nodeId;
        return _nodeId;
    }

    public void NotifyHoverEnter()
    {
        if (_isHovered) return;
        _hoverWindowEnterPending = false;
        _isHovered = true;
        if (_hoverOutline != null) _hoverOutline.Visible = true;
        ApplyHoverVisual();
        if (_hoverWindowJs)
            EmitHoverWindowEvent(0);
        if (_hoverEmitAction != null)
            RuntimeInterop.emitAction(_hoverEmitAction + ":enter");
    }

    /// Hover-exit transition (idempotent): hides the hover outline/overlay
    /// and emits the exit action.
    public void NotifyHoverExit()
    {
        if (!_isHovered) return;
        _isHovered = false;
        if (_hoverOutline != null) _hoverOutline.Visible = false;
        ApplyHoverVisual();
        if (_hoverWindowJs)
            EmitHoverWindowEvent(1);
        if (_hoverEmitAction != null)
            RuntimeInterop.emitAction(_hoverEmitAction + ":exit");
    }

    void EmitHoverWindowEvent(uint kind)
    {
        var cursor = RootNode.SimulatedMouse ?? GetGlobalMousePosition();
        // GuiInput's mb.Position is control-local. Apply the same inverse
        // canvas transform to the global canvas cursor before resolving a cell.
        var local = GetGlobalTransformWithCanvas().AffineInverse() * cursor;
        Godot.Vector2 contentLocal;
        bool inCameraClip = true;
        if (CameraActive && CameraClip != null)
        {
            var clipLocal = CameraClip.GetGlobalTransformWithCanvas().AffineInverse() * cursor;
            inCameraClip = CameraClip.GetRect().HasPoint(clipLocal);
            contentLocal = ScreenToContent(cursor);
        }
        else contentLocal = local;
        var cell = inCameraClip ? TryResolveTrackCell(contentLocal) ?? TryResolveGroupCell(contentLocal) : null;
        var rect = GetGlobalRect();
        if (kind < 2)
        {
            for (Node? current = this; current != null; current = current.GetParent())
                if (current is RootNode root) { root.SourceHoverChanged(_nodeId, kind == 0); break; }
        }
        RuntimeInterop.EmitUiHoverEvent(kind, _nodeId, HoverContainingWindowId(), cursor, rect, cell);
    }

    // Called after reconciliation and normal hover ownership transitions, when
    // geometry and the containing-window hierarchy are current.
    public void FlushHoverWindowEnter()
    {
        if (!_hoverWindowEnterPending) return;
        _hoverWindowEnterPending = false;
        if (_isHovered && _hoverWindowJs) EmitHoverWindowEvent(0);
    }

    public void NotifyHoverMove()
    {
        if (_isHovered && _hoverWindowJs) EmitHoverWindowEvent(2);
    }

    void ApplyHoverVisual()
    {
        if (_isHovered)
        {
                if (_hoverTexture != null)
                    SetBackground(_hoverTexture, _hoverBackgroundPaint);
            else if (_hoverColor.HasValue)
                SetHoverTint(_hoverColor.Value);
        }
        else
        {
            ClearHoverTint();
            // Revert to the base background if one was applied at Apply time.
            if (_baseBackgroundTexture != null)
            {
                SetBackground(_baseBackgroundTexture);
            }
            else if (_animName != null)
            {
                // Animation background: the hover swap replaced the current
                // frame; force a re-render of the frame for the current
                // elapsed time so the base frame is restored.
                _animLastElapsed = -1;
                AdvanceAnimationFrame(true);
            }
        }
    }

    void SetHoverTint(Color c)
    {
        if (_hoverOverlay == null)
        {
            _hoverOverlay = new ColorRect { Name = "hoverTint" };
            _hoverOverlay.SetAnchorsPreset(LayoutPreset.FullRect);
            _hoverOverlay.MouseFilter = Control.MouseFilterEnum.Ignore;
            _hoverOverlay.ZIndex = -5;
            AddChild(_hoverOverlay);
            MoveChild(_hoverOverlay, 1);
        }
        _hoverOverlay.Color = c;
        _hoverOverlay.Visible = true;
    }

    void ClearHoverTint()
    {
        if (_hoverOverlay != null)
            _hoverOverlay.Visible = false;
    }
}
