using Godot;
using NewGameProject.UI;
using System.Text.Json;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Flow container management (box/grid) and container-level visuals
/// (background border) for layout nodes.
public partial class UiWindow
{
    /// True when this node can host flow children.
    public bool IsFlowParent => FlowContainer() != null;

    /// The flow container (box/grid) holding leaf children, or null when
    /// this node has none yet.
    public Node FlowContainer()
    {
        var positioned = GetNodeOrNull<ScrollContainer>("scroll")?.GetNodeOrNull<Control>("positioned");
        if (positioned != null) return positioned;
        // The flow container is a direct child, or nested inside the overflow
        // scroll wrapper when one axis scrolls (the wrapper hosts the box/grid),
        // or nested inside the camera transform layer when the window has an
        // active camera (EnsureCameraNodes reparents the box/grid under it).
        return (Node)GetNodeOrNull<BoxContainer>("box")
            ?? (Node)GetNodeOrNull<UiGrid>("grid")
            ?? (Node)(GetNodeOrNull<ScrollContainer>("scroll")?
                .GetNodeOrNull<BoxContainer>("box"))
            ?? (Node)(GetNodeOrNull<ScrollContainer>("scroll")?
                .GetNodeOrNull<UiGrid>("grid"))
            ?? (Node)(_camera?.GetNodeOrNull<BoxContainer>("box"))
            ?? (Node)(_camera?.GetNodeOrNull<UiGrid>("grid"));
    }

    /// The flow content's combined minimum size (zero when there is no flow
    /// container yet). Used to size a pass-through division to its content so a
    /// parent's flow container / overflow scroll can see the overflow.
    Vector2 FlowContentMinimumSize()
    {
        var flow = FlowContainer();
        return flow is Control fc ? fc.GetCombinedMinimumSize() : Vector2.Zero;
    }

    /// Re-asserts the content-driven minimum size for a node without an
    /// explicit size (a pass-through division): its minimum tracks its flow
    /// content, which only grows once children are reparented into its flow
    /// container. Called every frame (cheap: a single combined-minimum query)
    /// because the content is not populated until after the first
    /// <see cref="Apply"/>. A node with an explicit size, or one with its own
    /// scroll wrapper, keeps the value <see cref="ApplyLayout"/> set.
    public void RefreshFlowMinimumSize()
    {
        var positioned = GetNodeOrNull<ScrollContainer>("scroll")?.GetNodeOrNull<Control>("positioned");
        if (positioned != null)
        {
            var extent = Vector2.Zero;
            foreach (var node in positioned.GetChildren())
                if (node is Control child)
                    extent = new Vector2(Math.Max(extent.X, child.Position.X + child.Size.X),
                        Math.Max(extent.Y, child.Position.Y + child.Size.Y));
            positioned.CustomMinimumSize = extent;
            if (CameraActive) { EnsureCameraNodes(); ReapplyCameraLimits(); }
        }
        if (_windowExplicitSize != Vector2.Zero) return;
        CustomMinimumSize = GetNodeOrNull<ScrollContainer>("scroll") != null
            ? Vector2.Zero
            : FlowContentMinimumSize();
    }

    /// True when this window is a flow child with an explicit size and should
    /// be sized exactly to it (not stretched to fill the container cross-axis).
    public bool FixedFlowSize;

    /// Applies (or clears) the fixed-size sizing mode for a flow child. A
    /// flow child with an explicit width/height must not stretch to fill the
    /// container cross-axis, so its background and content fit the declared
    /// size; a child without an explicit size keeps the default stretch.
    public void ApplyFixedFlowSize(bool apply)
    {
        if (apply)
        {
            // Expand (claim the child's space slot in the container) +
            // ShrinkBegin, but no ExpandFill: the container hands out space
            // yet the child is sized to its minimum (declared width/height),
            // so it does not stretch across the cross-axis.
            SizeFlagsHorizontal = SizeFlags.ShrinkBegin | SizeFlags.Expand;
            SizeFlagsVertical = SizeFlags.ShrinkBegin | SizeFlags.Expand;
        }
        else
        {
            // Default Control sizing: grow to fill the container.
            SizeFlagsHorizontal = SizeFlags.ShrinkBegin | SizeFlags.Fill | SizeFlags.Expand;
            SizeFlagsVertical = SizeFlags.ShrinkBegin | SizeFlags.Fill | SizeFlags.Expand;
        }
    }

    void ApplyLayout(UiNodeData node)
    {
        var opts = ParseOptions(node);
        _layoutSpec = UiGrid.UiGridLayoutSpec.Parse(opts);
        bool positionedScroll = opts.ValueKind == JsonValueKind.Object
            && opts.TryGetProperty("resolvedTrackAxes", out _)
            && (ParseOverflowAxis(opts, "width") == "scroll" || ParseOverflowAxis(opts, "height") == "scroll");
        var oldPositioned = GetNodeOrNull<ScrollContainer>("scroll")?.GetNodeOrNull<Control>("positioned");
        if (!positionedScroll && oldPositioned != null)
        {
            foreach (var child in oldPositioned.GetChildren())
            {
                oldPositioned.RemoveChild(child);
                AddChild(child);
            }
            oldPositioned.GetParent().RemoveChild(oldPositioned);
            oldPositioned.QueueFree();
        }
        if (!positionedScroll) EnsureFlowContainer();
        if (!positionedScroll && oldPositioned != null)
        {
            // EnsureFlowContainer moves registered children into its box/grid.
            // Track items and headers are XY-positioned, not flow children.
            foreach (var kv in _children)
            {
                if (!kv.Key.StartsWith(TrackItemPrefix) && !kv.Key.StartsWith(TrackEmptyPrefix) && !kv.Key.StartsWith("$$trackViewHeader:")) continue;
                var child = kv.Value;
                if (child.GetParent() == this) continue;
                child.GetParent()?.RemoveChild(child);
                AddChild(child);
            }
        }
        ApplyOverflow(opts, positionedScroll ? null : FlowContainer(), positionedScroll);
        // Cache the declared extent so container-view cell resolution
        // (ResolveCursorCell) resolves clicks against the declared view size —
        // frozen for the module's lifetime and matching the runtime's marker
        // layout — rather than the live stretched size.
        TryNum(opts, "width", out var dw);
        TryNum(opts, "height", out var dh);
        if (dw != 0 || dh != 0)
        {
            _windowExplicitSize = new Vector2(dw, dh);
            // A division with an explicit size is a bounded viewport (e.g. an
            // overflow scroll list): a fixed-size flow child, not one that
            // stretches to fill its host. Without this the host's flow
            // container hands it zero cross-axis space and the FullRect scroll
            // wrapper collapses, so its content can never overflow.
            FixedFlowSize = true;
            CustomMinimumSize = new Vector2(dw, dh);
        }
        else
        {
            _windowExplicitSize = Vector2.Zero;
            // No explicit size: the division stretches to fill its host window.
            FixedFlowSize = false;
            // A scroll region fills the host (its own ScrollContainer handles
            // overflow), so its minimum stays zero. A pass-through division has
            // no such wrapper, so it reports its flow content's minimum size: a
            // plain Control otherwise reports (0,0), and a parent flow container
            // (and a parent's overflow scroll) can never size to the content or
            // reveal a scrollbar.
            CustomMinimumSize = GetNodeOrNull<ScrollContainer>("scroll") != null
                ? Vector2.Zero
                : FlowContentMinimumSize();
        }
        ApplyBackground(opts);
        ApplyBorder(opts);
    }

    /// options.border: a full-rect frame around the node. `width` is the
    /// nine-slice margin (border thickness) applied to all four sides
    /// (default 1 px), `texture` an archive PNG path. The center region is
    /// never drawn, so only the texture's frame shows.
    void ApplyBorder(JsonElement opts)
    {
        if (opts.ValueKind == JsonValueKind.Undefined
            || !opts.TryGetProperty("border", out var border)
            || border.ValueKind != JsonValueKind.Object)
            return;
        if (!border.TryGetProperty("texture", out var t)
            || t.ValueKind != JsonValueKind.String
            || string.IsNullOrEmpty(t.GetString()))
            return;
        var path = t.GetString();
        var width = 1;
        if (border.TryGetProperty("width", out var w) && w.ValueKind == JsonValueKind.Number)
            width = Math.Max(1, (int)w.GetDouble());

        if (!RuntimeInterop.GetFileFromArchive().TryGetValue(path, out var data))
        {
            RuntimeInterop.Log($"ui: border texture not found in archive: {path}");
            return;
        }
        var img = new Image();
        img.LoadPngFromBuffer(data);
        var surf = GetNodeOrNull<UiTextureSurface>("border");
        if (surf == null)
        {
            surf = new UiTextureSurface { Name = "border" };
            surf.MouseFilter = Control.MouseFilterEnum.Ignore;
            AddChild(surf);
            surf.SetAnchorsPreset(LayoutPreset.FullRect, true);
        }
        surf.TextureFilter = TextureFilterEnum.Nearest;
        // `border.paint` carries the resolved fill (default a nine-slice frame
        // at `width`); an explicit paint overrides it.
        var paint = ParsePaintSpec(border, "paint", UiPaintSpec.Frame(width));
        paint = new UiPaintSpec(paint.TileWidth, paint.TileHeight, paint.KeepAspect,
            paint.FitWidth, paint.FitHeight, paint.SliceWidth, paint.SliceHeight, true);
        surf.Update(paint, ImageTexture.CreateFromImage(img));
    }

    /// Pick and (re)configure the flow container for this node's layout:
    /// "column"/"row" (or absent) use the BoxContainer path, a number N an
    /// N-column uniform grid, an object a full track grid.
    void EnsureFlowContainer()
    {
        bool isRow = _layoutSpec.Mode == UiGrid.UiGridLayoutSpec.ModeBoxRow;
        bool useGrid = _layoutSpec.Mode == UiGrid.UiGridLayoutSpec.ModeGrid;

        if (useGrid)
        {
            var bc = GetNodeOrNull<BoxContainer>("box");
            if (bc != null) bc.QueueFree();
            var grid = GetNodeOrNull<UiGrid>("grid");
            if (grid == null)
            {
                grid = new UiGrid { Name = "grid" };
                grid.SetAnchorsPreset(LayoutPreset.FullRect);
                AddChild(grid);
            }
            grid.Configure(_layoutSpec);
            MoveChildrenToContainer(grid);
            return;
        }

        var g = GetNodeOrNull<UiGrid>("grid");
        if (g != null) g.QueueFree();
        var bc2 = GetNodeOrNull<BoxContainer>("box");
        if (bc2 == null)
            bc2 = CreateBox(!isRow);
        bc2.Vertical = !isRow;
        MoveChildrenToContainer(bc2);
    }

    /// options.overflow: per-axis overflow handling for the flow content. Each
    /// axis is "show" (default: content overflows the panel bounds, no
    /// scrolling) or "scroll" (a ScrollContainer wraps the flow container for
    /// that axis, so overflowing content is scrollable). Only scroll axes are
    /// wrapped; a node whose overflow is all-"show" has no wrapper.
    void ApplyOverflow(JsonElement opts, Node flow, bool positionedScroll = false)
    {
        var current = GetNodeOrNull<ScrollContainer>("scroll");
        bool scrollH = ParseOverflowAxis(opts, "width") == "scroll";
        bool scrollV = ParseOverflowAxis(opts, "height") == "scroll";

        if (!scrollH && !scrollV)
        {
            if (current != null)
            {
                AttachFlowDirect(flow);
                RemoveChild(current);
                current.QueueFree();
            }
            ClearOverlayBar(horizontal: true);
            ClearOverlayBar(horizontal: false);
            _overlayScroll = null;
            return;
        }

        if (current == null)
        {
            current = new ScrollContainer { Name = "scroll" };
            current.SetAnchorsPreset(LayoutPreset.FullRect);
            AddChild(current);
        }
        if (positionedScroll)
        {
            var axes = opts.GetProperty("resolvedTrackAxes");
            float Inset(string key) => axes.TryGetProperty(key, out var v) ? Math.Max(0, v.GetSingle()) : 0;
            current.SetAnchorsPreset(LayoutPreset.FullRect);
            current.OffsetLeft = Inset("offsetX");
            current.OffsetTop = Inset("offsetY");
            current.OffsetRight = 0;
            current.OffsetBottom = 0;
        }
        else
            current.SetAnchorsPreset(LayoutPreset.FullRect, true);
        current.HorizontalScrollMode = scrollH ? ScrollContainer.ScrollMode.Auto : ScrollContainer.ScrollMode.Disabled;
        current.VerticalScrollMode = scrollV ? ScrollContainer.ScrollMode.Auto : ScrollContainer.ScrollMode.Disabled;
        ApplyBarSize(current, scrollH, scrollV, opts);
        // A scroll axis must not stretch the flow content to fill the panel
        // (that would remove any overflow); fit content to its natural size so
        // it overflows and scrolls. A non-scroll axis keeps the stretch-fill.
        if (positionedScroll)
        {
            var content = current.GetNodeOrNull<Control>("positioned");
            if (content == null)
            {
                content = new Control { Name = "positioned", MouseFilter = MouseFilterEnum.Pass };
                current.AddChild(content);
            }
            // Items retain their division-local geometry; PositionWithin subtracts
            // the viewport origin when placing them in this content node.
            foreach (var kv in _children)
            {
                if (!kv.Key.StartsWith(TrackItemPrefix) && !kv.Key.StartsWith(TrackEmptyPrefix)) continue;
                var child = kv.Value;
                if (child.GetParent() == content) continue;
                child.GetParent()?.RemoveChild(child);
                content.AddChild(child);
            }
            foreach (var name in new[] { "box", "grid" })
            {
                var stale = GetNodeOrNull<Node>(name) ?? current.GetNodeOrNull<Node>(name);
                if (stale == null) continue;
                foreach (var child in stale.GetChildren())
                {
                    stale.RemoveChild(child);
                    AddChild(child);
                }
                stale.GetParent().RemoveChild(stale);
                stale.QueueFree();
            }
            flow = content;
        }
        AttachFlowInScroll(current, scrollH, scrollV, flow);
        if (CameraActive) EnsureCameraNodes();
        // Track headers use view-origin coordinates and must not inherit the
        // ScrollContainer's content translation. Keep them above the viewport.
        foreach (var kv in _children)
        {
            if (!kv.Key.StartsWith("$$trackViewHeader:")) continue;
            var child = kv.Value;
            if (child.GetParent() != this)
            {
                child.GetParent()?.RemoveChild(child);
                AddChild(child);
            }
            MoveChild(child, GetChildCount() - 1);
        }
    }

    /// Default scrollbar thickness (px): Godot's built-in H/V scrollbar size.
    const float DefaultBarSize = 8f;

    /// options.barSize: the thickness of this node's overflow scrollbars. The
    /// content viewport is reduced by this on each scrolling axis, so the
    /// declared size equals viewport + bar on that axis (e.g. a 100px-tall
    /// window with barSize 10 leaves a 90px viewport for the bar's 10px).
    /// Absent/zero falls back to the default thickness. Also applies the
    /// optional textured track/grabber (options.scrollbarTrack /
    /// options.scrollbarGrabber, a `UiTexture`) as the bar's theme style-boxes.
    void ApplyBarSize(ScrollContainer scroll, bool scrollH, bool scrollV, JsonElement opts)
    {
        _sbAnims.Clear();
        float size = TryNum(opts, "barSize", out var b) && b > 0f ? b : DefaultBarSize;
        StyleBoxTexture? track = ResolveScrollbarBox(opts, "scrollbarTrack");
        StyleBoxTexture? grabber = ResolveScrollbarBox(opts, "scrollbarGrabber");

        // The ScrollContainer's own bars are hidden: they stay the scroll-state
        // source of truth (Value/MinValue/MaxValue/Page track the container) and
        // expose the configured thickness for inspection. The visible, interactive
        // bars are overlay ScrollBars placed over the content and inset from the
        // window edge by the resize hit zone, so they never sit on the window's
        // edge/corner resize zones (a bar there would swallow the resize press and
        // the resize cursor). Each overlay bar is styled identically to the hidden
        // bar it replaces.
        _overlayScroll = scroll;
        if (scrollH)
        {
            var h = scroll.GetHScrollBar();
            if (h != null)
            {
                h.CustomMinimumSize = new Vector2(0f, size);
                HideBuiltInBar(h);
            }
            CreateOverlayBar(horizontal: true, size, track, grabber);
        }
        else
            ClearOverlayBar(horizontal: true);
        if (scrollV)
        {
            var v = scroll.GetVScrollBar();
            if (v != null)
            {
                v.CustomMinimumSize = new Vector2(size, 0f);
                HideBuiltInBar(v);
            }
            CreateOverlayBar(horizontal: false, size, track, grabber);
        }
        else
            ClearOverlayBar(horizontal: false);
    }

    // Overlay scroll bars (direct children of this window, drawn over the
    // content) and the ScrollContainer they mirror. Tracked so re-applies reuse
    // the nodes and the no-scroll path can drop them.
    Godot.ScrollBar? _overlayBarH;
    Godot.ScrollBar? _overlayBarV;
    ScrollContainer? _overlayScroll;

    /// Creates (or reuses) the overlay scroll bar for an axis, positioned over the
    /// content and inset from the window edge by the resize hit zone so it never
    /// covers the edge/corner resize zones. The bar's grabber drives the container
    /// scroll offset (ValueChanged); the reverse direction (container → bar, e.g.
    /// mouse wheel) is mirrored per frame by SyncOverlayScrollbars.
    void CreateOverlayBar(bool horizontal, float barSize, StyleBoxTexture? track, StyleBoxTexture? grabber)
    {
        string name = horizontal ? "sbHOverlay" : "sbVOverlay";
        var bar = GetNodeOrNull<ScrollBar>(name);
        if (bar == null)
        {
            bar = horizontal ? new HScrollBar { Name = name } : new VScrollBar { Name = name };
            bar.MouseFilter = MouseFilterEnum.Stop;
            bar.ValueChanged += v =>
            {
                if (_overlayScroll == null) return;
                if (horizontal) _overlayScroll.ScrollHorizontal = (int)v;
                else _overlayScroll.ScrollVertical = (int)v;
            };
            AddChild(bar);
        }
        PositionOverlayBar(bar, horizontal, barSize);
        ApplyScrollbarStyle(bar, track, grabber);
        if (horizontal) _overlayBarH = bar; else _overlayBarV = bar;
    }

    /// Positions an overlay bar as a strip over the content, inset from the window
    /// edge by the resize hit zone so the outer hit zone stays clear for resize
    /// drags and the resize cursor.
    void PositionOverlayBar(ScrollBar bar, bool horizontal, float barSize)
    {
        var scroll = GetNodeOrNull<ScrollContainer>("scroll");
        bool inset = scroll != null && (scroll.OffsetLeft != 0 || scroll.OffsetTop != 0
            || scroll.OffsetRight != 0 || scroll.OffsetBottom != 0);
        float left = inset ? scroll.OffsetLeft : 0f;
        float top = inset ? scroll.OffsetTop : 0f;
        float right = inset ? scroll.OffsetRight : 0f;
        float bottom = inset ? scroll.OffsetBottom : 0f;
        float margin = inset ? 0f : ResizeHitZone;
        if (horizontal)
        {
            bar.AnchorLeft = 0f; bar.AnchorTop = 1f;
            bar.AnchorRight = 1f; bar.AnchorBottom = 1f;
            bar.OffsetLeft = left; bar.OffsetRight = right;
            bar.OffsetTop = bottom - barSize - margin;
            bar.OffsetBottom = bottom - margin;
        }
        else
        {
            bar.AnchorLeft = 1f; bar.AnchorTop = 0f;
            bar.AnchorRight = 1f; bar.AnchorBottom = 1f;
            bar.OffsetLeft = right - barSize - margin;
            bar.OffsetRight = right - margin;
            bar.OffsetTop = top; bar.OffsetBottom = bottom;
        }
    }

    /// Drops the overlay bar for an axis (no scroll on that axis this pass).
    void ClearOverlayBar(bool horizontal)
    {
        var bar = horizontal ? _overlayBarH : _overlayBarV;
        if (bar != null)
        {
            bar.QueueFree();
            if (horizontal) _overlayBarH = null; else _overlayBarV = null;
        }
    }

    /// Per-frame mirror of the container's scroll state into the overlay bars: the
    /// range (min/max/page) always follows the container, and an externally-driven
    /// offset (mouse wheel / programmatic) is copied into the bar. A user grabber
    /// drag already moved the bar and drove the container via ValueChanged, so
    /// those values agree and the copy is a no-op.
    void SyncOverlayScrollbars()
    {
        if (_overlayScroll == null || !IsInstanceValid(_overlayScroll)) return;
        var bh = _overlayScroll.GetHScrollBar();
        var bv = _overlayScroll.GetVScrollBar();
        // The ScrollContainer re-shows its own edge bars on layout (Visible does
        // not stick across the container's relayout); force them hidden, faded,
        // and non-interactive every frame so only the inset overlay bars show and
        // the window's edge/corner resize zones are never blocked.
        if (bh != null) HideBuiltInBar(bh);
        if (bv != null) HideBuiltInBar(bv);
        SyncOverlayAxis(_overlayBarH, bh);
        SyncOverlayAxis(_overlayBarV, bv);
    }

    /// Hides the ScrollContainer's own edge bar: it stays the scroll-state source
    /// of truth (Value/MinValue/MaxValue/Page) and the configured thickness, but
    /// is not drawn (self_modulate alpha 0 — a flag the container never resets,
    /// unlike Visible, which it re-asserts on relayout) and does not intercept
    /// input (MouseFilter.Ignore). The inset overlay bar is the visible one.
    void HideBuiltInBar(Godot.ScrollBar bar)
    {
        bar.Visible = false;
        bar.MouseFilter = MouseFilterEnum.Ignore;
        bar.SelfModulate = new Color(1f, 1f, 1f, 0f);
    }

    void SyncOverlayAxis(ScrollBar? overlay, ScrollBar? builtIn)
    {
        if (overlay == null || !IsInstanceValid(overlay)) return;
        if (builtIn == null || !IsInstanceValid(builtIn)) return;
        overlay.MinValue = builtIn.MinValue;
        overlay.MaxValue = builtIn.MaxValue;
        overlay.Page = builtIn.Page;
        if (overlay.Value != builtIn.Value)
            // SetValueNoSignal: an externally-driven offset (mouse wheel /
            // programmatic) is mirrored into the bar without re-driving the
            // container (that would be a no-op and could fight an in-flight
            // grabber drag).
            overlay.SetValueNoSignal(builtIn.Value);
    }

    /// Scrollbar texture cache: archive path → resolved Texture2D, shared by the
    /// track and grabber slots of this window.
    readonly Dictionary<string, Texture2D> _scrollbarTextures = new();

    /// Animated scrollbar slots: multi-frame animations whose texture advances
    /// per runtime elapsed time unit (same scheme as background animations).
    readonly List<SbAnimState> _sbAnims = new();

    class SbAnimState
    {
        public List<string> Frames = new();
        public int DurationTicks = 1;
        public bool Loop;
        public long StartTime;
        public long LastElapsed = -1;
        public string? CurrentFramePath;
        public StyleBoxTexture Box = null!;
        public ScrollBar? Bar;
    }

    /// Resolves a scrollbar track/grabber texture slot (`{ animation, paint }`)
    /// into a `StyleBoxTexture`. `animation` is a static archive path (a string)
    /// or a named animation ref (its first frame); `paint.sliceWidth/Height` map
    /// to the style-box's 9-slice margins. Null when absent or unresolvable: the
    /// bar keeps its engine-default style-box for that part.
    StyleBoxTexture? ResolveScrollbarBox(JsonElement opts, string prop)
    {
        if (!opts.TryGetProperty(prop, out var el) || el.ValueKind != JsonValueKind.Object
            || !el.TryGetProperty("animation", out var anim))
            return null;
        string? path = null;
        SbAnimState? sbAnim = null;
        if (anim.ValueKind == JsonValueKind.String)
            path = anim.GetString();
        else if (anim.ValueKind == JsonValueKind.Object
            && anim.TryGetProperty("name", out var nm) && nm.ValueKind == JsonValueKind.String)
        {
            var animName = nm.GetString();
            path = FirstAnimationFrame(animName);
            var def = UiState.GetAnimation(animName);
            if (def.HasValue && def.Value.TryGetProperty("frames", out var frames)
                && frames.ValueKind == JsonValueKind.Array)
            {
                var framePaths = new List<string>();
                foreach (var f in frames.EnumerateArray())
                {
                    var sprite = f.ValueKind == JsonValueKind.Object
                        && f.TryGetProperty("sprite", out var s) ? s : default;
                    string? fp = null;
                    if (sprite.ValueKind == JsonValueKind.String)
                        fp = sprite.GetString();
                    else if (sprite.ValueKind == JsonValueKind.Object
                        && sprite.TryGetProperty("name", out var snm) && snm.ValueKind == JsonValueKind.String)
                        fp = snm.GetString();
                    if (!string.IsNullOrEmpty(fp)) framePaths.Add(fp);
                }
                if (framePaths.Count > 1)
                {
                    int durationTicks = 1;
                    if (def.Value.TryGetProperty("duration", out var dd) && dd.ValueKind == JsonValueKind.Number)
                        durationTicks = Math.Max(1, (int)dd.GetDouble());
                    bool loop = def.Value.TryGetProperty("loop", out var ll) && ll.ValueKind == JsonValueKind.True;
                    path = framePaths[0];
                    sbAnim = new SbAnimState {
                        Frames = framePaths,
                        DurationTicks = durationTicks,
                        Loop = loop,
                        StartTime = UiState.GetOrSetAnimStartTime(_nodeId + ":" + prop),
                    };
                }
            }
        }
        if (string.IsNullOrEmpty(path))
            return null;
        var tex = LoadScrollbarTexture(path);
        if (tex == null)
            return null;
        var box = new StyleBoxTexture { Texture = tex };
        if (el.TryGetProperty("paint", out var p) && p.ValueKind == JsonValueKind.Object)
        {
            int sw = p.TryGetProperty("sliceWidth", out var swEl) && swEl.ValueKind == JsonValueKind.Number
                ? (int)swEl.GetDouble() : 0;
            int sh = p.TryGetProperty("sliceHeight", out var shEl) && shEl.ValueKind == JsonValueKind.Number
                ? (int)shEl.GetDouble() : 0;
            if (sw > 0) { box.TextureMarginLeft = sw; box.TextureMarginRight = sw; }
            if (sh > 0) { box.TextureMarginTop = sh; box.TextureMarginBottom = sh; }
        }
        if (sbAnim != null)
        {
            sbAnim.Box = box;
            _sbAnims.Add(sbAnim);
        }
        return box;
    }

    /// The first frame's sprite path of a named animation registration (the frame
    /// shown in test mode, where elapsed time never advances). Null when the
    /// animation or its first frame is missing.
    static string? FirstAnimationFrame(string name)
    {
        var def = UiState.GetAnimation(name);
        if (!def.HasValue
            || !def.Value.TryGetProperty("frames", out var frames)
            || frames.ValueKind != JsonValueKind.Array)
            return null;
        foreach (var f in frames.EnumerateArray())
        {
            var sprite = f.ValueKind == JsonValueKind.Object
                && f.TryGetProperty("sprite", out var s) ? s : default;
            if (sprite.ValueKind == JsonValueKind.String)
                return sprite.GetString();
            if (sprite.ValueKind == JsonValueKind.Object
                && sprite.TryGetProperty("name", out var nm) && nm.ValueKind == JsonValueKind.String)
                return nm.GetString();
        }
        return null;
    }

    /// Loads a scrollbar PNG from the archive into a cached Texture2D.
    Texture2D? LoadScrollbarTexture(string path)
    {
        if (_scrollbarTextures.TryGetValue(path, out var cached)) return cached;
        if (!RuntimeInterop.GetFileFromArchive().TryGetValue(path, out var data))
        {
            RuntimeInterop.Log($"ui: scrollbar texture not found in archive: {path}");
            return null;
        }
        var img = new Image();
        img.LoadPngFromBuffer(data);
        var tex = ImageTexture.CreateFromImage(img);
        _scrollbarTextures[path] = tex;
        return tex;
    }

    /// Paints the scrollbar's track and grabber with custom textures via the bar's
    /// theme style-boxes: the track fills the scroll area, the grabber fills the
    /// draggable thumb. A null box leaves that part at the engine default.
    void ApplyScrollbarStyle(ScrollBar bar, StyleBoxTexture? track, StyleBoxTexture? grabber)
    {
        if (track != null)
        {
            bar.AddThemeStyleboxOverride("scroll", track);
            bar.AddThemeStyleboxOverride("scroll_focus", track);
        }
        if (grabber != null)
        {
            bar.AddThemeStyleboxOverride("grabber", grabber);
            bar.AddThemeStyleboxOverride("grabber_highlight", grabber);
            bar.AddThemeStyleboxOverride("grabber_pressed", grabber);
        }
        foreach (var sb in _sbAnims)
            sb.Bar = bar;
    }

    /// Reads a single axis of the overflow option. A string value applies to
    /// both axes; an object `{ width?, height? }` sets each axis independently.
    static string ParseOverflowAxis(JsonElement opts, string axisKey)
    {
        if (opts.ValueKind != JsonValueKind.Object
            || !opts.TryGetProperty("overflow", out var ov))
            return "show";
        if (ov.ValueKind == JsonValueKind.String)
            return ov.GetString() == "scroll" ? "scroll" : "show";
        if (ov.ValueKind == JsonValueKind.Object
            && ov.TryGetProperty(axisKey, out var v)
            && v.ValueKind == JsonValueKind.String
            && v.GetString() == "scroll")
            return "scroll";
        return "show";
    }

    BoxContainer CreateBox(bool vertical)
    {
        var box = new InsetBox { Name = "box", Vertical = vertical };
        box.AddThemeConstantOverride("separation", 0);
        box.SetAnchorsPreset(LayoutPreset.FullRect);
        AddChild(box);
        return box;
    }

    void AttachFlowDirect(Node flow)
    {
        if (flow is BoxContainer box)
            box.SetAnchorsPreset(LayoutPreset.FullRect);
        else if (flow is UiGrid grid)
            grid.SetAnchorsPreset(LayoutPreset.FullRect);
        if (flow.GetParent() != this)
        {
            if (flow.GetParent() != null) flow.GetParent().RemoveChild(flow);
            AddChild(flow);
        }
    }

    void AttachFlowInScroll(ScrollContainer scroll, bool scrollH, bool scrollV, Node flow)
    {
        // Fill only the non-scrolling axis so the content hugs the panel there
        // while keeping its natural size on the scroll axis (so it can
        // overflow and scroll); Expand is off so the content never grows past
        // its own minimum to fake filling.
        SizeFlags h = scrollH ? SizeFlags.ShrinkBegin : (SizeFlags.ShrinkBegin | SizeFlags.Fill);
        SizeFlags v = scrollV ? SizeFlags.ShrinkBegin : (SizeFlags.ShrinkBegin | SizeFlags.Fill);
        if (flow is Control control)
        {
            control.SizeFlagsHorizontal = h;
            control.SizeFlagsVertical = v;
        }
        if (flow is BoxContainer box)
        {
            box.SizeFlagsHorizontal = h;
            box.SizeFlagsVertical = v;
        }
        else if (flow is UiGrid grid)
        {
            grid.SizeFlagsHorizontal = h;
            grid.SizeFlagsVertical = v;
        }
        if (flow.GetParent() != scroll)
        {
            if (flow.GetParent() != null) flow.GetParent().RemoveChild(flow);
            scroll.AddChild(flow);
        }
    }

    /// Move existing flow children into the given container.
    void MoveChildrenToContainer(Node container)
    {
        foreach (var kv in _children)
        {
            var child = kv.Value;
            child.ApplyFixedFlowSize(child.FixedFlowSize);
            if (child.GetParent() == container) continue;
            var parent = child.GetParent();
            if (parent == this || (parent is Node p && IsDescendant(p, container)))
                parent.RemoveChild(child);
            container.AddChild(child);
        }
    }

    static bool IsDescendant(Node node, Node candidate)
    {
        var cur = candidate.GetParent();
        while (cur != null)
        {
            if (cur == node) return true;
            cur = cur.GetParent();
        }
        return false;
    }

    /// Advances every animated scrollbar slot to the frame matching the
    /// current runtime elapsed time (same ticks-per-frame scheme as background
    /// animations). A null or unchanged frame is a no-op.
    void AdvanceScrollbarAnims()
    {
        if (_sbAnims.Count == 0) return;
        var elapsed = RuntimeInterop.GetElapsedTimeUnits();
        foreach (var sb in _sbAnims)
        {
            if (elapsed <= sb.LastElapsed) continue;
            sb.LastElapsed = elapsed;
            var localElapsed = elapsed - sb.StartTime;
            var ticksPerFrame = Math.Max(
                (int)Math.Round(sb.DurationTicks / (double)sb.Frames.Count), 1);
            var rawIndex = (int)((localElapsed - 1) / ticksPerFrame);
            if (rawIndex < 0) rawIndex = 0;
            var frameIndex = sb.Loop
                ? rawIndex % sb.Frames.Count
                : Math.Min(rawIndex, sb.Frames.Count - 1);
            var path = sb.Frames[frameIndex];
            if (path == sb.CurrentFramePath) continue;
            sb.CurrentFramePath = path;
            var tex = LoadScrollbarTexture(path);
            if (tex != null)
            {
                sb.Box.Texture = tex;
                sb.Bar?.QueueRedraw();
            }
        }
    }
}
