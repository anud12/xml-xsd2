using Godot;
using NewGameProject.UI;
using System.Text.Json;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// A single node of the .ui tree. The core holds the shared per-window state
/// and dispatches node kinds; layout, content, background, positioning, and
/// interactivity live in sibling partial files.
public partial class UiWindow : Control, IControlDuplicateState
{
    readonly Dictionary<string, UiWindow> _children = new();
    readonly Dictionary<Control, MouseFilterEnum> _savedMouseFilters = new();

    // Preserve each control's own interactive default, including Pass and Ignore.
    // Call after reconciliation to include newly attached controls.
    public void SetSubtreeInteractive(bool interactive)
    {
        if (interactive)
        {
            foreach (var (control, filter) in _savedMouseFilters)
                if (GodotObject.IsInstanceValid(control) && !control.IsQueuedForDeletion())
                    control.MouseFilter = filter;
            _savedMouseFilters.Clear();
            return;
        }
        void Visit(Node node)
        {
            if (node is Control control)
            {
                _savedMouseFilters.TryAdd(control, control.MouseFilter);
                control.MouseFilter = MouseFilterEnum.Ignore;
            }
            foreach (var child in node.GetChildren()) Visit(child);
        }
        Visit(this);
    }
    string _nodeId = "";
    bool _isText;
    // Cached window layout options; used to reposition on resize.
    Vector2 _windowOffset = Vector2.Zero;
    bool _windowHasXY;
    Vector2 _windowAnchorFrac = new(0.5f, 0.5f);
    // anchorOrigin: "center" places the window's CENTER at the resolved
    // anchor/x-y point instead of its top-left corner (the default).
    bool _anchorOriginCenter;
    Vector2 _windowExplicitSize = Vector2.Zero; // (0,0) = size to content
    bool _isWindow;
    // True when this node is a division (panel): a non-surface layout node that
    // lives inside a host window. Its onClick uses a pass-through MouseFilter so
    // the host's edge/corner resize drags reach the host, and it suppresses its
    // own onClick over the host's resize zones.
    bool _isDivision;

    // User-resizable (resizable: { horizontal, vertical, keepAspectRatio }
    // option): drag edge/corner hit zones resize the window on the enabled
    // axes. `_resizable` is true when any axis is enabled; `_resizableHorizontal`
    // / `_resizableVertical` are the per-axis opt-in flags. `_userSize` /
    // `_userPosition` are the drag-adjusted size/position; non-zero/has-value
    // while they differ from the declared values, so per-frame repaints keep
    // the user values instead of resetting to the declared ones (top/left edge
    // drags also move the window).
    bool _resizable;
    bool _resizableHorizontal;
    bool _resizableVertical;
    bool _resizableKeepAspect;
    float _borderWidth;
    bool _borderOutsidePlacement;
    Vector2 _userSize = Vector2.Zero;
    bool _hasUserPosition;
    Vector2 _userPosition = Vector2.Zero;

    // Titled window (title option): a title strip across the top that the
    // user can drag to move the window. Drag state mirrors the resize drag.
    ColorRect? _titleBar;
    Label? _titleLabel;
    bool _titleDragging;
    Vector2 _titleDragStartMouse = Vector2.Zero;
    Vector2 _titleDragStartPos = Vector2.Zero;

    // Parsed layout of this div/window (drives box vs grid).
    UiGrid.UiGridLayoutSpec _layoutSpec = new();
    // Interactivity.
    string? _onClickAction;
    string? _onClickStepsJson;
    // The container this panel represents; the click cursor cell resolves from
    // its sizeX/sizeY rather than the declared layout tracks.
    string? _spatialGroupId;
    bool _hoverWired;
    string? _hoverEmitAction;
    bool _hoverStopPropagation;
    Texture2D? _hoverTexture;
    // Fill rules for the hover background swap (from onHover.backgroundPaint);
    // defaults to cover so a bare ref keeps its behavior.
    UiPaintSpec _hoverBackgroundPaint = UiPaintSpec.Cover;
    Color? _hoverColor;
    Texture2D? _baseBackgroundTexture;
    bool _isHovered;
    ColorRect? _hoverOverlay;
    HoverOutline? _hoverOutline;
    // Background animation (object reference { name, duration, loop }):
    // frames advanced per GetElapsedTimeUnits like the legacy Panel.
    string? _animName;
    int _animDurationTicks = 1;
    bool _animLoop;
    long _animLastElapsed = -1;
    long _animStartTime;
    Texture2D? _animTexture;

    // Diagnostic: total time (ticks) spent decompressing PNGs and creating
    // ImageTextures across all windows. Used to find the per-frame texture cost.
    internal static long TextureCreateTicks;
    internal static void ResetTextureCreate() => TextureCreateTicks = 0;
    internal static double TextureCreateMs()
        => (double)TextureCreateTicks / System.Diagnostics.Stopwatch.Frequency / 1000.0;

    /// Decompresses a PNG buffer into a fresh ImageTexture, timing the work into
    /// <see cref="TextureCreateTicks"/> (diagnostic).
    static Texture2D CreateTextureTimed(byte[] data)
    {
        var sw = System.Diagnostics.Stopwatch.StartNew();
        var img = new Image();
        img.LoadPngFromBuffer(data);
        var tex = ImageTexture.CreateFromImage(img);
        TextureCreateTicks += sw.ElapsedTicks;
        return tex;
    }

    /// True when the window declares explicit x/y position options.
    public bool HasWindowXY => _windowHasXY;

    /// The runtime node id of this window (may contain NodePath separators).
    internal string NodeId => _nodeId;
    public string TrackItemPrefix => _nodeId + ":item:";
    public string TrackEmptyPrefix => "$$trackViewEmpty:" + _nodeId + ":";

    public virtual void Apply(UiNodeData node)
    {
        _isDivision = node.Kind == UiNodeKind.Division;
        WireOptions(node);
        if (node.Kind == UiNodeKind.Text || node.Kind == UiNodeKind.Field)
            ApplyText(node);
        else if (node.Kind == UiNodeKind.Image)
            ApplyImage(node);
        else if (node.Kind == UiNodeKind.Window
            || node.Kind == UiNodeKind.Screen)
            ApplyWindow(node);
        else if (node.Kind == UiNodeKind.Progress)
            ApplyProgress(node);
        else if (_isDivision)
        {
            var divOpts = ParseOptions(node);
            bool declaresXy = divOpts.ValueKind == JsonValueKind.Object
                && (divOpts.TryGetProperty("x", out _) || divOpts.TryGetProperty("y", out _));
            // A division declaring x/y is positioned directly under its parent
            // window, exactly like a window: cache the geometry so Reparent
            // sees HasWindowXY (flow container otherwise) and PositionWithin
            // places it against the parent's rect. ApplyLayout owns the size
            // and re-applies the size fields ParseWindowGeometry set here.
            // The title strip stays a window-only concept (options.title on
            // UiWindowOptions); divisions are never titled.
            if (declaresXy)
                ParseWindowGeometry(divOpts);
            ApplyLayout(node);
        }
        else
            ApplyLayout(node);
        // Paint re-applies every node each frame and ApplyBackground resets the
        // visual to the base texture; re-assert the hover visual so a background
        // hover-swap survives the re-apply while this window stays hovered.
        if (_isHovered)
            ApplyHoverVisual();
    }

    void WireOptions(UiNodeData node)
    {
        _nodeId = node.Id;
        var opts = ParseOptions(node);
        var hadHoverWindow = _hoverWindowJs;
        WireInteractivity(node, opts);
        if (!hadHoverWindow && _hoverWindowJs && _isHovered)
            _hoverWindowEnterPending = true;
        else if (!_hoverWindowJs)
            _hoverWindowEnterPending = false;
        WireDragDrop(node, opts);
        WireTrackHeader(node);
        if (!_guiInputWired && !_hoverWired
            && (node.Kind == UiNodeKind.Text || node.Kind == UiNodeKind.Field || node.Kind == UiNodeKind.Image))
            MouseFilter = MouseFilterEnum.Ignore;
    }

    public void SetChildren(List<string> childIds)
    {
        var flow = CameraContentTarget(positioned: false);
        if (flow == null) return;

        var wanted = new List<string>(childIds);

        foreach (var id in _children.Keys.ToArray())
        {
            if (!wanted.Contains(id))
            {
                RemoveFlowChild(_children[id]);
                _children[id].QueueFree();
                _children.Remove(id);
            }
        }

        for (int i = 0; i < wanted.Count; i++)
        {
            var id = wanted[i];
            if (_children.TryGetValue(id, out var child)
                && child.GetParent() == flow
                && child.GetIndex() != i)
            {
                flow.MoveChild(child, i);
            }
        }
    }

    void RemoveFlowChild(UiWindow child)
    {
        child.GetParent()?.RemoveChild(child);
    }

    static JsonElement ParseOptions(UiNodeData node)
    {
        try
        {
            // Clone detaches the element from the (unreferenced) JsonDocument,
            // whose finalizer would otherwise invalidate the pooled backing
            // memory under GC pressure.
            return JsonDocument.Parse(node.OptionsJson).RootElement.Clone();
        }
        catch
        {
            // Malformed options must not take the node down; treat as empty.
            return JsonDocument.Parse("{}").RootElement.Clone();
        }
    }

    static bool TryNum(JsonElement opts, string prop, out float value)
    {
        if (opts.ValueKind != JsonValueKind.Undefined
            && opts.TryGetProperty(prop, out var v)
            && v.ValueKind == JsonValueKind.Number)
        {
            value = (float)v.GetDouble();
            return true;
        }
        value = 0f;
        return false;
    }

    static string? TryStr(JsonElement opts, string prop)
    {
        if (opts.ValueKind == JsonValueKind.Undefined
            || !opts.TryGetProperty(prop, out var v)
            || v.ValueKind != JsonValueKind.String) return null;
        return v.GetString();
    }
}
