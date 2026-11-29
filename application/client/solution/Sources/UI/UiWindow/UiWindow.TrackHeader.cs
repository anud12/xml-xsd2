using Godot;
using NewGameProject.UI;
using System.Globalization;
using System.Text.Json;
using RuntimeInterop = NewGameProject.Runtime.RuntimeInterop;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

public partial class UiWindow
{
    const float MinTrackLength = 2f;
    string? _trackView, _trackAxis;
    long _trackIndex;
    bool _trackWired, _trackDragging, _trackResize;
    float _trackStartPointer, _trackStartSize;
    LineEdit? _trackEditor;

    void WireTrackHeader(UiNodeData node)
    {
        const string prefix = "$$trackViewHeader:";
        if (node.Kind != UiNodeKind.Window || !node.Id.StartsWith(prefix)) return;
        // Parse from the right: view IDs themselves may contain colons.
        var id = node.Id.Substring(prefix.Length);
        int last = id.LastIndexOf(':');
        if (last < 0 || !long.TryParse(id.Substring(last + 1), NumberStyles.AllowLeadingSign,
                CultureInfo.InvariantCulture, out var index)) return;
        int edgeSep = id.LastIndexOf(':', last - 1);
        if (edgeSep < 0) return;
        var edge = id.Substring(edgeSep + 1, last - edgeSep - 1);
        var axis = edge == "top" || edge == "bottom" ? "column" :
                   edge == "left" || edge == "right" ? "row" : null;
        if (axis == null) return;
        _trackView = id.Substring(0, edgeSep);
        _trackAxis = axis;
        _trackIndex = index;
        var options = ParseOptions(node);
        _trackResize = options.TryGetProperty("trackViewHeader", out var header) &&
            header.TryGetProperty("resize", out var resize) && resize.ValueKind == JsonValueKind.True;
        if (!_trackResize) { _trackDragging = false; MouseDefaultCursorShape = CursorShape.Arrow; }
        MouseFilter = MouseFilterEnum.Stop;
        if (!_trackWired) { _trackWired = true; GuiInput += OnTrackHeaderInput; MouseExited += OnTrackHeaderMouseExited; }
    }

    void OnTrackHeaderMouseExited()
    {
        if (!_trackDragging) MouseDefaultCursorShape = CursorShape.Arrow;
    }

    void SendTrackAction(string operation, object args) =>
        RuntimeInterop.UiTrackViewAction("ui:trackView:" + operation, JsonSerializer.Serialize(args));

    void OnTrackHeaderInput(InputEvent evt)
    {
        if (_trackView == null || _trackAxis == null) return;
        if (evt is InputEventMouseMotion motion)
        {
            if (_trackDragging)
            {
                float pointer = _trackAxis == "column" ? motion.GlobalPosition.X : motion.GlobalPosition.Y;
                float size = Mathf.Max(MinTrackLength, _trackStartSize + pointer - _trackStartPointer);
                SendTrackAction("resize", new { view = _trackView, axis = _trackAxis, index = _trackIndex, length = size });
                AcceptEvent();
            }
            else
            {
                bool column = _trackAxis == "column";
                float coordinate = column ? motion.Position.X : motion.Position.Y;
                float extent = column ? Size.X : Size.Y;
                MouseDefaultCursorShape = _trackResize && coordinate >= extent - 6f
                    ? (column ? CursorShape.Hsize : CursorShape.Vsize) : CursorShape.Arrow;
            }
            return;
        }
        if (evt is InputEventMouseButton button && button.ButtonIndex == MouseButton.Left)
        {
            if (button.Pressed)
            {
                float coordinate = _trackAxis == "column" ? button.Position.X : button.Position.Y;
                float extent = _trackAxis == "column" ? Size.X : Size.Y;
                if (_trackResize && coordinate >= extent - 6f)
                {
                    _trackDragging = true;
                    MouseDefaultCursorShape = _trackAxis == "column" ? CursorShape.Hsize : CursorShape.Vsize;
                    _trackStartPointer = _trackAxis == "column" ? button.GlobalPosition.X : button.GlobalPosition.Y;
                    _trackStartSize = extent;
                }
                else if (button.DoubleClick) BeginTrackRename();
            }
            else if (_trackDragging)
            {
                _trackDragging = false;
                MouseDefaultCursorShape = CursorShape.Arrow;
                float pointer = _trackAxis == "column" ? button.GlobalPosition.X : button.GlobalPosition.Y;
                float size = Mathf.Max(MinTrackLength, _trackStartSize + pointer - _trackStartPointer);
                SendTrackAction("resize", new { view = _trackView, axis = _trackAxis, index = _trackIndex, length = size });
            }
            AcceptEvent();
        }
    }

    void BeginTrackRename()
    {
        if (_trackEditor != null && IsInstanceValid(_trackEditor)) return;
        string current = "";
        foreach (var child in FindChildren("text", "Label", true, false))
            if (child is Label label) { current = label.Text; break; }
        var edit = new LineEdit { Text = current, Position = Vector2.Zero, Size = Size, ZIndex = 100 };
        _trackEditor = edit;
        AddChild(edit);
        edit.TextSubmitted += text => {
            SendTrackAction("rename", new { view = _trackView, axis = _trackAxis, index = _trackIndex, name = text });
            _trackEditor = null;
            edit.QueueFree();
        };
        edit.FocusExited += () => { if (IsInstanceValid(edit)) edit.QueueFree(); _trackEditor = null; };
        edit.GrabFocus();
        edit.SelectAll();
    }
}
