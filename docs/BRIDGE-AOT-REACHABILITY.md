# 新桥 NativeAOT 可达性审查

日期：2026-12-12（Asia/Shanghai）。审查基点：`2b32cb4992b6e142339b2fd1f515a5dc5925ee21`（checkpoint `2b32cb4`）。

**结论：不放行发布。28 个诊断并非 28 条启动必经路径；9 个 `will always throw` 是“执行到该生成方法就抛”，不是“每次启动必抛”。当前启用的 GPU 路径确实关联 NvApi 非泛型 delegate；motherboard 路径确实关联 WMI/IPMI，不能用 storage 未启用一笔豁免。BlackSharp 与六个磁盘 marshal 必抛点未证明由当前三组进入，也未证明已从产物排除。**

## 1. 范围、证据及判定口径

- 开始时 `git rev-parse HEAD` 符合上述基点，`git status --short` 为空。`glob` 和写入前 `Test-Path` 均确认本文件不存在。本轮唯一新增文件为本报告。
- 只读现有桥、日志、缓存 NuGet 元数据和固定 commit 的官方源码；远端源码只在内存作为文本/ZIP 数据读取，未保存、加载程序集或执行下载代码。没有 build/test/restore/publish、没有运行产品或桥、没有硬件采集、安装、提权、驱动操作或 Git 提交。没有更改源码、锁、依赖或发布模式。
- 已读[原基线报告](<../native/app/lhm-bridge/BASELINE-VALIDATION.md>)、[入口](<../native/app/lhm-bridge/Program.cs>)、[纯核心](<../native/app/lhm-bridge/BridgeCore.cs>)、[适配器](<../native/app/lhm-bridge/LhmHardware.cs>)及[最终 publish 日志](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log>)。本报告补充可达性，不覆盖原报告或把既有测试当本轮执行。
- 当前三份桥源码、项目文件及产品锁 SHA-256 与[最终源码清单:18–40](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-source-hashes.json#L18-L40>)逐项相符；因此本轮针对的是该最终日志对应源码，不混用首轮 publish。
- 精确 LHM `0.9.6` 来源由[缓存 nuspec:4–14](<C:/Users/16781/.nuget/packages/librehardwaremonitorlib/0.9.6/librehardwaremonitorlib.nuspec#L4-L14>)指向 `3d331e3370efb858411f19511373eff65a218701`。下文 LHM 源码链接全部固定到该 commit，不是 master/latest。
- BlackSharp.Core `1.0.7` 的[缓存 nuspec:4–14](<C:/Users/16781/.nuget/packages/blacksharp.core/1.0.7/blacksharp.core.nuspec#L4-L14>)指向 `c70b735c6cec123ee8a046ac4a0bc6c606f52cf0`；System.Management `10.0.2` 的[缓存 nuspec:4–21](<C:/Users/16781/.nuget/packages/system.management/10.0.2/system.management.nuspec#L4-L21>)指向 dotnet/dotnet `44525024595742ebe09023abe709df51de65009b`，故不能拿 net8 自带旧版 System.Management 源码替代。
- DiskInfoToolkit `1.1.2` 与 RAMSPDToolkit-NDD `1.4.2` 使用[既有来源记录:123–125](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md#L123-L125>)的 `25319eae5781e75bcf141e844ceab2afe94d40ea` / `3b47b960e0830fef344624ad5e389675d5f0a1ce`。这是包声明来源的源码审查，不是从 DLL 反编译验证每条 IL 的等价性。

### 三种等级与排除边界

1. **确定可达（D）**：在“驱动登记检查通过、未取消且此前同步调用正常返回”的前提下，桥明确调用的入口/方法。不是主机已实测，也不意味着方法内每条分支都执行。
2. **条件可达（C）**：调用链已连通，但实际风险点还依赖平台、DLL/函数指针、mutex、设备、返回码或错误分支。必须写出条件。
3. **静态无法证明（U）**：现有证据不足以证明当前执行路径触达具体诊断点；也不能从告警存在倒推出运行时触达。

另标 **当前门控排除（E）**：可在已核源码上指出 Windows/禁用组使某条已知入口不走；不是全程序不可达证明、不是已裁掉、更不是兼容性通过。编译保留、静态扫描与实际执行是三件事。

## 2. 当前调用图：哪些入口真的启用

[Program:19–29](<../native/app/lhm-bridge/Program.cs#L19-L29>) → [BridgeRunner:174–203](<../native/app/lhm-bridge/BridgeCore.cs#L174-L203>)先检查 PawnIO 注册，再创建 session 并 Open；缺登记时连 `Computer.Open` 都不会调用。

[适配器:25–38](<../native/app/lhm-bridge/LhmHardware.cs#L25-L38>)按顺序调用：

```text
Computer.Open()（全部组默认 false）
  → SMBios + Mutexes.Open + OpCode.Open
IsMotherboardEnabled = true
  → MotherboardGroup → Motherboard → Windows LpcIO
IsCpuEnabled = true
  → CpuGroup
IsGpuEnabled = true
  → AmdGpuGroup → NvidiaGroup → IntelGpuGroup（CPU 已启用）
```

- 默认 bool 字段及构造见 [Computer:42–61](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs#L42-L61)；基础 Open 在 [508–520](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs#L508-L520)。这些入口为 D，但前面的失败可以阻止后面的启用。
- CPU/GPU setter 见 [Computer:154–195](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs#L154-L195)，主板 setter 见 [236–249](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs#L236-L249)。**GPU setter 不先根据厂商筛选再决定是否构造 NvidiaGroup。**
- storage/memory/controller/power-monitor/PSU/battery/network 未被桥置 true；相应 AddGroups 条件见 [Computer:523–571](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs#L523-L571)。这些已知组构造入口为 E。
- [Update/Read:40–67](<../native/app/lhm-bridge/LhmHardware.cs#L40-L67>)递归更新所有已登记硬件和子硬件，然后才由[选择器:38–86](<../native/app/lhm-bridge/BridgeCore.cs#L38-L86>)筛选温度/功率。**只输出五项遥测不等于底层只执行五种传感器函数**；不能用输出字段证明危险路径没调用。
- [Close 所有权:253–271](<../native/app/lhm-bridge/BridgeCore.cs#L253-L271>)是 finally 调用保障，不解决第三方 AOT、同步卡住、构造失败前未登记资源或强杀；沿用[原报告:69–73](<../native/app/lhm-bridge/BASELINE-VALIDATION.md#L69-L73>)限制。

## 3. 28 个诊断：逐项归类

唯一计数采用[最终日志:231–267](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L231-L267>)。结尾 290–317 是重复，319–320 为 **28 warning / 0 error**；9 条必抛说明不计入 28。下表编号是审查编号，不是工具 ID。

| 编号 | 日志行 / 数量 | 具体诊断 | 当前三组关联及判定 |
|---|---|---|---|
| 01 | [231](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L231>) / 1 | NvApi.GetDelegate IL3050 | GPU 初始化入口 D；非泛型 Marshal 点 C：DLL 可加载且 QueryInterface 返回非零；详见 §4。 |
| 02–04 | [232、234、238](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L232-L240>) / 3 | OpCode.Open Assembly.GetType IL2026 | OpCode.Open D，但三个 Mono.Posix 类型查找仅 IsUnix 分支，当前 Windows 为 E。 |
| 05 | [233](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L233>) / 1 | OpCode.Open GetMethod IL2075 | 同上，mmap 反射点 E。 |
| 06–10 | [235–237、239–240](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L235-L240>) / 5 | OpCode.Open GetField IL2075 | 同上，PROT_READ/WRITE/EXEC 与 MAP_ANONYMOUS/PRIVATE 反射点 E。 |
| 11–12 | [241–242](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L241-L242>) / 2 | OpCode.Close IL2026 + IL2075 | Close 方法有关；Mono.Posix Syscall/munmap 查找点在 IsUnix 下，Windows 为 E。 |
| 13 | [243](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L243>) / 1 | BlackSharp ShallowCopy IL2090 | U：已核反射实现，未连通当前三组调用链；不能因缺调用证据压制。 |
| 14 | [244](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L244>) / 1 | BlackSharp DynamicLoader IL3050 | 已核 RAMSPD delegate 加载调用，memory 组入口 E；当前三组到该方法 U，不与 LHM NvApi 的独立实现混为一谈。 |
| 15 | [245](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L245>) / 1 | BlackSharp TypeExtensions.GetDefault MakeGenericType IL3050 | U；实现确定，当前三组调用者未证实。 |
| 16–19 | [246–249](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L246-L249>) / 4 | BlackSharp Default<T> 静态构造：Array.CreateInstance ×3、MakeArrayType ×1 | U；由 GetDefault 动态构造链可进入，分支取决于 T 的数组/集合形状；不等于任何 T 都执行四点。 |
| 20 | [250](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L250>) / 1 | HidSharp HResult.FromException IL2075 | U：异常反射不是 Linux 专属；未证明当前三组进入。HID 主要调用组禁用不能直接豁免此点。 |
| 21 | [251](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L251>) / 1 | HidSharp Linux NativeMethods.uname IL2075 | 名称明确是 Linux 实现，Windows 路径不预期触达；精确 2.6.4 平台调度源码未核齐，严谨等级 U（平台排除预期，不升级为完整证明）。 |
| 22 | [252](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L252>) / 1 | MsiCoreLiquidController.BytesToStruct<T> IL2091 | 已知 controller 组构造入口 E；当前三组没有已证实调用。不是 CPU/GPU 温度读取自身的 Marshal。 |
| 23 | [253](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L253>) / 1 | WireViewPro2.BytesToStructure<T> IL2091 | 已知 power-monitor 组入口 E；不能因桥读 GPU Power 就误认为调用 WireView。 |
| 24 | [254](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L254>) / 1 | System.Management MTAHelper.CreateInMTA IL2067 | C：主板 IPMI 检测 → ManagementPath → MTAHelper；直接 Activator 还取决于 IsNoContextMTA。 |
| 25 | [255](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L255>) / 1 | System.Management MTAHelper.WorkerThread IL2077 | C：同链，非 no-context MTA 时排队给 worker；两种 Activator 分支不应说同一次请求都必经。 |
| 26 | [262](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L262>) / 1 | WbemContext ctor IL3052 | WMI 子系统 C；**具体构造点 U**：GetContext 有 Count>0 门槛，桥不填 Context；另有 XML GetText 调用点。详见 §5、§7。 |
| 27 | [264](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L264>) / 1 | WbemObjectTextSrc ctor IL3052 | U：已核在 GetText(CimDtd20/WmiDtd20)；桥及已核 Ipmi 查询不调用该接口。 |
| 28 | [266](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L266>) / 1 | WbemStatusCodeText ctor IL3052 | C：WMI 错误格式化进入 ManagementException.GetMessage；不是成功查询必经。可能更早 COM 失败，不能保证实际执行到它。 |

OpCode 的 E 依据：[Open:227–257、Close:267–286](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/OpCode.cs#L227-L286)；[IsUnix:19–29](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Software/OperatingSystem.cs#L19-L29)由 OSVersion.Platform 的 Unix/MacOSX 判定。Windows VirtualAlloc/VirtualFree、机器码 delegate 的正确性未因此完成硬件验收；本节只解释这 **11 条**反射诊断。

## 4. NVIDIA：最高优先级的当前路径风险

完整已核链为 [Computer GPU setter:181–185](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs#L181-L185) → [NvidiaGroup:19–24](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Gpu/NvidiaGroup.cs#L19-L24) `NvApi.Initialize()` → [NvApi:57–100](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Interop/NvApi.cs#L57-L100) → [GetDelegate:243–254](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Interop/NvApi.cs#L243-L254)。

- `GetDelegate<T>(uint id) where T : class` 的名字虽然泛型，内部 **仍调用非泛型** `Marshal.GetDelegateForFunctionPointer(ptr, typeof(T)) as T`（249）。外层泛型不能抵消最终日志 IL3050。
- `DllExists()` 失败会提前返回（63–64；[实现:257–261](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Interop/NvApi.cs#L257-L261)）；QueryInterface 的零指针跳过 Marshal。故非 NVIDIA/无 DLL 主机的未出错不能证明 NVIDIA 主机安全。
- 初始化委托加载在窄 catch 中，只捕获 DllNotFoundException / ArgumentNullException / EntryPointNotFoundException / BadImageFormatException（68）。不能声称任意 AOT delegate 异常均被降级吞掉。初始化成功后 75–98 连续解析多个委托，不在该 catch 内。
- 可见委托含数组、StringBuilder、按 ref 传入的普通结构体 等形状，如 [NvApi:104–117](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Interop/NvApi.cs#L104-L117)。**换成泛型重载是最小候选修复方向，不是已证明所有封送签名兼容**。
- 一旦异常逸出，桥[初始化 catch:207–211](<../native/app/lhm-bridge/BridgeCore.cs#L207-L211>)会标记 INITIALIZATION_FAILED，随后 Close/重试或 once exit 1；不是自动退回“只采 CPU”。本轮未制造或观察此运行结果。

## 5. WMI：主板已关联；三个必抛构造不全是必经

### 5.1 主板直接证据

[MotherboardGroup:15–18](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Motherboard/MotherboardGroup.cs#L15-L18)创建 Motherboard；[Motherboard:64–72](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Motherboard/Motherboard.cs#L64-L72)在 Windows 创建 LpcIO。[LpcIO:21–31](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/LpcIO.cs#L21-L31)：ISA mutex 100 ms 获取失败则返回；否则 Detect/Release 返回后调用 `Ipmi.IsBmcPresent()`。这次检测**先查询，再判断有没有 BMC**，不是只在已知 Supermicro/已知 IPMI 主板才触发 WMI。

[Ipmi:269–279](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/Ipmi.cs#L269-L279)创建 `ManagementObjectSearcher("root\\WMI", "SELECT * FROM Microsoft_IPMI WHERE Active='True'")` 并 `Get().Count`；catch 全吞返回 false。因此 AOT/WMI 错误可能被当成“没有 BMC”，**静默缺 IPMI 传感器**，不一定表现为桥进程失败。

若检测成功，才 [new Ipmi:47–68](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/Ipmi.cs#L47-L68) 枚举 ManagementClass 并早期 Update；后续 [RunIPMICommand:290–302](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/Ipmi.cs#L290-L302)使用 GetMethodParameters/InvokeMethod。这些也不属于 storage 组；`NETWORK_FUNCTION_STORAGE` 的 IPMI 常量名不等于启用了磁盘组。

纠正另一个可能误判：当前版本 [SMBios Windows 分支:1186–1197](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/SMBios.cs#L1186-L1197)读 FirmwareTable，不是旧版常见的 WMI SMBIOS 实现。WMI 关联来自上述 LpcIO/IPMI，不能借旧版经验编造调用链。

### 5.2 精确 System.Management 10.0.2 的细分

- [ManagementObjectSearcher:137–139](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementObjectSearcher.cs#L137-L139)构造 scope；[ManagementScope:723](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementScope.cs#L723)构造 ManagementPath；[ManagementPath:190–193、248–251](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementPath.cs#L190-L251)非空路径通过 `MTAHelper.CreateInMTA(typeof(WbemDefPath))`。故 MTA 两项不是仅供未启用 storage 使用。
- [MTAHelper:1212–1221](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/InteropClasses/WMIInterop.cs#L1212-L1221)按线程上下文直接 Activator 或排队；[worker:1285–1296](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/InteropClasses/WMIInterop.cs#L1285-L1296)执行另一 Activator。WbemDefPath 不在日志列出的三个必抛构造中；“未列出”不证明它的 COM 激活安全。
- [ManagementNamedValueCollection.GetContext:62–88](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementNamedValueCollection.cs#L62-L88)仅 `Count > 0` 时 `new WbemContext()`，且有 catch。LHM 检测没有显式添加命名 Context。不能把“调用 GetContext”直接等同“执行 WbemContext ctor”。
- [ManagementBaseObject.GetText:581–611](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementBaseObject.cs#L581-L611)仅 CimDtd20/WmiDtd20 分支创建 WbemObjectTextSrc/WbemContext；桥没有调用 WMI GetText，debug 只是[已有 reading 文本输出:149–157](<../native/app/lhm-bridge/BridgeCore.cs#L149-L157>)。精确构造触达未证实。
- [ManagementException.GetMessage:753–771](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementException.cs#L753-L771)先 `new WbemStatusCodeText()` 再进入后面的 try；查询/连接的 WMI 错误可关联该路径，见 [Searcher:360–374](https://github.com/dotnet/dotnet/blob/44525024595742ebe09023abe709df51de65009b/src/runtime/src/libraries/System.Management/src/System/Management/ManagementObjectSearcher.cs#L360-L374)。但更早的 COM/类型激活失败可阻止执行到这里，故仅 C。

**风险结论：WMI 与当前 motherboard 路径实质相关；catch 可能降低崩溃概率，却会隐藏传感器缺失。三个 IL3052 不能以“不是每次执行”降为已解决；也不能夸大为“启动一定命中全部三个”。**

## 6. BlackSharp / HidSharp：已核与尚缺

BlackSharp 精确源码已核：

| 诊断实现 | 已核内容及边界 |
|---|---|
| [ShallowCopy:41–62](https://github.com/Blacktempel/BlackSharp/blob/c70b735c6cec123ee8a046ac4a0bc6c606f52cf0/BlackSharp.Core/Reflection/ShallowCopy.cs#L41-L62) | typeof(T).GetProperties → GetValue/SetValue；T 只约束 class，无所需成员保留注解。对 LHM、DiskInfoToolkit、RAMSPDToolkit 的固定源码文本扫描未找到 CopyValueTypeProperties 的直接调用；这不替代 IL/reflection 闭包证明。 |
| [DynamicLoader:23–47](https://github.com/Blacktempel/BlackSharp/blob/c70b735c6cec123ee8a046ac4a0bc6c606f52cf0/BlackSharp.Core/Interop/Windows/Utilities/DynamicLoader.cs#L23-L47) | 泛型 overload 转入 Type overload，最终仍非泛型 Marshal。已找到 [RAMSPD AtiAdlModule:94–98](https://github.com/Blacktempel/RAMSPDToolkit/blob/3b47b960e0830fef344624ad5e389675d5f0a1ce/RAMSPDToolkit/I2CSMBus/Interop/AMD/AtiAdlModule.cs#L94-L98)、[PawnIOLib:150–154](https://github.com/Blacktempel/RAMSPDToolkit/blob/3b47b960e0830fef344624ad5e389675d5f0a1ce/RAMSPDToolkit/Windows/Driver/Implementations/PawnIO/Interop/PawnIOLib.cs#L150-L154)调用；但 LHM [MemoryGroup:30–36](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Memory/MemoryGroup.cs#L30-L36)当前未构造。不能由含 AMD/PawnIO 名字推出 CPU/GPU 当前必经。 |
| [TypeExtensions:50–55](https://github.com/Blacktempel/BlackSharp/blob/c70b735c6cec123ee8a046ac4a0bc6c606f52cf0/BlackSharp.Core/Extensions/TypeExtensions.cs#L50-L55) | MakeGenericType(Default<>) 后反射读取 Value；当前三组直接调用未连通。 |
| [DefaultHelper:28–68](https://github.com/Blacktempel/BlackSharp/blob/c70b735c6cec123ee8a046ac4a0bc6c606f52cf0/BlackSharp.Core/Extensions/Helper/DefaultHelper.cs#L28-L68) | 数组维度、泛型集合决定不同 Array.CreateInstance/MakeArrayType 分支；string/普通 T 不经过这些数组分支。不能只看静态构造告警就断言所有 T 失败。 |

没有在已扫描生产源码发现 ModuleInitializer 文本，不意味着完成模块初始化/反射/编译条件的 IL 审计。原项目[TrimMode=partial:12–18](<../native/app/lhm-bridge/lhm-bridge.csproj#L12-L18>)及实际 ILC 参数[scanreflection/defaultrooting/resilient:240–245](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/obj/x64/Release/net8.0/win-x64/native/lhm-bridge.ilc.rsp#L240-L245>)说明不能以“日志包含方法”替代执行链证据；本轮不推测每个方法被保留的精确根因。

HidSharp 的[缓存 2.6.4 元数据](<C:/Users/16781/.nuget/packages/hidsharp/2.6.4/hidsharp.nuspec>)未给源码 commit；本轮没有拿任意 master 冒充 2.6.4。已核 LHM 使用 HidSharp 的硬件组主要是 controller/PSU；另有公共 [Identifier(HidDevice):59–79](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Identifier.cs#L59-L79)重载。**`using HidSharp` 或一个公共重载存在，不证明当前 string Identifier 路径调用了 HID；反之也不足以豁免 HResult 的异常反射。** 两个诊断仍保留 U，下一步可用现有 DLL/PDB 的只读元数据/来源映射补证，不能用 Linux 告警替另一条 Windows 可能路径消警。

## 7. 九个必抛点：精确分组，不混入 28

| 日志行 | 方法（共 9） | 已核关联与当前判定 |
|---|---|---|
| [256–257](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L256-L257>) | MEGARAID_PASS_THROUGH_IOCTL 的 NativeToManaged / ManagedToNative（2） | DiskInfoToolkit 磁盘 MegaRAID 封送；[ATAMethods:265–309](https://github.com/Blacktempel/DiskInfoToolkit/blob/25319eae5781e75bcf141e844ceab2afe94d40ea/DiskInfoToolkit/HardDrive/ATAMethods.cs#L265-L309)可见结构/StructureToPtr/DeviceIoControl。storage 已知入口 E；当前三组触达 U。 |
| [258–259](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L258-L259>) | MEGARAID_DCOMD 的 NativeToManaged / ManagedToNative（2） | 同磁盘结构族；上述 309 有 Marshal.SizeOf，**SizeOf 本身不证明双向转换均执行**。具体生成 stub 调用边未核齐，U。 |
| [260–261](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L260-L261>) | CSMI_SAS_STP_PASSTHRU_BUFFER 的 NativeToManaged / ManagedToNative（2） | [ATAMethods:129–157](https://github.com/Blacktempel/DiskInfoToolkit/blob/25319eae5781e75bcf141e844ceab2afe94d40ea/DiskInfoToolkit/HardDrive/ATAMethods.cs#L129-L157)的 CSMI 磁盘命令结构；storage 已知入口 E，当前三组触达 U。 |
| [263](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L263>) | WbemContext..ctor（1） | WMI 与主板 C；该 ctor 的非空 Context / XML GetText 门槛见 §5。当前准确调用 U，不能声称 IPMI 查询一定命中此 ctor。 |
| [265](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L265>) | WbemObjectTextSrc..ctor（1） | XML GetText 分支，未找到桥/已核 IPMI 调用；U。 |
| [267](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L267>) | WbemStatusCodeText..ctor（1） | WMI 错误格式化 C，可能先被更早异常截断；IsBmcPresent 外层 catch 可把失败变为 false。 |

六个磁盘生成方法原文原因是 `Failed to load type 'Byte[]' from assembly '?'`；三个 WMI 构造原文是 `Invalid IL or CLR metadata`，并有 IL3052 `COM interop is not supported with full ahead of time compilation.`。这些是最终产物的具体编译器证据，不是本轮运行观察。

磁盘正常入口已核：[StorageGroup:23–43](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Storage/StorageGroup.cs#L23-L43) → StorageManager.ReloadStorages。当前没开 storage 只排除这条入口；没有证明产物没有这些 stub，没有修复结构封送，也没有解除与磁盘无关的 NvApi/WMI 风险。

## 8. 已知、未知与最小下一步

### 已核

- 28 条计数、重复位置、9 条独立必抛说明及当前源码哈希关联。
- 基础 Open、主板/CPU/GPU 的启用顺序；OpCode 的 11 条具体反射点属于 Unix 分支。
- NvidiaGroup 无厂商预筛就尝试 NvApi.Initialize；Marshal 的实际条件和 catch 范围。
- 主板 WMI/IPMI 检测调用链、catch 静默返回 false，以及三个 WMI ctor 的不同门槛。
- BlackSharp 7 条的具体实现；DynamicLoader 的 RAMSPD 调用和当前 memory 禁用边界；磁盘结构族归属。

### 未核，不能据此发布

- 精确 AOT 产物对各 NVIDIA delegate 签名实际生成的封送 stub、真实 DLL/设备返回值，以及所有硬件/驱动组合。
- System.Management 所有 COM 激活/封送的 AOT 运行效果；未证明三个列名必抛 ctor 之外的 COM 路径可用。IPMI false 不能区分无 BMC 与兼容性失败。
- BlackSharp/HidSharp 完整 IL/reflection 根链、静态初始化边界与最终 native 可执行文件实际保留/调用映射。源码文本搜索不是全程序形式化证明。
- 六个磁盘双向 stub 的逐条调用映射，以及“禁用组在最终机器码中完全不存在”的证明。
- 强杀清理、卡住同步调用、真实硬件、分发许可：沿用原报告阻断，本轮没有新增运行证据。

### 按最小范围排序的选项（仅提案，未执行）

1. **优先形成 NvApi 单点补丁提案**：在精确上游基点上评审 `GetDelegate<T>` 使用 `where T : Delegate` 和泛型 Marshal 重载，逐项审查数组/StringBuilder/按 ref 传入的普通结构体 委托；不做 blanket root/NoWarn。获得修改与构建授权后才在新独占输出目录验证 IL3050 是否消失及封送限制，之后另获硬件授权。改桥调用者本身不能修掉包内这一行。
2. **把主板 IPMI/WMI 作为独立设计决策**：若必须保留 NativeAOT，评估上游可审查的 IPMI/WMI 可选开关或 AOT 兼容 interop 替代；若关闭，必须明确 IPMI 传感器能力下降，不能把异常 catch 当“支持”。不要直接关闭整个 motherboard 来偷偷改变需求，也不要声称 ComWrappers 是一行替换即可修复完整 System.Management。
3. **继续纯只读取证**：对现有缓存 DLL/PDB/ILC 参数建立 BlackSharp 7 项、HidSharp 2 项、磁盘 6 stub 的调用/保留根证据；先补精确 HidSharp 2.6.4 来源，再决定是否需最小注解/上游修复。这不需要运行桥，但额外工具安装、产物生成仍须另获授权。
4. **备选发布路线只做单独决策**：若 WMI/动态封送成本不可接受，再评估非 AOT 发布；须比较体积、运行时依赖、trim 与许可。本报告没有改成 JIT，也不建议拿切换模式掩盖 AOT 兼容性结论。

文档解释通过 Context7 先 resolve 到 `/dotnet/docs` 再 query，并指定 8.0；服务明确返回“无该版本索引，使用当前文档”。故只将 [IL3052 官方说明](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/warnings/il3052)和[动态代码 intrinsic 说明](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/intrinsic-requiresdynamiccode-apis)作为语义背景，精确 8.0.34 的诊断事实以本地最终日志为准。官方说明确认 built-in COM 的不支持路径执行时抛异常；不能据最新文档反推本次产物未报告/未生成的问题已经消失。

**最终状态：完成只读可达性分级，不是 AOT 兼容性验收。当前直接优先项为 NvApi；主板 WMI 是不能被 storage 门控掩盖的独立风险；其余未知保留为未知，不消警、不换包、不运行。**
