using Godot;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// BoxContainer whose FullRect sizing includes its anchor offsets (right/bottom edges use parent size plus offset).
public partial class InsetBox : BoxContainer
{
    bool _clamping;

    public override void _Ready()
    {
        ClampToAnchorRect();
        Resized += OnResized;
        if (GetParent() is Control parent) parent.Resized += ClampToAnchorRect;
        MinimumSizeChanged += ClampToAnchorRect;
    }

    void OnResized()
    {
        if (_clamping) return;
        ClampToAnchorRect();
    }

    void ClampToAnchorRect()
    {
        if (_clamping || GetParent() is not Control parent) return;
        var max = new Vector2(
            Mathf.Max(0f, parent.Size.X - OffsetLeft + OffsetRight),
            Mathf.Max(0f, parent.Size.Y - OffsetTop + OffsetBottom));
        var min = GetCombinedMinimumSize();
        Vector2 target = Size;
        if (Size.X > max.X && min.X <= max.X) target.X = max.X;
        if (Size.Y > max.Y && min.Y <= max.Y) target.Y = max.Y;
        if (target != Size)
        {
            _clamping = true;
            Size = target;
            _clamping = false;
        }
    }
}
