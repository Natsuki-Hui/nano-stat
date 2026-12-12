# LHM 新候选基线验证

日期：2026-12-12（Asia/Shanghai）。本轮从历史五键源码推导新的候选，不声称复现现存桥 EXE。**结论：源码、协议纯测试、locked restore、隔离 NativeAOT 编译已完成；真实硬件、完整 AOT 兼容性、强杀清理保证及正式发布均未通过验收。**

## 1. 范围和保全

- 起点：分支 `migration/native-bun`，HEAD `7cde6d9eeaa0205fc9fa52f6aa09df184837199a`。历史来源和第一次诊断见 [来源记录](<SOURCE-PROVENANCE.md>)。
- 仅改此桥源码目录；验证输出进入新独占目录 `native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc`。未修改 Rust/Bun 根配置、未提交 Git、未执行 cargo、未写入日常安装。
- [保全旧桥](<../lhm-bridge.exe>)：9,413,120 字节，SHA-256 `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C`。未覆盖、移动或执行。新旧桥都未运行；没有真实 `Computer.Open/Update` 调用，没有驱动安装/卸载/提权/下载/替换。
- [项目文件](<lhm-bridge.csproj>)仍为 `net8.0`、WinExe、NativeAOT、LHM `0.9.6`，未升级任何包。实际产物还含两个 MonoPosix helper DLL，因此纠正“单文件”注释，但未擅自删依赖。
- [产品锁](<packages.lock.json>) SHA-256 `7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564`，restore/publish 前后不变。测试另有[零包锁](<tests/packages.lock.json>)，不改变产品闭包。

## 2. 新旧差异与协议

| 项目 | 历史五键恢复件 | 新候选 |
| --- | --- | --- |
| 采样键 | `cpu_temp/gpu_temp/mb_temp/cpu_power/timestamp` | 上述五键 + `igpu_power`，另有 v1 状态信封 |
| iGPU 功率 | 无 | 精确 CPU Graphics；或明确 IntelIntegratedGpu 的 GPU Power；否则 null |
| CPU/GPU 选择 | 迭代顺序可能影响优先级，CPU power 泛匹配 | 分优先级求最大值，CPU package power 与 graphics 分域 |
| 驱动/初始化重试 | 无约定的 15 秒重试 | 每次重新读注册，失败关闭实例后可取消等待 15 秒 |
| EOF | Open 后才启动，Environment.Exit | Open 前启动 watcher，仅发取消请求，单一 finally Close |
| 日志 | debug 可能混入 stdout | JSON writer 独占捕获的 stdout；Console.Out 转向 stderr |
| 验证 | 恢复源码编译 | 无 LHM 引用的纯测试 + locked restore + 隔离编译 |

代码职责：[入口](<Program.cs>)、[纯协议/状态机/选择器](<BridgeCore.cs>)、[硬件适配](<LhmHardware.cs>)。这是新基线功能实现，不是旧二进制的逆向等价认证。

### JSON Lines v1

UTF-8，每行一个 JSON 对象，写入后 Flush；数字不随 locale 变化。**sample 必有六个原协议键**（5 个可空遥测 + Unix epoch 毫秒 timestamp）；另有 `protocol_version=1` 和 `status="sample"`，共 8 键。温度单位 °C，功率 W。示例仅是协议夹具，不是实测：

```json
{"protocol_version":1,"status":"sample","cpu_temp":null,"gpu_temp":null,"mb_temp":null,"cpu_power":null,"igpu_power":null,"timestamp":1723000000000}
{"status":"initializing","protocol_version":1}
{"status":"retrying","error":"PAWNIO_NOT_INSTALLED","retry_after_ms":15000,"protocol_version":1}
```

- `initializing`：仅连续模式，每轮读取注册/创建硬件实例前发；不证明驱动可用，不含假遥测。
- `sample`：Update/Read/选择器正常返回才发；缺测为 null，0 W 是有效数值，非有限数/超 float 范围/负功率不发布。null 不证明存在新读数。
- `retrying`：连续模式 `retry_after_ms=15000`；先完成实例 Close（若有），再发布状态并等待；不发倒计时或额外心跳。5 个错误枚举：
  - `PAWNIO_NOT_INSTALLED`：未找到可解析 DisplayVersion 的 PawnIO 注册。
  - `DRIVER_PROBE_FAILED`：读取注册失败，不等同驱动缺失。
  - `INITIALIZATION_FAILED`：创建/初始化失败。
  - `UPDATE_FAILED`：Update、Read 或采样处理失败；不重用旧快照。
  - `NO_SENSOR_DATA`：连续 15 秒没有消费者关心的 CPU/GPU 温度、CPU/iGPU 功率；主板单独有值仍不算。
- 正常节拍是每次采样后可取消等待 1 秒（实际间隔包含同步调用耗时，不是实时保证）。持续缺测仍每秒输出全 null/主板-only sample，15 秒后 Close → retrying → 等待 15 秒 → initializing。
- `--once`：只发一条 sample 或 retrying/error；不发 initializing、不重试、不因 stdin 已 EOF 提前取消。采样完成 exit 0（即使全 null）；初始化/更新/探测失败 exit 1；缺 PawnIO 注册 exit 2；错误行 `retry_after_ms=0`。Ctrl+C 仍可取消。若 sample 写出后 Close 失败，退出码 1 优先，不能撤回已写行。
- stdout 断管导致退出并经 finally 关闭；stderr 的 I/O 失败不阻止 Close。`--debug` 的硬件/传感器详情及异常说明只发 stderr。Console.SetOut 只隔离托管 Console 写入，不能保证未知原生依赖直接写 OS stdout 时也被隔离。

### 消费者衔接（由主代理在另一范围实现）

旧消费者把 10 秒没有有效遥测当桥死掉，与 15 秒重试冲突。约定新消费者分开 `last_message` 与 `last_update`：已知合法 v1 控制状态可证明通信活跃，但不刷新遥测；遥测仍 3 秒过期，通信看门狗 60 秒。`driver_missing` 只能由含有效 CPU/GPU 温度或 CPU/iGPU 功率的可靠 sample 清零；不能凭 initializing、未知错误或全 null sample 清零。旧五/六键裸 sample 的解析兼容不构成旧 EXE 运行授权。本报告的纯测试不替代主代理的 Rust 集成测试。

## 3. iGPU 依据与选择边界

已读取 LHM `0.9.6` NuGet 元数据所指源码 commit `3d331e3370efb858411f19511373eff65a218701`，而非凭显示名猜测：

1. [IntelCpu](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Cpu/IntelCpu.cs)定义 `CPU Graphics` 为 PP1（MSR `0x641`）域；Windows 跳过该 CPU 传感器，因它被移到 GPU。
2. [IntelIntegratedGpu](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Gpu/IntelIntegratedGpu.cs)的 identifier root 是 `gpu-intel-integrated`，Power 传感器准确名为 `GPU Power`，同样来自 PP1。
3. [IntelDiscreteGpu](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Gpu/IntelDiscreteGpu.cs)也使用 `HardwareType.GpuIntel`，但 root 为 `gpu-intel`，其 GPU Package/GPU Total **不准借作 iGPU**。[IntelGpuGroup](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Gpu/IntelGpuGroup.cs)依据 D3D 的 Integrated 标志区分，并非 Intel 厂商就等于核显。

规则：优先精确 `DeviceKind.Cpu + Power + CPU Graphics`；否则只接受 `DeviceKind.GpuIntel + identifier.StartsWith("/gpu-intel-integrated/", Ordinal) + Power + GPU Power`。大小写不敏感的传感器名是精确比较，不模糊匹配 `Graphics`。不借 CPU Package、GPU Package、GPU Total、NVIDIA、AMD、路径相似但不准确的设备值；未知/无证据保持 null。多设备同一优先级取最大值，不求和；跨 CPU/GPU 两路优先 CPU，避免同一域重复计数。此规则保守，不宣称覆盖 AMD APU。

其他修正：CPU package 温度优先，次选非 Distance-to-TjMax 绝对温度；GPU core 优先，排除 Hot Spot/Hotspot/Junction；主板/SuperIO 递归遍历；CPU power 只取 CPU Package/Package。优先级内求 max，不依赖传感器枚举顺序。

## 4. 重试、所有权和真实取消边界

- [PawnIo 上游实现](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/PawnIo/PawnIo.cs)把注册表 Version 缓存在静态构造器。新适配每轮只读 Registry64 的 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO` / `DisplayVersion` 并 `Version.TryParse`，避免“最初没装所以永远没装”的自身缓存。**登记存在不证明驱动正在运行、IOCTL 成功或硬件可用**；内部库仍有静态状态，不能保证任意热安装/卸载情形无须重启进程。
- stdin watcher 在 factory 创建/Computer.Open 之前启动；后台线程只 Request Cancellation，绝不 Environment.Exit，也不并发 Close。观察 EOF 时主线程若已在 Open/Update 中，只能待该同步调用返回后检查 token。
- 一个 session 由 runner 的唯一 finally Close 调用点负责，成功、部分 Open 失败、Update 失败、取消、stdout 异常均覆盖。Close 抛错后拒绝创建另一实例，退出 1。纯测试验证的是**调用所有权**，不是第三方驱动内部资源已全部释放。
- [Computer 上游实现](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/Computer.cs)在 `AddGroups()` 后才 `_open=true`，而 Close 在 `_open=false` 时直接返回。因此新适配先以全部组关闭的默认 Computer.Open 完成基础状态转换，再依次启用主板/CPU/GPU，各步之间检查取消，以便组启用失败时已有注册组可关闭。
- **剩余限制不能掩盖**：基础 Open（SMBios/Mutexes/OpCode）自身失败，或某硬件组构造函数先获取资源后抛错，仍可能没有完整登记给 Computer.Close；库内 Close 自身也可能抛错或卡住。桥没有反射修改私有状态，也没有擅自关闭不属于自己的全局资源。
- Open/Update/Read/Close 是第三方同步调用，没有可承诺的硬时限。正常“15 秒重试”仅指完成同步操作后的等待；不能声称最大静默必小于 15/30/60 秒。父进程可用 60 秒通信看门狗判断失联，但杀进程不等于 managed finally 被执行。
- 父级现有 EOF grace 1500 ms + force wait 2000 ms 是进程治理上限，**不是 Computer.Close 必能在 1500 ms 内完成的保证**。强杀、访问冲突、进程崩溃均可跳过 finally。这是待真实测试与上游可靠性评估的阻断，不用后台强行 Close 制造竞争条件。

## 5. 无硬件测试与隔离命令

[纯测试项目](<tests/Bridge.PureTests.csproj>)只链接 [BridgeCore.cs](<BridgeCore.cs>)和[测试夹具](<tests/PureTests.cs>)，没有 ProjectReference、LHM、测试框架包，不会编译产品入口/硬件适配。`TreatWarningsAsErrors=true`。首次生成独立零包锁后立即 locked restore。

**最终 38 passed / 0 failed；构建 0 warning / 0 error。** 首轮 35 例后，审阅补充：取消后 Close 失败必须 exit 1、factory 创建失败不关闭不存在的实例、真实 EOF 打断 15 秒重试；启动握手改为 Monitor，避免信号对象 Dispose/Set 的并发边界。最终源码已重新在全新子目录 locked restore/publish，首轮证据未覆盖。 覆盖：八键信封/六键内容与 null、文化无关 JSON、stderr 隔离、iGPU 精确规则和独显负例、0/NaN/负值、CPU/GPU 优先级、递归、多设备、预取消、Open 期间真实 EOF watcher、stdin I/O 异常、Update 期间取消、Open/Update/输出异常后的 Close、Close 失败停止、once 退出码、15 秒缺驱动与重新探测恢复、先 Close 再重建、15 秒无数据重试、1 秒正常采样。未运行任何真实桥 EXE。

| 步骤 | 结果 | 证据 |
| --- | --- | --- |
| 首轮测试 restore/build/run | exit 0，35/35 | [脚本](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/test-pure.ps1>)、[构建日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/tests-build.log>)、[测试日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/tests-result.log>) |
| 产品 locked restore | exit 0，0 warning/error，1.26 s，锁不变 | [脚本](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/restore-locked.ps1>)、[日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/restore-locked.log>)、[结果](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/restore-result.json>) |
| 首轮 NativeAOT 隔离 publish | exit 0，28 warning / 0 error，10.12 s，锁不变 | [脚本](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/publish.ps1>)、[精确命令](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/publish-command.cmd>)、[完整日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/publish-detailed.log>)、[结果](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/publish-result.json>) |

最终回归证据：

- 38/38：[最终测试脚本](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-test.ps1>)、[构建日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/tests-final-build.log>)、[结果日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/tests-final-result.log>)。
- 最终 locked restore exit 0，0 warning/error，0.81 s：[日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-restore.log>)。
- 最终 publish exit 0，28 warning / 0 error，9.58 s：[脚本](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish.ps1>)、[命令](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-command.cmd>)、[日志](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log>)、[锁不变结果](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-result.json>)。
- [最终源码与锁哈希清单](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-source-hashes.json>)关联此次产物；Program SHA-256 为 `6C09F81886B4CE20FF39B67951C4C7D83C767BACEC9F8B6B653A53ED012F0543`，BridgeCore 为 `EF687759960B0CF557389612FA73E29405F4D446897DA06BDBDAD150C84751B5`；硬件适配及测试的逐项哈希见该清单。

工具链：SDK `10.0.405`，MSBuild `18.9.25+13555f31c`，VS `17.14.46`，VC `14.44.35207`，Windows SDK `10.0.26100.0`，ILCompiler/ILLink `8.0.34`；仅使用已安装工具，不安装或升级。锁不覆盖整个 SDK/VC/Windows SDK，未声称逐字节可复现。精确工具哈希沿用 [首次工具证据](<../../../native-prototype/.runtime/bridge-lock-20261212-122442-c3b9795e/compiler-hashes.json>)。

实际命令由链接脚本执行：产品 restore 带 `--locked-mode -r win-x64 -p:SelfContained=true`，publish 带 `--no-restore -r win-x64 -c Release -p:UseSharedCompilation=false -p:TrimmerSingleWarn=false`。各步骤显式设置 `BaseIntermediateOutputPath/MSBuildProjectExtensionsPath/BaseOutputPath/PublishDir`；TEMP/TMP 位于独占目录子目录。未清理任何旧输出，未让新候选成为默认查找路径。复测应创建另一独占目录，不能覆盖本证据。

## 6. AOT 告警处置：展开，不压制

根据 [Microsoft trimming options](https://learn.microsoft.com/en-us/dotnet/core/deploying/trimming/trimming-options)与 [IL3053](https://learn.microsoft.com/en-us/dotnet/core/deploying/native-aot/warnings/il3053)，本轮通过 `TrimmerSingleWarn=false` 把原先 7 个程序集汇总告警展开为 **28 个具体诊断**；不是新增 21 个代码缺陷的计数，也不是旧问题已消失。未加 NoWarn、未关闭 trim/AOT 检查、未无根据添加 blanket root、未换包版本。日志在构建正文和结尾各重复一次，不能把 56 行当 56 个告警。

| 家族 | 数量 | 具体风险 / 现有可达性判断 |
| --- | ---: | --- |
| LHM OpCode.Open/Close：IL2026 ×4、IL2075 ×7 | 11 | Mono.Posix 反射类型/方法/字段可能被裁剪。已核对 [精确上游 OpCode](https://raw.githubusercontent.com/LibreHardwareMonitor/LibreHardwareMonitor/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Hardware/OpCode.cs)，这些反射发生于 IsUnix 分支；Windows 不应走此分支，不能因此宣称 Windows Open 必然失败。告警仍保留，未证明静态裁剪可安全移除。 |
| LHM NvApi.GetDelegate：IL3050 | 1 | 非泛型 `Marshal.GetDelegateForFunctionPointer(IntPtr,Type)` 可能缺 AOT marshalling；GPU 已启用，NVIDIA 路径有现实关联，未实测。 |
| LHM MSI/WireView BytesToStruct：IL2091 | 2 | 泛型 Marshal.PtrToStructure 缺成员保留注解；当前未启用 controller/power-monitor 组，但未以此擅自抑制程序集告警。 |
| BlackSharp：IL2090 ×1、IL3050 ×6 | 7 | 浅拷贝反射、动态 delegate、MakeGenericType/MakeArrayType/Array.CreateInstance；具体硬件路径可达性待审查。 |
| HidSharp：IL2075 | 2 | HResult.FromException 与 Linux uname 的反射 InvokeMember；Linux 分支在 Windows 应不走，但 HResult 路径不可一并豁免。 |
| System.Management：IL2067/IL2077 ×1、IL3052 ×3 | 5 | Activator 缺构造保留；COM interop 不支持完整 AOT。WMI 相关功能仍有兼容风险。 |

见 [28 个诊断与必抛点](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/publish-detailed.log#L231-L267>)。另有 **9 条 `will always throw`**，不包含在 28 warning 计数中：

- 6 条生成的 CSMI_SAS_STP_PASSTHRU_BUFFER、MEGARAID_PASS_THROUGH_IOCTL、MEGARAID_DCOMD 双向 marshal：`Failed to load type 'Byte[]' from assembly '?'`。当前未开启 storage，但仍需确认引用/裁剪边界，不能把它们说成已修复。
- 3 条 System.Management WbemContext/WbemObjectTextSrc/WbemStatusCodeText 构造：`Invalid IL or CLR metadata`，同时报告 `COM interop is not supported with full ahead of time compilation.`。这是实际兼容性风险，不是“编译成功即可忽略”。

后续只能在明确许可范围内选择：查具体可达性并提上游修复/最小可审查注解；或单独评估非 AOT 的发布路线。任何路线均需新诊断构建、许可审查及获授权的硬件验收。**本轮没有悄悄改成 JIT、改依赖、安装驱动或运行桥。**

## 7. 独立产物清单

以下是最终 38 例对应的**未执行诊断产物**，不是可发布包；[最终产物哈希](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-hashes.json>)。首轮 [35 例产物哈希](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/publish-hashes.json>)仍单独保留，不与最终版本混用。

| 文件 | 字节数 | SHA-256 |
| --- | ---: | --- |
| [lhm-bridge.exe](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/publish/lhm-bridge.exe>) | 9,518,592 | `669E9A026B1F1B3AD7C65C8DB60613D73ED7D0DD042028EE715A37348137DF25` |
| [lhm-bridge.pdb](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/publish/lhm-bridge.pdb>) | 34,394,112 | `910CF4067C8BE223331D73E30F8DBBBBC91EDC5B6A5307E290D60EA221B865EE` |
| [libMonoPosixHelper.dll](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/publish/libMonoPosixHelper.dll>) | 1,495,800 | `B16F77C155A36559A44DA32E17E0BF63D899DB0BB48C6590BC8EBA7BB0FF87A8` |
| [MonoPosixHelper.dll](<../../../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/publish/MonoPosixHelper.dll>) | 87,600 | `A57141B26D6EA3326B165BDCB15CA2BCD34737370F52358E12FFC8DF41B92C62` |

候选不是旧桥 9,413,120 字节的复现；大小/哈希不同属预期，禁止通过覆盖原文件来混淆身份。

## 8. 仍阻断的验收项

1. 新桥与主代理的 v1 消费者整合、异常/重启/停用边界的实际回归。
2. 具体 AOT warning 和 9 个必抛点的可达性/兼容性结论，尤其 NVIDIA、WMI 与 BlackSharp。
3. 取得明确授权后，在隔离环境进行硬件 smoke；没有授权前不得以 `--once` 名义偷跑 Open。
4. 不可取消调用、组构造失败、Close 失败和父级强杀条件下的资源边界验证；不得宣称“任何退出都保证 Close”。
5. 完整第三方分发许可/对应源码/嵌入驱动与 helper DLL 的证据。由主代理/许可子任务负责，不能从主包 MPL-2.0 推定整个分发包已合规。

**可交付的是可追溯、已纯测、可锁定构建的新源码候选；不是旧 EXE 的证明，更不是硬件及发布放行。**
