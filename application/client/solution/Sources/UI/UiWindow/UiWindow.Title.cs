using Godot;
using NewGameProject.UI;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;
using System.Text.Json;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Title bar for a titled window (options.title): the strip drawn across the
/// window top and the drag-to-move interaction on it.
public partial class UiWindow
{
    const float TitleBarHeight = 20f;
    UiTextureSurface? _titleAnimationSurface;
    UiPaintSpec _titleAnimationPaint = UiPaintSpec.Cover;

    /// options.title: draws a title strip across the window top with the
    /// title text centered, and makes the window draggable by the strip
    /// (native-window style). The flow container and any folded text label
    /// are inset below the strip. When the window is also resizable, the
    /// edge/corner resize hit zones keep precedence over the strip.
    void ApplyTitle(JsonElement opts)
    {
        var titleValue = opts.ValueKind == JsonValueKind.Object && opts.TryGetProperty("title", out var tv) ? tv : default;
        var title = titleValue.ValueKind == JsonValueKind.String ? titleValue.GetString()
            : titleValue.ValueKind == JsonValueKind.Object && titleValue.TryGetProperty("name", out var name) && name.ValueKind == JsonValueKind.String ? name.GetString()
            : null;
        if (string.IsNullOrEmpty(title))
        {
            if (_titleBar != null)
            {
                _titleBar.QueueFree();
                _titleBar = null;
                _titleLabel = null;
            }
            ApplyTitleInset(0f);
            return;
        }
        if (_titleBar == null)
        {
            // Distinctive names so the strip can never collide with a child
            // node id (a module may name a child "title" itself).
            _titleBar = new ColorRect { Name = "__titleBar" };
            _titleBar.Color = new Color(0.13f, 0.14f, 0.18f);
            _titleBar.MouseFilter = MouseFilterEnum.Stop;
            _titleBar.SetAnchorsPreset(LayoutPreset.TopWide);
            var border = _isWindow && !_isDivision && !_borderOutsidePlacement ? _borderWidth : 0f;
            _titleBar.OffsetLeft = border;
            _titleBar.OffsetTop = border;
            _titleBar.OffsetRight = -border;
            _titleBar.OffsetBottom = border + TitleBarHeight;
            AddChild(_titleBar);
            _titleLabel = new Label
            {
                Name = "__titleLabel",
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
                MouseFilter = MouseFilterEnum.Ignore
            };
            _titleLabel.SetAnchorsPreset(LayoutPreset.FullRect);
            _titleBar.AddChild(_titleLabel);
            _titleBar.GuiInput += OnTitleBarGuiInput;
            ApplyCameraClipInsets();
        }
        _titleLabel.Text = title;
        if (titleValue.ValueKind == JsonValueKind.Object
            && (!titleValue.TryGetProperty("background", out var background)
                || background.ValueKind == JsonValueKind.Null
                || background.ValueKind == JsonValueKind.Undefined))
        {
            // Enforcement lives in the JS host; the ABI collapses string/object titles so C# cannot distinguish them.
            _titleBar.Color = new Color(0.13f, 0.14f, 0.18f);
            ApplyTitleInset(TitleBarHeight);
            return;
        }
        ApplyTitleBackground(titleValue);
        ApplyTitleInset(TitleBarHeight);
    }

    void ApplyTitleBackground(JsonElement title)
    {
        if (_titleBar == null) return;
        var surface = _titleBar.GetNodeOrNull<UiTextureSurface>("__titleBackground");
        _titleBar.Color = new Color(0.13f, 0.14f, 0.18f);
        if (title.ValueKind != JsonValueKind.Object || !title.TryGetProperty("background", out var background))
        {
            if (surface != null) { _titleBar.RemoveChild(surface); surface.QueueFree(); }
            _titleAnimationSurface = null;
            return;
        }
        if (surface == null)
        {
            surface = new UiTextureSurface { Name = "__titleBackground", MouseFilter = MouseFilterEnum.Ignore, TextureFilter = CanvasItem.TextureFilterEnum.Nearest };
            surface.SetAnchorsAndOffsetsPreset(LayoutPreset.FullRect);
            _titleBar.AddChild(surface);
            _titleBar.MoveChild(surface, 0);
        }
        _titleAnimationSurface = surface;
        _titleAnimationPaint = ResolveUiTexturePaint(background);

        // Animation backgrounds share the body's frame clock and frame loader;
        // resolve the first frame synchronously in test mode.
        if (background.ValueKind == JsonValueKind.Object
            && background.TryGetProperty("name", out var directName)
            && directName.ValueKind == JsonValueKind.String)
        {
            var name = directName.GetString();
            if (!string.IsNullOrEmpty(name))
            {
                if (_animName != name)
                {
                    _animName = name;
                    _animDurationTicks = 1;
                    _animLoop = false;
                    _animStartTime = UiState.GetOrSetAnimStartTime(_nodeId);
                    _animLastElapsed = -1;
                    _currentFramePath = null;
                }
                if (background.TryGetProperty("duration", out var duration) && duration.ValueKind == JsonValueKind.Number)
                    _animDurationTicks = Math.Max(1, (int)duration.GetDouble());
                if (background.TryGetProperty("loop", out var loop) && loop.ValueKind == JsonValueKind.True)
                    _animLoop = true;
                if (_titleAnimationSurface.Texture == null) AdvanceAnimationFrame(true);
                if (_titleAnimationSurface != null) return;
            }
        }

        if (background.ValueKind == JsonValueKind.String)
        {
            var path = background.GetString();
            if (!string.IsNullOrEmpty(path) && RuntimeInterop.GetFileFromArchive().TryGetValue(path, out var data))
            {
                var tex = CreateTextureTimed(data);
                surface.Update(_titleAnimationPaint, tex);
                return;
            }
        }
        var texture = ResolveUiTexture(background);
        if (texture != null) surface.Update(_titleAnimationPaint, texture);
        else
        {
            _titleAnimationSurface = null;
            surface.QueueFree();
        }
    }

    /// Insets flow content under FullRect (0,0,1,1) anchors: positive left/top
    /// and negative right/bottom offsets move each edge inward. Re-applied on
    /// every apply because EnsureFlowContainer may recreate the container.
    void ApplyBorderContentInset() => ApplyTitleInset(_titleBar == null ? 0f : TitleBarHeight);

    void ApplyTitleInset(float top)
    {
        float border = _isWindow && !_isDivision ? _borderWidth : 0f;
        top += border;
        var scroll = GetNodeOrNull<ScrollContainer>("scroll");
        if (scroll != null)
        {
            // The scroll wrapper is the window's direct child and carries the
            // title inset; the flow container inside it sits at its origin.
            scroll.OffsetLeft = border;
            scroll.OffsetTop = top;
            scroll.OffsetRight = border;
            scroll.OffsetBottom = border;
            if (FlowContainer() is Control inner) inner.OffsetTop = 0;
            return;
        }
        var box = GetNodeOrNull<BoxContainer>("box");
        if (box != null)
        {
            box.OffsetLeft = border;
            box.OffsetTop = top;
            box.OffsetRight = -border;
            box.OffsetBottom = -border;
        }
        var grid = GetNodeOrNull<UiGrid>("grid");
        if (grid != null)
        {
            grid.OffsetLeft = border;
            grid.OffsetTop = top;
            grid.OffsetRight = -border;
            grid.OffsetBottom = -border;
        }
        var text = GetNodeOrNull<Label>("text");
        if (text != null) { text.OffsetLeft = border; text.OffsetTop = top; text.OffsetRight = -border; text.OffsetBottom = -border; }
    }

    void OnTitleBarGuiInput(InputEvent evt)
    {
        if (evt is InputEventMouseButton mb && mb.ButtonIndex == MouseButton.Left)
        {
            var local = GetGlobalTransform().AffineInverse() * mb.GlobalPosition;
            if (mb.Pressed)
            {
                // A resizable window keeps its edge/corner resize hit zones
                // over the strip: such a press starts a resize, not a drag.
                if (_resizable)
                {
                    BeginResizeAtLocal(local, mb.GlobalPosition);
                    if (_resizing) return;
                }
                _titleDragging = true;
                _titleDragStartMouse = mb.GlobalPosition;
                _titleDragStartPos = Position;
            }
            else
            {
                if (_resizing)
                    EndResizeAtLocal(local);
                _titleDragging = false;
            }
            GetViewport().SetInputAsHandled();
            return;
        }
        if (evt is not InputEventMouseMotion mm) return;
        if (_resizing)
        {
            // The strip captured the press, so the window's own resize path
            // sees none of the motion; drive it from here.
            UpdateResizeMotion(mm.GlobalPosition);
            return;
        }
        if (_titleDragging)
        {
            // Move the window with the cursor; persist it so the per-frame
            // PositionWithin repaint keeps the dragged position.
            Position = _titleDragStartPos + (mm.GlobalPosition - _titleDragStartMouse);
            _hasUserPosition = true;
            _userPosition = Position;
            GetViewport().SetInputAsHandled();
        }
        else if (_resizable)
        {
            var local = GetGlobalTransform().AffineInverse() * mm.GlobalPosition;
            ApplyResizeCursor(ResizeEdgeAt(local));
        }
    }
}
