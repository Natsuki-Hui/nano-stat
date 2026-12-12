// New traceable candidate derived from the restored five-field bridge; NOT a reproduction
// of the preserved ../lhm-bridge.exe. See SOURCE-PROVENANCE.md and BASELINE-VALIDATION.md.
namespace LhmBridge;

internal static class Program
{
    // --once: one sample (0), initialization/update failure (1), or missing PawnIO (2).
    // Continuous mode: 1s samples, 15s cancellable retries, stdin EOF/Ctrl+C cooperative exit.
    // Never installs drivers, elevates, downloads, or replaces another process's resources.
    private static int Main(string[] args)
    {
        bool once = args.Contains("--once");
        bool debug = args.Contains("--debug");
        try { Console.OutputEncoding = System.Text.Encoding.UTF8; }
        catch (IOException) { /* WinExe without a console, pipes still work. */ }

        // Capture the actual output stream. Redirect any dependency Console.WriteLine to stderr
        // so only our protocol writer can emit stdout JSON lines.
        var output = new JsonLineOutput(Console.Out, Console.Error);
        Console.SetOut(Console.Error);
        using var stop = new StopSignal();
        ConsoleCancelEventHandler cancel = (_, e) => { e.Cancel = true; stop.Request(); };
        Console.CancelKeyPress += cancel;
        try
        {
            // --once deliberately ignores stdin EOF (diagnostic shells commonly have no input).
            if (!once) StdinLifetime.Start(Console.In, stop);
            return new BridgeRunner(new LhmHardwareFactory(), new SystemBridgeClock(), output)
                .Run(once, debug, stop.Token);
        }
        finally { Console.CancelKeyPress -= cancel; }
    }
}
