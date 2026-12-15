// Deliberately independent of the production pins. These are source inputs only.
export const reviewPaths = [
  "net10-hostpack/REVIEW.json", "net10-hostpack/Microsoft.NETCore.App.Host.win-x64.nuspec",
  ...["REVIEW.json", "MS-RESOURCES.json", "MONO-REVIEW.json", "MONO-GNU-REVIEW.json"]
    .map(name => `net10-dependencies/${name}`),
  ...["BlackSharp-MPL", "DiskInfoToolkit-NOTICES", "DiskInfoToolkit-RAMSPDToolkit-MPL",
    "Info-ZIP-UnZip-5.50-LICENSE", "LibreHardwareMonitor-MPL", "LibreHardwareMonitor-NOTICES",
    "Mono-PATENTS-at-5.8.0.127", "Mono-Repository-LICENSE-at-5.8.0.127",
    "dotnet-MIT", "dotnet-NOTICES", "runtime-MIT", "runtime-NOTICES"]
    .map(name => `net10-dependencies/originals/${name}.txt`),
].map(name => `native-prototype/licenses/${name}`);
