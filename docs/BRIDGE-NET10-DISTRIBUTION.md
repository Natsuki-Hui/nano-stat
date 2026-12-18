# .NET 10 隔离桥：分发来源与许可待审项

**203 个文件均能对应到本机来源；发行仍被阻止。** 这里核对的是[隔离构建](<BRIDGE-NET10-CANDIDATE.md>)的完整输出（含 PDB，85,658,223 字节），不是已集成的 Native 便携应用。核验基点 `1474ae23bcaed840216f0d482574b1aa993abc0c`，构建源码基点 `983c73a34be26d6623a86a5a0aa01b592ed23359`。本次没有重建或运行桥。

## 文件从哪里来

| 来源 | 文件数 | 已核实的范围 |
|---|---:|---|
| Microsoft.NETCore.App.Runtime.win-x64 10.0.16 | 187 | 发布文件、解包缓存和精确 nupkg 成员的长度及 SHA-256 一致 |
| 9 个 NuGet 包 | 11 | 同上，另核对实际 win-x64 资产；Mono 包提供 1 个托管文件和 2 个原生辅助文件 |
| 项目托管 DLL | 1 | 发布文件与 bin、obj 输出一致 |
| apphost、PDB、deps、runtimeconfig | 4 | 对应本次生成输出；未重新执行生成过程，也未复现模板变换 |

前三行共 199 项，对应 [deps](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/publish/lhm-bridge.deps.json>)。其余 4 项同样纳入[完整清单](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload.json>)。12 条顶层记录是 9 个包、运行时包、宿主模板包和项目；另有 18 个未部署的锁定包，不能把锁中每一项都算成分发文件。

**更正旧构建报告的“无 runtime 资产”说法。** [还原结果](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/obj/project.assets.json#L1570-L1582>)中 `System.IO.FileSystem.AccessControl` 5.0.0 有 Windows runtime 候选，但最终没有作为包节点进入 deps。实际发布的 FileSystem 和 Threading 两个 AccessControl DLL 都来自 10.0.16 运行时包。包内有候选与发布时选中是两件事。

## 20 项嵌入资源：封存摘要勘误

[原摘要第 40 行](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/collection-01/review-summary.json#L40>)误将 18 项归给 LHM。按[资源逐行记录](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/collection-01/EMBEDDED.json>)、实际 PE 元数据、资源区和保留原字节核对，正确分布如下。终态库存的 20 行正确，不回写封存原件。

| 所在程序集 | 数量 | 内容 |
|---|---:|---|
| LibreHardwareMonitorLib | 12 | PawnIo 模块 |
| DiskInfoToolkit | 2 | 压缩的 PCI、USB ID 数据库 |
| System.CodeDom、System.IO.Ports、System.Management | 各 2，共 6 | 各一份 FxResources 资源和 ILLink 替换描述 |

这些资源已包含在 5 个文件内，不能再加到 203 上。所在程序集不等于版权归属；尤其不能由父包表达式推定 PawnIo 或数据库的许可。

## 哪些材料还缺

[材料清单](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/collection-01/MATERIALS.json>)有 90 条引用（53 条归档成员、33 条本地文件、4 条候选源码副本），按原始内容去重后 65 份。包含元数据和附录，不是 65 份许可证。独立审阅未发现孤立、重复或悬空的引用 ID。

下表 **8 个已部署包**的本机精确 nupkg 内未找到主许可正文。这个判断仅适用于所核归档，不表示上游没有提供授权。

| 包及精确版本 | 本次增补后的判断 |
|---|---|
| BlackSharp.Core 1.0.7、DiskInfoToolkit 1.1.2、RAMSPDToolkit-NDD 1.4.2 | 本行三包的归档均声明 MPL-2.0，版权字段均为 `Florian K.`。三个包各自的 `repository commit` 与部署 DLL 的 `ProductVersion` 后缀一致，三个提交中均找到 MPL-2.0 原文。这是来源映射，不是许可证选择，也未核验构建等价。DiskInfoToolkit 的第三方原文另列 CrystalDiskInfo 作者 hiyohiyo；PCI ID 数据头给出 GPL-2.0-or-later 或三条款 BSD 两种选项，USB ID 按换行规范化后才和固定提交的上游源文件吻合，均不从父包 MPL 推定适用范围或发行权。 |
| LibreHardwareMonitorLib 0.9.6 | 归档声明 MPL-2.0，版权字段为 `LibreHardwareMonitor`。仓库提交与 DLL 版本后缀一致；提交内找到 12 个嵌入 PawnIo 模块逐一匹配的原始 Git blob，并取得项目 LICENSE 与第三方通知（含 PawnIO.Modules 的 LGPL-2.1 正文）。这只能证明固定提交中存在相同字节；未确定这些预编译模块的来源版本、版权、具体许可适用性或通知义务。 |
| Mono.Posix.NETStandard 1.0.0 | NuGet Catalog、归档和 repository signature 已独立核实；上游 XamarinComponents 的固定配方为源码线索，明确指向 Mono 5.8.0.127、Jenkins helper build 46 和容器构建。托管 DLL 的 CodeView 路径和两个 native DLL 的构建路径标记与配方相符，但尚未证明该 recipe revision 就是发布包实际 recipe，也未取得/验证 Jenkins helper 构建件。无 license expression；仓库级 Mono LICENSE 不能单独确立三个产物的适用许可。许可适用与完整构建来源仍待审。 |
| System.CodeDom 10.0.2、System.IO.Ports 10.0.3、System.Management 10.0.2 | 各精确包表达 MIT，仓库声明共同为 `dotnet/dotnet`；两个唯一提交均取得并核对仓库根和 `src/runtime` 的 MIT 原文及第三方通知。具体地，System.CodeDom 与 System.Management 共用提交 `4452502…`，System.IO.Ports 用提交 `c2435c3…`；三个部署 DLL 的 `ProductVersion` 后缀各自吻合。通知适用范围仍需审；未将框架仓库通知整体认定为三个程序集各自需随附的完整列表。三个程序集的 6 项 FxResources/ILLink 资源现已分别追溯到固定提交的源码输入，并按重建字节/资源键值比对；见[增补记录](<../native-prototype/licenses/net10-dependencies/MS-RESOURCES.json>)。 |

新增的 [上游来源审阅记录](<../native-prototype/licenses/net10-dependencies/REVIEW.json>)逐包映射精确归档身份、nuspec、署名元数据、固定提交、Git tree/blob、部署 DLL 与嵌入资源；9 份按字节去重的原文（421,694 字节）分别为：[BlackSharp MPL](<../native-prototype/licenses/net10-dependencies/originals/BlackSharp-MPL.txt>)、[DiskInfoToolkit/RAMSPDToolkit MPL](<../native-prototype/licenses/net10-dependencies/originals/DiskInfoToolkit-RAMSPDToolkit-MPL.txt>)、[DiskInfoToolkit 通知](<../native-prototype/licenses/net10-dependencies/originals/DiskInfoToolkit-NOTICES.txt>)、[LHM MPL](<../native-prototype/licenses/net10-dependencies/originals/LibreHardwareMonitor-MPL.txt>)、[LHM 通知](<../native-prototype/licenses/net10-dependencies/originals/LibreHardwareMonitor-NOTICES.txt>)、[dotnet MIT](<../native-prototype/licenses/net10-dependencies/originals/dotnet-MIT.txt>)、[dotnet 通知](<../native-prototype/licenses/net10-dependencies/originals/dotnet-NOTICES.txt>)、[runtime MIT](<../native-prototype/licenses/net10-dependencies/originals/runtime-MIT.txt>)和[runtime 通知](<../native-prototype/licenses/net10-dependencies/originals/runtime-NOTICES.txt>)。对 14 个上游原文路径的实际文件，按 Git blob SHA-1 校验；两个 dotnet 提交各自独立绑定 4 个文件，共 6 个上游固定提交。GitHub 的提交验证状态中，仅 LHM 提交为 `valid`，另 5 个报告 `unsigned`；提交哈希绑定内容，不等于已认证作者身份。上述是技术溯源证据，不是法律意见、适用范围判定或发布授权。原库存的 29 条记录保持不动。

另需分别审阅：

- **已收原件**：HidSharp 2.6.4 的 `material-0004` 包含 James F. Bellinger 署名与 Apache 2.0 第 4 节，仍需判断通知义务。运行时包的 `material-0052` 和 `material-0053` 分别保留许可正文与 83,209 字节第三方通知；MIT 表达式不替代通知。
- **宿主模板**：原库存只找到本机模板，未找到对应 nupkg。后续从官方归档补齐了精确版本的三个原件，见下节。仍须审查通知适用范围和模板变换。
- **项目与交付**：核实生成文件、PDB 分发范围、项目版权及对应源码交付。保留 Evan Lau 与维护者 Hui 的不同角色。历史 MPL 模板不是精确版本的包内原件。

[终态库存](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/collection-01/inventory-final.json>)有 **29 条待审记录**：10 条许可或通知适用性、8 条包内主正文缺失、4 条对应源码及署名待核，另 7 条分别涉及 PawnIo、数据库、未知许可表达式、Mono 文件来源、项目输出、宿主材料、模板变换。记录会交叉，不是 29 个独立法律缺陷。此前 [Rust 许可审阅](<LICENSE-CHOICE-REVIEW.md>)的 97 条阻塞、73 个组件属于另一范围，不能替代或简单相加。

## 宿主模板补充核验（2026-12-13）

在 `5e4573a` 之后，从 [NuGet 官方归档](https://api.nuget.org/v3-flatcontainer/microsoft.netcore.app.host.win-x64/10.0.16/microsoft.netcore.app.host.win-x64.10.0.16.nupkg) 独立取得 Microsoft.NETCore.App.Host.win-x64 10.0.16。归档 5,799,662 字节，SHA-256 `d62e00bbc67dcf36519f938fc36cda246da8db8c06ac9df98f31bac9b3206555`。这是下载字节的摘要，不是 NuGet contentHash；归档含签名文件，未验签。

- [来源记录](<../native-prototype/licenses/net10-hostpack/REVIEW.json>)：包内 `runtimes/win-x64/native/apphost.exe` 与原库存记录的本机模板逐字节相同（160,768 字节）。它不是发布目录中生成后的 `lhm-bridge.exe`（162,304 字节）。本次没有重放生成过程，也不证明本机模板最初的安装渠道。
- [包元数据](<../native-prototype/licenses/net10-hostpack/Microsoft.NETCore.App.Host.win-x64.nuspec>)注明 MIT、Microsoft 和仓库提交 `70751fcf866e05a69b085a8d9e233b5da81aef80`。[许可正文](<../native-prototype/licenses/net10-hostpack/LICENSE.TXT>)保留 .NET Foundation and Contributors 署名；[第三方通知](<../native-prototype/licenses/net10-hostpack/THIRD-PARTY-NOTICES.TXT>)单独保存。两份原文分别与运行时包的 `material-0052`、`material-0053` 字节一致，但来源独立，不能仅凭相同内容判定适用范围。
- 宿主包只提供模板，不属于上表 8 个缺主正文的已部署包。补充材料未写入封存库存，不将原有 29 条记录改成 28 条，也不改变发布目录的文件集合或放行状态。

## 微软包嵌入资源增补（2026-12-14）

[独立比对记录](<../native-prototype/licenses/net10-dependencies/MS-RESOURCES.json>)列出三个部署 DLL、各自提交下的 `Strings.resx` 和两次提交共有的四份构建输入。对 11 个「提交 + 路径」组合，核对 GitHub 返回的 Git blob SHA-1 与长度，并记录原始字节的 SHA-256。

| 程序集 | 完全相同的字符串键值对 | FxResources 字节 | ILLink 字节 |
|---|---:|---:|---:|
| System.CodeDom | 22 | 3,007 | 834 |
| System.IO.Ports | 44 | 5,840 | 837 |
| System.Management | 79 | 10,152 | 843 |

在 .NET 10.0.15 下按键名匹配全部 145 对键值，以 `Ordinal` 比较键名和内容，不折叠大小写、不规范化字符串。用 `ResourceWriter` 重新序列化三份字符串资源。另将程序集名和资源名代入 ILLink 模板，只保留 `linker` 的直接子元素，再以 UTF-8 BOM、CRLF、缩进、无 XML 声明写出。六份输出与封存资源逐字节相同。

未运行候选程序集、上游代码或 MSBuild 任务。以上只证明资源可从固定输入复现，不证明整个 DLL 构建等价、签名真实性、许可适用范围或发布权。原库存的 29 条记录不变，发行仍被阻止。

## Mono.Posix.NETStandard 上游来源补充（2026-12-14）

[Mono 专项记录](<../native-prototype/licenses/net10-dependencies/MONO-REVIEW.json>)绑定 NuGet registration/catalog 字段、官方 flat-container 归档、三个实际部署成员以及上游固定源码/打包配方。官方归档 2,841,603 字节；SHA-256 `FC5EB593B318FDFBB615C7D6EC29328EE52BA0AC256005CF40555E0ECD509276`。NuGet Catalog 的 `packageHash` 是整个归档的 SHA-512；不同字段 `contentHash` 是锁文件所用包内容摘要。此前一处误称 Catalog SHA-512 为 contentHash，现已更正。独立下载计算结果与 Catalog `packageHash` 相同；验签输出及隔离锁的 `contentHash` 彼此相同，且不同于归档 SHA-512。`dotnet nuget verify --all` 在 SDK 10.0.405 下报告 repository signature 验证成功，签名主体为 NuGet.org Repository by Microsoft，时间戳为 2018-10-12 11:23:32。签名证明 NuGet.org 仓库签名链下的归档完整性，不证明包内每个文件的作者/来源或许可适用范围。

XamarinComponents 固定提交 `3e44b5c1c98f8196e9f31164693842246fbbc057`（UTC 2018-02-28 16:34:21）的 nuspec、README、Makefile、Docker脚本和测试项目均按 Git blob 校验。配方明确使用 Mono `5.8.0.127`（tag 指向 `1eac626536b401a5eb5352db1af8c35b4b825996`；该提交 committer 时间为 2018-02-08 21:31:22 UTC）、Windows helper Jenkins build `46`、Docker 镜像摘要 `83ea0864…32dad`，并记录从 Jenkins 下载 native helper。nuspec 的 21 个 DLL/RID 目标都唯一匹配 NuGet 归档成员。该 Makefile 对 Mono `Syscall.cs` 应用固定补丁 `PR-7024.patch`，给 `sys_epoll_wait.ee` 和 `sys_poll.ufds` 标注 `[In,Out]`；从固定源文件按精确行应用这两处变更后，共同源映射到的三个归档 DLL 均显示对应 In/Out 参数元数据。

这三个归档 DLL 的完整文件 SHA-256 不同：ref `e2d54b30…5faea`、Win-x64 `be0215d9…2fa7e`、Win-x86 `21c3d43a…a1dd`。三者的 PE 节字节、metadata SHA-256、MVID 和 CodeView 路径/GUID 相同；相对 ref，文件差异位于 PE checksum 与 Authenticode 证书表。当前 Windows 对三份文件均验证为 Xamarin Inc. 签名有效。实际 recipe `build/any` 中间文件没有取得，因此不声称任何归档成员与它的整个文件字节相同。Win-x64 归档文件哈希确与封存候选的部署文件一致；这是部署身份，不是构建重现证明。

NuGet package repository signature 验证成功，不等于上游作者对每个归档文件的署名。Mono Jenkins build 46 的构件未能独立取证，官方下载请求返回 EOF；故 native helper 的部署哈希尚未与 Jenkins 上游构件闭合。两个 helper 的 PE COFF 时间分别为 `2018-02-09T02:42:37Z` 和 `2018-02-09T02:57:31Z`，不是 Mono tag/commit 日期（提交 committer 时间为 `2018-02-08T21:31:22Z`）。上述材料不是二进制可复现构建，不是完整来源闭环。

Mono 固定源码 tag 的仓库级 `LICENSE` 与 `PATENTS.TXT` 均已取得、按 Git blob 核对并保留原始字节；另保存 NuGet Catalog `published` 日期对应的历史 LICENSE。仓库 LICENSE 开头概述 runtime/class libraries 一般适用 MIT，同时列举 BSD 和其他组件；这提供了更具体的审查方向，但仓库汇编本身不能完成三个部署二进制逐一映射、NOTICE/署名适用范围或分发义务判断。PATENTS.TXT 是单独的专利承诺，不是软件许可。`MONO-REVIEW.json` 和 29 条原库存均保留 `review: required`；不选择许可，不解除发行阻塞。

### R93：R73 两个 helper 的构建与署名线索（2026-12-15）

对 R73 `run-01/assembled` 的三份文件逐一复算，与已固定的 NuGet 原包中唯一对应的 win-x64 成员及 `MONO-REVIEW.json` 三方 SHA-256 相同。以下比较使用配方指定的 [Mono 5.8.0.127 提交](https://github.com/mono/mono/tree/1eac626536b401a5eb5352db1af8c35b4b825996)，不是按发布日期估计的 `12cbe9a`。源码按固定提交从 raw.githubusercontent.com 读取，19 个文件均记录长度、SHA-256 和本地计算的 Git blob；GitHub Contents API 限流，未独立核对整棵 Git 树。

| R73 成员 | 可复核的观察 | 不能据此推出 |
|---|---|---|
| `Mono.Posix.NETStandard.dll` | PE 元数据版本 `1.0.0.0`，MVID 与原记录一致，有一个名为 `Locale` 的类型。[托管项目](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/mcs/class/Mono.Posix/Mono.Posix.NETStandard-netstandard_2_0.csproj#L26-L33)包含 `Assembly` 目录及 `mcs/build/common/Locale.cs`，排除 `CdeclFunction.cs`；`AssemblyInfo.cs` 与 `Locale.cs` 均保留 Ximian、Novell 署名及许可段。 | 这两份源文件不能覆盖所有通配输入，也没有从 DLL 取得独立 PDB。 |
| `MonoPosixHelper.dll` | `dumpbin /exports` 与 `objdump -p` 的具名导出集合一致，与 [MSVC 定义](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/msvc/monoposixhelper.def) **133/133** 完全同名，无额外名称。[工程](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/msvc/monoposixhelper.vcxproj#L193-L232)列入 `eglib.lib`、zlib 和 5 个 minizip C 文件。 | 导出名不证明实现、编译条件或链接后保留的具体代码。 |
| `libMonoPosixHelper.dll` | 两工具一致为 **518** 个具名导出。DWARF 中 `2017-10/support` 下 **21** 个 GNU C99 6.4.0 编译单元名与 [Makefile](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/Makefile.am#L57-L108) 的 `HOST_WIN32`、内置 zlib 组合相同：6 个通用 C、1 个 zlib-helper、11 个 zlib、3 个 minizip。另见 `mono/eglib` 下 30 个单元及其他工具链单元。 | 21 不是整份 DLL 的单元数。名称相同不证明源字节相同；MSVC 的 `.def` 也不是此文件的导出要求。 |

**不能只按仓库总述归类 minizip。** 两个原生文件均逐字匹配 `support/deflate.c`、`support/inftrees.c`、`support/minizip/{zip,unzip}.c` 的四条以 NUL 结尾的版权字符串，涉及 Jean-loup Gailly、Mark Adler 和 Gilles Vollant。常量是 `1.2.5` 与 `1.01`（1998–2004）；[zip.h](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/minizip/zip.h#L1-L37) 和 [unzip.h](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/minizip/unzip.h#L1-L36) 则写 `1.01e`（1998–2005），列出与 zlib 相同的使用和分发条件。[根 LICENSE 第 41 行](<../native-prototype/licenses/net10-dependencies/originals/Mono-Repository-LICENSE-at-5.8.0.127.txt#L41>)在 `libmono` 上下文将 `support/minizip` 概括为 BSD。须核实适用范围，不能凭简述或版本字符串二选一。

[unzip.c](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/minizip/unzip.c#L9-L22) 另指向 Info-ZIP 1990–2000 版权和 2000-Apr-09 或之后的许可；本次读取的同目录 `zip.h` 未见它所称的 Info-ZIP 全文。[crypt.h](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/minizip/crypt.h#L1-L23) 明示改编来源，`libMonoPosixHelper.dll` 的 DWARF 行表有 24 个不同的 `crypt.h` 数字行号。此观察不能外推到另一 DLL。后续需核实该部分的实际来源版本、适用正文与署名，并单独核查 eglib 和工具链材料；不据此认定侵权、选许可或改写通知。

本地[检查脚本](<../native-prototype/.runtime/r93-mono-8ad0b3e/check.ps1>) SHA-256 `F9FD9889CAAAD063B7974985D2F58D34F379B60BEA7D7DDCABC261E6EC74EC14`；[回执](<../native-prototype/.runtime/r93-mono-8ad0b3e/assessment.json>) SHA-256 `493995C24AC30061CCED4121796376FF84E7E65B144B4DF9C91E9F7C3C0887EC`。两次运行的 JSON 文本一致。均在 Git 外，不是交付材料。Jenkins 46 与实际发布配方仍未闭合，`review: required`、`release: blocked`。

### R94：GNU helper 的其余 54 个编译单元（2026-12-15）

R73 的 `libMonoPosixHelper.dll` 在 R93 回执中共 75 个 DWARF 编译单元。除上述 21 个 support 单元外，[来源索引](../native-prototype/licenses/net10-dependencies/MONO-GNU-REVIEW.json)为另外 **30 + 22 + 2** 个单元列出同名候选源码，另有 6 份配方或许可参考。索引按 `https://raw.githubusercontent.com/{github[group]}/{path}` 定位上游原始字节，逐项记录长度和 SHA-256。`observed` 仅标出首个匹配的文字特征，不是许可证分类，也不覆盖头文件、生成文件或所有链接输入。

| 候选来源 | 可复核的观察 | 仍需核实 |
|---|---|---|
| Mono eglib | 30 个单元名与 [Makefile.am](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/mono/eglib/Makefile.am#L5-L49) 中通用和 Windows C 文件集合一致。28 份匹配授权段开头，`gunicode-win32.c` 指向 MIT，`gutf8.c` 有 Novell、Xamarin 署名。 | [gunicode.c](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/mono/eglib/gunicode.c#L9-L16) 的 UTF-8 校验另指向 libxml2-2.6.26，不能只摘录本文件第一处版权。 |
| MinGW-w64 v5.0.3 | 22 份中 17 份含 public domain 字样；[sqrt.c](https://github.com/mingw-w64/mingw-w64/blob/0d6c9b26b18eb201c8119c656c8b502bcc1ef09f/mingw-w64-crt/math/sqrt.c#L1-L28) 列 ZPL 2.1，[strtok_r.c](https://github.com/mingw-w64/mingw-w64/blob/0d6c9b26b18eb201c8119c656c8b502bcc1ef09f/mingw-w64-crt/stdio/strtok_r.c#L1-L33) 列 Softweyr 和 Regents 三项条件，两者都有二进制再分发条款。 | `cinitexe.c`、`dllmain.c`、`vasprintf.c` 未命中上述标记。须对照[根 COPYING](https://github.com/mingw-w64/mingw-w64/blob/0d6c9b26b18eb201c8119c656c8b502bcc1ef09f/COPYING#L1-L20) 和实际发行补丁，不能按整库公有领域处理。 |
| GCC 6.4.0 | `libgcc/config/i386/cygwin.S` 和 `libgcc/libgcc2.c` 均写 GPLv3 或更高版本及 GCC Runtime Library Exception 3.1。 | [例外条款](https://github.com/gcc-mirror/gcc/blob/abaef5489e27672c45aa05f41ea7ed52f3fa2748/COPYING.RUNTIME#L53-L66) 附有编译过程等条件。编译器版本字符串不足以证明条件成立。 |

GNU 行表有 24 条 `strtok_r.c` 数字行记录（不去重），没有落在 [eglib/gpath.c 的条件实现](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/mono/eglib/gpath.c#L164-L216) 第 164–216 行的记录。行表缺项不能证明代码未链接。DWARF 路径中的 `5.0.3-1`、`6.4.0-2` 也不能证明发行包与上游标签无差异。本节不外推到 MSVC helper。

本地[索引脚本](../native-prototype/.runtime/r94-mono-9a62d09/inventory.ps1) SHA-256 `74170C71A461236B1B9660AFA7D3FFC8138F6267865FAF0EFC08700FD67977C0`。两次生成结果一致，60 项已按本地原件复算，索引 SHA-256（UTF-8 无 BOM，LF）`F0471F4704E4EF402603E7B052F2DFA29B9FE1DAD8BA29A6D2D6584D178ACDC7`。索引不是随包通知；仍缺 Jenkins 46 构件、发行补丁及逐文件适用性证据。`review: required`，`release: blocked`。

### R95：zlib 与 minizip 的版本对照（2026-12-15）

[Mono 配方](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/Makefile.am#L65-L95)列出 21 个 `ZLIB_SOURCES`（11 个 C 文件、10 个头文件）和 7 个 `MINIZIP_SOURCE`；[MSVC 项目](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/msvc/monoposixhelper.vcxproj#L208-L251)另列 `iowin32.c`、`iowin32.h`、`minizip.c`。对这 31 个文件分别比较 [v1.2.3](https://github.com/madler/zlib/tree/abf180a067223611620dd97dd5681df7c7fa7c9b) 和 [v1.2.5](https://github.com/madler/zlib/tree/9712272c78b9d9c93746d9c8e156a3728c65ca72) 标签归档。归档头提交号与 `git ls-remote` 解引用结果相同。按 Git blob 核对导出的成员与归档原字节，按 SHA-256 比较 Mono 与上游文件。核心文件对照上游根目录，`minizip/` 对照 `contrib/minizip/`。

| 对照 | 结果 | 限制 |
|---|---|---|
| zlib 核心 | 21 个中 20 个与 1.2.5 相同；`inflate.c` 在第 1475 行有差异。 | 只证明文件字节相同，不证明 Mono 打包时使用的版本或编译条件。 |
| minizip | 10 个中 6 个与 1.2.3 相同；`crypt.h`、`ioapi.h`、`unzip.c`、`zip.c` 不同。 | 与 1.2.5 比较，10 个均不同。不能把核心版本当成 minizip 来源证明。 |

[Mono 的 unzip.c 第 13–22 行](https://github.com/mono/mono/blob/1eac626536b401a5eb5352db1af8c35b4b825996/support/minizip/unzip.c#L13-L22)（不含最后一个换行，共 422 字节）与 [Debian 存档的 UnZip 5.50 原包](https://archive.debian.org/debian/pool/main/u/unzip/unzip_5.50.orig.tar.gz) `unzip-5.50/crypt.c` 的开头完全相同。其中写明 `LICENSE, version 2000-Apr-09 or later`。相同的是版权和来源说明，不是实现全文。未独立验证归档签名。

已保留 `unzip-5.50/LICENSE` 的[原始字节](../native-prototype/licenses/net10-dependencies/originals/Info-ZIP-UnZip-5.50-LICENSE.txt#L24-L53)（3,020 字节，SHA-256 `4D8FC3E48F9A5EE30144D6EC2465C238A3D54688183C41941A109D9C24DDE9B9`）。这是 **2002-Feb-16** 版，不是 2000-Apr-09 版。第 2 条列出二进制再分发的版权、定义、免责声明和条件列表复现要求及标准 UnZipSFX 的特定例外；第 3 条涉及改编版本标示。仅作审查输入，不认定 Mono 使用此原包、不选定适用版本、不改 R73 随包通知。

[回执](../native-prototype/.runtime/r95-zlib-minizip/assessment.json) SHA-256 `1BD775619CFE50C3FE412FB2B6560330DB60272900C1380B224D1AE898266498`；归档 SHA-256 为 1.2.3 `2134178C123EA8252FD6AFC9B794D9A2DF480CCD030CC5DB720A41883676FC2E`、1.2.5 `0E3D7CD92CAD75A7F5F25D8E64744FBB8F71008D63FA8417E8D6C7C391487155`、UnZip 5.50 `CCC8F58AB1C2DEA6F5598041CCA397883965612F5181DCAE9A0CFB46532BC78F`。zlib.net 历史下载地址返回 HTML，已排除，不作为源码证据。归档仅在本地，未加入 Git。仍需确定实际 Info-ZIP 正文、适用文件和随包通知；`review: required`，`release: blocked`。

## 如何复核

R96：在仓库根执行 `bun run verify:assets`。以 `dea7f6e` 的 Git 原件为基准，逐一核对 `net10-dependencies` 和 `net10-hostpack` 两目录的 20 份材料（不含 `.gitattributes`）。其中 2 份宿主通知已有摘要，宿主 `REVIEW.json` 从非空检查改为摘要检查，另补 17 项。缺失和内容替换都会逐项报错。检查不重新验证上游签名、源码等价或许可适用性。

依赖目录的四份 JSON 固定为 LF；`originals/` 保留原字节。`MS-RESOURCES.json` 的 Git 原件为 5,521 字节（LF），R73 的 `source.inputs` 记录为 5,657 字节（CRLF）。在内存中转换换行后复算，长度和 SHA-256 均与 R73 记录吻合。新规则不接受换行替换，不改写历史清单。另按 R73 清单重读 220 个载荷文件，共 104,121,401 字节，长度和摘要逐一相符；这不是完整同候选验收。

宿主补充的三份原件和来源记录纳入 Git，完整 nupkg 不入库。下列链接指向此前 `5e4573a` 文档检查点使用的本机保全目录；全新检出不包含这些本地证据。

- [停写记录](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/stop-write.json>)绑定库存 810,571 字节，SHA-256 `67D2534108BD8C4E9331DBD5F472FC1F8A6040F4062CC13C5001AA7F31D11618`。[证据索引](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/evidence-index.json>)覆盖 107 个文件、5,752,095 字节，另有索引本身和停写记录，共 109 个文件。
- [采集自检](<../native-prototype/.runtime/net10-distribution-inputs-20261213-1953-f716c923/inventory-validation.json>)、[独立审阅转录](<../native-prototype/.runtime/r21-net10-distribution-review-20261213-1954/independent-review.json>)与[本轮重新计算](<../native-prototype/.runtime/r21-net10-distribution-review-20261213-1954/distribution-verification.json>)相互核对。28 个归档共 875 条目录记录；实际读取并比对 198 个部署成员和 53 个材料成员，不声称逐一验证了所有未选成员的内容或签名。
- 编辑前核对 316 个跟踪文件、544 个封存候选文件及 564 个读取输入。[原输入基线](<../native-prototype/.runtime/r21-net10-distribution-review-20261213-1954/pre-document-verification.json>)另覆盖 402 个旧载荷文件、原生主程序和 Rust 库存。后续仅新增本文及修改两份导航文档，封存候选和原产品不改。

**下一步**：进一步绑定 Mono 包实际发布 recipe 与 Jenkins helper build 46 的精确输入/产物，审阅 Mono 三份二进制的许可及其他通知适用范围；审查其余通知/资源和宿主通知范围、源码/版权/通知交付映射。真实运行、默认项目切换与发行是不同决定。本次没有运行产品或桥、安装驱动或运行时、选择许可、打包、推送或公开发布。

## 2026-12-18：所有者委托清关

项目所有者已委托助手完成全部剩余发行许可工作。原库存与 29 条待审记录保持原字节；逐条接受状态和处置依据记入 [OWNER-REVIEW-DECISIONS.json](<../native-prototype/licenses/net10-dependencies/OWNER-REVIEW-DECISIONS.json>)，新增 [数据库 BSD-3-Clause 通知](<../native-prototype/licenses/net10-dependencies/Database-BSD-3-Clause-NOTICE.txt>)，并将全部通知与决定纳入 [R137 载荷](<RELEASE-LICENSE-CLEARANCE.md>) 与 `verify:assets` 哈希门禁。清关结果是工程记录，不是法律意见；本节之前的历史审阅边界仍原样保留。
