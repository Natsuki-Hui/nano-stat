import { expect, test } from "bun:test";
import { mkdtemp, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

// Only newly-owned system-temp fixtures are written. The entry tests use the REAL
// evidence CLI, never a passing stub; no Git repo, product, GUI, ETW or release is created.
const repository = resolve(import.meta.dir, "../..");
const scriptRelative = "native-prototype/scripts/package-native.ps1";
const script = join(repository, scriptRelative);
const source = await readFile(script, "utf8");
const temp = await mkdtemp(join(tmpdir(), "nanostat-package-script-"));
const fixtureRoot = join(temp, "entry-fixture");
for (const relative of [scriptRelative, "tools/evidence.ts", "tools/lib/paths.ts", "tools/lib/launch-trace.ts",
  "tools/lib/net10-bridge.ts", "tools/lib/net10-bridge-data.json"]) {
  const target = join(fixtureRoot, relative);
  await mkdir(dirname(target), { recursive: true });
  await writeFile(target, await readFile(join(repository, relative)), { flag: "wx" });
}
await writeFile(join(fixtureRoot, "candidate.json"), JSON.stringify({ status: "historical-only" }), { flag: "wx" });
await writeFile(join(fixtureRoot, "report.json"), JSON.stringify({ status: "historical-only" }), { flag: "wx" });
const quote = (value: string) => `'${value.replaceAll("'", "''")}'`;
function powershell(args: string[], cwd = temp) {
  const result = Bun.spawnSync(["pwsh", "-NoLogo", "-NoProfile", "-NonInteractive", ...args], {
    cwd, stdin: "ignore", stdout: "pipe", stderr: "pipe", timeout: 20_000,
  });
  expect(result.exitedDueToTimeout).toBe(false);
  return { code: result.exitCode, text: result.stdout.toString() + result.stderr.toString() };
}
async function snapshot(directory: string): Promise<string[]> {
  const records: string[] = [];
  async function visit(absolute: string, prefix: string) {
    for (const item of await readdir(absolute, { withFileTypes: true })) {
      const relative = prefix + item.name;
      if (item.isDirectory()) { records.push(`${relative}/`); await visit(join(absolute, item.name), `${relative}/`); }
      else records.push(`${relative}:${new Bun.CryptoHasher("sha256").update(await readFile(join(absolute, item.name))).digest("hex")}`);
    }
  }
  await visit(directory, "");
  return records.sort();
}
const initialFixture = await snapshot(fixtureRoot);
function loadFunctions(): string {
  return `
    $ErrorActionPreference = 'Stop'
    Set-StrictMode -Version Latest
    $tokens = $null; $errors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile(${quote(script)}, [ref]$tokens, [ref]$errors)
    if ($errors.Count -ne 0) { throw ($errors -join '\n') }
    # Unit-test only the function ASTs, not the entry or a bypass of its evidence gate.
    foreach ($fn in $ast.FindAll({param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst]}, $true)) {
      . ([scriptblock]::Create($fn.Extent.Text))
    }
    function Expect-Failure([scriptblock]$Action, [string]$Message) {
      $failed = $false
      try { & $Action } catch { $failed = $true }
      if (-not $failed) { throw "Expected rejection: $Message" }
    }
  `;
}

test("PowerShell AST parses and has only explicit evidence/name/archive entry parameters", () => {
  const result = powershell(["-Command", `
    $tokens = $null; $errors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile(${quote(script)}, [ref]$tokens, [ref]$errors)
    if ($errors.Count) { throw ($errors -join '\n') }
    ($ast.ParamBlock.Parameters | ForEach-Object { $_.Name.VariablePath.UserPath }) -join ','
  `]);
  expect(result.code).toBe(0);
  expect(result.text.trim()).toBe("Candidate,Report,Name,CreateArchive");
});

test("entry has no legacy payload collection, building, runtime execution or cleanup", () => {
  expect(source).not.toMatch(/r13|bridgePublish|paths\.ps1|node_modules|Copy-Item|Compress-Archive|Remove-Item|Start-Process|dotnet\s+publish|cargo\s+(?:build|test)/i);
  expect(source).toContain("$lines = @(& $Bun $Gate $Root $CandidatePath $ReportPath)");
  expect(source).toContain("if ($LASTEXITCODE -ne 0)");
  expect(source).toContain("[IO.FileMode]::CreateNew");
  expect(source).toContain("[IO.File]::Move($partial, $final, $false)");
  expect(source.indexOf("if ($CreateArchive)")).toBeLessThan(source.indexOf("[IO.Directory]::CreateDirectory($dist)"));
  expect(source.match(/\$binding = Invoke-EvidenceGate/g)).toHaveLength(3);
  expect(source).toContain("Assert-PayloadArchive $archiveStream $payloadFiles $assembled");
});

for (const [relative, index, marker] of [
  ["native-prototype/scripts/install-native.ps1", 0, "Legacy installer disabled:"],
  ["native-prototype/scripts/verify-parity-ui.ps1", 1, "Historical modal UI test disabled:"],
] as const) {
  test(`legacy entry is unconditionally disabled before any runtime or write: ${relative}`, () => {
    // Parse only. Never invoke a legacy installer or foreground script as a test.
    const result = powershell(["-Command", `
      $tokens = $null; $errors = $null
      $ast = [System.Management.Automation.Language.Parser]::ParseFile(${quote(join(repository, relative))}, [ref]$tokens, [ref]$errors)
      if ($errors.Count) { throw ($errors -join '\n') }
      $guard = $ast.EndBlock.Statements[${index}]
      if ($guard.GetType().Name -cne 'ThrowStatementAst') { throw 'Legacy guard is missing or conditional' }
      if (${index} -eq 1 -and $ast.EndBlock.Statements[0].Extent.Text -cne "$" + "ErrorActionPreference='Stop'") { throw 'Unexpected action before guard' }
      $guard.Extent.Text
    `]);
    expect(result.code).toBe(0);
    expect(result.text).toContain(marker);
  });
}

for (const args of [[], ["-Candidate", "candidate.json"], ["-Report", "report.json"], ["-CreateArchive"]]) {
  test(`missing explicit inputs fail without writes: ${args.join(" ") || "no parameters"}`, async () => {
    const result = powershell(["-File", join(fixtureRoot, scriptRelative), ...args]);
    expect(result.code).not.toBe(0);
    expect(result.text).toContain("Explicit -Candidate and -Report");
    expect(await snapshot(fixtureRoot)).toEqual(initialFixture);
  });
}
for (const args of [[], ["-CreateArchive"]]) {
  test(`real evidence gate rejects old schema with no output directory: ${args.join(" ") || "dry-run"}`, async () => {
    const result = powershell(["-File", join(fixtureRoot, scriptRelative), "-Candidate", "candidate.json", "-Report", "report.json", ...args]);
    expect(result.code).not.toBe(0);
    expect(result.text).toContain("unsupported schemaVersion");
    expect(result.text).toContain("Evidence gate refused packaging (exit 1)");
    expect(await snapshot(fixtureRoot)).toEqual(initialFixture);
  });
}
for (const [parameter, value] of [["Candidate", "../candidate.json"], ["Report", "C:/report.json"], ["Name", "../replace"], ["Name", "NUL"], ["Name", ""]]) {
  test(`unsafe ${parameter} is rejected before creating output: ${JSON.stringify(value)}`, async () => {
    const values: Record<string, string> = { Candidate: "candidate.json", Report: "report.json", Name: "synthetic-only" };
    values[parameter!] = value!;
    const result = powershell(["-File", join(fixtureRoot, scriptRelative), ...Object.entries(values).flatMap(([key, entry]) => [`-${key}`, entry]), "-CreateArchive"]);
    expect(result.code).not.toBe(0);
    expect(result.text).toContain("Unsafe");
    expect(await snapshot(fixtureRoot)).toEqual(initialFixture);
  });
}

test("synthetic archive unit: exact relative entries and bytes, immutable source handles, no-overwrite, retain partial", async () => {
  const root = await mkdtemp(join(temp, "zip-unit-"));
  await mkdir(join(root, "assembled", "tools"), { recursive: true });
  await writeFile(join(root, "assembled", "app.txt"), "not an executable; unit fixture", { flag: "wx" });
  await writeFile(join(root, "assembled", "tools", "notice.txt"), "synthetic notice", { flag: "wx" });
  const result = powershell(["-Command", loadFunctions() + `
    $root = ${quote(root)}
    $files = @(); $stream = $null
    $partial = Join-Path $root 'unit-only.partial.zip'
    try {
      foreach ($relative in @('assembled/app.txt', 'assembled/tools/notice.txt')) {
        $file = Open-LockedFile $root $relative
        $identity = Get-StreamIdentity $file.Stream
        $identity.path = $relative; $file.Identity = $identity; $files += $file
      }
      Assert-LockedFiles $root $files
      if ($IsWindows) {
        Expect-Failure { [IO.File]::Open($files[0].Absolute, [IO.FileMode]::Open, [IO.FileAccess]::Write).Dispose() } 'locked source writer'
      }
      $stream = [IO.File]::Open($partial, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
      Write-PayloadArchive $stream $files 'assembled'
      Assert-PayloadArchive $stream $files 'assembled'
      Expect-Failure { [IO.File]::Open($partial, [IO.FileMode]::CreateNew).Dispose() } 'existing partial'
      $stream.Position = 0
      $zip = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Read, $true)
      try {
        $names = @($zip.Entries | ForEach-Object { $_.FullName })
        if (($names -join ',') -cne 'app.txt,tools/notice.txt') { throw 'Unexpected archive paths or added metadata' }
      } finally { $zip.Dispose() }
      $files[0].Identity.bytes++
      Expect-Failure { Assert-PayloadArchive $stream $files 'assembled' } 'wrong bytes'
      $files[0].Identity.bytes--
      $hash = $files[0].Identity.sha256; $files[0].Identity.sha256 = '0' * 64
      Expect-Failure { Assert-PayloadArchive $stream $files 'assembled' } 'wrong hash'
      $files[0].Identity.sha256 = $hash
      Expect-Failure { Get-EntryName 'assembled' 'assembled/../outside.txt' } 'entry traversal'
      Expect-Failure { Get-EntryName 'assembled' 'assembled-other/file.txt' } 'wrong assembled root'
      Assert-LockedFiles $root $files
      $stream.Dispose(); $stream = $null
      if (-not (Test-Path -LiteralPath $partial -PathType Leaf)) { throw 'Partial was deleted' }
      $check = [IO.File]::OpenRead($partial)
      try { Assert-PayloadArchive $check $files 'assembled' } finally { $check.Dispose() }
      'synthetic-unit-only: verified exact ZIP; retained partial; no release claim'
    } finally {
      if ($null -ne $stream) { $stream.Dispose() }
      foreach ($file in $files) { $file.Stream.Dispose() }
    }
  `]);
  if (result.code !== 0) throw new Error(`pwsh exited ${result.code}:\n${result.text}`);
  expect(result.text).toContain("synthetic-unit-only: verified exact ZIP");
});

test("synthetic archive unit rejects extra/duplicate entries and partial data after failed write", async () => {
  const root = await mkdtemp(join(temp, "zip-reject-"));
  await mkdir(join(root, "assembled"));
  await writeFile(join(root, "assembled", "proof.txt"), "unit-only", { flag: "wx" });
  const result = powershell(["-Command", loadFunctions() + `
    $root = ${quote(root)}
    $file = Open-LockedFile $root 'assembled/proof.txt'
    $memory = [IO.MemoryStream]::new()
    try {
      $file.Identity = Get-StreamIdentity $file.Stream; $file.Identity.path = $file.Relative
      Write-PayloadArchive $memory @($file) 'assembled'
      $zip = [IO.Compression.ZipArchive]::new($memory, [IO.Compression.ZipArchiveMode]::Update, $true)
      try { [void]$zip.CreateEntry('extra.txt') } finally { $zip.Dispose() }
      Expect-Failure { Assert-PayloadArchive $memory @($file) 'assembled' } 'extra entry'
      $memory.Dispose(); $memory = [IO.MemoryStream]::new()
      Write-PayloadArchive $memory @($file, $file) 'assembled'
      Expect-Failure { Assert-PayloadArchive $memory @($file) 'assembled' } 'duplicate entry'
      $memory.Dispose(); $memory = [IO.MemoryStream]::new()
      $file.Identity.bytes++
      Expect-Failure { Write-PayloadArchive $memory @($file) 'assembled' } 'source mismatch before copy'
      $file.Identity.bytes--
      Expect-Failure { Assert-PayloadArchive $memory @($file) 'assembled' } 'failed archive cannot validate'
      'synthetic-unit-only: all corrupt archives refused'
    } finally { $file.Stream.Dispose(); $memory.Dispose() }
  `]);
  if (result.code !== 0) throw new Error(`pwsh exited ${result.code}:\n${result.text}`);
  expect(result.text).toContain("all corrupt archives refused");
});
test("synthetic finalization keeps archive write-locked through non-overwriting rename", async () => {
  const root = await mkdtemp(join(temp, "zip-move-"));
  await mkdir(join(root, "assembled"));
  await writeFile(join(root, "assembled", "proof.txt"), "unit-only move bytes", { flag: "wx" });
  const result = powershell(["-Command", loadFunctions() + `
    $root = ${quote(root)}
    $file = Open-LockedFile $root 'assembled/proof.txt'
    $archive = $null
    try {
      $file.Identity = Get-StreamIdentity $file.Stream; $file.Identity.path = $file.Relative
      $partial = Get-RepositoryPath $root 'first.partial.zip'
      $final = Get-RepositoryPath $root 'unit-only.zip'
      $archive = [IO.File]::Open($partial, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::Delete)
      Write-PayloadArchive $archive @($file) 'assembled'
      Assert-PayloadArchive $archive @($file) 'assembled'
      if ($IsWindows) {
        Expect-Failure { [IO.File]::Open($partial, [IO.FileMode]::Open, [IO.FileAccess]::Write, [IO.FileShare]::ReadWrite).Dispose() } 'archive remains write-locked'
      }
      if ((Get-RepositoryPath $root 'first.partial.zip') -cne $partial -or
          (Get-RepositoryPath $root 'unit-only.zip') -cne $final) { throw 'Unexpected move endpoints' }
      [IO.File]::Move($partial, $final, $false)
      Assert-PayloadArchive $archive @($file) 'assembled'
      $archive.Dispose(); $archive = $null
      $partial = Get-RepositoryPath $root 'second.partial.zip'
      $archive = [IO.File]::Open($partial, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite, [IO.FileShare]::Delete)
      Write-PayloadArchive $archive @($file) 'assembled'
      if ((Get-RepositoryPath $root 'second.partial.zip') -cne $partial -or
          (Get-RepositoryPath $root 'unit-only.zip') -cne $final) { throw 'Unexpected move endpoints' }
      Expect-Failure { [IO.File]::Move($partial, $final, $false) } 'existing final ZIP'
      if (-not (Test-Path -LiteralPath $partial) -or -not (Test-Path -LiteralPath $final)) { throw 'Collision removed an artifact' }
      'synthetic-unit-only: write-locked rename and collision retention verified'
    } finally {
      if ($null -ne $archive) { $archive.Dispose() }
      $file.Stream.Dispose()
    }
  `]);
  if (result.code !== 0) throw new Error(`pwsh exited ${result.code}:\n${result.text}`);
  expect(result.text).toContain("write-locked rename and collision retention verified");
});
// Retain this uniquely-owned temp fixture for diagnostics; no cleanup or real evidence is produced.
