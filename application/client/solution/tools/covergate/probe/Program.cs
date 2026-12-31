// Dev probe: dump members of the GdUnit4 adapter's runner types (boundary-signal research).
using System.Reflection;

var binDir = @"E:\workspace\xml-xsd2\application\client\solution\.godot\mono\temp\bin\Debug";
AppDomain.CurrentDomain.AssemblyResolve += (_, e) => {
    var name = new AssemblyName(e.Name!).Name;
    var cand = Path.Combine(binDir, name + ".dll");
    return File.Exists(cand) ? Assembly.LoadFrom(cand) : null;
};

var api = Assembly.LoadFrom(Path.Combine(binDir, "GdUnit4Api.dll"));
var adapter = Assembly.LoadFrom(Path.Combine(binDir, "GdUnit4.TestAdapter.dll"));

string[] targets = {
    "GdUnit4.Core.GdUnit4TestEngine",
};
var flags = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly;

// all types in the api dll mentioning pipe/server/listener
Console.WriteLine("== api types (pipe/server/listener/runner)");
Type[] allTypes;
try { allTypes = api.GetTypes(); } catch (ReflectionTypeLoadException e) { allTypes = e.Types.Where(t => t != null).ToArray()!; }
foreach (var t in allTypes.Where(t => System.Text.RegularExpressions.Regex.IsMatch(t.FullName ?? "", "Pipe|Server|Listener|Runner|Host|Command")))
    Console.WriteLine("  " + t.FullName);

foreach (var tn in targets) {
    Console.WriteLine("== " + tn);
    Type? t = api.GetType(tn) ?? adapter.GetType(tn);
    if (t is null) { Console.WriteLine("  (null)"); continue; }
    Console.WriteLine("  BASE: " + t.BaseType?.FullName);
    foreach (var m in t.GetMembers(flags)) {
        if (m.Name.StartsWith("get_") || m.Name.StartsWith("set_")) continue;
        Console.WriteLine("  " + m.MemberType + " " + m.Name);
    }
}
Console.WriteLine("== scene core base chain");
var sc = api.GetType("GdUnit4.Core.Runners.GdUnit4TestRunnerSceneCore");
var bt = sc?.BaseType;
while (bt != null && bt != typeof(object)) { Console.WriteLine("  " + bt.FullName + " (" + bt.Assembly.GetName().Name + ")"); bt = bt.BaseType; }

// who holds IExecutionStage lists / stage registries?
Console.WriteLine("== stage holders");
foreach (var m2 in allTypes) {
    MemberInfo[] members;
    try { members = m2.GetMembers(flags); } catch { continue; }
    foreach (var m in members) {
        string d = m switch {
            FieldInfo f => f.FieldType.ToString(),
            PropertyInfo p => p.PropertyType.ToString(),
            _ => "",
        };
        if (d.Contains("IExecutionStage") || d.Contains("BaseCommand") || d.Contains("ITestEventListener"))
            Console.WriteLine($"  {m2.FullName} :: {m.Name} : {d}");
    }
}

// static-ness of ExecutionContext.Current + ITestEvent surface
Console.WriteLine("== ExecutionContext.Current / EventListeners detail");
var ctx = api.GetType("GdUnit4.Core.Execution.ExecutionContext");