# 下一步：桥接候选路线与许可审阅

本页基于本地检查点 `713631bcbcb950da174d1bb95a16580cf0cdd27f`。**只整理决策，不替主人选择、不改变默认项目、不授权运行或发行。**

## 主人后续确认：B 新隔离候选

主人已通过本轮确认问题选择 **B：JIT 新隔离候选**。授权仅限新的独占目录里的源码准备与隔离构建；**不改变产品默认项目/原锁，不覆盖旧资源或日常安装，不运行任何产品/桥，不安装驱动或系统运行时，不选择许可证或批准发行**。

[确认记录](<../native-prototype/.runtime/r18-decisions-20261213-1128/owner-choice.json>)保留问题ID、选项与边界。下方及此前[核验](<../native-prototype/.runtime/r18-decisions-20261213-1128/verification.json>)的“未选路线”是确认前的历史状态，不回写旧证据；新候选仍未构建。接续工作：固定当前源/工具/旧产品锁，在新候选副本中使用独立JIT锁与输出路径，核验完整发布清单；实际运行另行明确授权。

## 新进展：JIT 桥候选已构建，仍不授权运行

在源码基点 `10cd22dc4ec7ec5d7f4fb5d636a1f3fa86a2701f` 上已完成[新的独占桥候选](<BRIDGE-JIT-CANDIDATE.md>)：locked restore / no-restore publish均exit0，完整199文件 / 79,227,083 bytes，排PDB198文件 / 79,191,615 bytes，规范载荷身份 SHA-256 `237DBCD3D8F4F694644CE39A141E1E6310539E5195F2B321A3A6524E081E3DCE`。root与独立reviewer静态全核通过；原项目/锁/资源和日常安装不动，未运行或测试新产物。上方“未构建”保留为确认当时的历史状态。

但[官方支持表](https://raw.githubusercontent.com/dotnet/core/main/release-notes/README.md)已将.NET8（8.0.34）标为EOL，支持截止2026-11-10；本次2026-12-13结果只作为对照，不当受支持正式发行候选。建议接续单独评审.NET10 LTS的新副本/独立锁与兼容性，不能自动升级默认或依赖，更不能把本次构建成功当新增运行、安装或发行许可。

## 主人追加确认：仅新候选副本迁移.NET10 LTS

主人已通过[运行时范围确认](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/owner-runtime-choice.json>)允许评审并构建.NET10 LTS的新隔离候选；仅新副本的API/依赖/独立锁和必要最小兼容调整，不改采集语义。**不更改原产品项目/源/锁，不覆盖.NET8对照、旧资源或日常安装，不运行产品/桥、不安装驱动或系统运行时，不选择许可或批准发行。**

上述确认当时.NET10候选尚未构建。此后在 `983c73a34be26d6623a86a5a0aa01b592ed23359` 上已完成[全新.NET10候选构建](<BRIDGE-NET10-CANDIDATE.md>)：原3C#源/项目字节不变，CLI targetnet10.0/RuntimeFrameworkVersion10.0.16，自包含非AOT/非trim/非singlefile；独立锁生成、全新locked restore、publish --no-restore均exit0。完整203文件/85,658,223 bytes，排PDB统计202/85,621,471；规范载荷SHA `C4DB44314ED471138CF2B7A633F2E2F8C4EFD02EF9C683D4575BC6F3E80099F5`，比.NET8对照多4文件/6,431,140 bytes。根代理静态全核通过，独立reviewer终态审计通过（task-19）。

当前.NET10支持记录是Active LTS至2028-11-14；46共同target包项版本/hash不变，但LHM按net10依赖组和RID选择不同资产，不能保证运行行为等价。**未运行新产物、改默认或选择许可，release仍blocked**；下一关是新候选的运行/依赖/完整分发与Native整合审查，实际运行另行明确授权。上方.NET8结果及其EOL门禁仍仅作保全对照，不回写旧证据。

## 最新进展：文件来源已核实，许可与真实运行分开处理

[.NET 10 分发复核与勘误](<BRIDGE-NET10-DISTRIBUTION.md>)已对应全部 203 个文件。20 项嵌入资源分属 5 个程序集，不是 18 项都来自 LHM。8 个已部署包的归档未见主许可正文；29 条待审记录涉及多个重叠问题，不能与下方 Rust 库存合并计数。

1. **当前可继续**：按精确版本追溯正文、通知、宿主模板与对应源码，分别核实 PawnIo、PCI/USB 数据库及 Mono 辅助文件。保留原始署名，不因找到表达式就视为通过。
2. **需另行确认**：对这组字节的实际运行及硬件验证。此前旧桥的一次观测不能转用。运行许可也不等于允许修改默认项目、覆盖日常安装或发行。
3. **仍需验收**：Native 与新桥的候选绑定、独立副本与状态隔离、退出清理、UI/OSD、游戏、混合 DPI 和回滚。静态来源核验不替代这些证据。

## 1. 确认前的桥接候选路线对照

当前 [项目声明](<../native/app/lhm-bridge/lhm-bridge.csproj>)仍为 AOT；开发资源中的 [保全旧桥](<../native/app/lhm-bridge.exe>)来源未与新源码闭合。它与新 AOT、JIT 诊断产物是不同对象，不能混用证明。

| 路线 | 已有实证 | 下一步工作 | 仍然不证明 |
|---|---|---|---|
| **A：保留 AOT，先隔离修补** | 同源历史 AOT 已构建；最终诊断有28条 warnings/diagnostics及9条 will-always-throw 说明 | 精确 LHM 0.9.6 NvApi 泛型 delegate 补丁评审/独立编译；再单独决定 WMI/IPMI 兼容方案和能力边界 | 告警消失不代表硬件通过；不能直接关闭主板能力或 blanket-root/NoWarn 消警 |
| **B：JIT self-contained 新隔离候选** | 同源199文件构建通过；同一组字节曾有一次本机约25秒采样、EOF退出0 | 在新独占目录建立候选构建/锁/完整资源与许可清单；后续真实运行另行授权 | 那一次观察不证明驱动资源释放、所有机器、WMI/IPMI、Native消费者/UI/游戏整合或发行 |

**本系统建议优先评估 B 的新隔离候选**：已有一次基本观测，可避开本轮 AOT 编译模式的可达性障碍；代价是更大的运行时和分发审阅范围。此建议不是“JIT 已全面稳定”或许可认证，也不直接把 JIT 改成产品默认。

准确体积口径：双方均排除 PDB，旧 AOT 为3文件 / **11,101,992 bytes**，JIT 为198文件 / **79,191,615 bytes**，约 **7.1331×**；包含PDB时JIT实际199文件。不是ZIP尺寸、内存或启动时间。当前五个桥输入仍匹配旧对照，JIT 199文件当前字节也匹配；完整证据与权限边界见 [桥接路线报告](<BRIDGE-NEXT-CHOICE.md>)、[旧构建对照](<BRIDGE-JIT-COMPARISON.md>)和 [单次观测报告](<BRIDGE-JIT-RUNTIME.md>)。

选择 B 只允许后续设计/建立新的隔离候选，**不自动修改原默认项目/锁，不覆盖旧资源或日常安装，不追认新的运行权限**。若还要将 JIT 设为产品默认，必须另行明确批准。选择 A 也不允许暗中丢弃原有采集能力。

## 2. 许可审阅现在可以逐项处理

最新 [库存原件](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/SOURCES.json>)仍为 **322构建组件上界 / 97阻塞 / 73含阻塞组件**：67 OR选择未决、15外部正文待审、15适用范围/归属待审。它不是JIT 199文件的专属完整分发闭包。

- [67包人类清单](<LICENSE-CHOICE-REVIEW.md>)按10个原表达式分组，列明全部成员、当前选择、材料位置与其它阻塞。
- [无损机器清单](<../native-prototype/licenses/review-inputs/CHOICE-REVIEW.json>)保留67原组件、157条旧choices映射及127原生/70补充记录的身份。它 **不是 collector `--choices` 输入**；未生成新选择或删除阻塞。
- 两种纯 MIT/Apache 表达式共56包：47包有同一原生记录的固定短语/copyright提示，9包没有原生记录、仅有待审补充。**47只是 substring candidate-only，不能据此判断完整正文、适用、完整归属或批量安全选择。**另11包有其它表达式/附加条件，不能按纯双许可处理。
- 应先核对每包可采用正文及版权/NOTICE、AND附加条件和真实分发范围，再明确分支选择；外部材料和其它桥/.NET/字体/图标义务不会因选择一个OR分支自动解除。

## 3. 本轮实际完成与未做

本轮仅核验/生成决策资料及一个精确 LF 属性。没有重建或运行产品、桥、硬件、GUI、游戏或ETW，没有生成发行ZIP、安装、切换日常程序或推送。

[R18核验](<../native-prototype/.runtime/r18-decisions-20261213-1128/verification.json>)绑定当前主程序 **17,308,672 bytes / SHA-256 `3F59A651E44E8DBBC003467A3D5B8EFDC8969122C7E4EC9072C13E55A1088D8F`** 与库存 SHA-256 `0C7788ED62C7DA32660A15C4CCD133C9853E190532F82F7CA60904C7C9A8F594`，核对308个非本轮修改的tracked文件和新资料；不是新的编译、同期捕获或运行认证。最近 [原生217/0/3 ignored](<../native-prototype/.runtime/r17-path-identity-20261213-1044/cargo-test.log>)、[Bun640/1 skipped/0/1379 assertions](<../native-prototype/.runtime/r17-path-identity-20261213-1044/bun-test.log>)及 [51项资源检查](<../native-prototype/.runtime/r17-path-identity-20261213-1044/assets.json>)均是R17历史结果，不冒充本轮新测。

整体迁移目标继续；AOT/许可、真实UI/游戏/混合DPI/独立副本运行与回滚验收未放行。主人现已选择 **B的新隔离候选源码/构建路线**；这不改变产品默认，不构成任何新增运行、安装或发行许可。
