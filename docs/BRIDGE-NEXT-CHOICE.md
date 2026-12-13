# Bridge 下一步路线与证据边界

日期：2026-12-13（Asia/Shanghai）；本轮只读核验基点 `713631bcbcb950da174d1bb95a16580cf0cdd27f`，核验时间 11:32–11:34。**只整理 Owner 决策，不选路线、不放行；默认仍为 AOT。本轮没有重新构建或运行任何桥/产品。**

## 1. 证据适用绑定：不能把四种对象合并

| 对象 | 当前身份 | 证据能说明什么 / 不能说明什么 |
|---|---|---|
| 平铺保全旧桥 [lhm-bridge.exe](<../native/app/lhm-bridge.exe>) | 9,413,120 bytes；SHA-256 `D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C` | 本轮重新哈希仍一致；当前源码不是它的等价源码声明。来源差异见[来源报告:5–34](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md#L5-L34>)。不覆盖、不移动、不执行。 |
| 新桥最终 AOT 诊断 [lhm-bridge.exe](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final/publish/lhm-bridge.exe>) | 9,518,592 bytes；SHA-256 `669E9A026B1F1B3AD7C65C8DB60613D73ED7D0DD042028EE715A37348137DF25` | 与旧桥不同；对应[最终基线产物表:118–139](<../native/app/lhm-bridge/BASELINE-VALIDATION.md#L118-L139>)和[四文件清单](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/aot-payload-after.json>)。本轮四文件 bytes/hash 再核无差异，但没有新 AOT 构建/运行。 |
| 隔离非 AOT SCD [lhm-bridge.exe](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/final/publish/lhm-bridge.exe>) | 151,552-byte apphost；SHA-256 `BDC720727BD261953AC5566BBD4F51A30220BF809D7639D2C7B1ED6BCED9BBB2` | 不是整个桥的体积。完整 199 文件由[逐文件 manifest](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.json>)绑定；托管 [lhm-bridge.dll](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/final/publish/lhm-bridge.dll>)为 40,960 bytes，SHA-256 `ACF113CA54B47CF4C23B587F2C1F4CCE72A4D2D93E71057C7A775EF51B6D3C29`。唯一历史运行只适用于这组字节。 |
| 最新 Native 主程序 [nanostat-native-prototype.exe](<../native-prototype/target/release/nanostat-native-prototype.exe>) | 17,308,672 bytes；SHA-256 `3F59A651E44E8DBBC003467A3D5B8EFDC8969122C7E4EC9072C13E55A1088D8F` | 本轮重新哈希符合[R17记录:61–67](<../native-prototype/.runtime/r17-path-identity-20261213-1044/verification.json#L61-L67>)。这是 Rust/Native 主程序，不是任一桥；其回归或映像更新不修复 AOT 问题，不把历史 JIT 观察升级为新整合验收。 |

[当前项目:5–27](<../native/app/lhm-bridge/lhm-bridge.csproj#L5-L27>)仍为 `WinExe`、`net8.0`、`PublishAot=true`、`PublishTrimmed=true`、`TrimMode=partial`、`InvariantGlobalization=true`、LHM `0.9.6`，启用 `RestorePackagesWithLockFile=true` / `RestoreLockedMode=true`。JIT 是历史隔离副本的命令行覆盖，不是默认配置已切换。

## 2. 当前输入与历史对照仍相符

本轮对以下五个真实文件逐个计算 bytes/SHA-256，与[对照输入原件记录](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/inputs-before.json>)比较，**5/5 相符**；同时检查[R17源清单中的301个 unchangedFiles](<../native-prototype/.runtime/r17-path-identity-20261213-1044/source-inputs.json>)，**301/301 当前 bytes/hash 相符**，不是只接受汇总的 `unchangedTrackedInputs=301`。五输入及平铺旧桥均在其[原始条目:1327–1365](<../native-prototype/.runtime/r17-path-identity-20261213-1044/source-inputs.json#L1327-L1365>)内。

| 当前文件 | bytes | SHA-256 |
|---|---:|---|
| [Program.cs](<../native/app/lhm-bridge/Program.cs>) | 1,650 | `6C09F81886B4CE20FF39B67951C4C7D83C767BACEC9F8B6B653A53ED012F0543` |
| [BridgeCore.cs](<../native/app/lhm-bridge/BridgeCore.cs>) | 14,751 | `EF687759960B0CF557389612FA73E29405F4D446897DA06BDBDAD150C84751B5` |
| [LhmHardware.cs](<../native/app/lhm-bridge/LhmHardware.cs>) | 3,119 | `35B6581FE22A24CE66C4C1145682F7DAC3AC686296135EE2562417A5542CF419` |
| [lhm-bridge.csproj](<../native/app/lhm-bridge/lhm-bridge.csproj>) | 1,368 | `ED63A5049CA6AB545997C9A9E1E665AEBCAAB01A05DD9173D98A6BF932621749` |
| [packages.lock.json](<../native/app/lhm-bridge/packages.lock.json>) | 15,309 | `7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564` |

历史[AOT输入比较](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/aot-input-comparison.json>)也绑定这五项。因此当前源仍适用旧可达性分析和构建对照的输入范围，但**不推导逐字节可复现，不推导运行结果会在新主程序/其他主机重现**。历史 JIT 副本只改了自己的[诊断锁](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/src/packages.lock.json>)：14,184 bytes / SHA-256 `8AF2808041023CD8AB99F78F1B168508571CF82559D81C16294A50E8C3C8272A`；不是产品锁漂移。

本轮解析完整 199 文件 manifest，逐文件重算实际发布目录 bytes/hash，并双向比较相对文件名集合：**期望199、实际199、缺失/新增/bytes/hash差异均0**。未删除 PDB，未改任何 payload 文件；这是当前磁盘字节核验，不是加载时字节、进程身份或完整发行闭包认证。

## 3. 旧报告与新状态：明确适用时间

- [AOT可达性报告:3–16](<../docs/BRIDGE-AOT-REACHABILITY.md#L3-L16>)及[分发输入报告:3–13](<../docs/BRIDGE-DISTRIBUTION-INPUTS.md#L3-L13>)基点是 `2b32cb4992b6e142339b2fd1f515a5dc5925ee21`；当前 HEAD 较新，但五输入未变。旧报告是既有静态分析/旧诊断证据，**本轮没有新跑AOT，也没有重新检查所有上游IL或硬件路径**。
- [JIT构建对照:3–10](<../docs/BRIDGE-JIT-COMPARISON.md#L3-L10>)绑定 `45a02d7f0020a550b85826a4fe96394d69d72104`，其“未运行”是当轮正确事实；后续[单次运行报告:3–15](<../docs/BRIDGE-JIT-RUNTIME.md#L3-L15>)绑定 `749850c5fa0d55c9f8bdc2884d25fef928538879`，补上了同一199文件产物的一次观察，不能倒写为构建轮已运行。
- [基线验证报告:110–120](<../native/app/lhm-bridge/BASELINE-VALIDATION.md#L110-L120>)有首轮诊断链接；本页只使用 **final** 产物和[final诊断原文:231–267](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L231-L267>)，不混用首轮35例和最终38例对应产物。
- [旧运行报告:35](<../docs/BRIDGE-JIT-RUNTIME.md#L35>)的“许可库存88条阻塞”属于当时库存，不是当前全产品数。最新[R17原始核验:84–97](<../native-prototype/.runtime/r17-path-identity-20261213-1044/verification.json#L84-L97>)记录 Native 库存322组件、73 blocked组件、97条阻塞（67选择、15外部许可、15外部材料适用/归属），绑定[R17 SOURCES](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/SOURCES.json>)。它也**不是JIT 199文件的专属完整许可闭包**，不能拿88或97任一数字宣称 JIT 已审完。

## 4. 对照成本与唯一运行的准确口径

### 4.1 历史隔离构建

[真实publish参数](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/03-publish-args.json>)关闭 `PublishAot`、`PublishTrimmed`、`PublishSingleFile`，显式 `SelfContained=true`、`RuntimeIdentifier=win-x64`，所有中间/输出目录隔离。原锁复制件首次 locked restore 在[日志:8、27–34](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/01-locked-restore.log#L8-L34>)因 `NU1004` 失败（exit 1）；随后只在副本生成诊断锁，final locked restore / publish 均 exit 0，见[收据](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/03-result.json>)。不抹去首次失败，也不据日志建议自动解锁产品。

[结构化锁差异](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/lock-comparison.json>)移除4个目标条目/3个唯一AOT工具包：`Microsoft.DotNet.ILCompiler`（两目标）、`Microsoft.NET.ILLink.Tasks`、`runtime.win-x64.Microsoft.DotNet.ILCompiler`，均8.0.34；共同包版本/contentHash无漂移。移除工具包不表示发行运行时更少：[runtimeconfig:3–8](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/final/publish/lhm-bridge.runtimeconfig.json#L3-L8>)含 `Microsoft.NETCore.App 8.0.34`，[manifest:23–35、58–70](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.json#L23-L70>)实际带 CoreCLR/JIT/hostfxr/hostpolicy。

[final publish结尾:433–442](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/logs/03-publish.log#L433-L442>)的 **0编译warnings / 0errors 是该配置构建事实，不是功能、精度、清理、许可或所有机器认证**。关闭分析/发布模式造成诊断口径变化，不等于旧 AOT 28/9 风险已修复。

| 未压缩磁盘文件字节之和 | 最终AOT诊断 | 非AOT SCD | 增量 / 比值 |
|---|---:|---:|---:|
| 含所有PDB | 4文件 / 45,496,104 bytes | 199文件 / 79,227,087 bytes | +195文件 / +33,730,983 bytes；1.7414× |
| 双方同样排除PDB，仅统计、不删除 | 3文件 / 11,101,992 bytes | 198文件 / 79,191,615 bytes | +195文件 / +68,089,623 bytes；**7.1331×** |

来源：[AOT四文件清单](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/aot-payload-after.json>)、[JIT199文件清单](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.json>)及[原口径:21–30](<../docs/BRIDGE-JIT-COMPARISON.md#L21-L30>)。AOT PDB 34,394,112 bytes、JIT PDB 35,472 bytes，故含PDB比值不能替代实际排符号体积差异；不是ZIP尺寸、内存或启动性能。

### 4.2 唯一历史运行，不复用授权

本轮重新解析[stdout原文22行](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stdout.jsonl>)，并比较[SCM前快照](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/drivers-before.json>)/[后快照](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/drivers-after.json>)，符合[旧root复核](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/root-verification.json>)，没有启动新进程：

- [单次guard](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/single-attempt.json>)为唯一一次、空参数、无 `--once` / `--debug`；[运行收据:2–23](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/run-receipt.json#L2-L23>)记录北京时间2026-12-12 18:06:27.937启动，PID19956，25,012.4864ms请求EOF、25,033.0395ms观察退出、exit0、未强杀、两输出流排空。
- 1条initializing、21条sample、0条retrying；[stderr](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stderr.log>)为0 bytes。CPU温度39–53°C、GPU温度33–34°C、CPU功率12.924064636230469–19.702598571777344W；主板温度/iGPU功率21/21均null。只说明桥返回值，未独立校准，null不等于设备不存在或能力通过。
- SCM各458条，Name/Status/ServiceType三字段差异0；不含CIM StartMode/Started。收据明确 `DriverResourceReleaseVerified=false`。PID退出、EOF正常、stderr空和SCM相同**都不证明驱动内存/句柄全部释放**，不证明同步Open/Close不会卡住，不验证强杀清理。
- 该单机约25秒的基本采样/EOF观察不证明所有硬件/Windows、精度、长时稳定性、WMI/IPMI完整成功、Rust消费者整合、UI/托盘/OSD/FPS/ETW、干净机器部署或完整发行。WMI错误可能被上游吞掉；AOT从未获得本轮运行证据。

[旧运行授权及失败接管边界:3、25–35](<../docs/BRIDGE-JIT-RUNTIME.md#L3-L35>)仍保留：此前CIM前置查询超时发生在桥启动前，不能抹去，也不证明内部WMI请求完全撤销。一次实际运行授权已消费，**以后任何实际运行都需新的明确授权，不重跑已有运行目录**。

## 5. 路线A：保持默认AOT，先精确NvApi隔离修补/编译

**已知：** [适配器:25–38](<../native/app/lhm-bridge/LhmHardware.cs#L25-L38>)按Open→主板→CPU→GPU启用；[核心:253–270](<../native/app/lhm-bridge/BridgeCore.cs#L253-L270>)只有finally的Close所有权，不是第三方资源释放证明。当前五键遥测筛选不会限制底层只执行五种函数。旧[final诊断:231–267](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L231-L267>)及[结尾:319–320](<../native-prototype/.runtime/bridge-baseline-20261212-132945-2d68b6dc/final-publish-detailed.log#L319-L320>)为 **28 diagnostics/warnings、另9个will-always-throw说明、0errors**，不是28条启动必经路径或9条每次启动必抛。

1. **先提最小补丁并另获修改/编译授权：** 精确LHM `0.9.6`声明源码commit `3d331e3370efb858411f19511373eff65a218701` 的 [NvApi GetDelegate:243–254](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/3d331e3370efb858411f19511373eff65a218701/LibreHardwareMonitorLib/Interop/NvApi.cs#L243-L254)为 `GetDelegate<T>(uint id) where T : class`，内部仍为 `Marshal.GetDelegateForFunctionPointer(ptr, typeof(T)) as T`。拟评审 `where T : Delegate` / 泛型重载；这是包内修补，不是改桥调用者就能修掉。完整厂商/DLL/QueryInterface门槛和窄catch见[既有分析:75–83](<../docs/BRIDGE-AOT-REACHABILITY.md#L75-L83>)。不得blanket root、NoWarn或泛化消警。
2. **新独占输出目录编译，不覆盖现有证据：** 锁定精确源码、工具链、补丁和输入；审查数组/StringBuilder/ref结构体等所有具体delegate签名的封送生成，检查IL3050变化及其余diagnostics/stub。告警消失本身仍不是硬件通过；真实NVIDIA等运行另需授权。
3. **再作WMI/IPMI独立设计决策：** [既有主板链:85–105](<../docs/BRIDGE-AOT-REACHABILITY.md#L85-L105>)已关联LpcIO→Ipmi.IsBmcPresent→System.Management，不可借storage禁用豁免。catch返回false可能静默缺IPMI；三个列名ctor有不同门槛，不全必经。Owner需选择保留能力并评估AOT兼容interop，或评审显式可选IPMI/WMI路径并接受能力下降；不能直接关闭整块motherboard隐藏需求，ComWrappers也不是一行完整替换System.Management。
4. **剩余未知保留：** BlackSharp/HidSharp完整IL/reflection根链、六个磁盘marshal stub实际保留/调用映射仍未闭合；storage入口禁用不等于产物已裁掉或stub已修复。九点原因为六个磁盘`Failed to load type 'Byte[]' from assembly '?'`、三个WMI `Invalid IL or CLR metadata`；只属旧编译证据，见[精确分组:122–153](<../docs/BRIDGE-AOT-REACHABILITY.md#L122-L153>)。
5. **发行待做：** 修补后实际产物重新绑定asset/link/runtime/native/嵌入资源和许可/对应源；[分发后续门禁:71–76](<../docs/BRIDGE-DISTRIBUTION-INPUTS.md#L71-L76>)仍有效。当前较小体积是旧未修产物测量，不保证修补后相同。

**需主人决策：** 是否先授权仅精确NvApi补丁评审/隔离编译，保持默认AOT；其后是否必须保留IPMI能力及可接受的能力变化。以上当前均未执行，不能把本报告当修改或构建授权。

## 6. 路线B：JIT self-contained作为新隔离候选，不替换旧资源

**已知：** 已有隔离SCD构建和同一199文件的一次基本观察；不依赖目标机预装系统.NET，不等于没有Windows/native/驱动依赖。它用CoreCLR/JIT和未裁剪依赖，不是AOT修补完成。编译0warnings不能认证WMI、封送、硬件或完整发行。

1. **先确认路线含义：** 主人是否允许后续以非AOT SCD建立新的隔离候选？这是候选路线选择，不自动修改[默认项目](<../native/app/lhm-bridge/lhm-bridge.csproj>)或[产品锁](<../native/app/lhm-bridge/packages.lock.json>)。如果最终想把JIT设为产品默认路线，需单独明确批准后再设计配置/锁/资源布局迁移；本轮不推荐自动切换。
2. **新候选需新身份：** 在另行授权的独占源码/输出/状态目录重新捕获输入、独立锁、SDK与运行时、完整manifest及消费者资源路径。保留四种对象独立；不替换平铺保全旧桥、旧AOT/JIT证据、任何旧资源或日常程序，不让资源搜索顺序自动混用。
3. **接受更大交付闭包审查：** 排PDB为198文件/79,191,615 bytes，相对旧AOT为7.1331×；完整框架、第三方托管DLL与native helper均需逐项绑定许可、归属、对应源及嵌入资源。继续补Mono精确版本来源/许可、MPL对应源、PawnIO嵌入材料；既有[分发输入:34–76](<../docs/BRIDGE-DISTRIBUTION-INPUTS.md#L34-L76>)只是输入审查，R17 Native库存不是JIT专属闭包。
4. **实际运行独立申请新授权：** 明确候选hash/机器/权限、传感器与WMI/IPMI范围、时限/EOF/必要终止范围、退出与清理证据。不得复用PID19956的旧单次授权。随后才评估新Rust消费者整合、误差、所有目标硬件/Windows、干净部署及长时稳定性；本页不声称这些已通过。

**需主人决策：** 是否接受JIT新隔离候选及体积/闭包成本；默认产品路线是否另行评估切换，还是保留AOT直到其他门禁完成；后续实际运行范围与新授权是什么。选B不构成发行批准，也不追认覆盖或安装权限。

## 7. 核验材料哈希与方法

以下为本轮重新计算的证据文件身份；链接均从本页目录出发，指向仓库完整相对路径。哈希是字节绑定，不是签名/可信采集认证。

| 记录 | bytes | SHA-256 |
|---|---:|---|
| [对照inputs-before](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/inputs-before.json>) | 2,633 | `EB0B29FA8A88E8E3B7C027B271EAFE7B59CA73046468867124E950DB83E9E886` |
| [JIT199文件manifest](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.json>) | 54,949 | `2732CF9C82DC8241D9AC97639F233A69E7ED9F6788A8BAE9866B2D7AC9D1E66D` |
| [R17 source-inputs](<../native-prototype/.runtime/r17-path-identity-20261213-1044/source-inputs.json>) | 61,871 | `AF65DC81181DD3014E02D96B09ABFD04DABB1F47D44BBBC63A62F65F71A6B422` |
| [R17 verification](<../native-prototype/.runtime/r17-path-identity-20261213-1044/verification.json>) | 4,288 | `D4CAF185D1C671D4235F693940D755730FB4439BD1083AFDE1130BF4C0F895FE` |
| [唯一run-receipt](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/run-receipt.json>) | 1,154 | `80CE798558940A2B8261902E7825141C52C465667D8757F190B60E1BEB749D8D` |
| [运行payload-binding](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/payload-binding.json>) | 545 | `63BC8105A738E5F2880F7870DCE87BF775A14CF9B8879152F9F567D751BE34A1` |
| [stdout原文](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stdout.jsonl>) | 3,404 | `5593FB857D5597581D4835FA0EA3D1CCF9D8E9F4B0F3A7F3059C88731D92ED98` |
| [stderr原文](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stderr.log>) | 0 | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

只读方法：glob定位真实记录；read阅读源码、报告和原始日志/收据；PowerShell解析完整JSON并使用 `Get-Item` / `Get-FileHash -Algorithm SHA256`逐项核验，实际文件名集合与manifest双向比较，`Measure-Object`统计字节；重新解析22行JSONL及前后458条SCM三字段。没有调用历史执行脚本，也没有保存新机器收据到旧目录。

SDK行为通过Context7先resolve `/dotnet/docs` 再query，指定8.0；服务明确无该版本索引、返回当前官方文档。仅作为语义背景：[SCD发布模型](https://github.com/dotnet/docs/blob/main/docs/core/deploying/index.md)、[裁剪选项](https://github.com/dotnet/docs/blob/main/docs/core/deploying/trimming/trim-self-contained.md)、[独立单文件选项](https://github.com/dotnet/docs/blob/main/docs/core/deploying/single-file/overview.md)、[dynamic-code intrinsic](https://github.com/dotnet/docs/blob/main/docs/core/deploying/native-aot/intrinsic-requiresdynamiccode-apis.md)、[IL3052](https://github.com/dotnet/docs/blob/main/docs/core/deploying/native-aot/warnings/il3052.md)。具体8.0.34产物/诊断仍以本地证据为准；外部文档不是命令或操作授权，不能据新文档宣称旧风险已解决。

## 8. 本轮完成范围与不授权内容

- 已完成：当前五输入、R17 301未改输入、保全旧桥、最终AOT四文件、JIT199文件集合/bytes/hash、最新Native映像的只读核验；旧运行原文/收据和SCM三字段再核；两路线已知、待做、成本与主人决策整理。
- 唯一写入：[本报告](<../docs/BRIDGE-NEXT-CHOICE.md>)。不修改其他文件，不构建/restore/publish/test，不运行桥/主产品/Windows诊断工具/硬件采集/驱动，不重新消费旧JIT授权；不改默认项目或锁，不覆盖/移动/删除旧资源、平铺EXE或日常安装，不生成发行包，不根Git提交/推送。
- **交接：task-13完成后停写。root交叉核验本报告与原始证据，再向Owner询问A或B及具体后续授权；本系统没有代主人选择。两路线的发行与完整兼容性状态均仍blocked。**
