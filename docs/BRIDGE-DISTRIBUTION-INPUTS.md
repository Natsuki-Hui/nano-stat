# 新桥分发输入定界

2026-12-12；基线 `2b32cb4992b6e142339b2fd1f515a5dc5925ee21`。本页是只读资产图/本地包取证，不是链接闭包证明、完整许可认证或运行验收。没有运行桥、安装驱动、改变依赖或发布模式。

## 1. 绑定对象

- 新桥最终诊断 EXE：9,518,592 bytes，SHA-256 `669E9A026B1F1B3AD7C65C8DB60613D73ED7D0DD042028EE715A37348137DF25`，见[最终构建记录](<../native/app/lhm-bridge/BASELINE-VALIDATION.md#L118-L137>)；不是平铺保全旧桥。
- [最终 assets](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/obj/project.assets.json>) SHA-256 `200CD293D5E22258CCCD194D20925C6A15F35F69FA8A93A9EFD1E1EA048F0641`。
- [产品锁](<../native/app/lhm-bridge/packages.lock.json>)仍保留两个目标组；不能把两个组相加当分发组件数量。

## 2. win-x64 资产图实际选择

`net8.0/win-x64` 有 **30 个节点、10 个带 runtime 资产的节点、1 个带 native 资产的节点**。这里计数的是 NuGet restore 资产图，不是 NativeAOT 最终机器码包含的库数量。

| runtime 组件 | 版本 | 实际 runtime 路径 |
|---|---|---|
| BlackSharp.Core | 1.0.7 | lib/net8.0/BlackSharp.Core.dll |
| DiskInfoToolkit | 1.1.2 | lib/net8.0/DiskInfoToolkit.dll |
| HidSharp | 2.6.4 | lib/netstandard2.0/HidSharp.dll |
| LibreHardwareMonitorLib | 0.9.6 | runtimes/win-x64/lib/net8.0/LibreHardwareMonitorLib.dll |
| Mono.Posix.NETStandard | 1.0.0 | runtimes/win-x64/lib/netstandard2.0/Mono.Posix.NETStandard.dll |
| RAMSPDToolkit-NDD | 1.4.2 | lib/net8.0/RAMSPDToolkit-NDD.dll |
| System.CodeDom | 10.0.2 | lib/net8.0/System.CodeDom.dll |
| System.IO.Ports | 10.0.3 | runtimes/win/lib/net8.0/System.IO.Ports.dll |
| System.Management | 10.0.2 | runtimes/win/lib/net8.0/System.Management.dll |
| System.Threading.AccessControl | 10.0.3 | runtimes/win/lib/net8.0/System.Threading.AccessControl.dll |

Mono 同时选择 `runtimes/win-x64/native/MonoPosixHelper.dll` 和 `libMonoPosixHelper.dll`。其他平台的 System.IO.Ports 节点虽然存在，检查的 compile/runtime/native/build 字典没有本 win-x64 选中的资产；不能因其出现在锁中，就断言 Android/Linux/macOS 二进制被分发。

ILCompiler/ILLink 的 build props 是构建输入。`runtime.win-x64.Microsoft.DotNet.ILCompiler` 在这个资产图没有普通 runtime/native 字典，不表示其 AOT runtime 代码不可能进入 EXE，仍需按工具链及链接输入审查。

`downloadDependencies` 另列 8.0.34 的 ASP.NET/Core/WindowsDesktop ref/runtime、host 及 runtime ILCompiler；这是 SDK 下载需求集合，不是把这些框架全部打入桥的证据。实际 frameworkReferences 仅列 `Microsoft.NETCore.App`。旧“单文件且所有依赖都是 MPL”的表述不可恢复。

## 3. 本地可直接保存的原始材料

初次仅核验原件，未往最终 payload 填充文件。后续已将下列三份原文及两个精确 nuspec 共 5 文件原样保存到 [bridge-materials](<../native-prototype/licenses/bridge-materials/README.md>)，复制前后哈希及清单回查一致；记录缓存包 hash 但不冒称已验签。它们仍是审阅输入，应在确定发行闭包后纳入合适声明集合，不能用通用许可模板抹去作者。

| 原件 | bytes | SHA-256 |
|---|---:|---|
| [HidSharp 2.6.4 正文](<C:/Users/16781/.nuget/packages/hidsharp/2.6.4/LICENSE.txt>) | 10,784 | `B065E07179F06490C96BF946E73F821086B2F29EFDE395F092AEA69A907EAE16` |
| [AOT 8.0.34 MIT](<C:/Users/16781/.nuget/packages/runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/LICENSE.TXT>) | 1,139 | `D7A68596AB69B06F51CA278A6545148E4269A9381C26D597C13DF5D88E08CF5B` |
| [AOT 第三方通知](<C:/Users/16781/.nuget/packages/runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/THIRD-PARTY-NOTICES.TXT>) | 68,910 | `B60B2912DA28EAA6518593C9E2EFB5334EE062D3C42E80D8FDFA806B3DC52977` |

HidSharp 原件含 James F. Bellinger 归属及 Apache-2.0；AOT MIT/通知分别有 .NET 与其他组件条款，不能只分发 MIT 标识字符串。

## 4. 对应源锚点，不等于已完成对应源交付

本地各 exact nuspec 声明的 repository commit：

- LHM 0.9.6：`3d331e3370efb858411f19511373eff65a218701`，[仓库](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/3d331e3370efb858411f19511373eff65a218701)，MPL-2.0。
- DiskInfoToolkit 1.1.2：`25319eae5781e75bcf141e844ceab2afe94d40ea`，[仓库](https://github.com/Blacktempel/DiskInfoToolkit/tree/25319eae5781e75bcf141e844ceab2afe94d40ea)，MPL-2.0。
- RAMSPDToolkit-NDD 1.4.2：`3b47b960e0830fef344624ad5e389675d5f0a1ce`，[仓库](https://github.com/Blacktempel/RAMSPDToolkit/tree/3b47b960e0830fef344624ad5e389675d5f0a1ce)，MPL-2.0。
- BlackSharp.Core 1.0.7：`c70b735c6cec123ee8a046ac4a0bc6c606f52cf0`，[仓库](https://github.com/Blacktempel/BlackSharp/tree/c70b735c6cec123ee8a046ac4a0bc6c606f52cf0)，MPL-2.0。
- ILCompiler/ILLink/Core 8.0.34：dotnet/runtime `b455eab3a099cbec2bbd8e5b1b4703177c325284`。
- System.Management/CodeDom 10.0.2：dotnet/dotnet `44525024595742ebe09023abe709df51de65009b`。
- System.IO.Ports/Threading.AccessControl 10.0.3：dotnet/dotnet `c2435c3e0f46de784341ac3ed62863ce77e117b4`。

以上来自缓存元数据，尚未逐项证明远端可获取、包内全部源文件与 commit 完全一致、无改动或通知覆盖全部嵌入资源。特别是 PawnIO 内嵌资源不能从主库 MPL 自动推定。

## 5. Mono 缺口仍未闭合

[Mono nuspec](<C:/Users/16781/.nuget/packages/mono.posix.netstandard/1.0.0/mono.posix.netstandard.nuspec#L4-L12>)没有 repository commit 或内置许可正文路径，只含 Microsoft 归属和两个 fwlink。读取[许可跳转](https://go.microsoft.com/fwlink/?linkid=869050)及[项目跳转](https://go.microsoft.com/fwlink/?linkid=869051)时，网页工具报告跨域重定向至 github.com 而没有返回精确路径；本轮不猜测目标，也不把当前 main 正文当作 1.0.0 的版本证明。

本地包两 native 原件再次核验：

- [MonoPosixHelper.dll](<C:/Users/16781/.nuget/packages/mono.posix.netstandard/1.0.0/runtimes/win-x64/native/MonoPosixHelper.dll>)：87,600 bytes，`A57141B26D6EA3326B165BDCB15CA2BCD34737370F52358E12FFC8DF41B92C62`。
- [libMonoPosixHelper.dll](<C:/Users/16781/.nuget/packages/mono.posix.netstandard/1.0.0/runtimes/win-x64/native/libMonoPosixHelper.dll>)：1,495,800 bytes，`B16F77C155A36559A44DA32E17E0BF63D899DB0BB48C6590BC8EBA7BB0FF87A8`。

均与最终 publish 清单一致，证明的是该两个文件的包来源，不证明其源码/完整许可；也不说明它们必定在 Windows 运行路径执行。不得仅为减少义务而未经验证删 DLL。

## 6. 后续门禁

1. 选定 AOT 修正或其他发布评估路线后，重新绑定实际产物、构建工具与 asset/link 输入；本页不批准切换路线。
2. 补 Mono 版本来源、MPL 对应源说明、PawnIO/嵌入资源清单及各库原始归属。
3. 对最终 runtime/静态嵌入/native 闭包整理原文，而非把 restore 节点数当合规证明。
4. 完整许可与兼容性结论形成前保持 blocked；真实桥/硬件/UI 仍需单独明确授权。
