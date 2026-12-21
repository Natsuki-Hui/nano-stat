import { test, expect } from "bun:test";
import { readFileSync } from "node:fs";
import path from "node:path";

const installerScript = readFileSync(
  path.resolve(import.meta.dir, "../../native-prototype/installer/NanoStat.iss"),
  "utf8",
);

test("PawnIO notice is skipped in silent installer runs so winget validation cannot hang", () => {
  expect(installerScript).toMatch(/if\s+\(not WizardSilent\(\)\) and \(not HasPawnIO\(\)\)\s+then/);
});