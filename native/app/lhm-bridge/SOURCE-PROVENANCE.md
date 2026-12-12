# LHM 桥来源与新基线边界

更新日期：2026-12-12。**当前目录已从五键历史恢复件推进为新的、可追溯的六键候选基线，仍不是现存二进制的等价源码声明。**

## 当前候选：新实现，不冒充旧 EXE 复现

- [Program.cs](<Program.cs>)现在只是入口；新增 [BridgeCore.cs](<BridgeCore.cs>)承载无硬件依赖的协议、传感器选择和生命周期；[LhmHardware.cs](<LhmHardware.cs>)承载 LHM/注册表适配。
- 新增 `igpu_power`、`protocol_version=1`、`sample/initializing/retrying`、15 秒重试、初始化前启动 EOF watcher、单一 `finally` Close 所有权、stderr 诊断隔离。具体语义、取消边界及兼容风险见 [候选验证报告](<BASELINE-VALIDATION.md>)。
- 原有五键源码仍可从下方历史 commit/blob 提取；当前源码**不再匹配**原 Program SHA-256/blob。新增测试仅链接纯核心，不引用 LHM，不会调用真实 `Computer.Open/Update`。
- 产品框架/包版本/依赖锁没有升级：`net8.0`、LHM `0.9.6`、ILCompiler/ILLink `8.0.34`，产品锁 SHA-256 仍为 `7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564`。
- 原 [保全桥](<../lhm-bridge.exe>)仍为 9,413,120 字节、SHA-256 `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C`，没有覆盖、移动或执行。新候选仅发布到独占诊断目录，没有纳入自动运行路径。
- 当前只证明纯测试与锁定编译；详细 AOT 告警仍存在，硬件运行与正式分发验收未做，**发布仍阻断**。不得用“可编译”替代 AOT 兼容性或清理保证。

## 历史恢复与首次锁定诊断记录（下文均描述改造前状态）

以下记录保留原证据、历史哈希及第一次诊断结果；其中“本轮”“恢复源码”“Program 哈希”均指首次恢复时，不是上节的新候选。旧五键、缺重试等事实现在作为差异依据，而非当前实现说明。

### 已核验来源

- commit：`31689e0f2d2dd2fb9c034e49a42f3453e47710b4`。
- [Program.cs](<Program.cs>)来自历史路径 `src-tauri/lhm-bridge/Program.cs`；Git blob `3aaa6997dcde86b55eb6e179449919d8bbc117ba`。
- [lhm-bridge.csproj](<lhm-bridge.csproj>)的恢复基线来自历史路径 `src-tauri/lhm-bridge/lhm-bridge.csproj`；原 Git blob `3f34426bba7c06f20cdb3addae842e8138d6f21d`。本轮仅新增锁文件属性及说明注释，当前项目文件不再声称逐字等于历史 blob。
- 两份历史基线最后实际修改的可达提交为 `d01adab6444caab4c745af4e8eb40582349068cc`，与上述恢复来源提交内容相同。复制时校验原始 blob；没有更改保全二进制。
- 可达历史和 reflog 共 62 个提交，5 个桥 C# blob 均无 `igpu_power`。内部对象 `7f33cf3dc24bd7d0f64cefadbab5dde4c464d39b` 是 tree 而非 commit，只保留当前同一份桥 EXE，没有 C# 源码。

## 不匹配与发布阻断

[保全的现存桥](<../lhm-bridge.exe>)为 9,413,120 字节，SHA-256 `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C`。

恢复源码输出 `cpu_temp/gpu_temp/mb_temp/cpu_power/timestamp`，但 [当前 Rust 消费者](<../src/hardware/lhm.rs>)及 [历史六键合同](<../../../docs/PROGRESS.md#L146-L154>)还包含 `igpu_power`。旧源码缺该字段和采集逻辑；Rust 将缺键解析为 None，不会报错，因此“JSON 可解析”并不表示能力等价。

恢复源码没有 Rust 注释所说的 15 秒驱动就绪重试；stdin EOF watcher 已有，但启动在初始化之后，并使用 Environment.Exit(0)，不保证执行 computer.Close()。本轮暂不改变采集算法。

新源码构建只能放入独立 publish 目录用于协议验证，不可替换现存桥或自动被运行程序优先选中。在找到对应后续源码，或明确补齐、审查并验收新桥前，最终发布保持阻断。历史文档中后续提交 `9a66ae1/5b25665/df04976` 在本仓库均 missing，不能伪称已经恢复。

## 依赖证据边界

[项目文件](<lhm-bridge.csproj>)仍声明 `net8.0`、NativeAOT、`LibreHardwareMonitorLib 0.9.6`，没有升级这些值、变更采集源码或安装驱动。新增 `RestorePackagesWithLockFile=true` 和 `RestoreLockedMode=true`，默认拒绝依赖闭包漂移。初次生成时仅该命令显式传入 `-p:RestoreLockedMode=false`，之后使用 `--locked-mode`，发布使用 `--no-restore`。

2026-12-12 新生成的 [packages.lock.json](<packages.lock.json>)是**当前工具链首次捕获的新诊断依赖基线**，不是历史锁文件恢复。历史文字里的 ILCompiler `8.0.33` 无法证明原构建链；本机 SDK `10.0.404`、`10.0.405` 对 net8.0 的默认工具包均为 `8.0.34`。本轮使用 `10.0.405` 实际解析的 `8.0.34`，没有伪造 `Known*` metadata 来假复刻 `8.0.33`；这不是旧 EXE 的复现或升级认证。

### 官方规则与锁范围

- 已通过 Context7 和 [Microsoft NuGet 官方文档](https://learn.microsoft.com/en-us/nuget/consume-packages/package-references-in-project-files#locking-dependencies)核验：`RestorePackagesWithLockFile` 生成锁；locked mode 要么恢复锁中的包，要么失败；应用项目应将锁纳入源码管理。本轮未执行 git add/commit。
- [NativeAOT 官方文档](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/)要求明确 RID 及 Windows C++ 工具链，且编译成功不消除 trimming/AOT 兼容性警告。
- 锁格式 v1，具有 `net8.0`（29 项）和 `net8.0/win-x64`（23 项，RID 增量；不能将两组数量相加当作唯一包数）。记录版本、依赖边及 NuGet `contentHash`。本次只验证 `win-x64`，未验证其他 RID 或跨平台运行。
- SDK 隐式 PackageReference 已进入锁：`Microsoft.DotNet.ILCompiler 8.0.34`、`Microsoft.NET.ILLink.Tasks 8.0.34`，以及 RID 包 `runtime.win-x64.Microsoft.DotNet.ILCompiler 8.0.34`。
- 关键传递包：`BlackSharp.Core 1.0.7`、`DiskInfoToolkit 1.1.2`、`HidSharp 2.6.4`、`Mono.Posix.NETStandard 1.0.0`、`RAMSPDToolkit-NDD 1.4.2`、`System.Management/System.CodeDom 10.0.2`、`System.IO.Ports/System.Threading.AccessControl 10.0.3`。这些是 LHM 0.9.6 的当前真实解析闭包，不是将 TargetFramework 升到 net10.0。
- **未覆盖**：SDK、Roslyn、MSBuild、VC/link、Windows SDK 本体；SDK 的 framework reference/runtime/host packs 属 `downloadDependencies`，不全在锁中。具体 `8.0.34` 下载依赖见 [恢复规格](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/locked/obj/lhm-bridge.csproj.nuget.dgspec.json>)，关键工具另存 [SHA-256 记录](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/compiler-hashes.json>)。本轮没有新增 SDK 全局锁，也未证明跨工具链或逐字节可复现；更换 SDK 必须重新审核，不能靠解除 locked mode 静默漂移。

### 执行环境和隔离命令

诊断日期：2026-12-12，Asia/Shanghai。仓库当时 HEAD `7584c33a70932b5dc809e9a81210d76777838193`，不改变上述历史源码的来源提交。

- `dotnet 10.0.405`；MSBuild `18.9.25+13555f31c`；NuGet `7.9.1-rc.57119+13555f31c663b9fca05fc48a172e8be68c334d5c.13555f31c663b9fca05fc48a172e8be68c334d5c`。
- 已安装 `D:\VSBuildTools`；VC Tools `14.44.35207`；Windows SDK `10.0.26100.0`。仅在子进程调用已有 vcvars64，不安装全局工具或组件。
- NuGet 源 `https://api.nuget.org/v3/index.json`，正常读写默认用户 `.nuget/packages` 缓存；未改 NuGet 配置。
- 所有本轮诊断输出、中间产物和命令脚本仅位于新建独占目录 `native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e`，没有清理旧输出或写入日常安装。每次 restore/publish 都显式设置 BaseIntermediateOutputPath、MSBuildProjectExtensionsPath、BaseOutputPath、PublishDir，TEMP/TMP 也限定到该目录的独立子目录。

以下为实际命令的等价参数展开，`$D` 为上述独占目录的绝对路径，`$P` 为项目文件绝对路径；精确执行脚本及逐项结果见后文链接。复测须新建另一个带日期的独占目录，不复用或覆盖此证据目录。

```powershell
$P = 'C:\Users\16781\Documents\GitHub\nano-stat\native\app\lhm-bridge\lhm-bridge.csproj'
$D = 'C:\Users\16781\Documents\GitHub\nano-stat\native-prototype\.runtime\bridge-lock-20261212-122442-c3b9795e'

# 初次生成：仅这一次显式解除 locked mode。
dotnet restore $P --use-lock-file --runtime win-x64 --verbosity normal `
  -p:RestoreLockedMode=false -p:Configuration=Release -p:SelfContained=true `
  "-p:BaseIntermediateOutputPath=$D\generate\obj\" `
  "-p:MSBuildProjectExtensionsPath=$D\generate\obj\" `
  "-p:BaseOutputPath=$D\generate\bin\" "-p:PublishDir=$D\generate\publish\"

# 验证：使用全新 locked/obj，不是清理已有目录。
dotnet restore $P --locked-mode --runtime win-x64 --verbosity normal `
  -p:Configuration=Release -p:SelfContained=true `
  "-p:BaseIntermediateOutputPath=$D\locked\obj\" `
  "-p:MSBuildProjectExtensionsPath=$D\locked\obj\" `
  "-p:BaseOutputPath=$D\locked\bin\" "-p:PublishDir=$D\locked\publish\"

# 已有 vcvars64.bat 环境内；不再 restore，也不执行输出 EXE。
dotnet publish $P --no-restore --runtime win-x64 --configuration Release --verbosity normal `
  -p:SelfContained=true -p:RestoreLockedMode=true -p:UseSharedCompilation=false `
  "-p:BaseIntermediateOutputPath=$D\locked\obj/" `
  "-p:MSBuildProjectExtensionsPath=$D\locked\obj/" `
  "-p:BaseOutputPath=$D\locked\bin/" "-p:PublishDir=$D\publish/"
```

### 验证结果及准确风险

| 步骤 | 结果 | 本地证据 |
| --- | --- | --- |
| 初次锁生成 | exit 0，0 警告/0 错误，1 分 28.53 秒 | [脚本](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/restore-generate.ps1>)、[日志](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/restore-generate.log>) |
| 新中间目录 locked restore | exit 0，0 警告/0 错误，1.27 秒，锁哈希未变 | [脚本](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/restore-locked.ps1>)、[日志](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/restore-locked.log>)、[结果](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/restore-locked-result.json>) |
| 隔离 NativeAOT publish | exit 0，7 警告/0 错误，16.44 秒，锁哈希未变 | [脚本](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-diagnostic.ps1>)、[精确命令](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-command.txt>)、[日志](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-diagnostic.log>)、[结果](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-result.json>) |

初次下载曾出现 `Received an unexpected EOF or 0 bytes from the transport stream.` 及 `The SSL connection could not be established, see inner exception.`；NuGet 自身重试后成功，不是通过换版本或忽略失败完成。

发布的 7 条警告为 LHM、BlackSharp.Core、System.Management 各 `IL2104` + `IL3053`，HidSharp 一条 `IL2104`。此外 [ILC 诊断](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-diagnostic.log#L237-L246>)明确报告部分生成的 MEGARAID/CSMI marshal 方法 `will always throw because: Failed to load type 'Byte[]' from assembly '?'`，以及 WbemContext/WbemObjectTextSrc/WbemStatusCodeText 构造函数 `will always throw because: Invalid IL or CLR metadata`。本轮没有消警、改源码或运行传感器路径；是否触达这些路径尚未验证，不能将 exit 0 写成 AOT 兼容性通过。

### 哈希保全

- [依赖锁](<packages.lock.json>) SHA-256：`7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564`；locked restore 和 publish 前后均一致。
- [Program.cs](<Program.cs>) SHA-256：`78FAB1A452B684762D66F56C50C18B0F5C0B4ABC507B726B472230B0C04F6ACC`；Git blob 仍 `3aaa6997dcde86b55eb6e179449919d8bbc117ba`。
- [现存桥](<../lhm-bridge.exe>)仍为开头记录的 `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C`，未替换、未执行。
- 以下均是**未执行的诊断产物**；完整路径、字节数和 SHA-256 另见 [产物哈希记录](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish-hashes.json>)。

| 诊断产物 | 字节数 | SHA-256 |
| --- | ---: | --- |
| [lhm-bridge.exe](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish/lhm-bridge.exe>) | 9,410,560 | `6EA453232520C3302B5FCDF4624FC35EC7DA152C3E30F5631CEFFA8EA731DB7B` |
| [lhm-bridge.pdb](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish/lhm-bridge.pdb>) | 33,828,864 | `E408639F6D81A470D363583F652B3791556E6438B5070D1BBC4EAD298C3E628F` |
| [libMonoPosixHelper.dll](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish/libMonoPosixHelper.dll>) | 1,495,800 | `B16F77C155A36559A44DA32E17E0BF63D899DB0BB48C6590BC8EBA7BB0FF87A8` |
| [MonoPosixHelper.dll](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/publish/MonoPosixHelper.dll>) | 87,600 | `A57141B26D6EA3326B165BDCB15CA2BCD34737370F52358E12FFC8DF41B92C62` |

注意：本次 publish 除 EXE/PDB 外仍输出两个 MonoPosix helper DLL，因此原项目注释的“单文件”不能代替实际包内容验证；本轮没有移除这些依赖产物。

### 许可的下一步来源

本轮只记录已下载 NuGet 元数据和来源线索，**尚未完成可分发许可包/完整第三方审计**。下列 repository commit 是 NuGet 声明的对应版本来源，不自动证明所有嵌入二进制的来源等价。原始 nuspec 快照和 nupkg SHA-256 见 [包证据记录](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/package-evidence-hashes.json>)。

| 包 | 元数据许可/下一步来源 |
| --- | --- |
| LibreHardwareMonitorLib 0.9.6 | MPL-2.0；[包页](https://www.nuget.org/packages/LibreHardwareMonitorLib/0.9.6)、[源码 commit](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/3d331e3370efb858411f19511373eff65a218701)、[该 commit 许可正文（已读取）](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LICENSE)。继续核验内嵌 PawnIO/其他组件 notices 和对应源，不能以主仓 MPL 一笔代过。 |
| DiskInfoToolkit 1.1.2 | MPL-2.0；[声明源码 commit](https://github.com/Blacktempel/DiskInfoToolkit/tree/25319eae5781e75bcf141e844ceab2afe94d40ea)。 |
| RAMSPDToolkit-NDD 1.4.2 | MPL-2.0；[声明源码 commit](https://github.com/Blacktempel/RAMSPDToolkit/tree/3b47b960e0830fef344624ad5e389675d5f0a1ce)。 |
| BlackSharp.Core 1.0.7 | MPL-2.0；[声明源码 commit](https://github.com/Blacktempel/BlackSharp/tree/c70b735c6cec123ee8a046ac4a0bc6c606f52cf0)。 |
| HidSharp 2.6.4 | 包内 [LICENSE.txt 快照](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/license-metadata/HidSharp-2.6.4-LICENSE.txt>)为 Apache-2.0；继续检查 NOTICE、版本源码及打包保留要求。 |
| Mono.Posix.NETStandard 1.0.0 | nuspec 只给 [licenseUrl](https://go.microsoft.com/fwlink/?linkid=869050) 和 [projectUrl](https://go.microsoft.com/fwlink/?linkid=869051)；首次网页读取被跨域重定向限制，尚未核验最终正文。必须继续核验托管包与实际分发的两个 helper DLL，不能凭包名猜许可。 |
| Microsoft 包/NativeAOT 运行时 | 已读取 System.Management 10.0.2 与 ILCompiler 8.0.34 nuspec，均声明 MIT；ILCompiler [声明源码 commit](https://github.com/dotnet/runtime/tree/b455eab3a099cbec2bbd8e5b1b4703177c325284)。仍须逐项收集运行时及嵌入组件 LICENSE/THIRD-PARTY-NOTICES；编译工具自身与分发组件分开审计。 |

**结论：依赖锁生成、locked restore 和隔离诊断编译已完成；现存 EXE 来源证明、五键/六键协议等价、15 秒重试、硬件运行行为、AOT 告警处置及完整许可仍未完成。诊断成功不得解除这些发布阻断。**
