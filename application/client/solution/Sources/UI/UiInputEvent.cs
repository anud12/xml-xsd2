using System.Globalization;
using System.Text;
using Godot;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Maps Godot input events to the `ctx.input` descriptor delivered to a
/// panel's `onInputWhileHovered` handler.
///
/// The descriptor mirrors Godot's own InputEvent model (class reference):
/// the `type` discriminant is the Godot class name and every field carries
/// the meaning of the Godot property it maps (camelCased) —
/// <c>InputEvent.device</c>, the <c>InputEventWithModifiers</c> modifier
/// state (<c>altPressed</c>/<c>shiftPressed</c>/<c>ctrlPressed</c>/
/// <c>metaPressed</c>), <c>InputEventMouse.position</c>/<c>globalPosition</c>/
/// <c>buttonMask</c>, and the per-class fields of <c>InputEventMouseButton</c>
/// (<c>buttonIndex</c>/<c>pressed</c>/<c>doubleClick</c>/<c>canceled</c>/
/// <c>factor</c>), <c>InputEventMouseMotion</c> (<c>relative</c>/
/// <c>screenRelative</c>/<c>velocity</c>/<c>screenVelocity</c>/<c>pressure</c>/
/// <c>tilt</c>/<c>penInverted</c>) and <c>InputEventKey</c> (<c>keycode</c>/
/// <c>physicalKeycode</c>/<c>keyLabel</c>/<c>unicode</c>/<c>location</c>/
/// <c>pressed</c>/<c>echo</c>).
///
/// Convenience additions next to the raw values: <c>button</c> (the Godot
/// MouseButton name), <c>key</c>/<c>physicalKey</c> (the Godot Key enum name)
/// and <c>unicodeChar</c> (the character the unicode code point denotes — the
/// empty string when the code point is not a valid scalar value, so the field
/// is always present). The resolved grid/trackView cell is attached by the sim
/// context as <c>input.cursor</c> (see runtime_ui_js_input).
internal static class UiInputEvent
{
    static readonly CultureInfo Inv = CultureInfo.InvariantCulture;

    /// An <c>InputEventMouseButton</c> descriptor (press or release).
    public static string MouseButton(InputEventMouseButton mb)
    {
        var obj = Begin("InputEventMouseButton", mb);
        obj.Vec("position", mb.Position)
            .Vec("globalPosition", mb.GlobalPosition)
            .Num("buttonMask", (int)mb.ButtonMask)
            .Num("buttonIndex", (int)mb.ButtonIndex)
            .Str("button", ButtonName(mb.ButtonIndex))
            .Bool("pressed", mb.Pressed)
            .Bool("doubleClick", mb.DoubleClick)
            .Bool("canceled", mb.Canceled)
            .Num("factor", mb.Factor);
        return obj.Build();
    }

    /// An <c>InputEventMouseMotion</c> descriptor.
    public static string MouseMotion(InputEventMouseMotion mm)
    {
        var obj = Begin("InputEventMouseMotion", mm);
        obj.Vec("position", mm.Position)
            .Vec("globalPosition", mm.GlobalPosition)
            .Num("buttonMask", (int)mm.ButtonMask)
            .Vec("relative", mm.Relative)
            .Vec("screenRelative", mm.ScreenRelative)
            .Vec("velocity", mm.Velocity)
            .Vec("screenVelocity", mm.ScreenVelocity)
            .Num("pressure", mm.Pressure)
            .Vec("tilt", mm.Tilt)
            .Bool("penInverted", mm.PenInverted);
        return obj.Build();
    }

    /// An <c>InputEventKey</c> descriptor (press or release, echo included —
    /// Godot delivers echoes as regular key events with <c>echo</c> set).
    public static string Key(InputEventKey key)
    {
        var obj = Begin("InputEventKey", key);
        // unicodeChar is always present (Ui.d.ts declares it on every key
        // event): the character the code point denotes, or the empty string
        // when the code point is not a valid scalar value.
        var cp = (int)key.Unicode;
        var unicodeChar = cp > 0 && cp <= 0x10FFFF && !(cp >= 0xD800 && cp <= 0xDFFF)
            ? char.ConvertFromUtf32(cp)
            : string.Empty;
        obj.Num("keycode", (int)key.Keycode)
            .Str("key", key.Keycode.ToString())
            .Num("physicalKeycode", (int)key.PhysicalKeycode)
            .Str("physicalKey", key.PhysicalKeycode.ToString())
            .Num("keyLabel", (int)key.KeyLabel)
            .Num("unicode", key.Unicode)
            .Str("unicodeChar", unicodeChar)
            .Str("location", LocationName(key.Location))
            .Bool("pressed", key.Pressed)
            .Bool("echo", key.Echo);
        return obj.Build();
    }

    /// A left-press descriptor for trace replay: UiTraceability.Replay
    /// re-drives recorded mouse presses without the original Godot event,
    /// reconstructing the descriptor from the recorded pointer position.
    public static string MouseButtonReplay(double x, double y)
    {
        var pos = new Vector2((float)x, (float)y);
        return new JsonObj()
            .Str("type", "InputEventMouseButton")
            .Num("device", 0)
            .Bool("altPressed", false)
            .Bool("shiftPressed", false)
            .Bool("ctrlPressed", false)
            .Bool("metaPressed", false)
            .Vec("position", pos)
            .Vec("globalPosition", pos)
            .Num("buttonMask", (int)Godot.MouseButtonMask.Left)
            .Num("buttonIndex", (int)Godot.MouseButton.Left)
            .Str("button", "left")
            .Bool("pressed", true)
            .Bool("doubleClick", false)
            .Bool("canceled", false)
            .Num("factor", 0)
            .Build();
    }

    /// Opens a descriptor: the Godot class name plus the shared
    /// InputEvent/InputEventWithModifiers fields (device, modifier state).
    static JsonObj Begin(string type, InputEvent evt)
    {
        var obj = new JsonObj().Str("type", type).Num("device", evt.Device);
        if (evt is InputEventWithModifiers m)
            obj.Bool("altPressed", m.AltPressed)
                .Bool("shiftPressed", m.ShiftPressed)
                .Bool("ctrlPressed", m.CtrlPressed)
                .Bool("metaPressed", m.MetaPressed);
        return obj;
    }

    /// The Godot MouseButton enum name (lower-cased), matching the `button`
    /// convenience field's vocabulary.
    static string ButtonName(MouseButton b) => b switch
    {
        Godot.MouseButton.Left => "left",
        Godot.MouseButton.Right => "right",
        Godot.MouseButton.Middle => "middle",
        Godot.MouseButton.WheelUp => "wheel-up",
        Godot.MouseButton.WheelDown => "wheel-down",
        Godot.MouseButton.WheelLeft => "wheel-left",
        Godot.MouseButton.WheelRight => "wheel-right",
        Godot.MouseButton.Xbutton1 => "xbutton1",
        Godot.MouseButton.Xbutton2 => "xbutton2",
        _ => "none",
    };

    /// The Godot KeyLocation enum name (lower-cased first letter).
    static string LocationName(KeyLocation l) => l switch
    {
        KeyLocation.Left => "left",
        KeyLocation.Right => "right",
        _ => "unspecified",
    };

    /// Minimal JSON object builder (flat descriptor, invariant numbers).
    sealed class JsonObj
    {
        readonly StringBuilder _sb = new("{");
        bool _first = true;

        void Sep()
        {
            if (!_first) _sb.Append(',');
            _first = false;
        }

        public JsonObj Num(string key, double v)
        {
            Sep();
            _sb.Append('"').Append(key).Append("\":").Append(v.ToString("R", Inv));
            return this;
        }

        public JsonObj Bool(string key, bool v)
        {
            Sep();
            _sb.Append('"').Append(key).Append("\":").Append(v ? "true" : "false");
            return this;
        }

        public JsonObj Str(string key, string v)
        {
            Sep();
            _sb.Append('"').Append(key).Append("\":").Append(JsonStr(v));
            return this;
        }

        public JsonObj Vec(string key, Vector2 v)
        {
            Sep();
            _sb.Append('"').Append(key).Append("\":{\"x\":")
                .Append(v.X.ToString("R", Inv)).Append(",\"y\":")
                .Append(v.Y.ToString("R", Inv)).Append('}');
            return this;
        }

        public string Build() => _sb.Append('}').ToString();

        /// JSON string escaping (runes; astral code points become surrogate
        /// pair escapes so the Rust side's serde_json parser accepts them).
        static string JsonStr(string s)
        {
            var sb = new StringBuilder("\"");
            foreach (var rune in s.EnumerateRunes())
            {
                int v = rune.Value;
                if (v == 34) sb.Append("\\\"");
                else if (v == 92) sb.Append("\\\\");
                else if (v < 32) sb.Append("\\u").Append(v.ToString("x4"));
                else if (v > 0xFFFF)
                {
                    v -= 0x10000;
                    sb.Append("\\u").Append((0xD800 + (v >> 10)).ToString("x4"))
                        .Append("\\u").Append((0xDC00 + (v & 0x3FF)).ToString("x4"));
                }
                else if (v >= 0xD800 && v <= 0xDFFF) sb.Append("\\u").Append(v.ToString("x4"));
                else sb.Append((char)v);
            }
            sb.Append('"');
            return sb.ToString();
        }
    }
}
