# .NET10 新隔离 JIT 桥候选

## 范围与结论

按主人[明确授权](<../native-prototype/.runtime/r19-jit-candidate-review-20261213-1250/owner-runtime-choice.json>)，在干净源码检查点 `983c73a34be26d6623a86a5a0aa01b592ed23359` 上，仅建立新的独占候选副本。**独立锁生成、全新 locked restore、publish --no-restore 均 exit0，0警告/0错误；仍为 review-only / release blocked，产物未执行。**

根代理[独立核验](<../native-prototype/.runtime/r20-net10-review-20261213-1848/candidate-verification.json>)通过；[第二代理终态审计](<../native-prototype/.runtime/r20-net10-review-20261213-1848/independent-review.json>)通过（task-19）。以下是源码/构建/当前文件字节核验，不是实际硬件、进程、清理、部署、法律或无缓存可复现认证，不继承旧的单次JIT观测和历史测试。

## 源码与构建配置

- 新候选[说明](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/README.md>)与[收据](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-receipt.json>)绑定3个C#源和项目副本的原字节；没有兼容补丁，也没有删减采集字段、主板能力或生命周期代码。
- [原项目](<../native/app/lhm-bridge/lhm-bridge.csproj>)仍是 net8.0 / AOT / trim。**新副本项目也保留原字节，只以一致CLI全局属性覆盖 TargetFramework=net10.0**；这是候选构建 profile，不是产品默认迁移。
- SDK **10.0.405**、MSBuild **18.9.25+13555f31c6**；Release / win-x64 / SelfContained=true，PublishAot、PublishTrimmed、PublishSingleFile均false，显式 RuntimeFrameworkVersion=10.0.16。generation与final的obj、ProjectExtensions、bin、publish分离，TEMP/TMP在新目录中。
- 新src起初没有锁；仅[生成阶段](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/logs/02-generate-lock-args.json>)使用 `--use-lock-file / RestoreLockedMode=false`。随后[全新obj锁定还原](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/logs/03-locked-restore-args.json>)使用 `--locked-mode / RestoreLockedMode=true`，再[不还原发布](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/logs/03-publish-args.json>)；所有阶段采用同一target/runtime/RID与非AOT配置。
- 实际[运行时配置](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/publish/lhm-bridge.runtimeconfig.json>)是 net10.0，includedFrameworks唯一为 Microsoft.NETCore.App **10.0.16**；[deps](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/publish/lhm-bridge.deps.json>)目标为 `.NETCoreApp,Version=v10.0/win-x64`。自包含的显式版本是[精确运行时版本](https://github.com/dotnet/docs/blob/main/docs/core/project-sdk/msbuild-props.md)，不是依赖日常系统.NET安装的最低版本；本轮没有安装系统SDK或运行时。

## 独立锁与目标资产

[新锁](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/src/packages.lock.json>) **14,198 bytes / SHA-256 `515287F65DE52AB682E31D3839DE077AE0A796C898B661231B20F78F3BF924E5`**，生成备份、locked restore、publish及最终封存后均一致。[产品原锁](<../native/app/lhm-bridge/packages.lock.json>)与所有.NET8对照锁不动。

R87 将[独立锁原件副本](<../tools/lib/net10-bridge.lock.json>)纳入版本控制，保留 CRLF；三份 C# 与项目文件固定 LF，与封存副本逐字节一致。独立锁只用于核验及新隔离副本的锁定还原，不覆盖产品锁，不放入运行载荷。上述 CLI 覆盖仍是必要条件，不能只靠换锁切换目标框架。R87 未重新构建或运行桥。

[逐target对照](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/net8-net10-lock-comparison.json>)中，46个共同target包项（两个target各23项）的版本/contentHash不变，LHM仍为0.9.6。每target新增 **System.IO.FileSystem.AccessControl 5.0.0**，移除 **System.Threading.AccessControl 10.0.3**，来自LHM包的net10依赖组，不是无关包升级；不能据共同包身份声称所有依赖字段或加载字节都不变。

实际[assets](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/obj/project.assets.json>)使用 `ref/net10.0/LibreHardwareMonitorLib.dll` 编译，运行资产是 `runtimes/win-x64/lib/net10.0/LibreHardwareMonitorLib.dll`；根代理核对发布DLL与该包内资产hash一致。其它包也可选择新的TFM资产；**同一nupkg版本/contentHash不等于相同DLL、native probing或实际运行语义**。

## 全部载荷身份与体积

[JSON清单](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload.json>)为 **203文件 / 85,658,223 bytes**；仅作排PDB统计时为 **202文件 / 85,621,471 bytes**。没有生成ZIP，也没有删去PDB。

| 对象 | bytes | SHA-256 |
|---|---:|---|
| [清单JSON](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload.json>) | 56,577 | `1922EFEC7455C064978ACC76FEEED1F7C5D3D8304D7E3A9106F1622843976E45` |
| [规范载荷身份](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload-identity.txt>) | 20,223 | `C4DB44314ED471138CF2B7A633F2E2F8C4EFD02EF9C683D4575BC6F3E80099F5` |
| [apphost](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/publish/lhm-bridge.exe>) | 162,304 | `B744625228C9752D78D3069A9AFBF5C47C3386FE7635FF0171135D8A04C6F30D` |
| [managed桥](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/final/publish/lhm-bridge.dll>) | 44,032 | `30F84C74D711B57A4E629C7B2523D73CF2B8636E33B14A489F26CBAD53FF7167` |

两项桥二进制的FileVersion为1.0.0.0，ProductVersion为`1.0.0+983c73a34be26d6623a86a5a0aa01b592ed23359`，不是Native主程序的1.5.0.0。规范身份逐行是 `relative TAB decimal bytes TAB uppercase SHA256 LF`，覆盖清单当前顺序所有文件、UTF-8无BOM且最终LF；不是ZIP哈希。

相对[本次.NET8对照](<BRIDGE-JIT-CANDIDATE.md>)199文件/79,227,083 bytes，增加 **4文件 / 6,431,140 bytes**；[全集差异](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/net8-net10-all-files-diff.json>)为5项相同、193项修改、5项新增、1项移除。新增.NET10库、GC组件及新的版本化DAC，移除旧DAC文件；不推断全部hash变化因果、压缩体积、内存或启动时间。

## 复核与保全

[STOP-WRITE](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/stop-write.json>)于2026-12-13 19:12:25 +08:00封存。[全目录索引](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/evidence-index.json>)542项，实际目录544文件只排索引自身与stop标记，包含temp。根代理只读重算：203项payload双向全集/bytes/hash/静态版本，[CSV](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/candidate-payload.csv>)203行全部五字段及null/空值、规范字节、542项索引全集、源/锁/实际runtime与资产。

[旧输入核验](<../native-prototype/.runtime/r20-net10-review-20261213-1848/old-inputs-verification.json>)确认313个非本轮文档tracked文件、402个旧.NET8/JIT/AOT载荷文件、原Rust库存686文件及当前Native EXE均未变；原产品/锁/资源、日常安装不动。原Rust库存仍97阻塞/73组件，不是.NET10新桥的专属完整分发许可闭包。第二代理另绑定199项deps来源：1项项目、11项package runtime/native（9包）、187项.NET10 runtimepack，剩余4项是apphost/PDB/deps/runtimeconfig；FileSystem.AccessControl包无runtime资产未入deps，相关两项AccessControl DLL由框架提供。未把有签名nupkg的raw SHA512等同NuGet contentHash，也没有做签名或法律认证。

根代理初次[检查日志](<../native-prototype/.runtime/r20-net10-review-20261213-1848/candidate-verification.log>)将argv对象误当数组；第二次[日志](<../native-prototype/.runtime/r20-net10-review-20261213-1848/candidate-verification-final.log>)假定LHM使用普通lib路径。根据实际argv与RID assets修正核验器，[最终日志](<../native-prototype/.runtime/r20-net10-review-20261213-1848/candidate-verification-success.log>)exit0。两次失败保留，只是根核验器假设错误，不是NET10构建失败，未重建或修改候选。

## 支持与未认证边界

[支持/API记录](<../native-prototype/.runtime/jit-net10-candidate-20261213-184650-c84e217a/runtime-support-review.json>)的当前[官方表](https://raw.githubusercontent.com/dotnet/core/main/release-notes/README.md)列10.0.16 Active LTS、支持至 **2028-11-14**；.NET8于2026-11-10结束支持，仅保留对照。可变main观察不是验签、不可变上游快照或漏洞全面审计；Context7的10.0.15旧快照不冒充本轮实际补丁版本。

原源编译通过且未识别必须补丁；仍保留[C#14数组扩展方法绑定](https://learn.microsoft.com/en-us/dotnet/core/compatibility/core-libraries/10.0/csharp-overload-resolution)、[JSON元数据属性验证](https://learn.microsoft.com/en-us/dotnet/core/compatibility/serialization/10/property-name-validation)与[native DLL搜索行为](https://learn.microsoft.com/en-us/dotnet/core/compatibility/interop/10.0/search-assembly-directory)审查边界，不能把3源无直接P/Invoke说成LHM依赖层运行安全证明。

**本轮没有执行任何产品、桥、help/debug/smoke或测试，没有安装驱动/系统运行时，没有集成Native/UI/OSD/游戏/ETW、认证清理/混合DPI/独立部署，没有修改默认/旧资源、选择许可、生成发行ZIP或推送。** 后续真实运行与默认迁移分别需明确授权；完整.NET10分发许可/状态隔离/回滚和原生便携应用验收仍未完成，整体目标继续。

## R88：用仓库独立锁离线重建（对照，不替换 R20）

在干净的 `1b3d34eb7bec8f46d43c471296380d8452ed09eb` 上，SDK 10.0.405 用三份源码、原项目和[入库锁](<../tools/lib/net10-bridge.lock.json>)的新副本构建。沿用上述 net10.0 / win-x64 / Release / 自包含 10.0.16 非 AOT、非裁剪、非单文件配置。**本机依赖齐备时可从锁重建，但不是与 R20 逐字节相同的候选。**

- [构建脚本](<../native-prototype/.runtime/r88-net10-1b3d34e/build-02.ps1>)只从本机复制锁内 27 个不同包和 3 个运行时包的归档，唯一包源为新目录 `feed`，还原到独立空缓存。禁用 HTTP 缓存、NuGet 审计和共享编译，证书吊销检查使用离线模式。这不是联网审计、归档签名认证或无本机依赖的构建证明。
- `run-01` 还原成功，检查脚本误要求缓存路径以反斜杠结尾，在编译前停止。保留原现场。新 `run-02` 的 [locked restore](<../native-prototype/.runtime/r88-net10-1b3d34e/run-02/restore.json>) 和 [publish --no-restore](<../native-prototype/.runtime/r88-net10-1b3d34e/run-02/publish.json>) 均退出 0，均为 0 警告、0 错误。两个目标组的包版本及 NuGet 内容摘要均匹配；[输入记录](<../native-prototype/.runtime/r88-net10-1b3d34e/run-02/inputs.json>) SHA-256 `72C3FB905932C2700A74559B3FF5ADCF53C074EE74BFC6B657A9A1F001F98909`。
- [逐项对照](<../native-prototype/.runtime/r88-net10-1b3d34e/comparison.json>) SHA-256 `7F4537EC4A28BE67F50D06E18474ADF0F7A375F64CE51422C00704DFB42D0C50`。203 个路径相同，200 个文件长度和摘要相同。新输出共 85,658,187 bytes，按 R20 顺序计算的规范身份 SHA-256 `32BE0B38440DC70DD65C5C5622192FF49D6DE237906CFA645DCFB0928EA69B40`，另用 Bun 重算一致。

| 变化文件 | 新字节数 | 新 SHA-256 |
|---|---:|---|
| `lhm-bridge.exe` | 162,304 | `E386EC38C7FCF34F91437C34C76D901A52AEF85F3AFA9C3D9CCB75AEE36FF58C` |
| `lhm-bridge.dll` | 44,032 | `198D838B8081794DBB09561175FC3AEB114C4511C4B71ACA1DB98E69666B6CA8` |
| `lhm-bridge.pdb` | 36,716 | `4890DB1729197CFD4F85433263E34518423A223564E03580DE8374ED51EE2064` |

[只读对照脚本](<../native-prototype/.runtime/r88-net10-1b3d34e/compare.ps1>)在内存中仅替换旧 EXE 的 UTF-16 产品版本串（提交号从 `983c73a` 到 `1b3d34e`），即可与新 EXE 完全匹配。DLL 做同一比较仍不同，且含本机构建目录；PDB 缩小 36 bytes。未证明 DLL/PDB 的全部差异原因或运行等价性。

以两次实际产物的文件身份分别补上三条通知基准调用 `validateNet10BridgePayload`，R20 通过，R88 因相同的 deps/runtimeconfig 触发旧清单并报 `NET10 bridge identity mismatch: lhm-bridge.dll`。此处只测桥清单函数。保留原门禁、原候选与产品锁，不执行任何桥，不移用验收或许可结论。`release=blocked`。

## R89：同提交、不同目录的双构建对照

在 `79a68390191d079e275906d4c37c4fe127b81925` 上，用 [隔离构建脚本](<../native-prototype/.runtime/r89-map-79a6839/build-02.ps1>) 分别在 `a2` 和 `second-longer-root-2` 中构建。两份副本各有独立源码、锁、包源、空缓存和输出。沿用 R88 SDK 10.0.405 与 30 份本地归档（核对原始 SHA-256），还原和编译显式传入 `-p:Deterministic=true` 和 `-p:PathMap=<本次副本绝对根>=/_/bridge`，不覆盖提交号。两次 locked restore 和两次 publish --no-restore 均退出 0，均为 0 警告、0 错误。早期脚本的大小写同名变量冲突及已占目录拒绝均在还原前发生，旧目录未复用。

- [Bun 比对脚本](<../native-prototype/.runtime/r89-map-79a6839/compare.ts>)直接比较两树的文件名和原始字节。**203/203 完全相同**，各 85,657,471 bytes。按 R20 顺序的规范身份 SHA-256 `4C545AF1E34876111113BEDF013187D41F56C4F6E7304C56B8766243906CEB8C`。[本机回执](<../native-prototype/.runtime/r89-map-79a6839/comparison.json>) SHA-256 `EE3534EB510AFF2AB3974420999C2CC4130ACE6CE9409684D3AB8D5B02E1C651`。
- 另用 PEReader 和 Portable PDB 元数据只读核对：R88 的 DLL CodeView 路径和 17 条文档路径带本机构建目录；本次两份 DLL 均指向 `/_/bridge/obj/Release/net10.0/win-x64/lhm-bridge.pdb`，两份 PDB 的 17 条文档路径均以 `/_/bridge/` 开头。五个 `lhm-bridge.*` 文件中未找到本仓库根路径的 UTF-8 或 UTF-16LE 原串（正、反斜杠）。不据此推断所有依赖或日志均不含本机信息。
- 与 R20 仍有 EXE、DLL、PDB 三项不同。旧清单函数按预期拒绝新输出；未替换基线。本次仅证明同机、同提交、同 SDK 和相同输入下这两份不同目录的输出一致，不证明跨机器或跨提交可复现。未运行产品或桥，未变更默认项目与产品锁，`release=blocked`。

## R90：仓库内的离线桥构建入口

在干净提交 `c800fb207d2a781e3e5be8a4c95a23b3e1fed68d` 连续运行两次 [`bun run bridge:build:offline`](../tools/build-bridge.ts)。[30 份原包摘要](../tools/lib/net10-archives.json)由 R89 两份相同的归档记录提取；构建不再读取 R88/R89 的本机回执。独立锁、四份输入、SDK 10.0.405 和路径映射策略沿用 R89。脏工作树预检已确认拒绝。

| 本机独占构建 | 回执 SHA-256 |
| --- | --- |
| [第一份](<../native-prototype/.runtime/bridge-e572cc15-a5a1-4229-ba3a-90fd870f206d/receipt.json>) | `c5f24d5edb39e18cde43d84cde4c2d0a2b1d2813b58b07b028dc61fbfb307a80` |
| [第二份](<../native-prototype/.runtime/bridge-e658064b-983a-4b90-9d5e-324cf1f151e7/receipt.json>) | `04bcf185f67098a87e4402cc8c5a17856242930ab2abb7814d89f23e6634ba75` |

两次还原与编译均退出 0。两次还原的标准错误均出现“验证工作负载时遇到问题”，原因未定；保留原始日志，没有执行 workload 更新。离线指锁定本地包源和独立缓存，不是网络活动审计。

构建后另行核对输入记录、还原清单、阶段记录及标准输出/错误摘要，直接逐文件比较两棵输出树：**203/203 同字节，各 85,657,471 bytes**，规范身份 SHA-256 `a676d63048a8558066f8d7082ee764668b9a9026cc336e54398c9122971d3b98`。相对 R20 仍仅 `lhm-bridge.exe`、`lhm-bridge.dll`、`lhm-bridge.pdb` 不同。此身份不同于 R89，未提升为验收基准。未运行产品或桥，不计真实验收，`release=blocked`。

## R91：隔离评审输出与验收载荷

旧规则能借相同的 deps 和 runtimeconfig 识别完整重建树，却不能识别单独携带的重建文件。只读重算 R88 一份、R89 两份、R90 两份输出树，每树 203 文件，规范身份均与上文记录一致。[共用检查](../tools/lib/net10-bridge.ts)现在直接拒绝三轮变更的九个 SHA-256，不把评审桥加入验收基准。[回归测试](../tools/tests/build-bridge.test.ts)以 R20 的 200 个未变文件和每轮三项变化重算完整身份，防止录错摘要。

以实际字节重算的五份完整清单（各补三条通知身份）和十五个单文件身份调用桥检查，20 次均命中评审拒绝。另对 R73 两份独立便携副本执行只读预检，各 220 文件，仍为 `content-verified`、`release=blocked`。没有启动程序、桥或执行硬件验收。

## R92：重放历史编译元数据，逐字节复现 R20

**同机第二次重建与 R20 的 203 个发布文件逐字节相同，合计 85,658,223 bytes。** PowerShell 独立核对了入库清单、R73 冻结载荷中的这 203 份实际文件及新输出，规范身份 SHA-256 均为 `C4DB44314ED471138CF2B7A633F2E2F8C4EFD02EF9C683D4575BC6F3E80099F5`。没有替换任何旧产物或改验收基准。

工具检出为 `431dea65822a5ecab4b733d80fa275d3ef735e5e`。三份 C# 和项目由 `git cat-file blob` 读取 R20 的 `983c73a34be26d6623a86a5a0aa01b592ed23359`，独立锁取自工具检出。五项均核对封存摘要、当前文件和 R20 源副本。沿用 SDK 10.0.405、30 份固定归档和本地单源，两次各用全新缓存与输出。两次 locked restore 与 publish --no-restore 均退出 0；还原均有工作负载验证提示，未执行更新。

| 本机实验 | 对照结果 | comparison.json SHA-256 |
| --- | --- | --- |
| [第一次脚本](<../native-prototype/.runtime/r92-compare-431dea6/replay.ts>)：SourceRevisionId 指定原源码提交，PathMap 映射到历史目录，保留 `final/obj` 布局 | [201/203](<../native-prototype/.runtime/r92-compare-431dea6/replay-3d255d45/comparison.json>)，EXE 已相同，仅 DLL、PDB 有差异 | `616bd7e0d16361bd6c39d44dade02a59b291c68797984b7e403c92a4a9538907` |
| [第二次脚本](<../native-prototype/.runtime/r92-compare-431dea6/replay-sourcelink.ts>)：再固定 Source Link | [203/203](<../native-prototype/.runtime/r92-compare-431dea6/replay-c8e9a8b3/comparison.json>)，无差异 | `c524f82208bd88a4763c8779ec68cc5b9eaa342c1846d23b7efb1660f47b7699` |

第一次的 PDB 除调试 ID 外，仅 Source Link URL 内的提交号与原件不同：SDK 自动取工具检出的 HEAD，而非指定的 SourceRevisionId。第二次用原源码提交和仓库根在新目录生成 168 字节的 Source Link JSON，先核对其 SHA-256 `69d9896e73f02e1e3d86666d805194fde15c9d9973d0a0e6849f30a2f5c193c5`，再以 `EnableSourceLink=false` 关闭自动生成、`SourceLink` 指向该文件。不修改编译后的字节。

第一次仅有的两项差异已列入评审限制；第二次的文件身份与 R20 无法按内容区分。各补三条通知身份后，桥清单检查分别拒绝和匹配。内容匹配不能证明构建事件相同，也不授权使用新副本替换封存来源。历史调试信息包含本机绝对路径，未验证 Source Link URL 可访问性；常规离线命令仍映射至 `/_/bridge`，不重放历史身份。本次不证明跨机复现、许可闭合或运行通过。`release=blocked`。
