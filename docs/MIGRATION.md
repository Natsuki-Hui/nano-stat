# Rust + Slint 原生迁移与 Bun 开发工具链

## 已批准的范围（2026-12-12）

- 退出旧 Tauri/WebView 界面和旧发布链，保留历史及可恢复副本；并非把所有缺失文件都解释为主动删除。
- 原生主程序始终要求管理员启动，保留 `requireAdministrator` 与 PerMonitorV2；明确可能出现 UAC，不绕过权限或自动安装驱动。
- 基于现有 Rust、Slint、Win32 OSD 继续迁移；本轮不整体重写、不改名主目录、不拆 Workspace。
- Rust 负责产品与采集/持久化/生命周期；Slint 负责原生 UI；Bun 只负责开发依赖、TS 工具与任务编排。
- 不重新引入 WebView2；最终运行包不依赖 Bun、Node 或源码目录。继续复用 LHM NativeAOT 桥与固定 PresentMon，未承诺纯 Rust 重写桥。
- 不自动推送、公开发布、安装驱动、覆盖日常安装或执行未经同意的前台/物理输入。
- 拟交付：可回滚源码基线、开发工具链、绑定同一候选的验收证据、本地 x64 便携候选和回滚流程。正式安装器、签名和自动更新另行立项。

## 仓库外便携副本与正式验收门禁绑定方案审查（2026-12-17）

在检查点 `ab805c5fe0994ab48ecc5977a93d6915a9f7cd29` 上只读审查[仓库外便携副本与正式验收门禁的绑定方案](<EXTERNAL-COPY-BINDING.md>)。当前策略 2 的 [evidence.ts](<../tools/evidence.ts>)只认证仓库内 assembled 启动映像；[verify-portable.ts](<../tools/verify-portable.ts>)、[verify-prelaunch.ts](<../tools/verify-prelaunch.ts>)、[verify-launch-paths.ts](<../tools/verify-launch-paths.ts>)、[verify-launch-session.ts](<../tools/verify-launch-session.ts>)已能对仓库外副本产出 `content-verified` / `prelaunch-snapshot` / `path-binding-consistent` / `snapshot-trace-consistent`（均 `release: blocked`）预检证据，但不替代正式门禁。源码核对确认资源根只取显式绝对 `--resource-dir` 或 EXE 同级目录，状态目录只取显式绝对 `--state-dir` 或 `%LOCALAPPDATA%\NanoStatNativePrototype`，不回退 cwd/PATH；运行路径没有加载 Bun/Node/WebView2 的代码。

主人选择 **B** 后，策略 3 已在 [evidence.ts](<../tools/evidence.ts>)实现（`policyVersion: 3`、`launch.copyRoot` + `copyBinding.snapshot`；策略 2 行为不变，2/3 不交叉配对），[verify-portable.ts](<../tools/verify-portable.ts>)的载荷校验放行策略 3 候选；[evidence.test.ts](<../tools/tests/evidence.test.ts>)新增 9 个合成测试（1 通过 + 8 组反例）。实现修正了草案中“快照 stateRoot 等于 launch.stateDir”的假设：`verify-prelaunch.ts` 要求三个快照目录都在仓库外，因此门禁只绑定 `extractionRoot` 与 `workingDirectory` 的路径和 `dev/ino/birthtimeNs`，不声称快照证明了本轮 launch state 启动前为空。详见[实现记录](<EXTERNAL-COPY-BINDING.md#7-实现记录2026-12-17策略-3>)。

本轮未改 R98 候选原件，未运行产品/桥；`release` 仍为 `blocked`。

主人确认继续后，已在干净检查点 `1c8d724af76a9e2ce99f0fc0b3c45c8404e5b61c` 上经审阅复用 R98 payload 字节（`git diff --name-status 08a9c3c..1c8d724` 仅 `docs/` 与 `tools/` 13 项，无 `native-prototype/`、`native/app/`、`package.json`、`bun.lock` 改动），在**新目录**冻结 `policyVersion: 3` 候选 `native-prototype/.runtime/candidate-r107-policy3-1c8d724/run-01/`：`candidate.json` 136,297 bytes / SHA-256 `06135385295c5031aa990d5ad6942ac445dd224537ac8a931dd6ddd1ee9664c6`，`review.json` SHA-256 `7e28a7a60865646bcdd9c25277addf7281104a9b003066a166303060370d0273`；`source.inputs` 359 项，payload 220 文件 / 104,121,401 bytes；主程序仍为 `97dc21a2c44ff7fa43f801f0a0d53fc289040fef0acb666f73d587043e1a2b9f`；两份仓库外副本通过 `verifyPortable` 内容核验与 2 个反例控制。当前非管理员环境无法创建 symlink 夹具，完整 Bun 回归为 808 pass / 5 skip / 14 个 `EPERM` 夹具失败（与改动无关）；策略 3 专项 9 项全通过、`bun run typecheck` 与 `bun run verify:assets` 通过。`tools.powershell` 记录为当前系统 `7.6.11`（R98 为 `7.6.10`，其余构建工具一致），本轮未重新 cargo 构建。

随后按主人单独授权的受控运行，在 `native-prototype/.runtime/native-acceptance-20261217-r1/` 完成一次 `policyVersion: 3` 仓库外副本启动：先记录 `prelaunch.json` 启动前快照（817 bytes，SHA-256 `7058428e95210c1e0479a7d9811537945b99ee4a794620a8de9a180dc8b51411`），再以管理员启动副本 PID `34324`、参数 `--auto-close 45`；trace 48 行 / 42,000 bytes / SHA-256 `b687e7e249c4ca1aeafec7c87ee3ad62bbbccb261f34b1ba7198bf1dc882dffd`，含 `launch-paths`、`collector-start`、45 条真实 `sample`、`collector-stop`（`result=null`、`cleanup_error=null`），退出后无产品/桥/PresentMon 残留；旧 `nanostat-native.exe`（PID 8008）经主人指示结束后其残留 ETW 会话由新候选启动时自动回收。该次为 `--auto-close` 诊断启动，不是托盘退出；`primary/state` 未产生设置文件，未执行 17 项正式验收，也未生成通过报告或进行打包/发布。**本次文档提交会移动 HEAD**，所以该 run-01 trace 只作为过程实测证据，不直接作为之后 revision 的正式门禁报告；正式验收/门禁/许可仍待后续。

## .NET 10 宿主模板补充材料（2026-12-13）

已从 NuGet 官方源取得 Microsoft.NETCore.App.Host.win-x64 10.0.16，归档中的 160,768 字节模板与本机构建输入完全一致。[宿主材料记录](<../native-prototype/licenses/net10-hostpack/REVIEW.json>)绑定独立取得的 nuspec、MIT 正文和第三方通知。后两份与同版本运行时包原件逐字节相同；不据此推定通知适用范围相同。

[分发报告](<BRIDGE-NET10-DISTRIBUTION.md>)区分模板和生成后的程序。此次补充不是 8 个已部署包的主正文，不改原库存的 29 条记录。未验签、重放生成过程、运行或安装，发行仍被阻止。

## .NET 10 隔离桥八个依赖包上游溯源（2026-12-13）

[上游来源审阅记录](<../native-prototype/licenses/net10-dependencies/REVIEW.json>)将封存 inventory 所列 8 个精确 nupkg 版本（10 个部署资产）与 nuspec 元数据、固定仓库提交、Git blob、部署 DLL 以及实际嵌入资源相连。9 份原样、去重的上游许可/通知原文共 421,694 字节。7 个包的源代码仓库提交已由归档 repository 元数据确定；其中包 DLL 的 `ProductVersion` 后缀与该提交一致，但不代表重建验证或源码交付验收。GitHub 报告六个固定提交中一份为 `valid`、五份为 `unsigned`，因此提交内容锚定不能替代作者身份认证。原来的 29 条阻塞记录不变，发行仍阻止。

## Mono.Posix.NETStandard 来源增补（2026-12-14）

[专项记录](<../native-prototype/licenses/net10-dependencies/MONO-REVIEW.json>)已把该包精确 NuGet 归档、成功的仓库签名校验、Mono 5.8.0.127 源码 tag 与 XamarinComponents 打包 recipe 连起来；recipe 给出 Windows helper Jenkins build 46 和 Docker image digest。Nuspec 的 21 个 DLL 映射均与官方归档成员对应；固定补丁对两个 P/Invoke 参数的 In/Out 变化与三份同源映射 DLL 的元数据相符。三者整个文件 hash 不同，PE 节和 managed metadata 相同，差异在 PE checksum 和 Authenticode 证书表；实际 build/any 中间文件未取得，故不声称二进制匹配。先前把 helper COFF 时间误写为 tag 日期，现已改为分别记录：Mono commit committer 时间 `2018-02-08T21:31:22Z`，两个 helper 时间戳 `2018-02-09T02:42:37Z` / `2018-02-09T02:57:31Z`。仍缺 NuGet 发布版本与 recipe revision 的确切绑定、Jenkins 构件来源证明、组件许可/通知适用判定。29 项库存未改，发行保持 blocked；本轮未运行桥或产品。

- 四个第三方 MPL 包在对应提交找到 MPL-2.0 原文；LHM 提交内的 12 个 PawnIo 模块各自匹配上游 blob，且第三方通知含 PawnIO.Modules 的 LGPL-2.1 正文。并非因此厘清模块来源、适用范围或发行条件。
- PCI 数据库上游头列 GPL-2.0-or-later 或三条款 BSD；USB 数据库解压后经 CRLF→LF 正规化才匹配固定上游 Git blob。没有为 PCI 选定许可证，也没有由数据库包的 MPL 表达式推定权利。
- Mono 三个已部署二进制已有 NuGet 归档、固定 Mono 源码/打包配方和补丁/元数据比对线索；共同源映射的三个托管 DLL 经过独立 PE/签名比对，但未获得 recipe 的 build/any 中间字节，发布包与该配方的绑定、Jenkins native helper 构件取证及组件许可映射仍未完成。旧 URL 重定向和托管 DLL 私有字段名都不能独立闭合来源，详见本节及[专项审阅](<../native-prototype/licenses/net10-dependencies/MONO-REVIEW.json>)。
- 三个微软包各有 MIT 声明，并绑定各自精确 `dotnet/dotnet` 提交；提交中可核验仓库根和 `src/runtime` 的 MIT/第三方原文。六项 FxResources/ILLink 资源现已按固定提交源码重建并逐项核对；通知适用范围仍待审，见[资源增补记录](<../native-prototype/licenses/net10-dependencies/MS-RESOURCES.json>)。

本次只采集、校验和记录原文，未运行桥或产品、未改候选/锁/封存清单、未选许可、未安装驱动或运行时、未打包或推送。

## .NET 10 隔离桥分发来源复核（2026-12-13）

[分发来源与许可待审项](<BRIDGE-NET10-DISTRIBUTION.md>)覆盖 203 个文件、85,658,223 字节。187 个运行时包文件和 9 个包的 11 个文件与精确归档成员一致；项目 DLL 和其余 4 个生成输出与构建目录一致，未重放生成过程。FileSystem.AccessControl 5.0.0 有 runtime 候选，但实际发布的 DLL 来自运行时包。

- [独立复核](<../native-prototype/.runtime/r21-net10-distribution-review-20261213-1954/independent-review.json>)发现封存摘要错误：20 项嵌入资源中 LHM 占 12 项，DiskInfoToolkit 占 2 项，三个微软程序集各占 2 项。逐行库存正确，未改封存原件。
- [材料核验](<../native-prototype/.runtime/r21-net10-distribution-review-20261213-1954/distribution-verification.json>)覆盖 90 条引用、65 份去重原件。8 个已部署包的精确归档中未见主许可正文；宿主材料、对应源码、资源来源与通知仍待审。29 条记录不是法律缺陷数，也不与 Rust 的 97 条相加。
- 本轮只复核材料并记录结果。未执行产品、桥或测试，未修改默认项目、锁、候选或日常安装，未选择许可、生成发行 ZIP 或推送。**发行仍被阻止。**

## .NET10 LTS 新隔离桥候选构建（2026-12-13）

按[追加授权](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/owner-runtime-choice.json>)，在干净检查点 `983c73a34be26d6623a86a5a0aa01b592ed23359` 上完成[全新.NET10候选](<BRIDGE-NET10-CANDIDATE.md>)：仅源码副本/profile/独立锁/构建与静态核验，不修改产品默认，也不构成运行或发行授权。下方“.NET10尚未构建”是R19确认当时的历史状态。

- 原3C#源及项目复制字节不变，无兼容补丁；以CLI一致覆盖net10.0 / Release / win-x64 / SelfContained=true / RuntimeFrameworkVersion10.0.16，AOT/trim/singlefile均false。SDK10.0.405；新目录独立生成锁→全新obj locked restore→publish --no-restore均exit0，0警告/0错误。实际runtimeconfig/deps均证明.NET10/10.0.16；未安装系统运行时。
- [新锁](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/src/packages.lock.json>)14,198 bytes / SHA `515287F65DE52AB682E31D3839DE077AE0A796C898B661231B20F78F3BF924E5`保持稳定。46个共同target包项版本/contentHash不变；按LHM0.9.6的net10组，每target新增FileSystem.AccessControl5.0.0、移除Threading.AccessControl10.0.3。实际LHM运行资产为runtimes/win-x64/lib/net10.0，不把同包hash当运行语义等价。
- [完整203文件](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload.json>)85,658,223 bytes；排PDB仅统计202/85,621,471。相对.NET8对照增加4文件/6,431,140 bytes；[规范载荷身份](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload-identity.txt>)SHA `C4DB44314ED471138CF2B7A633F2E2F8C4EFD02EF9C683D4575BC6F3E80099F5`，不是ZIP hash。
- [根代理核验](<../native-prototype/.runtime/r20-net10-review-20261213-1848/candidate-verification.json>)重算全集、CSV五字段/静态版本/null、542项证据索引、源/锁/实际框架/RID资产；独立reviewer终态审计通过（task-19）。[原输入核验](<../native-prototype/.runtime/r20-net10-review-20261213-1848/old-inputs-verification.json>)确认313个非修改tracked文件、402旧载荷文件、原Rust686文件库存与当前Native EXE不变。根核验器最初argv/资产路径假设错误保留两日志，修正后exit0，非候选构建失败。
- [当前支持记录](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/runtime-support-review.json>)列10.0.16 Active LTS至2028-11-14；不把可变官方表、编译通过或较新的TFM当作验签、安全全面审计、第三方运行/硬件或法律认证。原Rust库存97/73不是.NET10新桥完整专属分发闭包。
- 未运行产品/桥/help/debug/smoke或测试，未认证硬件/清理/部署/Native/UI/游戏/ETW/混合DPI，未改原项目/锁/旧产物/日常安装、选择许可、生成发行ZIP或推送；R17的217/640/51仍为历史，不背书本轮.NET10。整体目标继续，release blocked。

## JIT 新隔离桥候选构建与支持风险（2026-12-13）

按主人确认的B路线，在干净源码检查点 `10cd22dc4ec7ec5d7f4fb5d636a1f3fa86a2701f` 上完成[新的独占JIT桥候选](<BRIDGE-JIT-CANDIDATE.md>)；这是桥的构建/静态核验，不是已经集成或验收的完整Native便携应用。报告检查点 `3ef75c169d5868384014ce01d355ce9d6684690c` 保存后，主人另经[明确确认](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/owner-runtime-choice.json>)批准仅在新候选副本中评审并迁移.NET10 LTS、建立独立锁与隔离构建；必要最小兼容调整不得改采集语义。原产品项目/源/锁、所有旧产物和日常安装保持不动，运行、安装、许可选择和发行仍未授权；新.NET10候选尚未构建。

- 新目录中 `restore --locked-mode` / `publish --no-restore` 均exit0，0警告/0错误；SDK10.0.405，profile关闭AOT/trim/singlefile、显式self-contained/win-x64及RuntimeFrameworkVersion8.0.34。[原项目](<../native/app/lhm-bridge/lhm-bridge.csproj>)仍AOT=true，[产品锁](<../native/app/lhm-bridge/packages.lock.json>)与[独立候选锁](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/src/packages.lock.json>)原字节不变；实际runtimeconfig包含Microsoft.NETCore.App8.0.34，未安装系统运行时。
- [完整199文件清单](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-payload.json>)为79,227,083 bytes，排PDB198文件/79,191,615 bytes；[规范载荷身份](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-payload-identity.txt>)SHA `237DBCD3D8F4F694644CE39A141E1E6310539E5195F2B321A3A6524E081E3DCE`，不是ZIP hash。与旧JIT集合相同、196项hash相同，只EXE/DLL/PDB变化，PDB少4bytes；不宣称完整差异因果或无缓存复现。
- [根代理全量核验](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/candidate-verification.json>)与独立reviewer核对完整payload、manifest、规范身份、504项证据索引和CSV；[旧输入后验](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/baseline-post-build-verification.json>)确认312个非本轮修改tracked文件、旧JIT199/AOT4、当前Native EXE `3F59A651E44E8DBBC003467A3D5B8EFDC8969122C7E4EC9072C13E55A1088D8F` 与原许可库存 `0C7788ED62C7DA32660A15C4CCD133C9853E190532F82F7CA60904C7C9A8F594` 未变。首次静态CSV导出exit1及不完整文件保留，续证据exit0，非构建失败，未重构建或执行产物。
- [官方支持表](https://raw.githubusercontent.com/dotnet/core/main/release-notes/README.md)标.NET8（最新8.0.34）已EOL，支持截止2026-11-10；本次2026-12-13构建只保留受控对照，不当受支持发行版本。建议单独评审.NET10 LTS的新候选框架/锁/兼容性，不自动升级默认、依赖或覆盖旧候选。技术构建通过不解除生命周期、许可或真实验收门禁；Native库存97/73不是JIT完整专属许可闭包。
- 未运行任何新产品/桥/测试，旧单次JIT授权不适用；未验证硬件/WMI/IPMI、消费者/UI/OSD/游戏/ETW、清理、混合DPI或独立部署。未改默认/原锁/旧资源，未安装驱动/系统运行时、切换日常版本、选择许可、生成发行ZIP或推送。整体目标继续，release仍blocked。

## 桥接候选路线与精确许可审阅（2026-12-13）

以检查点 `713631bcbcb950da174d1bb95a16580cf0cdd27f` 为基点，只读整理[下一步决策](<NATIVE-NEXT-DECISIONS.md>)；不自动改变已批准的 AOT 默认路线、choices 或运行权限。资料检查点 `21d4830ae52877bcd557fa206d36acf6007eef4a` 保存后，主人通过[明确确认](<../native-prototype/.runtime/r18-decisions-20261213-1128/owner-choice.json>)选择 **B：JIT 新隔离候选**，仅授权后续新独占目录中的源码准备/隔离构建；不更改产品默认项目/原锁，不运行产品/桥、不覆盖旧资源或日常安装、不安装驱动/系统运行时、不选择许可证或批准发行。下方“等待选择”与原核验记录保留为确认前历史，新候选尚未构建。

- [桥接对照复核](<BRIDGE-NEXT-CHOICE.md>)确认当前五输入与旧同源构建一致，JIT 199文件和最终 AOT 四文件当前 bytes/hash 不变。排PDB为 JIT 198文件/79,191,615 bytes 对旧 AOT 3文件/11,101,992 bytes（7.1331×）；旧一次约25秒EOF退出0的JIT观察不证明资源释放或完整兼容性，授权已消费。A保留AOT隔离修补与B建立JIT新隔离候选均等待主人选择，不修改日常安装或原资源。
- [67包人类清单](<LICENSE-CHOICE-REVIEW.md>)和[无损机器清单](<../native-prototype/licenses/review-inputs/CHOICE-REVIEW.json>)保留全部原组件/157旧choices映射、127原生与70补充记录；10个原表达式组，67包原选择仍为null且无choices映射项。纯MIT/Apache两组56包中的47包仅有同原生记录的固定短语/copyright信号，9包无原生记录且有未审补充；不是完整正文/适用/归属或批量安全选择证明，另11包的其它表达式/AND条件不能被合并。
- [本轮核验](<../native-prototype/.runtime/r18-decisions-20261213-1128/verification.json>)保全308个非修改tracked文件、当前主程序与R17库存；机器清单精确LF属性与独立检出保持原字节。最新EXE `3F59A651E44E8DBBC003467A3D5B8EFDC8969122C7E4EC9072C13E55A1088D8F`、库存 `0C7788ED62C7DA32660A15C4CCD133C9853E190532F82F7CA60904C7C9A8F594`、322构建上界/97阻塞/73组件均未变。本轮没有新编译/测试；下节217/640/51是R17历史回归。
- 本增量只保存审阅材料，不运行产品/桥/硬件/UI/游戏/ETW，不生成发行ZIP、安装、改驱动、切换日常版本或推送。AOT、完整许可与真实验收仍未放行，整体目标继续。

## 路径记录与文件系统身份精度（2026-12-13）

在检查点 `2dbead61f198352a2e15e3abc8d4b43d0f2b28c4` 上继续收紧 [路径观察模块](<../native-prototype/src/launch_paths.rs>)与两处路径绑定；不改变原绑定位置、schema/policy2、产品启动模式或权限。

- 观察模块以 `to_str()` 判定能否无损表示路径；无效 Unicode 请求不再 canonicalize，记录 null/error；无效 canonical 保留有效请求。合法中文、emoji、组合字符和字面 U+FFFD 不被误判。本模块的处理不等于整个 GUI/CLI 支持任意非 Unicode 参数；未实际启动产品。
- 在 canonical/ASCII 拼写约束之外增加当前文件系统身份核对，采用 `lstat({ bigint: true })` 的精确 dev/ino，初末重复绑定；新预检内部快照使用十进制字符串保留元数据精度。身份未知、类型错误、不同身份或漂移均保守拒绝，不声称所有文件系统、恶意并发或真实进程身份已经认证。Windows 大小写敏感目录未启用/实测，相关元数据边界由纯夹具验证。
- 补充内部 stamp 的运行时校验后才转十进制字符串：dev/ino 必须是正 bigint，birthtimeNs/size 非负，mtimeNs/ctimeNs 是 bigint 并允许合法负 epoch。原先仅 `String()` 的防御缺口由纯反例覆盖；没有 Number→BigInt 回退，也未把它说成实际文件系统事故。
- [原生回归](<../native-prototype/.runtime/r17-path-identity-20261213-1044/cargo-test.log>) **217 passed / 0 failed / 3 ignored**（189+12+5+11），locked/offline release build 与 Windows scoped metadata 成功；[全工具回归](<../native-prototype/.runtime/r17-path-identity-20261213-1044/bun-test.log>) **640 passed / 1 skipped / 0 failed，1379 assertions**，[typecheck](<../native-prototype/.runtime/r17-path-identity-20261213-1044/bun-typecheck.log>)通过，[资源检查](<../native-prototype/.runtime/r17-path-identity-20261213-1044/assets.json>) 51 项通过但 release blocked。唯一 Bun skip 仍是默认 Windows 临时目录无法构造同名大小写冲突；三个原生窗口/性能 ignored 未启用。
- [新原生产物](<../native-prototype/.runtime/r17-path-identity-20261213-1044/native-inputs-post.json>)为 **17,308,672 bytes / SHA-256 `3F59A651E44E8DBBC003467A3D5B8EFDC8969122C7E4EC9072C13E55A1088D8F` / 1.5.0.0**；[PE 清单](<../native-prototype/.runtime/r17-path-identity-20261213-1044/embedded.manifest>)保留 requireAdministrator、uiAccess=false、PerMonitorV2、UTF-8、longPathAware。旧 [产物与源码快照](<../native-prototype/.runtime/r17-path-identity-20261213-1044/source-inputs.json>)与 [独立源 tar](<../native-prototype/.runtime/r17-path-identity-20261213-1044/prechange-source.tar>)均保留；[完整核验](<../native-prototype/.runtime/r17-path-identity-20261213-1044/verification.json>)确认 301 原输入及 6 项已测试代码稳定，属于 dirty-tree 回归，不是冻结、同期捕获或无缓存可复现证明。
- 初次许可调用因 [相对 supplement-root](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-write.log>)被严格 CLI 拒绝（exit 2）；只修正为绝对根、保留失败现场，未改生成器或放宽门禁。[恢复 write/check](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-exit-codes-final.json>)均 exit 1=review blocked。新 [库存清单](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/SOURCES.json>) SHA-256 `0C7788ED62C7DA32660A15C4CCD133C9853E190532F82F7CA60904C7C9A8F594` 绑定当前 EXE/JSONL/metadata/锁及既有 choices/supplement；仍是 **322 构建组件上界 / 97 阻塞 / 73 组件**，67 OR 未决+15 外部正文+15 范围归属待审。两份各 685 显式文件+清单=686 的闭包全核；正文、选择和阻塞不变，7 个组件 artifact 顺序变化但多重集一致，旧库存不被覆盖。
- 未运行产品/桥/硬件/UI/游戏/ETW、生成发行包、安装或推送。AOT、许可及真实验收仍未放行；上述代码和内容核验不能填作运行 passed。

## 普通 GUI 启动路径记录与关联预检（2026-12-13）

在检查点 `c7de5194689940e397277798998e46cb72e041be` 上补普通 GUI 的 opt-in [启动路径记录](<../native-prototype/src/launch_paths.rs>)与 [只读关联预检](<../tools/verify-launch-paths.ts>)；现有 collector-start 只有 PID，不能替代实际 EXE/resource/state/cwd 路径。完整调用边界见 [工具说明](<../tools/README.md>)与 [portable-isolation 合同](<NATIVE-ACCEPTANCE.md#L303>)。

- 仅 `--trace` 启用时在窗口/采集前记录路径请求值、真实 canonical 值/错误、PID 和时间；未知目录保留 null/error，观察模块不创建状态目录；原 trace 初始化仍创建显式 trace 的父目录并 CreateNew 写记录，因此不是更早 state 空/不存在的证明。诊断模式不变；未启用 trace 时不增加这项路径观测或文件写入。
- 预检只关联完整记录与当前独立 payload/指定 state/实际 trace 文件，拒绝链接、重定向、未知与漂移；成功为 `path-binding-consistent / release: blocked`。不认证记录、进程/模块、加载字节、动作、状态隔离或清理真实性，不放宽当前策略 2 的仓库内映像绑定。
- 真实 Windows `K` 与 `K` 可是不同目录/映像，但旧全 Unicode 转小写比较会错配；两处都用文本假 EXE 夹具复现错误通过；新预检夹具只有普通 repo 目录、不验证 Git，完整同候选门禁另以真 Git 夹具验证 source clean、闭包和隔离。两处只收紧为 ASCII 大小写折叠、非 ASCII canonical 更严格匹配；保留 schema1/policy2、原仓库内绑定和权限，不假称 NTFS 全 Unicode 等价。
- [原生回归](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/cargo-test.log>) **212 passed / 0 failed / 3 ignored**（主 189、adapter 12、resources 5、路径 6）；locked/offline release build 成功。[全工具回归](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/bun-test.log>) **559 passed / 1 skipped / 0 failed，1126 assertions**，[类型检查](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/bun-typecheck.log>)通过，[资源检查](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/assets.json>) 51 项通过但 release blocked；唯一 Bun skip 仍是默认 Windows 临时目录不能构造同名大小写冲突。未启用三个真实窗口/性能 ignored 用例。
- 新 [原生产物与四项源码](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/native-inputs-post.json>)绑定 EXE **17,303,552 bytes / SHA-256 `77960D09F620CB30668FE1BA4420F1384F28139205D48DEED5A4BA675FE60447` / 1.5.0.0**；[PE 清单](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/embedded.manifest>)保留 requireAdministrator、uiAccess=false、PerMonitorV2、UTF-8、longPathAware。首次未收窄的 [离线 metadata](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/cargo-metadata.stderr.log>)因未缓存 arc-swap 1.9.5 失败，并非 test/build 失败；以实际 host `x86_64-pc-windows-msvc` 收窄后成功，原失败现场保留且未联网补依赖。Cargo artifacts 可来自缓存，不声称无缓存重建或可复现。
- [当前库存](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/license-bundle/SOURCES.json>)已重新绑定本轮 JSONL、Windows metadata、锁、现有 choices/supplement 与新 EXE，清单 SHA-256 `2F853672EECD3C581DCCABAC2C1C6F0ADCC334AEC99D9199F60BCE0979F6A8D4`；[write/check](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/license-exit-codes.json>)均 exit 1=blocked，不是输入错误。仍是 **322 构建组件上界 / 97 阻塞 / 73 组件**：67 OR 未决、15 外部正文待审、15 范围/归属待审；685 显式库存文件加清单共 686，正文/选择/阻塞不变，4 个组件的 artifact 顺序变化但多重集一致。旧库存逐文件未改，旧 EXE 不冒充新结果。
- [完整核验](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/verification.json>)确认 298 原输入、9 项已测试源码、两份库存闭包与当前 EXE；这是 dirty-tree 回归与内容核验，不是冻结候选，也不证明输入同期捕获或真实启动。真实 GUI/游戏/混合 DPI/最终副本运行及 AOT、许可仍未放行。
- 旧开发 EXE 已留 [独立备份](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/prechange-nanostat-native-prototype.exe>)；最初 [输入快照](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/source-inputs.json>)记录 300 个非初始白名单的 tracked 文件。已实证错配后 [新增门禁修复范围](<../native-prototype/.runtime/r16-launch-paths-20261213-0946/extended-write-scope.json>)保留原快照并追加两个既有门禁文件，剩余 298 个原文件应保持不变；这是编辑开始后的保全/核验，不是冻结候选或复现证明。未运行产品/桥/硬件/UI/游戏/ETW、生成发行 ZIP、安装、改驱动或推送。

## 便携独立解压内容预检（2026-12-13）

在本地检查点 `08e97087980da6d01fb9c99da8ad9e47a824d6a8` 上新增 [只读内容校验](<../tools/verify-portable.ts>)及 [合成反例](<../tools/tests/portable.test.ts>)，不修改产品、默认桥模式、打包入口或现有证据策略。调用形状和边界见 [工具说明](<../tools/README.md>)与 [portable-isolation 合同](<NATIVE-ACCEPTANCE.md#L303>)。

- 对候选原字节 SHA-256 与仓库外规范独立目录作 payload suffix 映射，严格验证文件集合/bytes/hash、必需许可与固定桥/PresentMon 布局，拒绝链接、硬链接、开发运行时与未列目录/文件；重复检查检测偶然漂移。成功仅为 `content-verified / release: blocked`，保留实际 `extractionRoot`，不是 Git/构建、ZIP 来源、真实解压动作或运行验收。
- 独立审查确认当前策略 2 把实际映像/resourceRoot 的 canonical 路径固定在仓库内 assembled；新预检不修复真正独立仓库外副本的运行绑定。最终路径的真实运行证据仍需另行设计/审阅与授权；不得放宽 samePath、使用源码链接别名或填写虚假报告绕过。
- [本轮全工具回归](<../native-prototype/.runtime/r15-portable-content-20261213-0917/bun-test.log>)为 **291 passed / 1 skipped / 0 failed，541 assertions**；其中新内容校验 143 passed / 1 skipped，唯一 skip 是 Windows 默认不区分大小写的临时目录无法创建同名大小写冲突。真实 symlink/junction、payload/candidate hardlink、两遍期间根替换及 bytes/hash/文件集合漂移均实际执行；未将权限失败计作 pass。[类型检查](<../native-prototype/.runtime/r15-portable-content-20261213-0917/bun-typecheck.log>)通过，[资源检查](<../native-prototype/.runtime/r15-portable-content-20261213-0917/assets.json>)通过但 release blocked；[原输入核验](<../native-prototype/.runtime/r15-portable-content-20261213-0917/post-regression-inputs.json>)确认原 301 个 tracked 文件与历史 EXE 未变，这是内容核验，不是新的原生构建或冻结证明。
- 本增量不运行主程序/桥/硬件/UI/游戏/ETW，不生成项目 ZIP、安装、改驱动或推送。当前许可仍是此前快照的 **97 条阻塞 / 73 个组件**，默认 AOT 兼容性及真实验收未放行；历史原生 205/0/3 ignored 不冒充本轮新结果。

## NVML / rspolib 来源补充与当前许可阻塞（2026-12-13）

本轮在此前 OpenGL/Lyon review-only 输入上新增 NVML 两个精确包与 rspolib 一个精确包的固定 commit 原文和源包对照，不动原有 choice、不自动选许可。完整边界见 [NVML/Rspolib 材料报告](<RUST-NVML-RSPOLIB-MATERIALS.md>)和 [当前许可库存第 13 节](<RUST-LICENSE-BASELINE.md#L356>)。

- 缓存 `.crate` 哈希均匹配 Cargo.lock；113 个归档普通成员逐字节等于 registry 展开树。12 个固定上游文件与归档作精确或换行规范化比较；NVML manifests 原字节 CRLF/LF 不同但 TOML/统一换行内容相等，rspolib 原始 manifest bytes 一致。不宣称整个 crates.io 包与 Git commit 全树等价。
- 新隔离 supplement 为 15 个包/100 条引用/71 个去重文件，哈希 `6E0BB2CC85609F849ECD6285A7A0C759243C4EAF37B58E52550541B0663ED53E`；write/check 均按预期 blocked。当前许可库存 322 构建组件上界、**97 条阻塞 / 73 个组件**：67 OR 未决、15 外部正文待审、15 适用范围/归属待审；缺正文候选数为 0，但外部材料不等于法律/发行许可。
- NVML sys 根正文适用仍未知，NVIDIA header 与 wrapper 中复制 NVIDIA 文档的来源义务仍待审；rspolib Polib 移植与 Django 标记 fixture 仍待审。未运行产品/桥/硬件，未重建 Cargo、改 choices、安装或推送。

## 固定 OpenGL / Lyon 来源与许可库存增量（2026-12-13）

本轮只把此前已保存的固定上游材料接入许可收集器的**新、隔离、review-only**输入/快照；不运行产品或扩大此前单次 JIT 桥授权。来源细节见 [OpenGL / Lyon 材料审阅](<RUST-GL-LYON-MATERIALS.md>)、[最终核验清单](<../native-prototype/licenses/upstream-rust-gl-lyon/FINAL-VERIFICATION.json>)与[补充输入](<../native-prototype/licenses/review-inputs/RUST-REVIEW-SUPPLEMENT.json>)。

- 新清单绑定 12 个精确 package ID：既有六包 25 个引用仅加 `upstream-rust/` 路径前缀，新六包 41 个按包引用；合计 66 个引用、50 个路径去重原文。新六包的 lock checksum、local crate manifest hash 与已保存 SOURCES 一致。清单 SHA-256 `4C6A4CAB92A1786F368E7D29705DA996E6EB9A53C1EB2D1CE3B577D692E782AC`，36483 bytes；前一版清单保留于隔离运行目录，SHA `FCB747F4684D15C5F507D11AE60B3ED488A344BA2AADC4B0878FFB4D02E196B8`。
- 该清单不是完整上游树快照：supplement root 不递归扫描，仅绑定明确列出的文件；仍有 11 份材料未进入 v1 bundle（10 个不同 commit 的子模块原文，以及一个同属 `khronos_api` package commit 但 URL host/query 不符合固定 `raw.githubusercontent.com/<commit>/<path>` 白名单的 Git tree API 响应）。它们仍在独立来源材料目录/报告里。v1 接入不能把不同子模块伪装成包主提交，也不把未归档材料视为豁免。
- 新审阅说明区分 gl-rs 的 Apache 根候选、Lyon 完整 MIT 与短 Apache notice、README 的 MPL 提及、Khronos/ANGLE/WebGL 子模块与 Lyon 派生代码。未人工核准适用范围/完整归属、实际生成或链接保留内容；未作任何 OR 选择。
- 新许可快照仍为 **322 构建组件上界、579 份原生 Cargo 文本**，bundle 含 651 个显式文件，另有 SOURCES.json 自身（总 652 文件）。阻塞变为 **94 条 / 73 个组件**：67 OR 未决、12 外部正文待人工审、12 适用范围/归属待人工审、3 个原生正文缺失（nvml-wrapper-sys 0.8.0、nvml-wrapper 0.10.0、rspolib 0.1.2）。增加的阻塞是审阅要求被显式登记，不能解释成许可倒退或发行放行。
- 收集器 79 项纯合成测试通过；新快照 write/check 均按预期 exit 1（blocked），并另经离线逐文件 hash、旧清单/输入不变、bundle 闭包及错误 commit/hash 负例核对。详见[许可基线第 12 节](<RUST-LICENSE-BASELINE.md#L343>)和隔离 [review bundle](<../native-prototype/.runtime/r13-review-20261213-0051/bundle-final/SOURCES.json>)。旧 bundle 不覆盖。
- 未重建产品；重用了 2026-12-12 22:24 已记录的 build JSONL/metadata/Cargo.lock/EXE/choices，故这是同一源码构建证据上的新许可审阅快照，不是新的编译或产品验收。未运行 UI/硬件/游戏/ETW，未创建便携 ZIP、安装、改驱动、切换日常版本或推送。

## 当前源码回归与许可快照（2026-12-12 22:24）

以干净提交 `5ccd8f533792cb5f185a0434adf0c84a007401a9`（`migration/native-bun`）为目标，重新执行锁定离线原生回归、release 构建、Bun 类型检查/工具测试/资源检查，并针对新 EXE 重建 Rust 许可库存快照。以下均为源码回归，不是冻结发行候选。

- **原生**：`cargo test --release --locked --offline` 得到 **205 passed / 0 failed / 3 ignored**（主测试 188、适配器 12、资源 5），release build 成功。三项 ignored 为 PresentMon/OSD 性能测试与创建自有 HWND 的无输入 smoke。见 [测试日志](<../native-prototype/.runtime/final-regression-20261212-2225/cargo-test.log>)、[构建输出](<../native-prototype/.runtime/final-regression-20261212-2225/cargo-build.stderr.log>)。
- **Bun**：**148 passed / 0 failed / 247 expect() calls**，typecheck 成功，资源 **51/51**。见 [工具测试](<../native-prototype/.runtime/final-regression-20261212-2225/bun-test.log>)、[类型检查](<../native-prototype/.runtime/final-regression-20261212-2225/bun-typecheck.log>)、[资源清单](<../native-prototype/.runtime/final-regression-20261212-2225/assets.json>)。资源的 `ok=true` 只代表只读检查，`release` 仍为 **blocked**。
- **EXE**：17,304,064 bytes，SHA-256 `5B1608358F0015A35DA19A599CF58ACC9CD4E041EA4952FA68B70437474001D8`，File/ProductVersion 1.5.0.0。见 [产物身份](<../native-prototype/.runtime/final-regression-20261212-2225/summary.json>)；[重新提取的 PE manifest](<../native-prototype/.runtime/final-regression-20261212-2225/embedded.manifest>)确认 `requireAdministrator`、`uiAccess=false`、`PerMonitorV2` 与 `longPathAware=true`。
- **输入核验**：[构建后 220 个 tracked 文件](<../native-prototype/.runtime/final-regression-20261212-2225/current-inputs-post.json>)与该 HEAD 的 Git blob 一致、无隐藏 index flags。对比 13:50 旧编译输入，仅 `native-prototype/build-support.rs` 因后来新增回放测试入口而不同；[核验说明](<../native-prototype/.runtime/final-regression-20261212-2225/input-verification.json>)明确这是构建后对干净 HEAD 的核对，不是新一轮构建前后逐字节快照。旧证据不覆盖，也不假称输入从未改变。
- **许可**：[本轮独立快照](<../native-prototype/.runtime/final-regression-20261212-2225/license-bundle/SOURCES.json>)绑定本轮 JSONL/metadata/lock/EXE，仍为 322 个构建组件上界、579 份 Cargo 文本、25 份 supplemental 副本，**88 条阻塞 / 73 个组件**（9 缺正文候选、6 外部正文待审、6 适用/归属待审、67 OR 未决）。新旧 package 身份、原生正文/选择、supplement 路径及 blockers 一致；全清单差异还包括少量 build artifact 顺序重排（多重集一致）。write/check exit 1 是预期 blocked，不是输入错误或发行放行。见 [逐文件核验](<../native-prototype/.runtime/final-regression-20261212-2225/license-verification.json>)与 [许可库存第 11 节](<RUST-LICENSE-BASELINE.md#L334>)。
- **本轮未做**：主程序/新桥启动、真实硬件/UI/游戏/ETW/混合 DPI 验收、便携 ZIP、安装/切换日常版本与推送。此前获准的单次 JIT 桥观测见 [独立报告](<BRIDGE-JIT-RUNTIME.md>)，不能扩大为本轮或全部候选验收通过。旧 AOT 兼容性与完整分发许可仍阻断发行。

## 新桥、字体与最终回归增量（2026-12-12 13:50）

已选择建立**独立新桥**及**可复现新字体**，不再把恢复旧源说成保全二进制的复现。原源码回归检查点 `7cde6d9eeaa0205fc9fa52f6aa09df184837199a` 继续保留；以下增量尚不是冻结发行候选。

- **主程序**：[最终 locked/offline release 回归](<../native-prototype/.runtime/new-baselines-final-20261212-1350/cargo-test.log>)为 **202 passed / 0 failed / 3 ignored**（主程序 185、适配器 12、资源 5）；release build/metadata 成功。[87 项编译输入](<../native-prototype/.runtime/new-baselines-final-20261212-1350/compile-inputs.json>)前后无漂移。[本轮 EXE 记录](<../native-prototype/.runtime/new-baselines-final-20261212-1350/baseline.json>)为 17,304,064 bytes，SHA-256 `075283530F9FA0A22250DB44D56E3DA243A5D95C03C31898FA532663045C25BC`；[重新提取的 PE 清单](<../native-prototype/.runtime/new-baselines-final-20261212-1350/embedded.manifest>)确认 1.5.0.0、requireAdministrator、PerMonitorV2。
- **新桥**：[38 项纯测试和隔离 AOT 构建](<../native/app/lhm-bridge/BASELINE-VALIDATION.md>)完成；v1 协议、保守 iGPU 功率、15 秒重试、EOF 协作关闭。Rust 区分通信 60 秒与遥测 3 秒，独立 stderr，重启/全空数据不会提前清除驱动缺失。强杀不保证 managed finally。新 EXE 留在独占诊断目录，未执行、未替换平铺保全桥；**28 个 AOT 诊断和 9 个必抛点仍阻断运行兼容性结论**。
- **字体**：[新可复现基线](<FONT-BASELINE.md>)保留精确上游/工具/字符集及完整 Adobe/Source 归属，独立重建逐字节相同；root [14 项复测](<../native-prototype/.runtime/new-baselines-final-20261212-1350/font-tests.log>)通过。正式 OSD 系统字体策略未变。字体校验首次因遗漏 UTF-8 环境而输出失败，按已有文档前提重跑成功，失败证据保留。
- **工具**：[Bun 回归](<../native-prototype/.runtime/new-tooling-final-20261212-1348/bun-test.log>) **148 passed / 0 failed / 247 assertions**，typecheck 成功；新字体 SHA-256 固定，两个完整正文加入必需 payload，`schemaVersion=1 / policyVersion=2`，策略 1 不再放行。只读资产检查仍明确 `release: blocked`。
- **许可库存**：[新收集器及真实结果](<RUST-LICENSE-BASELINE.md>)按当次 package ID/锁/EXE 收集，54 项纯测试通过；322 个构建组件上界、576 份文本副本，仍有 **83 条阻塞 / 74 个组件**。16 缺正文、67 未决 OR；157 机械预选不等于人工法律认证。新 EXE 必须使用新快照，不复用旧哈希报告。
- **未执行**：真实桥/主程序启动、传感器读取、UI/托盘/OSD/游戏/混合 DPI、真实 ETW 清理、发行 ZIP、驱动安装和日常安装切换。既有三个 ignored 用例未擅自启用；所有测试计数只适用于各自范围。

提交前再次执行 [Bun 回归与类型检查](<../native-prototype/.runtime/checkpoint-20261212-1422/test.log>)及 [资源校验](<../native-prototype/.runtime/checkpoint-20261212-1422/assets.json>)，全部成功；87 项原生输入及 EXE 哈希再次匹配 13:50 记录。本轮仅保存本地源码检查点，不推送、不运行产品、不生成发行 ZIP。

14:36 后续审查修正许可收集器遗漏 `UNLICENSE` 文件名的问题：[57 项回归及新库存](<RUST-LICENSE-BASELINE.md#L288>)确认 322 组件、579 份文本，15 个未匹配正文 + 67 未决 OR = **82 条阻塞 / 73 个组件**。上面的 54/576/83 是 13:50 历史快照，保留而不反写。另见 [16 项原缺项上游追溯](<RUST-MISSING-LICENSE-SOURCES.md>)和 [新桥分发输入定界](<BRIDGE-DISTRIBUTION-INPUTS.md>)；找到来源候选不是已经补齐发行材料。

[AOT 可达性审查](<BRIDGE-AOT-REACHABILITY.md>)已把 28 诊断与 9 必抛点逐项分级：NvApi 非泛型 delegate 与当前 GPU 路径条件可达；WMI/IPMI 与当前主板路径相关，catch 可能静默伪装为无 BMC。不是全部启动必抛，也不能以 storage 未启用豁免。尚未修改上游依赖、消警或切换发布模式。

15:26 已将六项固定上游材料接入 [严格补充接口](<RUST-SUPPLEMENT-SCHEMA.md>)，root 78 项合成测试通过，真实 write/check 均按预期 exit 1。[新库存](<RUST-LICENSE-BASELINE.md#L304>)保持原 579 份原件/选择不变，另归档 25 份外部副本；88 条阻塞涉及 73 个组件（9 缺正文、6 外部正文待审、6 适用归属待审、67 OR），新增审阅维度而非虚假消项。无产品重建或运行。

16:00 修复外部适用说明/路径文字的 Markdown 结构注入风险，[79 项回归及新库存](<RUST-LICENSE-BASELINE.md#L325>)通过；仅显示编码和 collector 身份变化，库存内容/选择/88 条阻塞不变。修复检查点 `45a02d7f0020a550b85826a4fe96394d69d72104`。

用户随后明确选择**仅做非 AOT 隔离构建对照，不运行、不切换产品模式**。[对照报告](<BRIDGE-JIT-COMPARISON.md>)已保存于 `ec66f203000a159dc32952db276f68a14bb56a28`：同源关闭 AOT/裁剪、self-contained win-x64、非单文件；副本诊断锁 locked restore 与 publish 均 exit 0。排除 PDB 同口径为 198 文件 / 79,191,615 bytes，相对旧 AOT 的 3 文件 / 11,101,992 bytes 为 7.1331×。该产物包含 CoreCLR/JIT，不需另装系统 .NET，但不是 NativeAOT，不能把 0 warning 当作已修复旧 AOT 或硬件兼容性通过。

root 后续独立复核：实际 publish 文件集合精确为清单的 199 项（含 PDB）；产品五输入与四份源/项目副本哈希未变；诊断锁只移除 3 个唯一 AOT/裁剪工具包的 4 个 target 条目，共同包版本/contentHash 无变化，无新增锁包。产品默认 AOT 与产品锁保持不变。

上述 16:34 对照之后，用户另行授权过一次指定 JIT 诊断产物的有界硬件运行，结果见 [单次观测报告](<BRIDGE-JIT-RUNTIME.md>)，已捕获输出并加入 Rust 消费者离线回放测试。该授权已使用完毕，不能自动重跑，也不是产品默认发布模式切换许可。当前下一关卡仍是解决默认 AOT 路径兼容性与完整分发许可，再冻结实际候选并另获主 UI/游戏/混合 DPI 的操作授权；源码检查点不解除发行门禁。

## 原始现场与保全

原始 HEAD：`31689e0f2d2dd2fb9c034e49a42f3453e47710b4`。

首次盘点：105 个已跟踪删除、2 个修改、117 个未跟踪文件；工作树与 Git 元数据共 173 个文件、29,668,482 字节。没有重解析点。当前远端引用是本地缓存，不代表已在线核对 GitHub。

- [完整备份结果](<../../_nano-stat-migration-backups/20261212-112353-4a077543/backup-result.json>)：逐文件 SHA-256 校验、源文件未改变、Git bundle 完整性及五项恢复检查通过。
- [备份文件清单](<../../_nano-stat-migration-backups/20261212-112353-4a077543/file-manifest.json>)包括 `.git`、未跟踪及被忽略的实际文件。
- 两次先前未完成备份保留在备份父目录，分别因命令参数表达式、Git `core.autocrlf` 影响历史归档字节校验而失败；不能当成有效备份。最终归档显式禁用本次调用的换行转换，未修改 Git 配置。
- 原始工作树副本与旧 HEAD 是不同恢复对象：只恢复 HEAD 会丢失尚未提交的原生工作，禁止用硬重置代替恢复。

## 当前资源事实

| 资源 | 大小 | SHA-256 | 证据边界 |
| --- | ---: | --- | --- |
| [现有 LHM 桥](<../native/app/lhm-bridge.exe>) | 9,413,120 | `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C` | 已保全；对应源码版本尚待证实，未执行桥。 |
| [PresentMon 2.6.0](<../native/app/tools/PresentMon-2.6.0-x64.exe>) | 980,320 | `B2A706BC6AD475749E3B7E3409263AA1E6906D45BDCF993F6DBC0F660188F1AF` | 与当前控制器固定校验值相符；不等于已成功采集。 |

本轮实际使用 Cargo/Rust 1.99.1、Bun 1.4.5、PowerShell 7.6.10、.NET SDK 10.0.405；机器另装 10.0.404。MSVC/Windows SDK 已通过原生 release 和隔离 NativeAOT 诊断构建验证可用，精确 .NET 工具与警告见 [桥来源记录](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)。本轮进程为管理员、Windows 会话 1；实际桌面输入、真实采集和游戏仍未验收。

当前 [Cargo 配置](<../native-prototype/Cargo.toml>)为应用 1.5.0、Slint 1.19.1。内部迁移阶段保留 1.5.0；正式发行版本另行确定。历史 Tauri 1.5.1 与旧打包脚本 0.1.0 均不作为本轮制品版本。

## 实施关卡

| 阶段 | 必须产出与门禁 | 当前状态 |
| --- | --- | --- |
| 0 现场保全 | 完整备份、逐项删除/未跟踪台账、恢复演练；未确认项不静默删除 | 完成：备份和恢复核验通过，台账覆盖 224 项 |
| 1 源码检查点 | 归档旧 HEAD、迁移分支、明确 unverified 检查点；恢复桥源与许可输入 | 检查点 7584c33；桥旧源、诊断依赖锁及四项直接许可已恢复；桥等价和完整许可仍 blocked |
| 2 原生基线 | 修复构建路径/资源/权限/ETW，执行锁定回归及隔离诊断 | 最新 release 构建和 217 项测试通过（3 ignored）；PE 清单已重新核对；真实传感器/GUI/ETW 生命周期未验收 |
| 3 Bun 工具链 | 私有开发 package、冻结锁文件、TS 类型检查及工具单测；Cargo 不依赖 Bun | 完成开发工具：Bun 1.4.5、锁固定；最新 647 测试通过（1 skipped / 0 failed，1399 assertions）与 typecheck 通过；task-27 已将封存 .NET 10 桥的 203 项完整清单绑定到同候选证据与独立便携预检。R34 修复 Windows canonical Unicode 大小写误等价，见本地检查点 `136e0a7`；资源完整性检查为 51 项通过、release blocked；工具门禁不代表真实验收或发行通过 |
| 4 当前 UI 验收 | 内联设置、芯片拖拽、主题、托盘、OSD、采集与生命周期同候选证据 | [当前合同](<NATIVE-ACCEPTANCE.md>)已建立；真实操作尚未执行，待授权与前置阻塞闭合 |
| 5 便携交付 | 完整资源/许可、干净解压运行、哈希门禁、安装/配置分离回滚 | 打包入口改为同候选门禁；无通过验收的 ZIP，不覆盖安装。R34 在独占临时目录完成程序入口与配置分别回退的合成演练；真实安装路径仍未授权、未测试 |

阶段 0 台账已覆盖原始 224 项，详见 [逐文件台账](<MIGRATION-INVENTORY.md>)。旧 HEAD 已建立本地 `archive/pre-native-20261212` 引用，后续在 `migration/native-bun` 分支工作。

首个 **unverified** 检查点 `7584c33a70932b5dc809e9a81210d76777838193` 保存原生成果、文档及 94 项旧路径退出；当时暂缓的 11 项既有缺失已完成 [单独处置审查](<MIGRATION-DEFERRED.md>)：桥源恢复到新路径，旧 WOFF2/React 弹窗/更新入口保留历史而退出旧构建。不存在再次删除现存文件的动作，也不把归档解释为功能等价验收。

以下是 `7cde6d9` 检查点的历史回归，保留其原始证据，不为本轮新 EXE 背书；最新增量见本文开头：

- [原生源码回归](<../native-prototype/.runtime/native-regression-20261212-1223/baseline.json>)：release、locked、offline；190 passed / 0 failed / 3 ignored。主测试 174、适配器 11、资源 5。首次旧候选路径断言失败已按平铺桥合同纠正，失败日志保留，不掩盖重跑。
- [提取的 PE manifest](<../native-prototype/.runtime/native-regression-20261212-1223/embedded.manifest>)：版本 1.5.0.0、requireAdministrator、PerMonitorV2；该轮 EXE 为 17,294,336 字节，SHA-256 `4D867E16AFA931C2BB1F64605A6E41392713E7528CBBF28F9F12B081E809C32C`。
- [Bun 最终集成回归](<../native-prototype/.runtime/bun-final-20261212-1300/test.log>)：142 passed / 0 failed，239 assertions（资源 43、证据 81、打包/禁用旧入口 18）；[类型检查](<../native-prototype/.runtime/bun-final-20261212-1300/typecheck.log>)退出 0。实际 symlink/junction/hardlink 反例运行，无跳过；未执行任何真实 GUI 或发行成功路径。
- [本轮资源检查](<../native-prototype/.runtime/bun-final-20261212-1300/assets.json>)：49/49，仍明确 `release: blocked`；输出为纯 JSON，保全桥和 PresentMon 字节未改。
- [提交前工具复测](<../native-prototype/.runtime/bun-checkpoint-20261212-1312/test.log>)再次得到 142 passed / 0 failed、239 assertions，typecheck 和资源检查也通过。新增 [.gitattributes](<../.gitattributes>)仅固定六份有字节来源约束的许可文本为 LF；独立目录在 `core.autocrlf=true` 下检出后，六项 SHA-256 均与原文件一致，不改全局 Git 配置。
- [桥诊断](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)：locked restore、隔离 publish 成功；诊断 EXE 与保全 EXE 哈希不同且源码能力有缺口，有 7 条 AOT/trimming 警告，未运行任何桥。

以上源码记录当时是 `HEAD + dirty 输入哈希`，不是已冻结、已完成 UI/游戏验收的发行候选。原生 79 个输入与 EXE 共 80 项已再次核验 hash/bytes，未发现漂移。没有安装、覆盖日常程序、公开发布或擅自前台操作。

当时的来源/许可缺口保存在 [历史专项清单](<NATIVE-LICENSE-GAPS.md>)。后续已选择新桥和新字体独立基线：字体派生与归属问题已有新证据，新桥仍受 AOT 兼容性及真实验收限制，Rust/.NET 完整分发声明仍未放行。保留各轮源码检查点和旧分支；提交本身不等于发行通过。

## 已落实的修复与保留边界

1. [构建适配器](<../native-prototype/build-support.rs>)统一监听实际读取的 16 个采集输入，补真实转换、精确锚点、CRLF、模块顺序和框架残留失败测试；只写 OUT_DIR，不改原采集模块。
2. [Windows 资源构建](<../native-prototype/windows_resources.rs>)绑定 Cargo 版本、管理员/DPI manifest 和三项 RC 声明；缺资源、找不到 rc 或编译失败立即终止，成品已提取资源核对。
3. [资源根检查器](<../native-prototype/resource_root_check.rs>)已接入；运行仅使用显式绝对资源根或 EXE 同级，不回退编译机源码绝对路径；桥只取平铺 payload，不自动优先诊断 publish。
4. [ETW 回收器](<../native-prototype/src/etw_reap.rs>)把不可确认的进程状态保留为 Unknown；严格自有名字、对齐缓冲、部分枚举和停止错误可报告。hardware-only 不回收历史 ETW。纯函数测试不等于真实 ETW 清理已验收。
5. [配置存储](<../native-prototype/src/settings.rs>)提前读取未来 style_version 并禁止覆盖；[主题读取](<../native-prototype/src/native_ui.rs>)在注册表读取失败或非 DWORD 长度时默认深色，均有负例测试。
6. [当前监控 UI](<../native-prototype/ui/monitor.slint>)采用内联控制和芯片网格；旧弹窗脚本禁用，真实交互仍按新合同验收，不把源码存在当体验通过。
7. [打包入口](<../native-prototype/scripts/package-native.ps1>)改为显式候选/报告与哈希门禁，不依赖旧 r13、旧 dist、前端 node_modules 或隐式桥 publish；[旧安装器](<../native-prototype/scripts/install-native.ps1>)禁用以避免绕过门禁覆盖日常安装。
8. 正式 OSD 使用系统字体资源而非保留子集字体；[字体字节](<../native-prototype/src/osd.rs>)仍是编译输入，继续保留资产与许可，不按旧说明删除。

## 功能与数据合同

- 保留硬件总览、采集缺测降级、布局预览与真实 OSD 分离、设置持久化、失败回滚、三态主题、托盘隐藏/退出区分、八方向 OSD 和 DPI 处理。
- UI 通过 Rust 回调操作状态；后台采集通过 Slint 事件线程更新 UI，不直接跨线程改模型。
- 保留配置字段、style_version 4 和默认独立状态目录；不自动导入旧版设置，不因工具链迁移重置用户选择。
- PID Present 不等于 FG 前原始帧；FG 标签仅依据目标进程近期明确标记，未知/冲突/过期不显示，不按倍数或 DLL 推断。
- 旧弹窗“反向点击”用例标记历史不适用；当前控件执行 A→B→A、独立状态回读、落盘和重启验证。
- 独占全屏不承诺所有环境覆盖，不为测试改成注入方案；缺少混合 DPI 多屏设备不能记跨屏通过。

## 验收与制品规则

- 每次使用唯一 run-id、独立 state-dir、明确 EXE/resource-dir；日志和截图不覆盖旧轮次。
- 记录源码 revision、锁文件/脚本/工具版本、EXE/桥/PresentMon 哈希、PID、运行映像、权限、GPU/系统/DPI、逐项结果和退出清理结果。
- 状态区分 passed、failed、blocked、skipped；必需项不是 passed 就不得打包。重建或替换 payload 后旧证据失效。
- 必须核对程序启动、传感器数据和 ETW 清理；bridge_started 不等于全部传感器已就绪。
- 物理拖拽、前台焦点、托盘展开、游戏启动、系统显示设置变更需要明确操作许可。不得越过 UAC/完整性级别限制。
- 安装先 dry-run 和备份实际程序/快捷方式/状态目录，以版本目录旁路切换，不逐文件覆盖运行中的程序；程序与配置分别回滚。

## 文档和署名

保留 [MIT 原作者声明](<../LICENSE>)，区分原作者 Evan Lau 与本项目 Hui；不因 Git 作者名而改写版权。保留官方 AboutSlint 顶层可达入口。历史进度/验收结果标记适用版本，不篡改历史，也不让旧结果为新二进制背书。

## 安全与回滚

不使用 git clean、reset --hard 或直接删除清理现场；仅按审核清单暂存。后续退役文件先归档。大批量实际移动仍须干跑、列清单与总大小并确认。源码修复分批提交；无法继续时保留当前可验证成果、失败证据和明确阻塞，不宣称交付完成。

### 便携 ZIP 与安装分开

1. 先完成 [当前合同](<NATIVE-ACCEPTANCE.md>)的 17 项真实验收，冻结所有进程退出后的文件和报告。先从无源码依赖的 assembled 目录实测，不能使用 target 目录截图冒充便携运行。
2. 用 [打包入口](<../native-prototype/scripts/package-native.ps1>)显式指定 candidate/report，默认 dry-run。确认 hash/revision/run-id/文件集合后，只有显式 `-CreateArchive` 才生成 ZIP；不覆盖同名 ZIP 或 partial，失败保留现场。ZIP 只含清单 payload，不加入 Bun/Node 或未验收附件。
3. ZIP 生成后，在另一个独占目录解压并重新核对每项 bytes/hash/完整集合，再经授权从该路径运行、读回状态并确认清理；保存 ZIP hash→解压文件 hash→实际运行映像的关系。门禁校验和 ZIP 字节测试不代替这次解压实测。解压运行未通过时不可交付或安装。
4. 本轮没有真实验收 ZIP，也没有通过解压运行；测试中的 synthetic ZIP 仅为工具单元夹具。

### 后续日常安装切换（当前未获授权，未执行）

- **输入/干跑**：先列出旧/新程序完整路径、候选 ZIP 与清单 hash、旧/新版本目录、实际快捷方式及程序真实使用的配置目录。不要凭默认路径猜测；先出将修改的文件清单、字节数和恢复路径，等本人确认。旧安装器已无条件拒绝执行。
- **备份**：仅关闭本人确认且归属明确的旧实例；分别备份旧程序整目录/快捷方式和配置文件，生成并复核逐文件 SHA-256。若操作涉及全局规则中的关键配置目录，先执行相应快照。备份失败不切换。
- **切换**：新程序解压到全新的版本目录，校验通过后先使用隔离 state-dir 试运行。用户批准后再切换已备份的启动入口；不把新 EXE/DLL 逐文件覆盖到旧目录，不改卸载项，不自动迁移日常配置，不恢复旧自动更新器。
- **程序回滚**：先正常退出本轮实例并核对其子进程/ETW；把启动入口恢复到保留的旧版本目录，再核对旧程序哈希。保留失败的新版本和日志，不删除现场、不按名称批量杀进程。
- **配置回滚**：与程序回滚分开决定；先备份切换后产生的配置，再由本人确认是否恢复旧配置快照，避免丢失新设置。未来 style_version 的只读保护不得通过降版本或静默覆盖绕过。
- **完成标准**：旧版本可再次启动、入口指向及配置读取均独立核对、无本轮残留；否则标 failed/blocked。保留两个版本与两代配置的期限由本人决定，迁移脚本不自动清理。
