# 仓库外便携副本与正式验收门禁的绑定方案审查

2026-12-17，R106。**最初为只读审查；随后主人选择 B，策略 3 已在 `tools/evidence.ts` 实现并通过合成反例测试**（见第 7 节）。仍未运行任何产品/桥，也未执行真实验收；`release` 仍为 `blocked`。

## 结论摘要

- 当前 **策略 2** 的正式门禁 [evidence.ts](<../tools/evidence.ts>) 只认证**仓库内 assembled 目录**中的启动映像：`candidate.payload` 的路径相对仓库根，`verifyPayloadClosure` 从仓库内读取整套载荷，`launch.image` 与 `launch.resourceRoot` 的 realpath 必须分别等于仓库内候选 app 及其目录。仓库外真实副本即使逐字节相同，也无法用策略 2 报告通过。
- 现有只读预检（[verify-portable.ts](<../tools/verify-portable.ts>)、[verify-prelaunch.ts](<../tools/verify-prelaunch.ts>)、[verify-launch-paths.ts](<../tools/verify-launch-paths.ts>)、[verify-launch-session.ts](<../tools/verify-launch-session.ts>)）**已经接受仓库外 `extractionRoot`**，能证明内容一致、目录身份、首次启动前的空目录与 GUI 日志路径一致；但它们都只输出 `*/release: blocked`，不替代正式验收门禁。
- 源码层面，资源根只接受显式绝对 `--resource-dir` 或 EXE 同级目录，状态目录只接受显式绝对 `--state-dir` 或 `%LOCALAPPDATA%\NanoStatNativePrototype`，不回退 cwd/PATH；Rust 运行路径中没有加载或调用 Bun/Node/WebView2 的代码（只有注释、帮助和诊断文本提到 WebView2）。仓库外副本用显式绝对参数启动时，其行为与 `--trace` 观察结构一致。
- 策略 3 已作为**独立的 `policyVersion: 3` 外置副本模式**实现：要求 `launch.copyRoot` 与 `copyBinding.snapshot`，策略 2 的候选/报告按原逻辑校验且 2/3 不交叉配对。实现中把草案里“快照 stateRoot 必须等于 launch.stateDir”修正为只绑定 `extractionRoot` 与 `workingDirectory`（原因见第 7 节：`verify-prelaunch.ts` 的三个目录都必须独立于仓库，而策略 3 的 `launch.stateDir` 仍在 run-id 内）。
- 需要主人决定的事项：是否在**新目录**重新冻结 `policyVersion: 3` 候选（新冻结需要干净 revision、重新构建或经审阅复用；不能改 R98 原件）。真实启动仍需另行授权。

## 1. 当前状态

### 1.1 策略 2 的硬约束

[evidence.ts](<../tools/evidence.ts>) 的 `validateBinding` / `verifyEvidence` 对启动路径有以下要求：

- `candidate.schemaVersion === 1 && candidate.policyVersion === 2`，`report` 相同；`report.candidateSha256` 必须等于候选原始字节 SHA-256。
- `candidate.payload` 是相对仓库根的规范路径；`app.path` 位于专用 `<assembled>` 目录，桥与 PresentMon 位置固定，所有载荷文件都在 `<assembled>/` 下。
- `verifyPayloadClosure(root, binding.app.path, binding.payload)` 只从仓库内逐项列目录、拒绝链接/旁文件，并要求与清单文件集合一致；`verifyIdentities` 重新核对仓库内文件字节。
- `bindLaunchPaths` 要求 `realpath(binding.image)` 等于仓库内解析出的 `<assembled>/<app>`，`realpath(binding.resourceRoot)` 等于 `dirname(expectedApp)`，并核对 `dev/ino/birthtimeNs` 身份。
- `verifyPrimaryTrace` 要求 trace 的 `launch-paths.image/resources` 与上述仓库内路径一致；`state`、`trace` 为仓库内本轮 run-id 下的实际文件/目录。
- 17 项用例、清理字段、时间顺序、Git clean/revision、工具版本等其余不变量见 [NATIVE-ACCEPTANCE.md](<NATIVE-ACCEPTANCE.md>)。

因此，从 `C:\Temp\...` 等仓库外目录启动的真实进程，其 `launch.image` / `resourceRoot` 与上述断言必然不符；把它写成仓库内路径则是伪造报告，不能绕过。

### 1.2 现有仓库外只读预检能证明的范围

| 工具 | 输出状态 | 已核对 | 不能证明 |
| --- | --- | --- | --- |
| [verify-portable.ts](<../tools/verify-portable.ts>) | `content-verified / release: blocked` | 候选原始字节与独立 pin；仓库外规范绝对 `extractionRoot`（与仓库互不为祖先/后代）；payload 后缀映射后的精确文件集合/bytes/SHA-256；拒绝 symlink/junction/硬链接/未列目录/开发运行时名；前后两次复查 | ZIP 来源、真实解压动作、运行隔离、许可或正式验收 |
| [verify-prelaunch.ts](<../tools/verify-prelaunch.ts>) | `prelaunch-snapshot / release: blocked` | 上述内容核验；启动前 `extraction`/`state`/`cwd` 三目录规范路径、互不包含、`dev/ino/birthtimeNs`；`state`/`cwd` 为空（连空子目录也拒绝）；前后目录身份不变 | 首次使用、全程为空、独占权限、未来启动行为 |
| [verify-launch-paths.ts](<../tools/verify-launch-paths.ts>) | `path-binding-consistent / release: blocked` | 候选 pin 与内容；trace 原始 SHA；唯一 `launch-paths → collector-start → sample… → collector-stop` 顺序与 PID；`image/resources/state/trace/cwd` 的 requested/canonical 与本轮外部 `extractionRoot`/state/实际 trace 文件一致，并核对文件系统身份；`cwd` 独立于仓库（`resolveIndependentDirectory`）；前后两次复查 | trace 记录真实性、真实进程/模块/加载字节、动作、状态隔离、清理、时间 |
| [verify-launch-session.ts](<../tools/verify-launch-session.ts>) | `snapshot-trace-consistent / release: blocked` | 候选 JSON、预检快照、trace 三份原件 SHA-256；快照紧凑格式与候选/文件数；快照结束时间 ≤ `launch-paths` 记录时间 ≤ 当前时间；快照中三个路径与 `launch-paths` 一致；快照保存的 `dev/ino/birthtimeNs` 与当前目录一致（同路径被替换也会拒绝）；保留 collector 错误 | 日志真实、唯一一次启动、期间其他写入、实际加载模块、正式验收 |

这些工具已经覆盖“外部副本内容等于冻结候选”和“路径观察一致”，缺的只是**正式门禁如何承认外部 launch.image 是该副本而不是仓库内 assembled**。

### 1.3 原生程序的路径与运行时事实（源码核对）

- [main.rs](<../native-prototype/src/main.rs>)：`Options::resources()` 只接受显式绝对 `--resource-dir`，否则取 `current_exe()` 父目录；`Options::state()` 只接受显式绝对 `--state-dir`，否则为 `dirs::data_local_dir()/NanoStatNativePrototype`；未知参数报错而不是静默忽略。相对 `--resource-dir` / `--state-dir` 会被拒绝。
- `--trace` 仅在显式提供时启用 [launch_paths.rs](<../native-prototype/src/launch_paths.rs>) 的 `launch-paths` 记录：在窗口/采集前记录 `image/resources/state/cwd/trace` 的 requested/canonical/error；不创建目录，失败保留 `null/error`；Windows canonical 可能带 `\\?\` 前缀，由预检按明确规则处理。
- 源码检索到的环境变量只有 `NANOSTAT_DRAG_TRACE`、`NANOSTAT_OSD_DEBUG`（诊断开关），均不参与资源根或状态根解析；没有从 `PATH` 或当前工作目录查找桥、PresentMon、字体或状态目录的代码。
- 源码中的 `WebView2`、`Bun` 只出现在注释、帮助文本和 `--diagnose` 报告的说明字符串里；没有加载 WebView2、Node 或 Bun 的运行时调用。源码检索只能作为静态线索，不能替代运行时的进程/模块观察。

## 2. 扩展时必须保持的不变量

无论选哪种方案，以下策略 2 的不变量都不能放宽：

1. 同一候选原始字节 SHA-256、同一套载荷集合/bytes/SHA-256；候选/报告各限 8 MiB；冻结时间、run-id 隔离、17 项用例、清理字段、Git clean/revision 与工具版本全部保留。
2. 路径比较保持“规范本机绝对路径 + ASCII 大小写折叠”的 `sameCanonicalPath` 规则；不引入全 Unicode 折叠；不接受相对路径、UNC/设备路径、`\\?\` 请求路径或非规范拼写。
3. 不接受任何 symlink/junction/重解析点、硬链接（`nlink !== 1`）、未列旁文件/空目录或开发运行时名称（`checkPayloadRuntimeNames`）。
4. 路径字符串相等不等于身份：必须继续以 `lstat({ bigint: true })` 的 `dev/ino/birthtimeNs` 核对，未知、零值、类型不符或前后漂移一律拒绝。
5. 不把仓库外副本的路径写回候选的仓库内 `payload`；不改写、不覆盖已冻结的候选、报告或历史证据。
6. 不把“内容一致/路径一致”写成 `passed` 或 `release: allowed`；本文不解除许可、VC++ 运行库、真实硬件/UI/混合 DPI、清理等独立阻塞。

## 3. 可选方案

### 方案 A：保持策略 2（状态 quo）

- 正式验收门禁继续只认证仓库内 assembled 运行；仓库外副本仅保留第 1.2 节的预检证据。
- 优点：零门禁改动，不引入新的攻击面；已有冻结候选 `a0e87125…`（R98）与策略 2 工具链原样可用。
- 代价：若最终交付位置在仓库外（例如 `C:\Temp` 或用户自选的独立目录），正式 `portable-isolation` 用例仍需在仓库内 assembled 复跑一次；外部副本的预检不能作为终态位置的形式验收。与 [NATIVE-ACCEPTANCE.md](NATIVE-ACCEPTANCE.md) 第 16 项“若把包复制到新的最终位置……再验收”的预期不完全一致。

### 方案 B：新增策略 3（外置副本绑定）

- 新 `policyVersion: 3` 只接受**外置副本模式**：报告必须声明 `launch.copyRoot`（仓库外规范绝对路径），门禁以候选载荷 + 该目录逐文件核对来绑定 `launch.image/resourceRoot`，并要求附一份仓库内 run-id 下的 `prelaunch-snapshot` 原件。
- 策略 2 的候选/报告仍按现逻辑严格校验，二者不交叉配对（`candidate.policyVersion` 与 `report.policyVersion` 必须同为 2 或同为 3；版本不符或混合字段即拒绝）。
- 优点：把“外部最终位置”的形式验收变成可复算、可复核的只读绑定，而不是靠人工信任；与既有预检语义一致（复用 `resolveIndependentDirectory`、`verifyPortable` 的闭包规则、快照字段、trace 解析器）。
- 代价：需要修改正式门禁与载荷校验器、补充合成反例、更新文档；需要**新冻结** `policyVersion: 3` 候选（新目录），不能沿用 R98 原件；仍需另行授权真实启动。

## 4. 策略 3 草案（供审阅，未实现）

### 4.1 版本与字段

- `candidate.policyVersion === 3 && report.policyVersion === 3`；`schemaVersion` 可保持 `1` 或同步升为 `2`（实现前确认）。`validatePayload` 对 2/3 共用同一套载荷结构规则，仅版本号分支不同，避免为策略 3 放宽任何现有检查。
- 报告新增必填字段（示意，字段名实现前可调整，但必须用 `exact()` 做完整键集校验，禁止缺省或多余字段）：

```json
{
  "launch": {
    "pid": 1234,
    "elevated": true,
    "image": "C:\\Temp\\NanoStat Copy\\nanostat-native-prototype.exe",
    "resourceRoot": "C:\\Temp\\NanoStat Copy",
    "stateDir": "native-prototype/.runtime/<runId>/.../state",
    "tracePath": "native-prototype/.runtime/<runId>/primary/launch-01/samples.jsonl",
    "copyRoot": "C:\\Temp\\NanoStat Copy"
  },
  "copyBinding": {
    "snapshot": {
      "path": "native-prototype/.runtime/<runId>/prelaunch/prelaunch.json",
      "sha256": "<64-hex>",
      "bytes": 6184
    }
  }
}
```

- `copyBinding.snapshot` 指向仓库内本轮 run-id 下的 `prelaunch-snapshot` 原件（即 `verify-prelaunch.ts` 的成功标准输出单行紧凑 JSON，独立封存，不能是含 `raw` 字段的汇总回执）。
- 策略 2 报告若出现 `launch.copyRoot` 或 `copyBinding` 不改变其语义（当前实现忽略额外字段）；策略 3 必须包含且只包含上述新增键。

### 4.2 门禁校验顺序（草案）

1. 读取 candidate/report 原始字节并计算 SHA-256（与策略 2 相同），按 `policyVersion === 3` 进入外置分支；仍执行全部公有校验（schema、工具版本、时间、runId、17 项用例、清理字段等）。
2. 解析 `launch.copyRoot`：必须是规范本机绝对路径，经 `resolveIndependentDirectory(root, copyRoot)` 核对：与仓库根互不为祖先/后代/相等、每一级祖先为非链接目录、canonical 拼写与请求一致。`launch.resourceRoot` 必须与 `copyRoot` 规范相等；`launch.image` 必须等于 `join(copyRoot, posix.basename(candidateAppPath))`。`launch.image`/`resourceRoot` 均不得位于仓库内。
3. 读取并核对 `copyBinding.snapshot`：路径在 `native-prototype/.runtime/<runId>/` 下，`resolveContainedFile` + 非链接 + `nlink === 1`，实际 bytes/SHA-256 与声明一致；解析为单行紧凑 UTF-8 JSON（无 BOM，可带一个 LF/CRLF），校验与 `verify-launch-session.ts` 相同的字段集合与类型：
   - `status === "prelaunch-snapshot"`、`release === "blocked"`；
   - `candidateSha256` 等于候选原始字节 SHA-256；`files` 等于 payload 文件数；
   - `extractionRoot`、`stateRoot`、`workingDirectory` 分别与 `copyRoot`、`resolve(root, launch.stateDir)`、trace 的 `launch-paths.paths.cwd.canonical` 逐字一致；
   - `stateEntries === 0 && workingDirectoryEntries === 0`；
   - 时间顺序：`frozenAt ≤ snapshot.startedAt ≤ snapshot.finishedAt ≤ trace.launch.recordedAtUnixMs ≤ completedAt`（允许同毫秒，不证明先后）。
4. 以候选原始字节 pin 调用外置内容核验（复用 [verify-portable.ts](<../tools/verify-portable.ts>) 的闭包规则，写操作零）：逐文件核对 `copyRoot` 的精确文件集合/bytes/SHA-256、拒绝链接/硬链接/未列目录/开发运行时名；返回的 `extractionRoot` 必须与 `launch.copyRoot` 规范相等。候选内部的仓库内 assembled 仍由 `verifyPayloadClosure(root, app.path, payload)` 单独核对，两处都与同一 payload 一致。
5. 核对三个目录的当前身份与快照一致：`copyRoot`、`stateDir`、`cwd` 的 `dev/ino/birthtimeNs`（十进制字符串）必须逐项等于 `copyBinding.snapshot` 中 `directories.{extraction,state,cwd}`，且三者互不相同；`copyRoot` 与 `stateDir`、`cwd` 互不为祖先/后代/相等；`cwd` 还必须经 `resolveIndependentDirectory` 与仓库根独立（与 `verify-launch-paths.ts` 对 `cwd` 的现有要求对齐）。
6. 核对 trace 与启动记录：复用 `parseTrace` 与 `verifyPrimaryTrace` 的样本/时间/PID/管理员要求；`launch-paths.image` 的 requested/canonical 指向 `copyRoot/<app>`，`resources` 指向 `copyRoot`，并用 `verifyFileSystemIdentity` 与当前磁盘文件/目录身份核对；`state`/`trace` 仍为仓库内本轮文件；`cwd` 为仓库外独立目录且与快照一致。
7. 全部原件（candidate、report、所有 `files` 中的输入/载荷/证据、快照）在首轮读取后再做第二轮字节/身份核对（沿用策略 2 的双读模式）；`copyRoot` 内容与目录身份同样在末尾再核一次，发生替换、漂移或缺失即拒绝。
8. 成功返回仍只代表“此绑定门禁通过”，输出 `status: "passed", policyVersion: 3, copyRoot, ...`；不自动解除许可、运行稳定性或人工验收责任。

### 4.3 必须覆盖的合成反例（实现阶段加入 [evidence.test.ts](<../tools/tests/evidence.test.ts>) / [launch-paths.test.ts](<../tools/tests/launch-paths.test.ts>)）

| 反例 | 预期 |
| --- | --- |
| `copyRoot` 与仓库相等/为仓库祖先/为仓库后代/为相对路径/UNC/含重定向祖先 | 拒绝 |
| `copyRoot` 与 `stateDir` 或 trace 的 `cwd` 相等、互为祖先或后代 | 拒绝 |
| `launch.image/resources` 指向仓库内 assembled（策略 2 形态混入策略 3） | 拒绝 |
| 外部副本多一个文件、少一个文件、单字节改动、硬链接、空子目录、junction/symlink | 拒绝 |
| 外部副本命中 `checkPayloadRuntimeNames` 的 Bun/Node/WebView2/`node_modules` 名称 | 拒绝 |
| 快照 SHA-256/bytes 不符、非紧凑格式、字段多/少、`files` 与 payload 数不符、候选摘要不符 | 拒绝 |
| 快照早于 `frozenAt`、晚于 `launch-paths` 记录时间、`finish` 在未来 | 拒绝 |
| 同路径目录被删除后新建（`dev/ino/birthtimeNs` 变化），或载荷文件在两次读取之间变化 | 拒绝 |
| `launch-paths.image` 的 requested/canonical 拼写不一致、非规范或有错误字段 | 拒绝 |
| candidate 为 `policyVersion: 2` 而 report 为 3（或反之），或策略 2 报告缺字段/混入新字段 | 拒绝 |
| 原有策略 2 全套用例 | 行为与现在完全一致 |

## 5. 策略 3 也不能证明什么

- 快照、候选清单、trace 都由本地操作者生成；假定本地操作者、磁盘和工具可信。门禁能复核“当前磁盘内容、路径和身份与报告一致”，不能证明操作者诚实、时间戳真实、日志确系该次进程写出或未被伪造。
- 不能证明实际加载的模块、内存中的代码字节、进程 token 或 PID 归属；`elevated: true` 仍是报告声明加 trace 字段，不是门禁重新读取进程令牌。
- 不能证明外部副本所在目录在运行期间未被其他进程读取/写入，也不能证明 `stateDir` 的“全程隔离”；两次目录观察只检测偶然漂移，不是恶意并发防篡改，也不是文件系统沙箱。
- 不能替代 17 项真实用例的硬件/UI/游戏/混合 DPI/ETW 验收，也不解除许可、VC++ 运行库部署、桥来源等待决阻塞。

## 6. 需要主人决定

1. 选 **A**（维持策略 2，外部副本仅作预检）还是 **B**（实现策略 3）。
2. 若选 B：是否同意新增 `policyVersion: 3` 并在完成实现与反例测试后，另行在**新目录**重新冻结 policy 3 候选（R98 原件保留不动）；真实启动、验收与任何发布动作仍需单独授权。

未决期间：`release` 保持 `blocked`，本轮不修改任何已跟踪的代码/候选/证据，不运行产品或桥。
## 7. 实现记录（2026-12-17，策略 3）

主人选择 B 后，策略 3 已按第 4 节草案实现，入口仍为 [evidence.ts](<../tools/evidence.ts>) 的 `validateBinding` / `verifyEvidence`：

- `candidate.policyVersion` 与 `report.policyVersion` 必须相同且同为 `2` 或 `3`；策略 2 的字段、顺序、错误与校验行为保持不变，策略 3 只接受外置副本模式。
- `report.launch` 必须精确包含 `pid, elevated, image, resourceRoot, stateDir, tracePath, copyRoot`；`launch.copyRoot` 为规范本机绝对路径，`launch.resourceRoot` 必须等于它，`launch.image` 必须等于 `copyRoot/<候选 app 文件名>`。
- `report.copyBinding` 必须精确为 `{ snapshot: { path, sha256, bytes } }`，快照是 run-id 下的紧凑 `prelaunch-snapshot` 原件，≤ 256 KiB；它同时进入 `binding.files` 参与两次字节/摘要核对，并进入 `verifyRunIsolation` 的 `nlink === 1` 与路径包含检查。
- `verifyEvidence` 以候选原始字节 pin 调用 [verify-portable.ts](<../tools/verify-portable.ts>) 对 `launch.copyRoot` 做两次完整内容/闭包核验；仓库内 assembled 的 `verifyPayloadClosure` 仍照旧执行，两处必须对应同一 payload。`resolveIndependentDirectory` 确认 `copyRoot` 与仓库互不为祖先/后代/相等且每级祖先非重定向；`trace` 的 `cwd` 也必须仓库独立、非重定向。
- 快照校验：紧凑 JSON、状态/空目录声明、`candidateSha256` 与候选原始字节一致、`files` 等于 payload 数、时间顺序 `frozenAt ≤ snapshot.finishedAt` 与 `snapshot.finishedAt ≤ launch-paths.recordedAtUnixMs`、`snapshot.startedAt ≤ snapshot.finishedAt ≤ 当前时间`、三个快照目录互不为祖先/后代/相等且 `dev:ino` 互不相同。
- **对草案的修正**：[verify-prelaunch.ts](<../tools/verify-prelaunch.ts>) 的 `directory()` 复用 `resolveIndependentDirectory`，要求 `extractionRoot`、`stateRoot`、`workingDirectory` 三者都独立于仓库；因此任何合法快照的 `stateRoot` 都不可能在仓库内，而策略 3 为保持状态/证据都在 run-id 内，仍要求 `launch.stateDir` 位于 `native-prototype/.runtime/<runId>/.../state`。所以门禁只绑定：
  - `snapshot.extractionRoot == launch.copyRoot`，并用当前 `lstat` 核对 `directories.extraction` 的 `dev/ino/birthtimeNs`；
  - `snapshot.workingDirectory == trace launch-paths.paths.cwd.canonical`，并核对 `directories.cwd` 的 `dev/ino/birthtimeNs`；
  - `snapshot.stateRoot` 与 `directories.state` 只作结构/独立性/身份记录，**不**要求等于 `launch.stateDir`，也不声称证明了本轮 launch state 启动前为空。这是既有预检工具语义下的诚实边界。
- 验证末尾再次 `verifyPortable` 并重读 `copyRoot`、`cwd` 的目录身份，与首次观察到的 `dev/ino/birthtimeNs` 比较；同路径替换、删除后重建、内容漂移均拒绝。
- [evidence.test.ts](<../tools/tests/evidence.test.ts>) 新增 9 个合成测试（1 个通过 + 8 组反例，覆盖跨版本配对、字段集合、非独立/重定向 copyRoot、副本内容与旁文件、快照格式/时间/身份、同路径替换、trace 指向仓库或非独立 cwd），不运行任何 EXE。`verify-portable.ts` 的 `validatePayload` 对策略 2/3 共用同一套载荷结构规则，仅策略号放行 `3`；旧策略 1/4 仍以 `unsupported policyVersion` 拒绝。
- 2026-12-17 已在干净检查点 `1c8d724` 经审阅复用 R98 payload 冻结策略 3 候选：`native-prototype/.runtime/candidate-r107-policy3-1c8d724/run-01/candidate.json`（SHA-256 `06135385295c5031aa990d5ad6942ac445dd224537ac8a931dd6ddd1ee9664c6`，220 文件 / 104,121,401 bytes，359 输入）；`run-01/review.json` 记录 delta（`08a9c3c..1c8d724` 13 项全在 `docs/`、`tools/`）、复制计划与外部副本 `content-verified`。随后在 `native-acceptance-20261217-r1` 完成一次经单独授权的 `--auto-close 45` 受控启动（`prelaunch.json` SHA-256 `7058428e95210c1e0479a7d9811537945b99ee4a794620a8de9a180dc8b51411`，trace SHA-256 `b687e7e249c4ca1aeafec7c87ee3ad62bbbccb261f34b1ba7198bf1dc882dffd`，45 条真实采样，process 自动退出，无残留）；该 trace 是过程实测证据，不是 17 项正式验收报告。
- 未做：托盘退出/UI 交互等 17 项正式验收、策略 3 门禁绑定报告、许可清理、VC++ 运行库部署结论、ZIP/安装/发布动作；`release` 仍为 `blocked`。
