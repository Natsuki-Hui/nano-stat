# Bridge 非 AOT 自包含发布对照（仅构建，不运行）

日期：2026-12-12（Asia/Shanghai）。仓库 HEAD：`45a02d7f0020a550b85826a4fe96394d69d72104`。

## 结论与范围

- **构建通过**：同一份桥输入，命令行关闭 NativeAOT、关闭裁剪、显式关闭单文件，发布自包含 `win-x64`。
- **不是 NativeAOT**：包内含 .NET 8.0.34 CoreCLR/JIT。SCD 不要求目标机器另装系统 .NET，但仍可能依赖 Windows/原生组件；本次没有运行桥、任何新产物或 `--help`，不能据此宣称兼容性/硬件运行通过。
- **blocked / 未测**：真实硬件采集、WMI/驱动路径、干净机器部署、各 Windows 版本兼容性、启动性能、实际运行内存、硬件副作用、完整发行许可闭包审核。未运行测试，测试退出码为 `null`，不是 0。
- 不修改产品默认模式、源码或产品锁；不安装驱动/系统运行时、不覆盖旧产物或日常安装、不 commit、不 push。NuGet 正常网络/缓存访问属于授权 restore。
- SCD 的运行时、框架 DLL 与未裁剪依赖扩大了**发行审查和许可交付范围**；文件数量不等于许可证数量，也不能因本次 0 warning 便认定许可已闭合。

## 证据入口

全部隔离证据：[本轮证据目录](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/>)；产物：[JIT 发布目录](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/final/publish/>)。

- [机器可读对照汇总](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/comparison-summary.json>)、[体积与文件名差异](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/payload-diff.json>)。
- [JIT 全量逐文件大小/SHA256/版本 JSON](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.json>)、[CSV](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.csv>)。
- [旧 AOT 发布目录](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/publish/>)、[旧构建脚本](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish.ps1>)仅只读；[本轮复核旧 AOT 清单](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/aot-payload-after.json>)。

## 体积（未压缩磁盘文件字节之和）

| 口径 | 旧 NativeAOT | 非 AOT SCD | 增量 |
|---|---:|---:|---:|
| 整个 publish，包含 PDB | 4 文件 / 45,496,104 bytes | 199 文件 / 79,227,087 bytes | +195 文件 / +33,730,983 bytes；1.7414× |
| 同样排除所有 PDB，仅统计对比，不删除文件 | 3 文件 / 11,101,992 bytes | 198 文件 / 79,191,615 bytes | +195 文件 / +68,089,623 bytes；7.1331× |

旧 AOT PDB 为 34,394,112 bytes，本次 PDB 为 35,472 bytes，故只看含符号总量会弱化实际交付体积差异。以上不是压缩包尺寸，不是经过许可/部署验证的正式发行清单。

旧 AOT EXE：9,518,592 bytes，SHA256 `669E9A026B1F1B3AD7C65C8DB60613D73ED7D0DD042028EE715A37348137DF25`（与给定证据一致）。本次 EXE 仅为 151,552-byte apphost，SHA256 `BDC720727BD261953AC5566BBD4F51A30220BF809D7639D2C7B1ED6BCED9BBB2`；不能拿这一个小 EXE 当成完整产品大小。托管桥 DLL 为 40,960 bytes，SHA256 `ACF113CA54B47CF4C23B587F2C1F4CCE72A4D2D93E71057C7A775EF51B6D3C29`。

## 构建流程与退出码

所有构建步骤使用以下命令行属性，项目文本保持逐字节不变：

```text
-p:Configuration=Release
-p:PublishAot=false
-p:PublishTrimmed=false
-p:SelfContained=true
-p:RuntimeIdentifier=win-x64
-p:PublishSingleFile=false
```

另将 `BaseIntermediateOutputPath`、`MSBuildProjectExtensionsPath`、`BaseOutputPath`、`PublishDir` 定位于本轮唯一隔离目录，分别使用 `initial`、`diagnostic`、`final` 三组目录；临时目录也隔离。没有加载 VC 环境。

| 步骤 | 退出码 | 结果 / 日志 |
|---|---:|---|
| 原产品锁复制件 `restore --locked-mode` | 1 | 预期集合差异：NU1004；0 warning / 1 error。[完整日志](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/01-locked-restore.log>) |
| 副本 `restore -p:RestoreLockedMode=false` | 0 | 仅生成诊断锁；没有改 PackageReference 版本、没有使用 `--force-evaluate`。[完整日志](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/02-diagnostic-restore.log>) |
| 全新 final obj `restore --locked-mode` | 0 | 诊断锁验证通过；0 warning / 0 error。[完整日志](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/03-locked-restore.log>) |
| `publish --no-restore` | 0 | 0 warning / 0 error。[完整日志](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/03-publish.log>) |
| 静态清单与输入边界检查 | 0 | 现有 tracked 文件无变化，旧产物无变化。[检查证据](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/evidence-checks.json>) |
| 桥运行 / 测试 / 硬件验证 | null | **blocked：本轮授权禁止执行任何产物** |

脚本与完整参数：[初始还原](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/01-locked-restore.ps1>)、[诊断还原](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/02-diagnostic-restore.ps1>)、[锁定还原及发布](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/03-locked-restore-publish.ps1>)、[证据生成](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/04-evidence.ps1>)；[warning/error 摘录](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/warnings-errors.json>)。

## 锁与依赖差异

原锁 SHA256 `7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564`；诊断锁 SHA256 `8AF2808041023CD8AB99F78F1B168508571CF82559D81C16294A50E8C3C8272A`，最终 locked restore / publish 前后不变。

锁变化只有以下 4 个目标条目移除（3 个唯一包）；**所有共同包版本和 contentHash 均未漂移**：

| target | 移除包 | 原版本 |
|---|---|---|
| net8.0 | Microsoft.DotNet.ILCompiler | 8.0.34 |
| net8.0 | Microsoft.NET.ILLink.Tasks | 8.0.34 |
| net8.0/win-x64 | Microsoft.DotNet.ILCompiler | 8.0.34 |
| net8.0/win-x64 | runtime.win-x64.Microsoft.DotNet.ILCompiler | 8.0.34 |

[完整结构化锁差异](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/lock-comparison.json>)、[诊断锁](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/src/packages.lock.json>)。

发布 deps 中包含项目、`runtimepack.Microsoft.NETCore.App.Runtime.win-x64/8.0.34` 及 10 个包：LibreHardwareMonitorLib 0.9.6、BlackSharp.Core 1.0.7、DiskInfoToolkit 1.1.2、HidSharp 2.6.4、Mono.Posix.NETStandard 1.0.0、RAMSPDToolkit-NDD 1.4.2、System.CodeDom 10.0.2、System.IO.Ports 10.0.3、System.Management 10.0.2、System.Threading.AccessControl 10.0.3。运行时包是 SDK 框架解析的一部分，不要将锁中移除 AOT 工具误读为发布运行时依赖变少。

[完整 deps](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/final/publish/lhm-bridge.deps.json>)、[runtimeconfig](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/final/publish/lhm-bridge.runtimeconfig.json>)、[deps 库表](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/deps-libraries.json>)。

runtimeconfig 使用 `includedFrameworks` 指向 Microsoft.NETCore.App 8.0.34。发布目录实际包含 CoreCLR、JIT、hostfxr、hostpolicy 以及框架 DLL，保留两个 MonoPosix helper DLL。关闭裁剪意味着不再主动裁掉这些相关托管依赖；**不代表 System.Management/WMI 或硬件驱动路径已通过运行验证**。

## 工具、输入与保护边界

- SDK 10.0.405，MSBuild 18.9.25+13555f31c6，主机 dotnet 10.0.16，Windows 10.0.26300，RID win-x64。目标/包含运行时 net8.0 / 8.0.34。[SDK 信息](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/dotnet-info.log>)。
- 开始前查询本地 NuGet 缓存及源；原锁 net8.0 的 29 个包均已缓存，恢复日志访问/复用漏洞索引。没有执行安装系统运行时的命令。[缓存检查](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/cache-before.json>)、[NuGet 缓存目录](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/nuget-locals.log>)、[NuGet 源](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/nuget-sources.log>)。
- 五个输入复制时 SHA256 逐字节一致，四个源/项目副本始终不变，仅独立副本锁按授权变更。产品五文件保持原始哈希；与旧 AOT 构建输入五文件也一致。[输入前](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/inputs-before.json>)、[输入后](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/inputs-after.json>)、[AOT 输入同一性](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/aot-input-comparison.json>)。
- 全仓现有 tracked 文件逐文件哈希无变化；旧 AOT 四个发布文件逐文件哈希无变化。仅新增本文档以及被忽略的唯一隔离证据目录。[tracked 前](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/tracked-before.json>)、[tracked 后](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/tracked-after.json>)。
- 此为已有旧产物与本轮隔离构建的对照，不是重新构建旧 AOT；旧 AOT 命令另外使用过关闭共享编译、展开裁剪警告等诊断选项，构建路径/时间不同。不能用本次比较宣称 bit-reproducible。

## CLI 依据

通过 Context7 查询官方文档：[restore / locked-mode](https://github.com/dotnet/docs/blob/main/docs/core/tools/dotnet-restore.md)、[发布模型 / SCD](https://github.com/dotnet/docs/blob/main/docs/core/deploying/index.md)、[NativeAOT 与 JIT 区别](https://github.com/dotnet/docs/blob/main/docs/core/deploying/native-aot/index.md)、[CLI 关闭裁剪](https://github.com/dotnet/docs/blob/main/docs/core/tools/sdk-errors/netsdk1144.md)、[单文件属于独立发布选项](https://github.com/dotnet/docs/blob/main/docs/core/deploying/single-file/overview.md)。
