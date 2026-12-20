# NanoStat 开发工具（Bun）

产品是 **Rust + Slint**；Bun / TypeScript 只用于开发期检查，不进入产品 runtime 或 ZIP。
没有 React、Vite、WebView、生产 npm 依赖或安装生命周期脚本；没有 `dev` / 原生启动脚本。

## 还原与命令

在仓库根目录使用既有 **Bun 1.4.5**（不安装全局工具）：

```powershell
# 首次还原并生成文本锁；禁止依赖生命周期脚本
bun install --ignore-scripts
# 后续还原必须符合已审阅的锁，不允许自动改锁
bun install --ignore-scripts --frozen-lockfile

bun test tools/tests/assets.test.ts   # 本资源工具的独立测试
bun run typecheck                    # tsc --noEmit；只检查 tools/**/*.ts
bun run verify:assets                # 只读检查资源；JSON 输出；失败 exit 1
# verify:evidence 必须显式传入 repo、candidate、report，见下方
bun test tools/tests                 # 所有开发工具测试（含证据负例与打包单元测试）

# 以下只构建/测试原生工程，不启动应用；不是 GUI/游戏验收
bun run native:build
bun run native:test
```

[package.json](../package.json) 精确固定 `typescript@5.9.3` 和 `@types/bun@1.4.5`，
[bun.lock](../bun.lock) 锁住传递依赖与 integrity。
版本经 npm registry 查询确认；不用 latest 范围。TypeScript 7.0.2 虽已存在，
但携带多平台原生可选包；此处采用无依赖的 5.9.3，保持工具层最小。
安装只还原本地 `node_modules` 并使用 Bun 正常缓存，不改全局配置或既有运行时 EXE。

## 可选：离线构建 .NET 10 评审桥

在干净的 Windows x64 本地 Git 检出中执行 `bun run bridge:build:offline`（无参数）。需要本机已审阅的 `C:\Program Files\dotnet\dotnet.exe`、SDK 10.0.405，以及用户 `.nuget/packages` 中完整的 [30 个归档](lib/net10-archives.json)。不自动安装或补下载，归档 SHA-256 与独立锁的 NuGet `contentHash` 分开核对。

每次在 `native-prototype/.runtime/bridge-<UUID>/` 独占新建源码副本、包源、缓存、中间目录和输出。只复制三份 C#、项目及 [独立锁](lib/net10-bridge.lock.json)，不改产品默认项目或原锁。使用本地单源 locked restore 和 `publish --no-restore`，以路径映射构建 win-x64 自包含 .NET 10.0.16 JIT 桥。这里的离线指包还原策略，不是系统级断网保证。

成功时 `receipt.json` 记录两个阶段、日志摘要、输入与还原记录摘要、203 文件清单和规范身份。可在同一提交下运行两次比对 `identity`（不是含时间与绝对路径的回执摘要）。相对 R20，只允许桥自身的 EXE、DLL、PDB 变化；这三项仍计入身份。失败时保留现场。工具不运行桥、不替换验收基准、不组装发行包，构建成功仍为 `release: blocked`。详见[候选对照](../docs/BRIDGE-NET10-CANDIDATE.md)。

## 可选：Windows x64 隔离重映射构建

在干净的本地盘 Git 检出、已备好离线依赖和 MSVC/Windows SDK 的环境中执行：

```powershell
bun run native:build:remapped
```

[构建入口](build-remapped.ts)不接收参数，不替代 `native:build` / `native:test`。每次独占
`native-prototype/.runtime/remap-<UUID>/target`，仅子进程使用 `CARGO_ENCODED_RUSTFLAGS`。
先映射仓库再映射 target，分别覆盖普通和 `\\?\` 前缀。保留路径中的空格；拒绝 `=`、控制字符和冲突的编译器、目标目录或 runner 环境覆盖。
执行 `cargo build` 和默认 `cargo test`（均为 `--release --locked --offline`），不启用 ignored 测试，不启动产品、桥或打包。两者完成后，对最终 EXE 做限定范围 PE 资源检查；图标帧、清单及版本不符时失败，并将 `resources.json` 纳入回执产物。

构建前先在同一子进程环境执行 `cargo metadata --format-version=1 --filter-platform=x86_64-pc-windows-msvc --locked --offline`。平台过滤让元数据依目标 Windows x64 收敛，避免离线误要求无关目标的缓存包。`metadata.stdout.log` 是原始 metadata JSON，`build.stdout.log` 是单次 release build 的 `--message-format=json` 原始 JSONL；测试输出仍单独保存。构建工具核对 target、工作区主包、主 EXE 产物与成功结束标记，回执新增 `appPackageId`，并纳入 metadata 命令记录及分流日志。两份 stdout 分别交给[许可收集器](../native-prototype/scripts/build-third-party-licenses.py)的 `--metadata`、`--build-log`；`--app-package-id` 取自同一回执，`--exe` 必须指向该次 target 的 release 主程序。收集器另行校验完整构建记录，不得借用旧快照或把测试日志拼入构建日志。

检查各阶段前和测试后的 HEAD、Git 清洁状态、跟踪文件清单与原始字节；检查测试没有改变主 EXE。
在主 EXE 中检查两类映射后的 `.rs` 路径，并拒绝已知仓库、用户目录、运行标识及 `.runtime` 字符串
（UTF-8 / UTF-16LE、ASCII 大小写折叠、普通/正斜线/转义反斜线）。这不是通用隐私扫描、运行时路径验证或逐字节可复现保证。
保留本地 `inputs.json`、命令退出码、分流日志和成功时的 `receipt.json`；这些文件含本机路径，不进便携载荷。
失败保留现场，下次使用新目录。资源检查仅覆盖 AMD64 PE32+ GUI、数值资源 ID 与单一 1033 locale；不代替同候选门禁、许可审阅或真实 GUI/管理员验收。回执始终 `release: blocked`。

## 资源检查的实际范围

[verify-assets.ts](verify-assets.ts) 从自身位置定位仓库，**不依赖调用者当前目录**，不接受替代根参数。
它只读取、求 SHA256、输出检查结果，不执行、复制、覆盖或下载资源。

- [lhm-bridge.exe](../native/app/lhm-bridge.exe)：固定 SHA256
  `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C`。
- [PresentMon-2.6.0-x64.exe](../native/app/tools/PresentMon-2.6.0-x64.exe)：固定 SHA256
  `B2A706BC6AD475749E3B7E3409263AA1E6906D45BDCF993F6DBC0F660188F1AF`。
- 原生图标：[app.ico](../native-prototype/assets/app.ico)、
  [128x128.png](../native-prototype/assets/icons/128x128.png)、
  [32x32.png](../native-prototype/assets/icons/32x32.png)，以及
  [common.slint](../native-prototype/ui/common.slint) 引用的 30 个 SVG（工具内明确列出，避免“空目录=通过”）。
- 字体：[nanostat-sans-bold.ttf](../native-prototype/ui/fonts/nanostat-sans-bold.ttf)
  仍被 [osd.rs](../native-prototype/src/osd.rs) 的 `include_bytes!` 用于测试字体契约。
  正式 UI/OSD 使用系统字体；检查保留字体不等于证明其派生来源、授权或进入最终发行包。
- 许可正文与说明：根 [LICENSE](../LICENSE)（MITNC-1.0）、上游 [NanoStat-MIT.txt](../Licenses/NanoStat-MIT.txt)、
  [项目许可副本](../native-prototype/licenses/NanoStat-MITNC-1.0.txt)、
  [PresentMon 许可](../native/app/tools/PresentMon-LICENSE.txt) 和
  [PresentMon 第三方声明](../native/app/tools/PresentMon-THIRD-PARTY.txt)、
  [MPL-2.0](../native-prototype/licenses/MPL-2.0.txt)、
  [Apache-2.0](../native-prototype/licenses/Apache-2.0.txt)、
  [HidSharp 2.6.4 包内许可原文](../native-prototype/licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt)、
  [Rust 第三方清单](../native-prototype/licenses/THIRD-PARTY-RUST.md) 与
  [NOTICE](../native-prototype/NOTICE.md) 检查非空并输出实际哈希。
- [SOURCES.json](../native-prototype/licenses/SOURCES.json)：验证当前 `schema_version: 1`、
  `recorded_on`、`scope`、`remaining` 与非空 `inputs`；每条要求
  `file/component/version/source/acquisition/sha256`，逐项核对文件和 SHA256。
  必须包含 Slint / Lucide / Noto OFL / 上游 NanoStat MIT / 项目 MITNC-1.0 等已恢复许可记录，不硬编码总条目数；
  额外输入也逐条核验。缺失、重复（大小写不敏感）、越界、空文件、无效字段、错误哈希均失败，
  不下载补齐、不自动更新 expected hash、不把未核对内容标为通过。

图标和未固定哈希的许可文件只检查存在、regular file、非空，并报告现值 SHA256。
字体及下述三份桥原文另查固定 SHA-256。本工具不是图像/字体解析器，不宣称格式、来源或许可证合规已审计。
候选证据门禁还会把 bridge-materials `SOURCES.json` 与 HidSharp 2.6.4 原文绑定为源码输入，
并要求 HidSharp 原文纳入载荷。当前锁定桥是 .NET 10 自包含（非 AOT）；宿主模板贡献的
[`net10-hostpack`](../native-prototype/licenses/net10-hostpack/) MIT 正文和第三方通知也作为源码输入及载荷必需项。
不将旧 .NET 8 ILCompiler 通知误作当前 .NET 10 分发材料；这仍不补足其他桥组件许可、来源或完整发行闭包。
资源检查器也会校验 bridge-materials 清单的 schema、5 个必需记录、每项规范相对路径、字节数与 SHA-256；
这些原始材料由 `.gitattributes` 禁止换行转换。包哈希只是清单记录，不会在此处重新验证 NuGet 签名或
证明展开文件来自相应归档，也不代表许可已获法律审查。
固定资源集合如随源码改变，须一起审阅此检查器；这里不尝试解析或运行 Rust/Slint。

## 路径与测试边界

[lib/paths.ts](lib/paths.ts) 固定导出：

```typescript
resolveContainedFile(root: string, relativePath: string): Promise<string>
```

根必须是本机绝对目录；文件只接受规范 forward-slash 相对路径。
拒绝绝对路径、盘符/UNC、反斜线、空段、`.`、`..`、Windows ADS/保留设备名及含糊尾部点/空格。
根与目标都 `realpath`，以 canonical 根检查 containment（Windows 路径比较考虑大小写），
拒绝越界链接和非 regular file；根内链接允许。它不是抵御并发文件系统替换的沙箱，
检查期间应保持输入树不变；不修改 ACL、不提权。

[tests/assets.test.ts](tests/assets.test.ts) 使用 Bun 原生 `bun:test` 和独占系统 temp fixture，
只清理本次新建的唯一 temp 目录，不拿仓库资源做可写 fixture。
覆盖合法/缺失/空资源、哈希错、相对根、路径遍历、Windows 大小写、内部链接与外部 symlink/junction、
许可 schema/元数据/缺项/新增项/重复/遍历。
系统若不给 symlink 权限，仅相关测试明确 **SKIP** 并输出原因，不伪装 PASS。
不执行传感器、驱动、GUI、UAC、ETW 或真实 EXE。

## 同候选证据与打包入口

[evidence.ts](<evidence.ts>)只读验证 `schemaVersion = 1`、`policyVersion = 2` 或 `3` 的候选/报告（两处版本必须相同）。完整合同与精确字段见 [当前原生验收](<../docs/NATIVE-ACCEPTANCE.md#L321-L436>)：覆盖全部 tracked 源码、锁与工具版本、完整 assembled 文件集合、实际运行路径、本 run-id 的独占状态/证据和清理结果；17 个必需项全部 passed 才放行。Git 隐藏标志、旧 run 链接、硬链接、未列旁文件、Unknown/不完整 ETW 查询均拒绝。

策略 2 只认证仓库内 assembled 启动映像；**策略 3 为仓库外副本模式**：`report.launch` 必须精确含 `copyRoot`（仓库外规范独立目录，`resourceRoot` 等于它、`image` 为其下候选 app 文件名），`report.copyBinding.snapshot` 指向本 run-id 下紧凑 `prelaunch-snapshot` 原件。门禁以候选原始字节 pin 对 `copyRoot` 两次调用 `verifyPortable`，核对快照摘要/字段/时间与 `extractionRoot`、`workingDirectory` 的当前目录身份，并保留仓库内 assembled 闭包双检；`trace cwd` 必须仓库独立。快照 `stateRoot` 只作结构记录，不绑定 `launch.stateDir`。详见[策略 3 实现记录](<../docs/EXTERNAL-COPY-BINDING.md#7-实现记录2026-12-17策略-3>)。两种策略都只证明本地绑定一致，不启动产品。

`settings-roundtrip` 的 artifacts 必须包含 `<launch.stateDir>/settings.json`，`theme-three-modes` 的 artifacts 必须包含 `<launch.stateDir>/ui-preferences.json`。路径逐字匹配。门禁核对两份原件的路径隔离、链接数、字节数与 SHA-256；即使报告全为 passed，缺少任一项绑定也会拒绝。run-id 目录还必须与 assembled 载荷目录分离（大小写不敏感），防止状态文件落在产品自己的资源树里。这不替代实际重启和主题切换验证。

报告还必须指定 `launch.tracePath`，并将同一份主实例 GUI trace 原件同时列入 `hardware-live-and-missing` 和 `shutdown-cleanup` 的 artifacts。门禁与独立目录预检[共用 JSONL 解析器](<lib/launch-trace.ts>)，上限 32 MiB。完整门禁另要求 PID、启动时间窗口、映像、资源目录、状态目录及 trace 路径相符，且 `collector-stop.result` 和 `cleanup_error` 均为 `null`。

完整门禁至少需要两条 `sample`。逐条检查 `stats.timestamp` 在主实例启动至报告结束之间严格递增，`run_time_seconds` 不倒退，CPU、GPU、内存使用率为有限数值或 `null`。独立路径预检仍可检查零采样日志。这些检查不认证真实采集、权限、UI 显示或 ETW 清理。

同候选门禁和独立便携预检均需随工具保留[原始清单](<lib/net10-bridge-data.json>)的 CRLF 字节。命中已封存 .NET 10 桥五个专属输出中的任一 SHA-256 时，两者都按清单核对全部 203 个文件（含 PDB），再按[独立基准](<lib/net10-bridge.ts>)核对 HidSharp 和 10.0.16 宿主包共三份原文的路径、长度与 SHA-256。同候选门禁还要求 `source.inputs` 绑定清单、三份原文及宿主包 `REVIEW.json`。旧桥共享的依赖 DLL 不触发此检查。预检不认证来源、运行或发布许可。

`verify:assets` 单独核对 [.NET 10 隔离锁](<lib/net10-bridge.lock.json>) 的 SHA-256。命中上述桥时，同候选门禁还要求 `source.inputs` 包含这份锁、三份 C# 源码和原项目文件，逐项比对封存长度和摘要。隔离锁不替换产品锁，独立便携预检不要求把构建输入复制到载荷。

`verify:assets` 与同候选门禁共用[18 份审查材料的基准](<lib/net10-bridge.ts>)：.NET 10 依赖的 4 份审查索引、12 份原件，以及宿主包的审查记录与 nuspec。前者按 SHA-256 检查仓库原件，不读取历史 `.runtime`。后者命中上述桥时，逐项核对 `source.inputs` 的路径、长度与 SHA-256。更新材料时须先核实来源，再单独更新基准；不要从待验索引自动接受新值。独立便携预检不要求把这些材料加入载荷。见[换行与旧候选的区别](<../docs/BRIDGE-NET10-DISTRIBUTION.md#如何复核>)。

重建桥仅供评审。两种检查都拒绝[R88–R90 和 R92 第一次重建独有的十一个摘要](<lib/net10-bridge.ts>)，即使文件改名、单独出现或与完整 R20 桥混放。构建工具仍可按原规则生成并比对评审产物。此限制只识别已知字节，不能区分与 R20 同字节的历史重放，也不会自动登记新摘要。

以下只示意调用形状；这里没有已通过验收的 candidate/report。必须用真实冻结清单及实测报告替换示例路径，不能把单测 fixture 作为报告：

```powershell
$repo = (Resolve-Path '.').Path   # 在 nano-stat 仓库根目录运行
bun tools/evidence.ts $repo `
  'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  'native-prototype/.runtime/acceptance-EXAMPLE/report.json'

# 默认只读，不创建 dist 目录
pwsh -NoProfile -File native-prototype/scripts/package-native.ps1 `
  -Candidate 'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  -Report 'native-prototype/.runtime/acceptance-EXAMPLE/report.json'
# 只有显式增加 -CreateArchive 才写 ZIP；输入若未全部通过则拒绝
```

[安全打包脚本](<../native-prototype/scripts/package-native.ps1>)打开只读共享句柄，校验原始 candidate/report hash、所有绑定文件和 ZIP 内的逐项 bytes/hash；只打包已验收 payload，不临时补资源、不重建。使用 CreateNew 和不覆盖重命名，碰到既有产物拒绝，失败 partial 保留。不安装、不启动产品、不公开上传。程序/配置分离回滚见 [迁移计划](<../docs/MIGRATION.md#L93>)。

[证据测试](<tests/evidence.test.ts>)、[打包入口测试](<tests/package-script.test.ts>)仅使用独占临时夹具、合成 ZIP 和真实门禁负例；它们不生成真实 passed 验收，也不运行旧安装/前台脚本。门禁只证明本地字节绑定一致，不能验证截图内容、人工操作真实性或许可结论；必须先审查原始动作时间线。

## 独立解压内容预检（不是发布验收）

[verify-portable.ts](<verify-portable.ts>)只读比较候选清单与已独立解压的目录；不会解压 ZIP、复制文件、启动产品或生成通过报告。它不要求完整验收报告，以免把内容预检与 `portable-isolation` 真实运行验收互相设为前提。

```powershell
# 仅示意调用形状；两个 EXAMPLE 路径都须由真实输入替换。
bun tools/verify-portable.ts $repo `
  'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  'C:\Temp\Nano Stat Portable EXAMPLE'
# 可选地将候选清单绑定到预先核实的 64 位十六进制 SHA-256：
bun tools/verify-portable.ts $repo `
  'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  'C:\Temp\Nano Stat Portable EXAMPLE' `
  'EXPECTED_CANDIDATE_SHA256'
```

- 接受 `schemaVersion=1 / policyVersion=2` 或 `3` 的候选（载荷结构规则相同）；源码 revision/clean 仅做字段语法检查，**不认证 Git、构建、工具版本或实际冻结动作**。读取原始候选 SHA-256，并去掉 payload 的 assembled 前缀后逐文件比较。
- 可选第四个参数 `EXPECTED_CANDIDATE_SHA256` 可将结果绑定到从独立可信记录取得的候选摘要；格式错误或不匹配即拒绝。不应从待验清单临时计算该参数。省略时维持既有行为。
- 解压根必须为规范本机盘符绝对目录，与仓库无祖先/后代/相等关系；拒绝 UNC、设备路径、重定向、symlink/junction、硬链接、非普通文件、大小写冲突和未列目录/文件。文件集合、bytes 和 SHA-256 必须匹配；再次检查清单及目录，检测偶然漂移，不承诺防恶意并发替换。
- 便携预检与完整证据门禁共用 [checkPayloadRuntimeNames](<evidence.ts>)，对清单及实际目录逐段检查，不区分大小写。即使列入清单并标为 `notice`，也拒绝 `node_modules`、Bun/Node 常见程序和库，以及 WebView2 加载器、宿主、托管组件和安装程序的已知名称。许可说明文件名可包含这些字样。此规则不识别改名、静态链接或从系统加载的组件，不能替代实际进程和模块观察。
- 成功输出 `status: "content-verified"`、`release: "blocked"`、`candidateSha256`、实际 `extractionRoot` 和 `files`，失败 exit 1；须保留原始清单及调用记录，才能解释核了哪棵树。未认证 ZIP 来源、真实解压动作、进程/模块、设置隔离、GUI、硬件、游戏、混合 DPI、清理或许可；合成测试成功不能填成真实验收 passed。
- **仓库外副本的正式绑定**：策略 2 的 [evidence.ts](<evidence.ts>)只把 `launch.image/resourceRoot` 绑定到仓库内 assembled；策略 3 已允许仓库外 `launch.copyRoot` 作为正式模式（见上文与[实现记录](../docs/EXTERNAL-COPY-BINDING.md#7-实现记录2026-12-17策略-3)），要求同候选 pin、快照原件与目录身份核对，不放宽任何策略 2 规则。源码链接的外部拼写不是真正独立副本，禁止用链接回接或虚改路径绕过。

[独立内容测试](<tests/portable.test.ts>)只写独占系统临时夹具，保留失败现场；不执行真实 EXE，不创建项目发行 ZIP。全工具回归仍使用 `bun test tools/tests`。

## 首次启动前的空目录快照（不启动程序）

[verify-prelaunch.ts](<verify-prelaunch.ts>)用于在 GUI 创建 trace 目录**之前**记录环境。先单独准备全新空状态目录和空工作目录。二者及独立载荷目录都须在仓库外，互不相等、互不包含。不要使用日常目录，也不要把输出保存在这三个目录内。

```powershell
# 仅示意。$pin 必须来自独立核实过的冻结记录，不要从待验清单现算。
bun tools/verify-prelaunch.ts $repo `
  'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  'C:\Temp\Nano Stat Payload EXAMPLE' `
  'C:\Temp\Nano Stat State EXAMPLE' `
  'C:\Temp\Nano Stat Cwd EXAMPLE' $pin
```

- 此入口**必填**清单 SHA-256。它调用独立内容预检，在核验前后检查两个空目录，连空子目录也拒绝。三处目录均检查规范绝对路径、重定向、`dev/ino` 和创建时间信号。任一条件不满足即退出 1，不创建或清空目录。
- 成功仅输出 `prelaunch-snapshot / release: blocked`。单独保留原始 JSON、调用记录和创建目录的证据；时间来自本机。两个时点为空不能证明首次使用、全程为空、独占权限或未来启动行为。真实启动须另行授权，重启保留配置时不要套用空目录条件。

## 普通 GUI 启动路径关联预检（仍不是运行验收）

[verify-launch-paths.ts](<verify-launch-paths.ts>)将已获单独授权的普通 GUI `--trace` 原始 JSONL 与独立 payload 内容和调用者指定的 state 目录关联。它只读文件，不启动应用、不创建 state、不复制或解压，也不调用完整证据门禁。

```powershell
# 仅命令形状：必须先取得另行授权的真实 trace；EXAMPLE 不是已通过报告。
bun tools/verify-launch-paths.ts $repo `
  'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  'C:\Temp\Nano Stat Payload EXAMPLE' `
  'C:\Temp\Nano Stat State EXAMPLE' `
  'launch.jsonl'
```

- 普通 GUI 在窗口/采集启动前、且仅 `--trace` 启用时记录一条 `launch-paths`：schemaVersion 1、实际 PID/毫秒时间，以及 image/resources/state/cwd/trace 各路径的 `requested/canonical/error`。失败保留 `canonical: null` 和错误，不以猜测值补齐；观察模块不创建状态目录。既有 trace 初始化仍会创建显式 trace 的父目录并以 CreateNew 写文件，记录是在这之后的快照，不能证明更早 state 为空或不存在；未来获授权测试前应准备全新空 state 目录。诊断模式仍不写 GUI trace。
- 预检要求唯一 launch-paths/collector-start/collector-stop 的完整 JSONL 顺序、启动 PID 一致、管理员字段为 true；关联实际 trace 文件和独立 EXE/resource/state/cwd 路径，拒绝未知值、链接、硬链接、重定向和偶然漂移。Rust 原始 canonical 的本机 `\\?\C:\` 前缀只按明确盘符形式转换比较，不接受 UNC/其他设备命名空间。
- 观察模块只在 `Path::to_str()` 成功时保存路径字符串；无效 Unicode 请求/结果保留 null/error，合法中文、emoji、组合字符或字面 U+FFFD 原样保留。这不承诺整个 GUI/CLI 支持所有非 Unicode OS 参数；纯内存测试不代表实际创建或启动了这类路径。
- 拼写比较之外，两处绑定另核对当前文件系统 `dev/ino`，以 `lstat({ bigint: true })` 避免超过 2^53 的身份被 Number 舍入；新预检内部身份/时间/size 快照用十进制字符串并重复检查。未知身份、错误类型或前后变化保守拒绝；精度和文件系统支持取决于平台，不认证真实进程/加载时字节，也不是恶意并发安全沙箱。Windows 大小写敏感 flag 未启用，相关身份差异仅由纯夹具覆盖。
- 新路径预检与同候选门禁在 Windows 仅折叠 ASCII 大小写，非 ASCII canonical 拼写采取更严格匹配；不把 JavaScript 全 Unicode 折叠当作 NTFS 等价规则。真实 `K`/`K` 不同目录的映像/资源错配已在两处复现并修复；保留 schema1/policy2 与原权限、路径限制。
- trace 最多 32 MiB，严格 UTF-8、末尾换行、逐行 JSON；不截断旧记录来隐藏额外事件。两次内容/目录/记录检查保留 SHA-256 与实际路径；原始 collector-stop 的 result/cleanup_error 也保留，不能当作已证明清理。
- 成功仅 `path-binding-consistent / release: blocked`：证明当前磁盘内容和记录字段一致，**不验证 Git clean/revision 或实际编译来源，不认证记录、进程/模块、加载时字节、动作、状态隔离、时间或许可真实性**。不改变策略 2 的仓库内映像绑定，也不能把本工具或 [合成测试](<tests/launch-paths.test.ts>)输出填成 portable-isolation passed。

## 关联首次启动快照与 GUI 日志

[verify-launch-session.ts](<verify-launch-session.ts>)只读检查上述两份记录能否对应同一候选和同一组目录。先把首次启动前预检的**成功标准输出**独立留存在仓库内专用证据目录，不能用包含 `raw` 字段的汇总回执代替。快照为单行紧凑 UTF-8 JSON（无 BOM，最多 256 KiB，可无行尾或带一个 LF/CRLF）。在运行前单独记录其原始字节 SHA-256。实际启动仍需另行授权；退出后再封存完整 trace 和它的 SHA-256。

```powershell
# 仅示意。三个摘要依次来自冻结清单、启动前快照、结束后日志的独立封存记录。
bun tools/verify-launch-session.ts $repo `
  'native-prototype/.runtime/candidate-EXAMPLE/candidate.json' `
  'C:\Temp\Nano Stat Payload EXAMPLE' `
  'C:\Temp\Nano Stat State EXAMPLE' `
  'launch.jsonl' `
  'native-prototype/.runtime/session-EXAMPLE/prelaunch.json' `
  $candidatePin $snapshotPin $tracePin
```

- 清单和快照路径相对仓库，trace 路径相对 state。独立检查三份原件的摘要，复用启动路径预检两轮观察的目录身份，逐字核对快照中的规范路径及 `dev/ino/birthtimeNs`。同路径下换成同内容的新目录也拒绝。快照中的路径不用于选择读取对象。
- 要求快照开始 ≤ 快照结束 ≤ `launch-paths` 记录时间 ≤ 当前本机时间。允许同一毫秒，不证明先后顺序或时钟真实性。成功仅输出 `snapshot-trace-consistent / release: blocked`，保留采集和清理错误。它不证明日志真实、唯一一次启动、期间没有其他写入或实际加载了哪些模块，不代替策略 2 运行验收。

## 不是发布许可证

**源码回归 ≠ 发布验收。** 即使 `ok: true`，报告也始终明确 `release: "blocked"`：
保全旧桥仍不冒称为新源产物；新桥和新字体已有独立来源基线，但新桥 AOT 兼容性与 Rust/NativeAOT 完整分发许可仍待解决；
真实前台验收需要主人单独明确授权。不得把资源完整性通过解释成桥来源已证明、
许可义务全满足、用户体验验收完成或允许发布。

API 依据：Context7 查询 Bun 1.4.5，返回最近可用 1.4.2 文档（本机以 1.4.5 实测）：
[TypeScript](https://github.com/oven-sh/bun/blob/bun-v1.4.2/docs/guides/runtime/typescript.mdx)、
[原生测试](https://github.com/oven-sh/bun/blob/bun-v1.4.2/docs/test/writing-tests.mdx)、
[禁用生命周期](https://github.com/oven-sh/bun/blob/bun-v1.4.2/docs/pm/lifecycle.mdx)、
[锁文件](https://github.com/oven-sh/bun/blob/bun-v1.4.2/docs/pm/lockfile.mdx)。
独立目录检查参照 [Node.js 文件系统 API](https://github.com/nodejs/node/blob/main/doc/api/fs.md) 的 `lstat/readdir/realpath/Stats.nlink` 契约，实际在 Bun 1.4.5 执行兼容 API；这不引入 Node 产品运行依赖。严格 UTF-8 依据 [TextDecoder 构造参数](https://github.com/mdn/content/blob/main/files/en-us/web/api/textdecoder/textdecoder/index.md) 与 [decode 异常](https://github.com/mdn/content/blob/main/files/en-us/web/api/textdecoder/decode/index.md)：`fatal: true` 在坏编码时抛出 TypeError，而非替换成 U+FFFD。
