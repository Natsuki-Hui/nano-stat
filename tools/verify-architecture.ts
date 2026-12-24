import path from "node:path";
import { fileURLToPath } from "node:url";
import { auditArchitecture } from "./lib/architecture.ts";

const repository = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const report = await auditArchitecture(repository);

if (report.violations.length > 0) {
  console.error(`Architecture check failed (${report.violations.length} violations):`);
  for (const violation of report.violations) console.error(`- ${violation}`);
  process.exit(1);
}

console.log(
  `Architecture OK: ${report.modules.length} modules, ${report.edges} internal edges, no cycles or layer violations.`,
);