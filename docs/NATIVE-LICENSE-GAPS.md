# 方案一：原生分发许可缺口

> **历史快照说明（后续集成更新）**：下文保留首次审计事实；其中字体元数据、旧许可生成器行号和“当前源码”描述对应 `7cde6d9` 之前的字节，不再表示现文件状态。新字体来源/归属已单独闭合，见 [新字体基线](<FONT-BASELINE.md>)；新桥实现、AOT 风险见 [新桥验证](<../native/app/lhm-bridge/BASELINE-VALIDATION.md>)；精确构建许可库存和仍未解决的 83 条阻塞见 [Rust 许可基线](<RUST-LICENSE-BASELINE.md>)。未因此宣布整包合规或发行通过。

审计日期：2026-12-12。基线 `7584c33a70932b5dc809e9a81210d76777838193` / `migration/native-bun`，同时审阅当前未提交内容。**这是缺口清单，不是完整合规结论或发行放行。**

本轮先确认本文不存在，仅新增本文；未改其他文件、未做 Git 写入、未构建、未运行产品/桥 EXE、未下载软件或驱动。使用已有源码、Git 对象、Cargo/NuGet 缓存及诊断报告；唯一依赖解析命令为下述 locked/offline metadata。下列“可本地闭合”指后续获准修改交付材料后可做，本轮没有代为补写数百份许可证。

## 1. 现有清单：哪些仍有效，哪些不能照抄

| 项目 | 本轮证据与结论 | 最小后续动作 |
| --- | --- | --- |
| 四份直接正文 | [SOURCES.json](<../native-prototype/licenses/SOURCES.json>)的 Slint、Lucide、OFL、自有 MIT 四项 SHA-256 全部与现文件一致；Slint 另与本地 1.19.1 crate 正文一致，OFL/MIT 分别与保全源一致。它明确只覆盖新恢复的直接输入，并非总清单。 | 保留来源记录；审计时发现的 `remaining` 过期待办已由主任务改正，明确区分**新诊断锁已完成**和**保全 EXE 来源未明**，来源阻断仍保留。 |
| Rust 旧表与现锁 | [旧表](<../native-prototype/licenses/THIRD-PARTY-RUST.md#L19-L36>)标称“编译 327、锁 611”。本轮重数[现锁](<../native-prototype/Cargo.lock>)为 **611 个 package 条目**；旧表实际 **326 行第三方 name/version 均存在于现锁，未发现这些行版本漂移**。锁中另 285 项未列，含主项目、其他平台/可选/构建依赖，不能称为 285 个分发遗漏。 | 不把旧“实际编译”标签、许可分布或全锁规模当成本次 release 闭包；按同候选的目标/feature/编译与链接输入重新定界。 |
| Windows metadata | 下述命令成功；`resolve.nodes` 为 **381**（含主项目及构建等依赖），不是 release 链接数量。与旧表相比有 57 个第三方解析节点未列；旧表的 `bitflags 1.3.2`、`tiny-skia 0.11.4`、`tiny-skia-path 0.11.4` 不在该次解析节点中，但仍在锁中。 | 这是**图口径差异**，不是新增 57 项侵权结论。metadata 不能完整表达不同构建种类的 feature/链接关系，不能据出现 Skia 等节点就断言已打进产品。 |
| 生成器 | [脚本:103–116](<../native-prototype/scripts/build-third-party-licenses.py#L103-L116>)扫描所有历史 release fingerprint，仅按 crate 名匹配锁中版本；多版本同名可误配，旧缓存会混入；[163–164](<../native-prototype/scripts/build-third-party-licenses.py#L163-L164>)空集回退全锁。[155–157](<../native-prototype/scripts/build-third-party-licenses.py#L155-L157>)的 `--check` 只验证 MPL/Apache 两正文，不检查清单完整性。 | 后续修生成器时绑定候选构建证据、精确 package ID/版本及 normal/build/proc-macro 身份；禁止空集静默当全分发。当前不能运行它来“刷新即通过”。 |
| NuGet 旧表 | [旧表:38–50](<../native-prototype/licenses/THIRD-PARTY-RUST.md#L38-L50>)及[生成器:59–72](<../native-prototype/scripts/build-third-party-licenses.py#L59-L72>)仍硬编码 ILCompiler **8.0.33**、只有六类组件，并笼统称 LHM“及其依赖”为 MPL。实际 HidSharp 是 Apache；Mono/Microsoft 等不能一并归 MPL。 | 以诊断锁/候选实际资产重建 .NET 分区，改为逐组件许可；工具包与静态带入产品的运行时代码分开。 |
| 现 NOTICE | [NOTICE](<../native-prototype/NOTICE.md>)已明确 Slint/OFL、保全桥与诊断桥、新锁 8.0.34、字体编译输入及发行未放行；这些边界正确。 | 不回退到[历史审计](<../native-prototype/notes/license-audit.md#L35-L55>)的“字体义务解除”“已合规”等旧结论；NOTICE 的警告也不能补足缺失正文/归属。 |

```powershell
cargo metadata --manifest-path native-prototype/Cargo.toml --locked --offline --filter-platform x86_64-pc-windows-msvc --format-version 1
```

[Cargo.lock](<../native-prototype/Cargo.lock>)调用前后 SHA-256 均为 `C291542D895D537002A2DC05A745BBF2785934E9DFD43412A643EE9F87324F4D`。图仅在内存分析，未保存全图。方法边界亦见 [Cargo 官方 unit-graph 说明](https://github.com/rust-lang/cargo/blob/master/doc/book/src/reference/unstable.md#unit-graph)。

### Rust：具体缺的是交付归属，不是“所有 crate 内容未知”

[旧表:16–17](<../native-prototype/licenses/THIRD-PARTY-RUST.md#L16-L17>)只有“正文以各 crate 自带文本为准”，接收者拿到表格不等于拿到正文/版权行。现[许可目录](<../native-prototype/licenses>)仅有通用 MPL/Apache、四直接正文与清单/来源；没有完整的候选组件归属集合。已抽查可本地继续闭合的例子：

- `icu_collections 2.4.0`：[本地 LICENSE](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/icu_collections-2.4.0/LICENSE>)有 Unicode-3.0 全文、Unicode 2020–2024 及 ICU/IBM 衍生声明；不能用自有 MIT 或 Apache 代替。
- `arrayref 0.3.9`：[本地 LICENSE](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/arrayref-0.3.9/LICENSE>)有 David Roundy 版权和 BSD-2 二进制分发条款；`libloading 0.8.9`：[本地 LICENSE](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/libloading-0.8.9/LICENSE>)有 Simonas Kazlauskas 的 ISC 文本，Lucide 的 ISC 不能替它署名。
- `option-ext 0.2.0`：旧表只列 MPL 标识，未给该组件对应源获取说明。[本地 Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/option-ext-0.2.0/Cargo.toml#L12-L22>)、完整源码与[版本来源](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/option-ext-0.2.0/.cargo_vcs_info.json>)已在缓存，commit `272f22fc9ea1ac6b08f01704af52c4ac338df4e2`，仓库 `https://github.com/soc/option-ext.git`。MPL [§3.2](<../native-prototype/licenses/MPL-2.0.txt#L170-L183>)的对应源获取说明可据此补齐，不需主人提供未知源码。

**动作：**先定候选分发集合，再从精确版本缓存提取所选许可分支的正文/版权/必要 NOTICE，允许共享相同正文但保留逐组件归属；保留 `AND` 条件，不能把首选许可统计当完整义务。本轮不数百项泛判，也不因没有单独文件就断言已发生侵权。

## 2. Slint 1.19.1：官方入口已保留

- [Cargo.toml:10、26](<../native-prototype/Cargo.toml#L9-L26>)钉住 1.19.1；[Royalty-free 2.0 §2(a)](<../native-prototype/licenses/Slint-Royalty-free-2.0.md#L21-L27>)要求顶层菜单可达的 About 屏幕/对话框显示官方 AboutSlint。
- [about.slint:4、109](<../native-prototype/ui/about.slint#L109>)导入并实例化 `AboutSlint { }`，不是只放自制文字/超链接。[主导航:113–124](<../native-prototype/ui/main.slint#L109-L124>)“关于”直接切换页面；[托盘:142](<../native-prototype/ui/main.slint#L138-L144>)及 F1 也接到该页，[Rust 回调](<../native-prototype/src/app.rs#L550-L592>)设置 `page=2` 并显示主窗口。
- **已确认：源码入口与官方组件保留、正文匹配。仍未知：当前候选运行时是否实际可见/可达。**后续同候选 UI 验收需覆盖窄窗口/滚动/托盘入口；本轮不运行 GUI，不将源码存在写成运行验收通过。

## 3. 桥：先选能说明来源的基线，再完成分发许可

### 3.1 不可互相冒充的两个对象

| 对象 | 本轮确认 | 不能推导 |
| --- | --- | --- |
| [保全桥 EXE](<../native/app/lhm-bridge.exe>) | SHA-256 `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C`，本轮只读哈希 | 不能说由恢复源码/新锁构建，也不能由诊断包许可为它背书。 |
| [恢复 Program.cs](<../native/app/lhm-bridge/Program.cs>) / [新锁](<../native/app/lhm-bridge/packages.lock.json>) / [诊断产物记录](<../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-hashes.json>) | C# blob 仍 `3aaa6997dcde86b55eb6e179449919d8bbc117ba`；锁 SHA-256 `7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564`；隔离诊断 EXE SHA-256 `6EA453232520C3302B5FCDF4624FC35EC7DA152C3E30F5631CEFFA8EA731DB7B` | 它是 net8/LHM 0.9.6、ILCompiler/ILLink 8.0.34 的**新诊断基线**，不是旧 8.0.33 的复现，也不是现存桥替代品。 |

[Program.cs:27–33](<../native/app/lhm-bridge/Program.cs#L27-L33>)只有五键；没有 `igpu_power`、没有 15 秒驱动重试；[EOF watcher:122–138](<../native/app/lhm-bridge/Program.cs#L122-L138>)在初始化后启动且调用 `Environment.Exit(0)`，不保证走到 `computer.Close()`。这些差异影响“对应源/候选身份”，不是补一份 MPL 即可消除。已有 7 条 trimming/AOT 警告及部分方法 `will always throw`，见[来源记录](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md#L75-L101>)；未运行诊断产物。

**主人必须二选一：**提供与保全 EXE 对应的后续桥源码、依赖/工具链及构建记录；或明确批准以恢复源码建立新桥基线，再补协议/重试/清理、审查告警并独立验收。不能由本次许可审计擅自替换桥。

### 3.2 新诊断锁已帮助定界，但不是所有内容的许可证

[项目锁属性](<../native/app/lhm-bridge/lhm-bridge.csproj#L19-L25>)已开启；锁含 `net8.0` 与 `net8.0/win-x64` 两组，不能相加当唯一分发包数。SDK/downloadDependencies/工具链不全受该锁覆盖，详见[来源记录:25–36](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md#L25-L36>)。

| 组件 | 已知许可证/精确来源 | 缺口与可操作下一步 |
| --- | --- | --- |
| LHM 0.9.6 | [nuspec](<../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/license-metadata/librehardwaremonitorlib.0.9.6.nuspec#L4-L14>)：MPL-2.0，commit `3d331e3370efb858411f19511373eff65a218701` | 可本地整理包哈希、版本、主库源码入口；尚未证明内嵌 PawnIO/其他第三方资源与其来源/通知。不得把主库 MPL 推及全部资源，也不因此下载/安装驱动。 |
| DiskInfoToolkit 1.1.2 / RAMSPDToolkit-NDD 1.4.2 / BlackSharp.Core 1.0.7 | 各 nuspec 已有 MPL 与精确 commit，集中见[来源记录:109–112](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md#L109-L112>) | 根据最终所选桥实际输入，保留 MPL 正文、原始版权与接收者可用的对应源获取说明；不能沿用“未修改全部库”的无证据笼统断言。 |
| HidSharp 2.6.4 | [包内正文快照](<../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/license-metadata/HidSharp-2.6.4-LICENSE.txt>)包含 James F. Bellinger 2010–2025 + Apache-2.0 | **正文已在本地，不是内容未知。**通用 Apache 文件不包含这条归属；后续交付集合需保留包内文本/必要通知。 |
| Microsoft NativeAOT/运行时及 System.* | 当前锁 ILCompiler/ILLink 8.0.34；[本地 LICENSE](<C:/Users/16781/.nuget/packages/runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/LICENSE.TXT>)为 .NET Foundation MIT；[本地 THIRD-PARTY-NOTICES](<C:/Users/16781/.nuget/packages/runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/THIRD-PARTY-NOTICES.TXT>)有独立第三方条款 | **缓存已有正文/通知，缺的是按候选挑选并纳入交付。**结合已保存[project.assets.json](<../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/locked/obj/project.assets.json>)区分编译工具和实际带入的运行时代码；无需主人重找已存在的文件。 |
| Mono.Posix.NETStandard 1.0.0 + 两 helper | [nuspec](<C:/Users/16781/.nuget/packages/mono.posix.netstandard/1.0.0/mono.posix.netstandard.nuspec>)只有 licenseUrl/projectUrl，缓存未带 LICENSE/NOTICE；诊断两 DLL 哈希与包 `runtimes/win-x64/native` 对应文件一致 | **包/二进制来源已定位，精确许可正文和源码对应仍未核验**。旧报告“MIT 为主、部分 BSD”及可变 `main` 链接不能代替版本证据。需补官方版本材料/历史包源；不要因 Windows 未必调用就擅自删 helper。 |

R67 对本地缓存的精确 `.nupkg` 执行 `dotnet nuget verify --all`，exit 0，签名类型为 NuGet.org Repository，签名使用者为 `CN=NuGet.org Repository by Microsoft`；包 SHA-256 为 `FC5EB593B318FDFBB615C7D6EC29328EE52BA0AC256005CF40555E0ECD509276`。包内目录清单含签名文件但没有 LICENSE/NOTICE。R68 另只读核实 nuspec：`authors/owners=Microsoft`、`requireLicenseAcceptance=true`、copyright 为 Microsoft、license/project URL 为 go.microsoft.com 间接链接；OPC 属性记录 NuGet 4.3.0.6。它们是包自述元数据，不代替许可文本或源码/二进制来源证明。见 [R67 签名核验](<../native-prototype/.runtime/r67-mono-nuget-signature/assessment.md>) 与 [R68 包元数据](<../native-prototype/.runtime/r68-mono-nuget-metadata/assessment.md>)。

R69 复核当前 net8 锁、net10/win-x64 锁和 R54 固定候选：Mono 1.0.0 在两锁的 contentHash 与 R54 `deps.json` 一致，目标 payload 实含其 managed DLL 和两个 helper；Mono 许可/来源未闭合。HidSharp 的 Apache 正文及归属原文已从精确缓存包保全，原文 SHA-256 `B065E071…907EAE16`，但 R54 候选只列 Apache 与可变仓库首页，assembled payload 未纳入该正文/归属。更正 R69 对版本的判断：历史表中 ILCompiler 8.0.33 与旧 net8 锁的 8.0.34 均不能代表 R54 实际分发的 .NET 10 非 AOT 桥。对六个本地桥 NuGet 包执行 `dotnet nuget verify --all` 均 exit 0，操作前后包 SHA-256 均不变；归档完整输出和文件清单见 [R69 同候选核验](<../native-prototype/.runtime/r69-bridge-inputs/assessment.md>)。签名验证不证明来源或许可闭包；未更改旧候选，发行保持阻塞。

R70 将 HidSharp 2.6.4 原文纳入候选门禁：`tools/evidence.ts` 要求 source manifest 与原文均作为候选源码输入，并要求精确包内许可路径 `licenses/bridge-materials/hidsharp/2.6.4/LICENSE.txt` 出现在 assembled payload；`tools/verify-assets.ts` 也检查本地保全原文。历史 R54 候选未被改写，不会因此追溯性通过；门禁只保证将来候选不能静默漏掉这份原文，不代表桥的许可/来源审计已闭合。

R71 加强该门禁：资源检查器现在会验证 bridge-materials `SOURCES.json` 的 schema、固定提交格式、5 个必要记录、规范相对路径、包/条目 SHA-256 形状、每个保全文件的实测哈希和字节数，并拒绝重复路径、缺项与路径穿越。`.gitattributes` 对该材料目录禁用换行转换，以免 checkout 改变被记录的原始字节。包 SHA-256 仍只是清单中的既有记录；检查器未重新核实 NuGet 签名、nupkg archive entry 与缓存展开文件等价，也不作法律许可结论。历史 R54 与 package/license gaps 均不因此改变。

R72 对命中[已封存 .NET 10.0.16 自包含桥](<BRIDGE-NET10-DISTRIBUTION.md>)的候选，除 203 个发布文件外，同候选门禁和便携预检还逐项固定 HidSharp 原文及 `licenses/net10-hostpack/` 下 `LICENSE.TXT`（1,139 字节）、`THIRD-PARTY-NOTICES.TXT`（83,209 字节）的路径、长度和 SHA-256。完整门禁还核对三份原文的源码输入，要求列入[宿主包审阅记录](<../native-prototype/licenses/net10-hostpack/REVIEW.json>)，不要求随包分发这份记录。旧 .NET 8 ILCompiler 通知只有 68,910 字节，不可替代。宿主包两份原文与运行时库存 `material-0052/0053` 字节相同，不代表所有条款适用性已判定。历史 R54 不追溯放行。

截至 2026-12-14 的固定提交静态追查补充：Mono [`12cbe9a7bd20b360cd44a3e2e96d89b1f1edea83`](https://github.com/mono/mono/tree/12cbe9a7bd20b360cd44a3e2e96d89b1f1edea83) 含 `Mono.Posix.NETStandard` 的候选 managed 项目及 `Mono.Posix.dll.sources`；该提交的 `mcs/class/Mono.Posix` 目录清单没有目录级 LICENSE/NOTICE（不代表仓库其他位置没有适用条款）。其 [`msvc/monoposixhelper.vcxproj`](https://github.com/mono/mono/blob/12cbe9a7bd20b360cd44a3e2e96d89b1f1edea83/msvc/monoposixhelper.vcxproj) 描述 Windows helper DLL 构建，`support/stdio.c`、`support/stdlib.c` 是可定位的 helper 源。项目文件跨 Mono 与 `dotnet/mono.posix` 历史提交存在相同 Git blob，且历史变更记录提及 Windows CRT 边界修复。这些是候选源码/构建线索，不证明 NuGet 1.0.0 由该提交构建，也未将两份包内 DLL 与这些源逐字节或构建链对应。

该提交根 [`LICENSE`](https://github.com/mono/mono/blob/12cbe9a7bd20b360cd44a3e2e96d89b1f1edea83/LICENSE) 的总述为 runtime/class libraries 通常 MIT、部分第三方 BSD-3；它未在已审阅范围内给上述 helper 文件作逐文件许可映射。单独版权头也不等同于许可条款。公开 [Windows issue #13679](https://github.com/mono/mono/issues/13679) 报告了该包在特定预览版环境的入口点错误，但不能据此推断普遍故障、包源身份或许可。故精确包构建来源、helper 二进制到源码映射及逐文件许可仍属未解决；不得据总述自行给 helper 定许可证或放行发行。详见本地静态记录：[R56 包元数据](<../native-prototype/.runtime/r56-mono-source/assessment.md>)、[R57 时间线](<../native-prototype/.runtime/r57-mono-provenance/assessment.md>)、[R58 候选项目](<../native-prototype/.runtime/r58-mono-candidate-source/assessment.md>)、[R59 跨仓库 blob](<../native-prototype/.runtime/r59-mono-crossrepo/assessment.md>)、[R60 源文件](<../native-prototype/.runtime/r60-mono-helper-source/assessment.md>)、[R61 issue](<../native-prototype/.runtime/r61-mono-windows-issue/assessment.md>)、[R62 Windows 构建目标](<../native-prototype/.runtime/r62-mono-helper-build/assessment.md>)、[R63 许可范围](<../native-prototype/.runtime/r63-mono-license-scope/assessment.md>)、[R66 目录许可文件核查](<../native-prototype/.runtime/r66-mono-license-files/assessment.md>)。

两个 helper 哈希分别为 `B16F77C155A36559A44DA32E17E0BF63D899DB0BB48C6590BC8EBA7BB0FF87A8`、`A57141B26D6EA3326B165BDCB15CA2BCD34737370F52358E12FFC8DF41B92C62`，见[诊断记录](<../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-hashes.json#L12-L20>)。这只能证明诊断产物来自已恢复包，不能证明保全桥组成。

## 4. 字体与图标：正文已补，来源链仍有具体断点

### 字体

- [字体源目录](<../fonts/src/package/files>)现有六个 WOFF2，二进制签名均为 `wOF2`；它们与历史 `31689e0f2d2dd2fb9c034e49a42f3453e47710b4` 的六个同名 WebView 字体 **Git blob 全部不同**。历史六份仍有保全记录，见[归档台账](<MIGRATION-DEFERRED.md#L15-L20>)。本地大字体可以作为后续比对输入，不能冒称已恢复旧子集的逐字等价副本。
- [当前 TTF](<../native-prototype/ui/fonts/nanostat-sans-bold.ttf>) SHA-256 为 `CA8180D84DD5250FDC0EFBBA7C2EA54B146E253CF316959789926E82C6DD88E6`。本轮只读解析 `name` 表：ID0 `© 2014-2020 Adobe (http://www.adobe.com/).`，ID8 `Adobe`，ID7 `Noto is a trademark of Google Inc.`，ID13 明确 OFL 1.1，ID14 指向 `http://scripts.sil.org/OFL`；family 为 `NanoStat Sans Native`、版本 `2.004`。
- 因而**不是连字体许可类型都不知道**；[OFL 正文](<../native-prototype/licenses/Noto-Sans-SC-OFL.txt>)也已存在。但它首行只写 Google Inc.，需与实际字体保留的 Adobe 等元数据一起核对归属、完整原始版权及 reserved-font-name 条件，不能只凭文件名/Google 署名宣布派生链闭合。不得覆盖/删除字体原始署名。
- [build-osd-font.py](<../native-prototype/scripts/build-osd-font.py#L27-L28>)只修现 TTF 的 `name` 表，**不负责输入下载、字形合并或字符子集生成**。检查当前脚本、现有 `.runtime` 文本和可达 Git 文件历史，仅定位到保全检查点 `7584c33`；未找到把原 WOFF2/字体源变成此 TTF 的完整命令、输入版本/哈希和字符集记录。这是生成链未知，不是 OFL 正文缺失。
- [osd.rs:1505–1507](<../native-prototype/src/osd.rs#L1505-L1507>)仍以 `include_bytes!` 引用 TTF；[正式字体请求:1569–1576](<../native-prototype/src/osd.rs#L1569-L1576>)显式选系统 `Microsoft YaHei`，字重为粗体。系统字体选择与保留编译输入须分别记录；未显示子集、ZIP 无独立 TTF 或 EXE 字符串搜索阴性都不能直接解除许可/来源检查。也不要为证明来源复制系统雅黑字体到发行包。

**动作：**可先用本地六源字体、历史六子集和现 TTF 做字形/元数据比对并记录归属；但完整原始生成链仍需主人提供原脚本/可信输入记录，或另行批准从可核验字体源建立新派生基线。当前 name 修复脚本不能冒充完整重建证据。

### Lucide 图标

- [图标目录](<../native-prototype/ui/icons>)30 个 SVG 均含 `class="lucide lucide-…"`，可恢复名称映射，例如 [gpu.svg](<../native-prototype/ui/icons/gpu.svg>)→`monitor-play`、[memory.svg](<../native-prototype/ui/icons/memory.svg>)→`memory-stick`、[disk.svg](<../native-prototype/ui/icons/disk.svg>)→`hard-drive`、[close.svg](<../native-prototype/ui/icons/close.svg>)→`x`，统一白色 stroke。不是 30 份完全不明内容。
- 历史 `31689e0f2d2dd2fb9c034e49a42f3453e47710b4:package-lock.json` 确认 `lucide-react 0.563.0` 及 registry tarball；[SOURCES.json](<../native-prototype/licenses/SOURCES.json#L14-L22>)记录该版本许可来源，[Lucide 正文](<../native-prototype/licenses/Lucide-LICENSE.txt>)已含 ISC + Feather MIT。**缺的不是这两段正文，而是逐 SVG 与该版本源图形/导出改写的对应表。**
- 当前源码/脚本、可达历史及检查的 npm 索引/Bun 缓存未找到精确包内容/导出脚本；Git 历史只能定位这批 SVG 的保全检查点，不能证明它们都由 0.563.0 生成。

**动作：**先本地记录 30 个 SVG 哈希、class→上游名及改色关系；若归档/已有缓存另有 0.563.0 包源，用结构化 path/shape 对比闭合。若仍无，需主人提供原导出源/包，或另行授权核验官方版本材料；不能把“许可证已下载”写成“全部 SVG 来源已认证”。

## 5. 按责任收口，不扩大任务

1. **可直接利用本地已有源继续：**纠正旧表/生成器口径与 8.0.33 残留；按候选集合补 Rust 版权/正文/必要 NOTICE；补 option-ext 对应源说明；整理 HidSharp、Microsoft 现成许可；记录 NuGet 诊断资产来源；字体元数据与 Lucide 名称映射。缺材料主要是尚未整理交付，不必要求主人重新提供。
2. **已有官方来源线索，但本轮本地证据不足：**Mono 1.0.0 托管/两个 helper 的精确许可和对应源、LHM 内嵌 PawnIO/其他资源、精确 Lucide 版本图形。这些需下一次获准读取官方版本材料或主人给可信存档，不是现在就断言许可证冲突，更不是安装驱动的理由。
3. **必须由主人补源或作新基线决定：**保全桥 EXE 对应后续源码/构建链；无法从现存记录复原的字体完整派生链。诊断桥可作为新基线候选，不能自动取代保全桥；字体新生成同样须另行授权。
4. **最终门禁：**上述来源/许可问题闭合后，把实际 app、桥、helper、嵌入资产及许可证/NOTICE/源码获取说明绑定到同一候选 manifest/哈希；再做实际 About 可达性等验收。保留固定 PresentMon 的[许可](<../native/app/tools/PresentMon-LICENSE.txt>)与[第三方通知](<../native/app/tools/PresentMon-THIRD-PARTY.txt>)。资源检查或证据门禁通过只能证明其校验范围，不能替代许可审阅。

以上没有将大量 crate 统称侵权，也没有宣称完整合规。发行仍未放行。
