using Godot;
using NewGameProject.UI;
using System.Text.Json;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

public partial class UiWindow
{
    Control? _cameraClip;
    Control? _camera;
    Vector2 _cameraPan;
    float _cameraScale = 1f;
    float _cameraRotation;
    byte _cameraFlags;
    byte _cameraZoomMode;
    bool _cameraHasLimit;
    byte _cameraLimitMode;
    float _cameraLimitOffset;
    Vector2 _cameraBaseline;
    bool _cameraPanCaptured, _cameraRotateCaptured;
    MouseButton _cameraDragButton;
    Vector2 _cameraPress, _cameraLast, _cameraRotateContent;
    float _cameraPressAngle;
    bool _cameraHasPressAngle;
    bool _cameraCaptured;
    Vector2 _cameraPointer;

    // TODO: bookmarks belong beside this per-window camera state.
    public float CameraScale => _cameraScale;
    public Vector2 CameraPan => _cameraPan;
    public float CameraRotation => _cameraRotation;
    public bool CameraActive => (_cameraFlags & 15) != 0 || _cameraZoomMode != 0 || _cameraHasLimit;
    public Control? CameraContent => _camera;
    public Control? CameraClip => _cameraClip;
    public byte CameraFlagsForInput => _cameraFlags;

    public Node? CameraContentTarget(bool positioned)
    {
        var flow = FlowContainer();
        if (!CameraActive) return flow;
        if (positioned && flow is Control control && control.Name == "positioned") return CameraContent;
        return flow ?? CameraContent;
    }

    void ApplyCameraOptions(JsonElement options)
    {
        byte flags = 0, zoom = 0, mode = 0;
        bool hasLimit = false;
        float offset = 0;
        if (options.ValueKind == JsonValueKind.Object && options.TryGetProperty("camera", out var c) && c.ValueKind == JsonValueKind.Object)
        {
            if (True(c, "pan")) flags |= 1;
            if (True(c, "keyboardPan")) flags |= 2;
            if (True(c, "edgePan")) flags |= 4;
            if (True(c, "rotate")) flags |= 8;
            if (c.TryGetProperty("zoom", out var z) && z.ValueKind == JsonValueKind.String)
                zoom = z.GetString() switch { "pointerAnchor" => (byte)1, "viewportCenterAnchor" => (byte)2, _ => (byte)0 };
            if (c.TryGetProperty("limit", out var l) && l.ValueKind == JsonValueKind.Object
                && l.TryGetProperty("offset", out var o) && o.ValueKind == JsonValueKind.Number
                && double.IsFinite(o.GetDouble()) && o.GetDouble() >= 0)
            {
                hasLimit = true;
                offset = (float)o.GetDouble();
                mode = l.TryGetProperty("overscroll", out var ov) && ov.ValueKind == JsonValueKind.String && ov.GetString() == "keepInside" ? (byte)1 : (byte)0;
            }
        }
        bool wasActive = CameraActive;
        bool becomesActive = flags != 0 || zoom != 0 || hasLimit;
        _cameraFlags = flags; _cameraZoomMode = zoom; _cameraHasLimit = hasLimit; _cameraLimitMode = mode; _cameraLimitOffset = offset;
        if (!becomesActive) RemoveCameraNodes();
        else
        {
            if (!wasActive) { _cameraPan = Vector2.Zero; _cameraScale = 1f; _cameraRotation = 0f; }
            EnsureCameraNodes();
            ReapplyCameraLimits();
        }
    }

    static bool True(JsonElement obj, string key) => obj.TryGetProperty(key, out var value) && value.ValueKind == JsonValueKind.True;

    void EnsureCameraNodes()
    {
        if (!CameraActive) return;
        if (_cameraClip == null || !GodotObject.IsInstanceValid(_cameraClip))
        {
            _cameraClip = new Control { Name = "__cameraClip", ClipContents = true, MouseFilter = MouseFilterEnum.Stop };
            AddChild(_cameraClip);
        }
        if (_camera == null || !GodotObject.IsInstanceValid(_camera))
        {
            _camera = new Control { Name = "__camera", ClipContents = false, MouseFilter = MouseFilterEnum.Ignore };
            _camera.SetAnchorsPreset(LayoutPreset.FullRect);
            _cameraClip.AddChild(_camera);
        }
        var scroll = GetNodeOrNull<ScrollContainer>("scroll");
        if (scroll != null)
        {
            // ScrollContainer remains the viewport and owns the scroll offset;
            // the transformed layer is its content, so scroll and camera compose.
            _cameraClip.SetAnchorsPreset(LayoutPreset.FullRect, true);
            _cameraClip.OffsetLeft = _cameraClip.OffsetTop = 0;
            _cameraClip.OffsetRight = _cameraClip.OffsetBottom = 0;
            _cameraClip.CustomMinimumSize = scroll.GetNodeOrNull<Control>("positioned")?.CustomMinimumSize
                ?? FlowContentMinimumSize();
            if (_cameraClip.GetParent() != scroll)
            {
                _cameraClip.GetParent()?.RemoveChild(_cameraClip);
                scroll.AddChild(_cameraClip);
            }
        }
        else
        {
            _cameraClip.SetAnchorsPreset(LayoutPreset.FullRect, true);
            if (_cameraClip.GetParent() != this)
            {
                _cameraClip.GetParent()?.RemoveChild(_cameraClip);
                AddChild(_cameraClip);
            }
        }
        ApplyCameraClipInsets();
        if (_camera.GetParent() != _cameraClip)
        {
            _camera.GetParent()?.RemoveChild(_camera);
            _cameraClip.AddChild(_camera);
        }
        _camera.SetAnchorsPreset(LayoutPreset.FullRect, true);
        _camera.OffsetLeft = _camera.OffsetTop = _camera.OffsetRight = _camera.OffsetBottom = 0;
        var content = FlowContainer();
        if (content != null && content != _camera && content != _cameraClip)
        {
            if (content.GetParent() != _camera)
            {
                content.GetParent()?.RemoveChild(content);
                _camera.AddChild(content);
            }
            if (content is Control contentControl)
                contentControl.MouseFilter = MouseFilterEnum.Ignore;
        }
        ApplyCameraTransform();
        if (!_cameraInputWired)
        {
            _cameraClip.GuiInput += OnCameraGuiInput;
            _cameraInputWired = true;
        }
        _cameraClip.MouseFilter = MouseFilterEnum.Stop;
    }

    void ApplyCameraClipInsets()
    {
        if (_cameraClip == null || !GodotObject.IsInstanceValid(_cameraClip)) return;
        if (GetNodeOrNull<ScrollContainer>("scroll") != null) return;
        float borderInset = _isWindow && !_isDivision ? _borderWidth : 0f;
        float titleInset = (_titleBar == null ? 0f : TitleBarHeight) + borderInset;
        _cameraClip.OffsetLeft = borderInset;
        _cameraClip.OffsetTop = titleInset;
        _cameraClip.OffsetRight = _cameraClip.OffsetBottom = -borderInset;
    }

    void RemoveCameraNodes()
    {
        if (_cameraClip != null && GodotObject.IsInstanceValid(_cameraClip))
        {
            if (_cameraInputWired) _cameraClip.GuiInput -= OnCameraGuiInput;
            var parent = _cameraClip.GetParent();
            foreach (var child in _cameraClip.GetChildren())
                if (child != _camera)
                {
                    _cameraClip.RemoveChild(child);
                    parent?.AddChild(child);
                    if (child is Control contentControl) contentControl.MouseFilter = MouseFilterEnum.Pass;
                }
            if (_camera != null && GodotObject.IsInstanceValid(_camera))
                foreach (var child in _camera.GetChildren())
                    if (child is Control contentControl)
                    {
                        _camera.RemoveChild(child);
                        parent?.AddChild(child);
                        contentControl.MouseFilter = MouseFilterEnum.Pass;
                    }
            parent?.RemoveChild(_cameraClip);
            _cameraClip.QueueFree();
        }
        _cameraInputWired = false;
        _cameraClip = null; _camera = null;
        _cameraPan = Vector2.Zero; _cameraScale = 1f; _cameraRotation = 0f;
    }

    bool _cameraInputWired;

    MouseButton CameraPanButton() => Enum.TryParse<MouseButton>(UiCameraOptions.PanBinding, true, out var pb) ? pb : MouseButton.Middle;
    MouseButton CameraRotateButton() => Enum.TryParse<MouseButton>(UiCameraOptions.RotateBinding, true, out var rb) ? rb : MouseButton.Right;

    void BeginCameraGesture(InputEventMouseButton button)
    {
        if (_cameraCaptured) return;
        var rotateButton = CameraRotateButton();
        if (!(button.ButtonIndex == CameraPanButton() && (_cameraFlags & 1) != 0 || button.ButtonIndex == rotateButton && (_cameraFlags & 8) != 0)) return;
        _cameraDragButton = button.ButtonIndex; _cameraPress = _cameraLast = button.GlobalPosition;
        _cameraPanCaptured = button.ButtonIndex == CameraPanButton() && (_cameraFlags & 1) != 0;
        _cameraRotateCaptured = button.ButtonIndex == rotateButton && (_cameraFlags & 8) != 0;
        _cameraHasPressAngle = false;
        if (_cameraPanCaptured && UiCameraOptions.PanMode == "steerCamera") _cameraPress = button.GlobalPosition;
        if (_cameraRotateCaptured) { var center = _cameraClip!.GetGlobalTransformWithCanvas() * (_cameraClip.Size * .5f); _cameraPressAngle = (button.GlobalPosition - center).Angle(); _cameraRotateContent = ScreenToContent(center); _cameraHasPressAngle = true; }
        _cameraCaptured = true;
        _cameraPointer = button.GlobalPosition;
        GetViewport().SetInputAsHandled();
    }

    void ApplyCameraGestureMotion(InputEventMouseMotion motion)
    {
        var pos = motion.GlobalPosition;
        if (_cameraPanCaptured) { _cameraPointer = pos; if (UiCameraOptions.PanMode == "grabMap") ApplyPanDelta(pos - _cameraLast); _cameraLast = pos; GetViewport().SetInputAsHandled(); }
        if (_cameraRotateCaptured && _cameraHasPressAngle) { var center = _cameraClip!.GetGlobalTransformWithCanvas() * (_cameraClip.Size * .5f); var angle = (pos - center).Angle(); SetRotation(_cameraRotation + Mathf.Wrap(angle - _cameraPressAngle, -Mathf.Pi, Mathf.Pi)); _cameraPressAngle = angle; GetViewport().SetInputAsHandled(); }
    }

    void OnCameraGuiInput(InputEvent evt)
    {
        if (!CameraActive) return;
        if (evt is InputEventMouseButton button)
        {
            if (button.Pressed && button.ButtonIndex is MouseButton.WheelUp or MouseButton.WheelDown && _cameraZoomMode != 0)
            {
                var local = _cameraClip!.GetGlobalTransformWithCanvas().AffineInverse() * button.GlobalPosition;
                if (_cameraClip.GetRect().HasPoint(local)) { var anchor = _cameraZoomMode == 1 ? local : _cameraClip.Size * .5f; var steps = (button.ButtonIndex == MouseButton.WheelUp ? 1f : -1f) * button.Factor; ApplyWheel(steps, anchor); GetViewport().SetInputAsHandled(); }
            }
            else if (button.Pressed) BeginCameraGesture(button);
            else if (_cameraCaptured && button.ButtonIndex == _cameraDragButton) { EndCameraGesture(); GetViewport().SetInputAsHandled(); }
        }
        else if (evt is InputEventMouseMotion motion && (_cameraPanCaptured || _cameraRotateCaptured)) ApplyCameraGestureMotion(motion);
    }

    // Node input precedes GUI input, giving camera gestures priority over content controls.
    public override void _Input(InputEvent evt)
    {
        if (!CameraActive || !IsInsideTree() || _cameraClip == null) return;
        if (evt is InputEventMouseButton button)
        {
            var bounds = _cameraClip.GetGlobalRect();
            if (button.Pressed && !_cameraCaptured)
            {
                bool pan = button.ButtonIndex == CameraPanButton() && (_cameraFlags & 1) != 0;
                bool rotate = button.ButtonIndex == CameraRotateButton() && (_cameraFlags & 8) != 0;
                if ((pan || rotate) && bounds.HasPoint(button.GlobalPosition)) BeginCameraGesture(button);
            }
            else if (!button.Pressed && _cameraCaptured && button.ButtonIndex == _cameraDragButton) { EndCameraGesture(); GetViewport().SetInputAsHandled(); }
        }
        else if (evt is InputEventMouseMotion motion && (_cameraPanCaptured || _cameraRotateCaptured)) ApplyCameraGestureMotion(motion);
    }

    void EndCameraGesture()
    {
        _cameraPanCaptured = _cameraRotateCaptured = _cameraHasPressAngle = false;
        _cameraCaptured = false;
    }

    public override void _UnhandledInput(InputEvent evt)
    {
        if (!_cameraCaptured) return;
        if (evt is InputEventMouseMotion motion)
        {
            var pos = motion.GlobalPosition;
            _cameraPointer = pos;
            if (_cameraPanCaptured && UiCameraOptions.PanMode == "grabMap") ApplyPanDelta(pos - _cameraLast);
            _cameraLast = pos;
            GetViewport().SetInputAsHandled();
        }
        else if (evt is InputEventMouseButton button && !button.Pressed && button.ButtonIndex == _cameraDragButton)
        {
            EndCameraGesture();
            GetViewport().SetInputAsHandled();
        }
    }

    public void ApplyPanDelta(Vector2 delta) { _cameraPan += delta; ClampCameraPan(); ApplyCameraTransform(); }

    public void ApplyWheel(float deltaSteps, Vector2 anchorPoint)
    {
        if (_camera == null || _cameraClip == null) return;
        var center = _cameraClip.Size * 0.5f;
        var transform = new Transform2D(_cameraRotation, new Vector2(_cameraScale, _cameraScale), 0f,
            _cameraPan + center - new Transform2D(_cameraRotation, new Vector2(_cameraScale, _cameraScale), 0f, Vector2.Zero).BasisXform(center));
        var contentPoint = transform.AffineInverse() * anchorPoint;
        var next = Mathf.Clamp(_cameraScale * Mathf.Pow(2f, deltaSteps * UiCameraOptions.ZoomSensitivity), UiCameraOptions.ZoomMin, UiCameraOptions.ZoomMax);
        _cameraScale = next;
        _cameraPan = anchorPoint - center - new Vector2((contentPoint.X - center.X) * next, (contentPoint.Y - center.Y) * next).Rotated(_cameraRotation);
        ClampCameraPan(); ApplyCameraTransform();
    }

    public void SetRotation(float radians)
    {
        _cameraRotation = radians; ClampCameraPan(); ApplyCameraTransform();
    }

    public void ReapplyCameraLimits() { ClampCameraPan(); ApplyCameraTransform(); }

    void ApplyCameraTransform()
    {
        if (_camera == null || _cameraClip == null) return;
        var center = _cameraClip.Size * 0.5f;
        // Explicit affine matrix: T(pan+center) R S T(-center).
        var basis = new Transform2D(_cameraRotation, new Vector2(_cameraScale, _cameraScale), 0f, Vector2.Zero);
        _camera.Position = _cameraPan + center - basis.BasisXform(center);
        _camera.Rotation = _cameraRotation;
        _camera.Scale = new Vector2(_cameraScale, _cameraScale);
    }

    public Vector2 ScreenToContent(Vector2 point) => _camera == null
        ? point
        : _camera.GetGlobalTransformWithCanvas().AffineInverse() * point;

    void ClampCameraPan()
    {
        if (_cameraClip == null) return;
        if (!_cameraHasLimit) return;
        if (_cameraClip.Size == Vector2.Zero) return;
        Control? content = _camera?.GetChild(0) as Control;
        content ??= FlowContainer() as Control;
        var bounds = content?.GetCombinedMinimumSize() ?? Vector2.Zero;
        if (content != null && content.Name == "positioned") bounds = content.CustomMinimumSize;
        if (bounds.X <= 0 || bounds.Y <= 0) { _cameraPan = _cameraBaseline; return; }
        float c = Mathf.Abs(Mathf.Cos(_cameraRotation)), s = Mathf.Abs(Mathf.Sin(_cameraRotation));
        var extent = new Vector2((bounds.X * c + bounds.Y * s) * _cameraScale, (bounds.X * s + bounds.Y * c) * _cameraScale);
        for (int axis = 0; axis < 2; axis++)
        {
            float v = axis == 0 ? _cameraClip.Size.X : _cameraClip.Size.Y;
            float b = axis == 0 ? extent.X : extent.Y;
            float p = axis == 0 ? _cameraPan.X : _cameraPan.Y;
            // Projected bounds are centered around the transformed logical center;
            // derive their origin at zero pan, then constrain viewport overlap.
            float centerShift = axis == 0 ? (_cameraClip.Size.X - extent.X) * .5f : (_cameraClip.Size.Y - extent.Y) * .5f;
            float lo, hi;
            if (_cameraLimitMode == 0)
            {
                lo = v - b - _cameraLimitOffset - centerShift;
                hi = _cameraLimitOffset - centerShift;
                p = lo > hi ? -centerShift : Mathf.Clamp(p, lo, hi);
            }
            else
            {
                float overlap = Mathf.Min(_cameraLimitOffset, Mathf.Min(v, b));
                lo = overlap - b - centerShift; hi = v - overlap - centerShift;
                p = Mathf.Clamp(p, lo, hi);
            }
            if (axis == 0) _cameraPan.X = p; else _cameraPan.Y = p;
        }
    }

    void CameraGestureFrameUpdate(double delta)
    {
        // Edge panning on the window's own bounds (module-defined size): while
        // the pointer is inside the window within EdgePanBand of one of its
        // edges, the content pans away from that edge (diagonal at corners).
        if ((_cameraFlags & 4) != 0 && UiCameraOptions.EdgePanEnabled && !_cameraCaptured && IsInsideTree()
            && GetWindow().HasFocus() && _cameraClip != null)
        {
            var bounds = GetGlobalRect();
            // For a titled window the top band starts at the content top
            // (below the title strip): hovering the strip drags the window,
            // it must not also edge-pan.
            if (_titleBar != null)
                bounds.Position = new Vector2(bounds.Position.X, _titleBar.GetGlobalRect().End.Y);
            // The simulated mouse (test hook) is authoritative when set,
            // matching the steer branch below; in the real game it is null
            // and the live viewport mouse is used.
            var pointer = RootNode.SimulatedMouse ?? GetViewport().GetMousePosition();
            if (bounds.HasPoint(pointer))
            {
                var band = Mathf.Max(0, UiCameraOptions.EdgePanBand);
                Vector2 direction = Vector2.Zero;
                if (pointer.X <= bounds.Position.X + band) direction.X++;
                else if (pointer.X >= bounds.End.X - band) direction.X--;
                if (pointer.Y <= bounds.Position.Y + band) direction.Y++;
                else if (pointer.Y >= bounds.End.Y - band) direction.Y--;
                if (direction != Vector2.Zero) ApplyPanDelta(direction.Normalized() * UiCameraOptions.EdgePanSpeed * (float)delta);
            }
        }
        if (_cameraPanCaptured && UiCameraOptions.PanMode == "steerCamera" && _cameraClip != null)
        {
            var globalPointer = RootNode.SimulatedMouse ?? _cameraPointer;
            var pointer = _cameraClip.GetGlobalTransformWithCanvas().AffineInverse() * globalPointer;
            var press = _cameraClip.GetGlobalTransformWithCanvas().AffineInverse() * _cameraPress;
            var displacement = pointer - press;
            var distance = displacement.Length();
            var range = Mathf.Max(UiCameraOptions.SteerFullRange - UiCameraOptions.SteerDeadZone, 0.001f);
            var speed = UiCameraOptions.PanSpeed * Mathf.Clamp((distance - UiCameraOptions.SteerDeadZone) / range, 0, 1);
            if (distance > 0 && speed > 0) ApplyPanDelta(displacement / distance * speed * (float)delta);
        }
        if (_cameraRotateCaptured && _cameraClip != null)
        {
            var center = _cameraClip.GetGlobalTransformWithCanvas() * (_cameraClip.Size * .5f);
            var fixedContentPoint = center - new Vector2((_cameraScale * (_cameraRotateContent.X - _cameraClip.Size.X * .5f)), (_cameraScale * (_cameraRotateContent.Y - _cameraClip.Size.Y * .5f))).Rotated(_cameraRotation);
            _cameraPan = fixedContentPoint;
            ClampCameraPan(); ApplyCameraTransform();
        }
    }

    public override void _Notification(int what)
    {
        if (what == NotificationResized && CameraActive) ReapplyCameraLimits();
        if (what == NotificationVisibilityChanged && !IsVisibleInTree()) EndCameraGesture();
        if (what == NotificationApplicationFocusOut) EndCameraGesture();
    }

    // TODO: box zoom gesture routing belongs in the camera input extension point.
}
