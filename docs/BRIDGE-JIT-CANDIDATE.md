# JIT 新隔离桥候选：仅构建与静态核验

源码基点：`10cd22dc4ec7ec5d7f4fb5d636a1f3fa86a2701f`。依据主人[明确确认的B路线](<../native-prototype/.runtime/r18-decisions-20261213-1128/owner-choice.json>)，本轮只准备与构建新隔离候选，不修改产品默认，不执行任何产品/桥或测试，不安装或发行。

## 1. 结论

- **构建通过**：全新目录中 `restore --locked-mode` 与 `publish --no-restore` 均退出0，发布日志为0警告/0错误。源码项目仍声明AOT，JIT只由独立命令行profile覆盖。
- **完整静态载荷核验通过**：199文件 / **79,227,083 bytes**；双方统一排PDB后为198文件 / **79,191,615 bytes**。本系统与独立reviewer逐项复核文件集合、bytes/hash、规范载荷身份、源/锁与旧产物边界。
- **仍是 review-only / release blocked**。这只是桥的构建候选，不是已经集成/运行/验收的Native便携应用，不是完整许可或静态链接义务认证。
- **新增发行风险**：精确.NET8.0.34已处于官方EOL；本次保留为同路线受控对照，不当作受支持正式发行版本。受支持.NET10候选的框架/锁/依赖兼容性需另行评审，不自动迁移。

## 2. 新产物与唯一目录

[独占证据目录](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/>)、[发布目录](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/final/publish/>)及[作者说明](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/README.md>)均保留。作者已[停止写入](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/stop-write.json>)，后续校验不回写该目录。

| 对象 | bytes | SHA-256 |
|---|---:|---|
| [最终收据](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-receipt.json>) | 12,416 | `D91391078794535C2B60C444D3FF4DB63EB6AACAECC5145A0044FB3BADC863D8` |
| [199文件manifest](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-payload.json>) | 54,949 | `C29E3016FC3A7EFDAC965347E25950E99352A81AA3FBA9D054BD3940F643DA25` |
| [规范载荷身份](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-payload-identity.txt>) | 19,832 | `237DBCD3D8F4F694644CE39A141E1E6310539E5195F2B321A3A6524E081E3DCE` |
| [apphost EXE](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/final/publish/lhm-bridge.exe>) | 151,552 | `F5C047318347D1241A063680BB1C4694004FAF32482F9EC622C9AB9BA02506C0` |
| [托管桥DLL](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/final/publish/lhm-bridge.dll>) | 40,960 | `59275D5568907E6E21A14E4C9F580E0547962190A442C2BF2F6F887A9043A210` |

规范身份按manifest当前顺序，逐行 `relative TAB decimal bytes TAB uppercase SHA256 LF`，UTF-8无BOM且含PDB；它是完整文件身份清单的hash，**不是ZIP hash、代码签名或加载时字节证明**。小apphost不是整个桥。

## 3. 输入、profile与工具

当前[四源/项目](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/copied-source-before.json>)逐字节复制，连同[五项原输入](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/inputs-before.json>)均保持原身份；原[项目](<../native/app/lhm-bridge/lhm-bridge.csproj>)仍为 `net8.0 / PublishAot=true / PublishTrimmed=true / LHM0.9.6`。

- [产品锁](<../native/app/lhm-bridge/packages.lock.json>)及独立备份为 `7973D0A9E9040D7DAAC32B2CC7292A126402EB3A78F1535C9BB1215A5E9EE564`；没有解锁或替换。
- [候选锁](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/src/packages.lock.json>)使用已核实的旧JIT profile，SHA `8AF2808041023CD8AB99F78F1B168508571CF82559D81C16294A50E8C3C8272A`，还原/发布前后不变。与产品锁仅移除4个目标条目/3个唯一AOT工具包，共同包版本/contentHash未漂移，见[结构对照](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/product-candidate-lock-comparison.json>)。
- [工具信息](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/logs/dotnet-info.log>)为SDK10.0.405 / MSBuild18.9.25；显式profile：`PublishAot=false`、`PublishTrimmed=false`、`PublishSingleFile=false`、`SelfContained=true`、`RuntimeIdentifier=win-x64`、`RuntimeFrameworkVersion=8.0.34`。obj、项目扩展、bin、publish及TEMP/TMP均在新独占目录。
- 实际`TargetLatestRuntimePatch=true`未另覆盖；显式版本对self-contained选择精确runtime。还原与发布使用同一profile，见[restore参数](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/logs/03-locked-restore-args.json>)、[publish参数](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/logs/03-publish-args.json>)与[退出收据](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/logs/03-result.json>)；[runtimeconfig](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/final/publish/lhm-bridge.runtimeconfig.json>)实际`includedFrameworks`为Microsoft.NETCore.App8.0.34。
- SDK语义以官方[版本选择](https://github.com/dotnet/docs/blob/main/docs/core/versions/selection.md)、[MSBuild属性](https://github.com/dotnet/docs/blob/main/docs/core/project-sdk/msbuild-props.md)、[restore/publish一致性](https://github.com/dotnet/docs/blob/main/docs/core/deploying/runtime-patch-selection.md)为背景；当前文档不是旧版本复现证明，真实属性/字节以本次记录为准。

## 4. 与旧产物的边界

[完整新旧文件差异](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/old-jit-candidate-all-files-diff.json>)显示同一199文件集合，无增删，196项hash相同，变化仅桥DLL、EXE、PDB；PDB从35,472变为35,468 bytes，解释总量统计少4bytes，**不证明所有hash差异的完整因果**。新生成的[AssemblyInfo](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/final/obj/Release/net8.0/win-x64/lhm-bridge.AssemblyInfo.cs>)绑定当前10cd22源码基点，不声称与历史构建逐字节可复现。

[12个deps库对照](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/old-jit-candidate-deps-comparison.json>)与旧JIT一致，共同版本/hash无漂移。这不是完整JIT分发许可审核，也不能拿Native库存97阻塞替代框架/托管DLL/native helper/嵌入资源的专属闭包。

[根代理保全](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/source-inputs-pre.json>)与[独立后验](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/baseline-post-build-verification.json>)确认312个非本轮修改tracked文件、当前Native主程序/原许可清单、旧JIT199/AOT4文件未变；[根代理新候选全核](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/candidate-verification.json>)重算manifest、规范身份、全部载荷、504项证据索引及输入边界。Reviewer另逐项核对静态版本和正式CSV的199行/五字段，未发现本次静态核验的确定阻断问题。发布目录没有整合或执行Native主程序。

## 5. 失败记录与复用限制

[首次CSV导出失败](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/logs/04-evidence-failure.json>)退出1，错误为 `Object reference not set to an instance of an object.`，发生在静态`Export-Csv`，不是restore/publish失败。不完整[首次CSV](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-payload.csv>)保留；改用已有JSON的PSCustomObject，生成独立[正式CSV](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/candidate-payload.final.csv>)及续证据exit0，没有重构建、改payload或执行产物。

作者[收尾脚本](<../native-prototype/.runtime/jit-candidate-20261213-124801-adf9e79b/06-close-evidence.ps1>)本身只验既有清单项和CSV行数，不独立证明全集/全部CSV字段；本次由root与reviewer补充核对并通过。未来不能把脚本单独成功当成同等核验，不修改这份已停写的证据目录。

## 6. 运行时支持与下一步

截至本次2026-12-13检索，微软[官方发布/支持表](https://raw.githubusercontent.com/dotnet/core/main/release-notes/README.md)明确.NET8（最新8.0.34）状态为 **EOL，支持截止2026-11-10**；.NET10为Active LTS，表列10.0.16，支持至2028-11-14。背景政策见[官方支持政策](https://dotnet.microsoft.com/en-us/platform/support/policy/dotnet-core)，[本次摘要](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/runtime-support-review.json>)说明它是可变main分支的观察，不是原始HTTP/签名证据或特定漏洞评估。

.NET8.0.34的技术构建通过，不等于生命周期支持通过；**本候选仅保留对照用途，不作为受支持正式发行候选**。建议下一步单独评审.NET10 LTS的新候选副本、独立锁与兼容性，不自动升级默认项目、当前源/依赖或覆盖本轮产物。

任何新产物的运行、硬件/WMI/IPMI、Rust消费者/UI/托盘/OSD/FPS/ETW、误差、稳定性、独立部署、清理和混合DPI均未通过；旧单次PID19956授权不适用新产物。测试退出码为null，不拿旧38/217/640等历史测试冒充本轮新结果。没有安装驱动/系统运行时、切换日常安装、选择许可、生成发行ZIP或推送。整体目标继续，运行/安装/发行仍需各自明确授权和证据。
