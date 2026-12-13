import { expect, test } from "bun:test";
import { sameCanonicalPath } from "../lib/paths.ts";

test("canonical paths compare ASCII case according to platform", () => {
  expect(sameCanonicalPath("C:\\NanoStat\\App.EXE", "c:\\nanostat\\app.exe")).toBe(process.platform === "win32");
  expect(sameCanonicalPath("/NanoStat/App.EXE", "/nanostat/app.exe")).toBe(process.platform === "win32");
});

test("Windows canonical comparison does not Unicode-fold Kelvin sign to K", () => {
  const ascii = "C:\\Temp\\K\\app.exe";
  const kelvin = "C:\\Temp\\K\\app.exe";
  expect(ascii.toLowerCase()).toBe(kelvin.toLowerCase());
  expect(sameCanonicalPath(ascii, kelvin)).toBe(false);
});
