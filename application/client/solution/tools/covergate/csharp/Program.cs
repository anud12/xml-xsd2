// Covergate C# layer tool — coverlet 6.0.4 driver for the Godot-subprocess case.
//
// Commands:
//   instrument --module <path.dll> --out <dir>
//       Instruments <path.dll> in place (coverlet backs the original up in %TEMP%),
//       copies the instrumented assembly + a serialised coverlet "prepare result"
//       (hit-index <-> source-line model) into <dir>, and prints JSON with the
//       identifier and hits-file path. The coverlet ProcessExit hook restores the
//       original file on tool exit, so the runner re-copies the instrumented copy
//       back into place before `dotnet test -no-build`.
//
//   report --prepare <dir\prepare.dat> --out <dir> [--formats cobertura,json]
//       [--hits <file>]
//       Re-reads the hits file the instrumented process wrote on shutdown and
//       produces coverage reports (cobertura xml + coverlet json) in <dir>.
//       With --hits, every module's hits file is REPLACED by <file> (used by
//       the runner's --per-test mode to report a single test's hits delta,
//       written by the bootstrap's boundary listener in the same binary
//       format).
//
//   info
//       Debug helper: prints the internal coverlet types' constructors.
//
// coverlet.core is strong-named and keeps essentially its whole surface
// `internal` (friends: coverlet.* + DynamicProxyGenAssembly2), so EVERYTHING
// here is driven through reflection; coverlet.core's internal ILogger is
// implemented through a System.Reflection.DispatchProxy (granted via
// InternalsVisibleTo("DynamicProxyGenAssembly2")).

using System.Reflection;
using System.Text.Json;

namespace Covergate.CSharp;

internal static class Program {
    private static readonly Assembly Core =
        Assembly.Load("coverlet.core"); // resolved from the local build output

    private const string VerboseEnv = "COVERGATE_CS_VERBOSE";

    private static int Main(string[] args) {
        if (args.Length == 0) { Usage(); return 2; }
        try {
            return args[0] switch {
                "instrument" => Instrument(args),
                "report" => Report(args),
                "info" => Info(),
                _ => Fail($"unknown command '{args[0]}'"),
            };
        } catch (Exception e) {
            Console.Error.WriteLine("covergate-cs: " + e);
            return 1;
        }
    }

    private static void Usage() =>
        Console.Error.WriteLine("covergate-cs <instrument|report|info> [options]");

    private static int Fail(string msg) { Console.Error.WriteLine(msg); return 2; }

    private static string Opt(string[] args, string name, string fallback = "") {
        for (int i = 0; i < args.Length - 1; i++)
            if (args[i] == name) return args[i + 1];
        return fallback;
    }

    // ------------------------------------------------------------- reflection kit

    /// <summary>
    /// Extracts the sequence points of every method of the symbol-enabled
    /// snapshot module into a plain map (key: type FullName + "#" + method
    /// name + "/" + parameter count) so the caller can dispose the snapshot
    /// (and its file handles) before writing the instrumented module.
    /// </summary>
    private static Dictionary<string, List<Mono.Cecil.Cil.SequencePoint>> CaptureDebugInformation(
            Mono.Cecil.ModuleDefinition preMd) {
        var map = new Dictionary<string, List<Mono.Cecil.Cil.SequencePoint>>();
        foreach (var t in preMd.GetTypes()) CaptureTypeDebugInformation(t, map);
        return map;
    }

    private static void CaptureTypeDebugInformation(Mono.Cecil.TypeDefinition from, Dictionary<string, List<Mono.Cecil.Cil.SequencePoint>> map) {
        foreach (var m in from.Methods) {
            var di = m.DebugInformation;
            if (di == null || di.SequencePoints.Count == 0) continue;
            map[DebugKey(from.FullName, m)] = new List<Mono.Cecil.Cil.SequencePoint>(di.SequencePoints);
        }
        foreach (var n in from.NestedTypes) CaptureTypeDebugInformation(n, map);
    }

    private static void ApplyDebugInformation(
            Dictionary<string, List<Mono.Cecil.Cil.SequencePoint>> map, Mono.Cecil.ModuleDefinition md) {
        foreach (var t in md.GetTypes()) ApplyTypeDebugInformation(t, map);
    }

    private static void ApplyTypeDebugInformation(Mono.Cecil.TypeDefinition to, Dictionary<string, List<Mono.Cecil.Cil.SequencePoint>> map) {
        foreach (var m in to.Methods) {
            if (!map.TryGetValue(DebugKey(to.FullName, m), out var points)) continue;
            // Cecil 0.11.6: MethodDebugInformation's ctor is internal and takes
            // the owning MethodDefinition, so build a fresh one per method via
            // Activator and copy the captured sequence points into it. The
            // snapshot's Scope (local-variable scopes typing into the snapshot
            // module) is what made Write fail with "declared in another
            // module"; the fresh instance leaves Scope empty. The sequence
            // points keep the real source documents, which is what GdUnit4's
            // test discovery reads.
            var mdi = (Mono.Cecil.Cil.MethodDebugInformation)Activator.CreateInstance(
                typeof(Mono.Cecil.Cil.MethodDebugInformation),
                BindingFlags.Instance | BindingFlags.NonPublic, null,
                new object[] { m }, null)!;
            foreach (var sp in points) mdi.SequencePoints.Add(sp);
            m.DebugInformation = mdi;
        }
        foreach (var n in to.NestedTypes) ApplyTypeDebugInformation(n, map);
    }

    private static string DebugKey(string typeFullName, Mono.Cecil.MethodDefinition m) =>
        typeFullName + "#" + m.Name + "/" + m.Parameters.Count;

    private static Type T(string name) =>
        Core.GetType(name) ?? throw new InvalidOperationException($"type '{name}' not found in coverlet.core");

    /// <summary>Constructs an (possibly internal) type, matching ctor by arg assignability.</summary>
    private static object New(string typeName, params object[] args) {
        var t = T(typeName);
        foreach (var c in t.GetConstructors(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)) {
            var ps = c.GetParameters();
            if (ps.Length != args.Length) continue;
            bool ok = true;
            for (int i = 0; i < ps.Length; i++)
                if (args[i] is null || !ps[i].ParameterType.IsInstanceOfType(args[i])) { ok = false; break; }
            if (ok) return c.Invoke(args);
        }
        throw new MissingMemberException($"no ctor on {typeName} matching {args.Length} args: {string.Join(", ", args.Select(a => a?.GetType().Name))}");
    }

    private static object Call(object obj, string method, params object[] args) {
        var m = obj.GetType().GetMethod(method,
            BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
        if (m is null) throw new MissingMethodException(obj.GetType().FullName, method);
        return m.Invoke(obj, args);
    }

    private static object Get(object obj, string member) {
        var t = obj.GetType();
        var p = t.GetProperty(member, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
        if (p != null) return p.GetValue(obj);
        var f = t.GetField(member, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
        if (f != null) return f.GetValue(obj);
        throw new MissingMemberException(t.FullName, member);
    }

    private static void Set(object obj, string property, object value) {
        var p = obj.GetType().GetProperty(property,
            BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)
            ?? throw new MissingMemberException(obj.GetType().FullName, property);
        p.SetValue(obj, value);
    }

    // ------------------------------------------------------------------ instrument

    private static int Instrument(string[] args) {
        string module = Path.GetFullPath(Opt(args, "--module"));
        string outDir = Path.GetFullPath(Opt(args, "--out"));
        if (!File.Exists(module)) return Fail($"module not found: {module}");
        Directory.CreateDirectory(outDir);

        var logger = NewLogger();
        var fileSystem = NewTolerantFileSystem(New("Coverlet.Core.Helpers.FileSystem"));
        var exitHandler = New("Coverlet.Core.Helpers.ProcessExitHandler");
        var retry = New("Coverlet.Core.Helpers.RetryHelper");
        var translator = New("Coverlet.Core.Helpers.SourceRootTranslator", logger, fileSystem);
        var helper = New("Coverlet.Core.Helpers.InstrumentationHelper", exitHandler, retry, fileSystem, logger, translator);
        var symbolHelper = NewCecilSymbolHelper(logger, fileSystem, retry);

        var parameters = Activator.CreateInstance(T("Coverlet.Core.CoverageParameters"))!;
        // The test assembly IS the assembly under test in this project:
        // Sources/** and Tests/** compile into "New Game Project.dll".
        Set(parameters, "IncludeTestAssembly", true);
        Set(parameters, "DeterministicReport", true);
        Set(parameters, "ExcludeAssembliesWithoutSources", "true");

        var coverage = New("Coverlet.Core.Coverage",
            module, parameters, logger, helper, fileSystem, translator, symbolHelper);

        // Snapshot the ORIGINAL module WITH symbols before coverlet rewrites it
        // in place (its WriteSymbols pdb lands nowhere, and the instrumented
        // dll no longer matches the on-disk pdb). The sequence points are copied
        // onto the instrumented module below so the regenerated pdb is complete.
        // Capture + DISPOSE before PrepareModules: Cecil keeps the snapshot's
        // file handles open until Dispose, which would lock the module against
        // coverlet's own (read/write) open and make instrumentation fail.
        var preMd = Mono.Cecil.ModuleDefinition.ReadModule(module,
            new Mono.Cecil.ReaderParameters { ReadSymbols = true });
        var debugMap = CaptureDebugInformation(preMd);
        preMd.Dispose();

        var prepare = Call(coverage, "PrepareModules"); // instruments <module> on disk, backs it up
        string identifier = (string)Get(coverage, "Identifier");

        // Serialise the prepare result (DataContractSerializer stream).
        var prepareType = prepare.GetType();
        var serialize = prepareType.GetMethod("Serialize", BindingFlags.Public | BindingFlags.Static)!;
        using (var stream = (Stream)serialize.Invoke(null, new object[] { prepare })!) {
            using var fs = File.Create(Path.Combine(outDir, "prepare.dat"));
            stream.CopyTo(fs);
        }

        // coverlet rewrites the module in place but its WriteSymbols pdb lands
        // nowhere, so the on-disk pdb stays the ORIGINAL one: dll/pdb MVID
        // mismatch. Consumers reading symbols from the file (GdUnit4's test
        // discovery) then fall back to no-symbols metadata. Regenerate a
        // matching portable pdb for the instrumented module.
        string pdbPath = Path.ChangeExtension(module, ".pdb");
        // Read the instrumented module (no symbols — its pdb no longer matches)
        // via MemoryStream: Cecil keeps the input stream alive for lazy metadata
        // reads during Write, and a file handle would also block the swap-in.
        var md = Mono.Cecil.ModuleDefinition.ReadModule(new MemoryStream(File.ReadAllBytes(module)));
        ApplyDebugInformation(debugMap, md);
        // Write module + matching pdb to temp files, then swap them in (a failed
        // in-place Write would otherwise leave a truncated module behind).
        string tmpDll = module + ".covergate-tmp";
        string tmpPdb = pdbPath + ".covergate-tmp";
        try {
            using (var pdbStream = File.Create(tmpPdb))
            using (var modStream = File.Create(tmpDll)) {
                md.Write(modStream, new Mono.Cecil.WriterParameters {
                    WriteSymbols = true,
                    SymbolStream = pdbStream,
                    SymbolWriterProvider = new Mono.Cecil.Cil.PortablePdbWriterProvider(),
                });
            }
            CopyWithRetry(tmpDll, module);
            CopyWithRetry(tmpPdb, pdbPath);
        } finally {
            md.Dispose();
            if (File.Exists(tmpDll)) File.Delete(tmpDll);
            if (File.Exists(tmpPdb)) File.Delete(tmpPdb);
        }
        // Keep a stable copy of the instrumented assembly + pdb (the ProcessExit
        // hook in InstrumentationHelper restores the original into place when we exit).
        string instrumentedCopy = Path.Combine(outDir, Path.GetFileName(module) + ".instrumented");
        File.Copy(module, instrumentedCopy, overwrite: true);
        File.Copy(pdbPath, Path.ChangeExtension(instrumentedCopy, ".pdb"), overwrite: true);

        // Collect hits file paths (one per instrumented module).
        var hits = new List<string>();
        foreach (var r in (Array)(object)Get(prepare, "Results"))
            hits.Add((string)Get(r, "HitsFilePath"));

        var info = new {
            module,
            instrumentedCopy,
            identifier,
            hitsFilePaths = hits,
        };
        var json = JsonSerializer.Serialize(info, new JsonSerializerOptions { WriteIndented = true });
        File.WriteAllText(Path.Combine(outDir, "instrument.json"), json);
        Console.WriteLine(json);
        return 0;
    }

    // ---------------------------------------------------------------------- report

    private static int Report(string[] args) {
        string prepareFile = Path.GetFullPath(Opt(args, "--prepare"));
        string outDir = Path.GetFullPath(Opt(args, "--out"));
        var formats = Opt(args, "--formats", "cobertura,json")
            .Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        if (!File.Exists(prepareFile)) return Fail($"prepare file not found: {prepareFile}");
        Directory.CreateDirectory(outDir);

        var logger = NewLogger();
        var fileSystem = NewTolerantFileSystem(New("Coverlet.Core.Helpers.FileSystem"));
        var exitHandler = New("Coverlet.Core.Helpers.ProcessExitHandler");
        var retry = New("Coverlet.Core.Helpers.RetryHelper");

        var prepareType = T("Coverlet.Core.CoveragePrepareResult");
        var deserialize = prepareType.GetMethod("Deserialize", BindingFlags.Public | BindingFlags.Static)!;
        object prepare;
        using (var fs = File.OpenRead(prepareFile))
            prepare = deserialize.Invoke(null, new object[] { fs })!;

        // Per-test mode: report against a single hits file (a delta written by
        // the bootstrap's boundary listener) instead of the run-global one.
        string hitsOverride = Opt(args, "--hits");
        if (hitsOverride.Length > 0) {
            hitsOverride = Path.GetFullPath(hitsOverride);
            if (!File.Exists(hitsOverride)) return Fail($"hits file not found: {hitsOverride}");
            foreach (var r in (Array)Get(prepare, "Results"))
                r.GetType().GetField("HitsFilePath",
                    BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance)
                    ?.SetValue(r, hitsOverride);
        }

        // Deterministic-path mapping is only loaded by the 4-arg translator ctor
        // (CoberturaReporter calls ResolveDeterministicPath, which NREs on the
        // 2-arg one).
        string moduleOrDir = (string)Get(prepare, "ModuleOrDirectory");
        if (!File.Exists(moduleOrDir)) moduleOrDir = prepareFile; // any existing file
        var translator = New("Coverlet.Core.Helpers.SourceRootTranslator", moduleOrDir, logger, fileSystem,
            New("Coverlet.Core.Helpers.AssemblyAdapter"));

        // The report process must NOT restore the original assembly from the
        // %TEMP% backup (the instrument process already did that on exit, and
        // the runner owns the instrumented/original swap) — swallow Restore*.
        var realHelper = New("Coverlet.Core.Helpers.InstrumentationHelper", exitHandler, retry, fileSystem, logger, translator);
        var helper = (ForwardProxy)System.Reflection.DispatchProxy.Create(
            T("Coverlet.Core.Abstractions.IInstrumentationHelper"), typeof(ForwardProxy));
        helper.Target = realHelper;

        var coverage = New("Coverlet.Core.Coverage", prepare, logger, helper, fileSystem, translator);
        var result = Call(coverage, "GetCoverageResult"); // reads the hits files

        foreach (var format in formats) {
            var factory = New("Coverlet.Core.Reporters.ReporterFactory", format);
            var reporter = factory.GetType()
                .GetMethod("CreateReporter", Type.EmptyTypes)!.Invoke(factory, null);
            if (reporter is null) { Console.Error.WriteLine($"warn: no reporter for '{format}'"); continue; }
            string report = (string)Call(reporter, "Report", result, translator);
            string ext = ((string)Get(reporter, "Extension")).TrimStart('.');
            string file = Path.Combine(outDir, "coverage." + ext);
            File.WriteAllText(file, report);
            Console.WriteLine(file);
        }
        return 0;
    }

    // ------------------------------------------------------------------------ info

    private static int Info() {
        foreach (var name in new[] {
            "Coverlet.Core.Helpers.FileSystem", "Coverlet.Core.Helpers.ProcessExitHandler",
            "Coverlet.Core.Helpers.RetryHelper", "Coverlet.Core.Helpers.SourceRootTranslator",
            "Coverlet.Core.Helpers.InstrumentationHelper", "Coverlet.Core.Symbols.CecilSymbolHelper",
            "Coverlet.Core.Reporters.ReporterFactory", "Coverlet.Core.CoveragePrepareResult" }) {
            var t = T(name);
            Console.WriteLine($"{t.FullName} (public={t.IsPublic})");
            foreach (var c in t.GetConstructors(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance))
                Console.WriteLine("  .ctor(" + string.Join(", ", c.GetParameters().Select(p => p.ParameterType.Name + " " + p.Name)) + ")");
        }
        return 0;
    }

    // --------------------------------------------------------------------- helpers

    private static object NewCecilSymbolHelper(object logger, object fileSystem, object retry) {
        foreach (var candidate in new Func<object[]>[] {
            () => new object[] { New("Coverlet.Core.Helpers.SystemConsole"), fileSystem, retry, logger },
            () => new object[] { logger, fileSystem, retry },
            () => new object[] { },
        }) {
            try { return New("Coverlet.Core.Symbols.CecilSymbolHelper", candidate()); }
            catch (MissingMemberException) { /* try next shape */ }
        }
        throw new InvalidOperationException("cannot construct CecilSymbolHelper");
    }

    /// <summary>
    /// File.Copy with retries: IDE indexers (Rider) and MSBuild/Roslyn build
    /// servers hold transient handles on the built dll+pdb.
    /// </summary>
    private static void CopyWithRetry(string source, string dest, int attempts = 12, int delayMs = 500) {
        for (var i = 0; ; i++) {
            try { File.Copy(source, dest, overwrite: true); return; }
            catch (IOException) when (i < attempts) { Thread.Sleep(delayMs); }
        }
    }

    /// <summary>
    /// Forwards IFileSystem to a concrete instance but swallows IOExceptions
    /// on Copy/Delete. The MSBuild/Roslyn build servers keep transient handles
    /// on the test assembly's dll+pdb; coverlet's ProcessExit restore then
    /// fails and would abort the tool with a non-zero exit code even though
    /// instrumentation itself succeeded (the runner re-copies the
    /// instrumented pair afterwards, so a failed restore is harmless).
    /// Stream-returning members (NewFileStream/OpenRead) are NOT swallowed —
    /// coverlet would just get a null stream and fail more confusingly.
    /// </summary>
    private static object NewTolerantFileSystem(object target) {
        var proxy = System.Reflection.DispatchProxy.Create(
            T("Coverlet.Core.Abstractions.IFileSystem"), typeof(TolerantFileSystemProxy));
        proxy.GetType().GetProperty("Target")!.SetValue(proxy, target);
        return proxy;
    }

    private class TolerantFileSystemProxy : DispatchProxy {
        public object Target { get; set; }

        protected override object Invoke(MethodInfo targetMethod, object[] args) {
            var m = Target.GetType().GetMethods()
                .First(x => x.Name == targetMethod.Name && x.GetParameters().Length == args.Length);
            try {
                return m.Invoke(Target, args);
            } catch (TargetInvocationException tie)
                  when (tie.InnerException is IOException &&
                        (targetMethod.Name == "Copy" || targetMethod.Name == "Delete")) {
                Console.Error.WriteLine($"[w] covergate: {targetMethod.Name} skipped ({tie.InnerException.GetType().Name}: file locked)");
                if (targetMethod.ReturnType == typeof(void)) return null;
                return targetMethod.ReturnType.IsValueType ? Activator.CreateInstance(targetMethod.ReturnType) : null;
            }
        }
    }

    /// <summary>
    /// Forwards an internal coverlet interface to a concrete instance but
    /// swallows Restore*/Backup* calls (used for the report process).
    /// </summary>
    private class ForwardProxy : DispatchProxy {
        public object Target { get; set; }

        protected override object Invoke(MethodInfo targetMethod, object[] args) {
            if (targetMethod.Name.StartsWith("Restore", StringComparison.Ordinal) ||
                targetMethod.Name.StartsWith("Backup", StringComparison.Ordinal))
                return targetMethod.ReturnType == typeof(void) ? null : Activator.CreateInstance(targetMethod.ReturnType);
            var m = Target.GetType().GetMethods()
                .First(x => x.Name == targetMethod.Name && x.GetParameters().Length == args.Length);
            return m.Invoke(Target, args);
        }
    }

    /// <summary>
    /// Implements coverlet.core's internal ILogger via DispatchProxy
    /// (coverlet.core grants InternalsVisibleTo to DynamicProxyGenAssembly2).
    /// </summary>
    private static object NewLogger() {
        var t = T("Coverlet.Core.Abstractions.ILogger");
        return System.Reflection.DispatchProxy.Create(t, typeof(LoggerProxy));
    }

    private class LoggerProxy : DispatchProxy {
        private static readonly bool s_verbose = Environment.GetEnvironmentVariable(VerboseEnv) == "1";

        protected override object Invoke(MethodInfo targetMethod, object[] args) {
            switch (targetMethod.Name) {
                case "LogVerbose":
                    if (s_verbose) Console.Error.WriteLine("[v] " + args[0]);
                    break;
                case "LogInformation":
                    if (args.Length > 1 && args[1] is true) Console.Error.WriteLine("[i] " + args[0]);
                    break;
                case "LogWarning":
                    Console.Error.WriteLine("[w] " + args[0]);
                    break;
                case "LogError":
                    Console.Error.WriteLine(args[0] is Exception e ? "[e] " + e : "[e] " + args[0]);
                    break;
            }
            return null;
        }
    }
}