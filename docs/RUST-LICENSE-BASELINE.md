# Rust 许可构建证据基线

日期：2026-12-12。范围仅 Rust 收集器、纯单元测试及历史 Rust 表；不修改产品、Cargo/Rust 源码、桥、字体、上层 SOURCES/NOTICE/其他许可正文。**这不是法律认证，完整分发仍 blocked。**

## 1. 本轮状态

- 已替换 [旧收集器](<../native-prototype/scripts/build-third-party-licenses.py>)；不扫描历史 fingerprint、不按名称猜版本、不从全锁回退、不硬编 NuGet/ILCompiler/桥许可。
- [历史 Rust 表](<../native-prototype/licenses/THIRD-PARTY-RUST.md>)保留原文并置顶“不可发行/旧结论撤销”；避免把历史 327/611、旧 NuGet 8.0.33 或“全部依赖 MPL”继续当作现状。
- [纯单元测试](<../native-prototype/scripts/test_third_party_licenses.py>)全部使用合成 crate/metadata/日志/EXE 字节，未运行产品、Cargo build/test、网络下载或全局安装。
- **已收到 2026-12-12 13:36 统一源码回归的成功 release JSON/metadata/锁/EXE，实际生成 raw 与 mechanical-v2 两份独立 bundle，并完成逐字节只读 check。**两者均返回 `1`：证据一致，但组件许可库存仍 blocked。实际 **322 组件、576 份原始文本、16 个无候选正文组件**；机械选择 157 项后仍有 **67 个未决 OR、合计 83 条 blocker / 74 个组件**。详见第 6 节；这不是冻结发行候选或法律放行。
- 非法律意义的收集状态分为 `blocked` / `ready-for-manual-review`；即使后者退出 0，`distribution_status` 始终为 `blocked-not-a-legal-certification`。

## 2. 证据与覆盖口径

输入：同一次候选构建的 `cargo build --release --locked --offline --message-format=json` stdout，以及相同 manifest/target/feature 配置的 `cargo metadata --locked --offline --format-version 1` JSON、对应 Cargo.lock、显式 app package ID/target、该 app EXE。

1. 全部 `compiler-artifact.package_id` 必须精确命中 metadata `packages[].id`；再以 **name + version + source** 精确匹配唯一 Cargo.lock 条目。不同版本/registry/git/path 不互相冒充。
2. 要求非空组件集、恰好一个成功且末尾的 `build-finished`，以及显式 app 的非 test、优化 profile、`kind=["bin"]` artifact。EXE 必须与其 `executable` 和 `filenames` 一致，位于 metadata target_directory 下的 release 目录；不能用测试/debug EXE 顶替。允许 Cargo 对 release EXE 的常规硬链接（仅只读哈希绑定，不复制 EXE）；EXE 的 symlink/junction 仍禁止，许可/其他证据/输出的硬链接也禁止。
3. 收集本轮 artifact 的**构建组件上界**，含 build-script、proc-macro、host-side helper、`fresh=true`；不声称这些全静态链接进 EXE，也不声称稳定 JSON 能完整复原 unit graph 或 normal/build 依赖种类。
4. 只把显式 app package ID 排除为自有代码；不根据名字跳过任何第三方。日志不含任何第三方时硬失败，不退回全锁。
5. 保留逐 artifact target/kind/profile/features/filenames/executable/fresh；记录 EXE、原始 JSONL、metadata、Cargo.lock、可选 choices、收集器与组件 manifest SHA-256。三份文本输入的原始字节随 bundle 留档，**不复制 EXE**。
6. JSON 日志是调用方提交的证据，不是受认证的构建证明。首次生成仅建立当前快照；哈希无法证明事先已被混用的日志/EXE 原本同时产生。调用方必须同次捕获并立即保全，额外记录实际命令、工具链、前后锁哈希和候选文件。后续 check 则可发现与该快照不同的日志/metadata/锁/EXE/许可文件/收集器。

官方文档依据：[Cargo 外部工具消息](https://github.com/rust-lang/cargo/blob/master/doc/book/src/reference/external-tools.md)、[cargo metadata JSON](https://github.com/rust-lang/cargo/blob/master/doc/book/src/commands/cargo-metadata.md)。本轮查到的是现行文档，不冒称存在 Cargo 1.99.1 专属索引。

## 3. 正文、许可分支与来源

### 正文复制

- 只从 **metadata.manifest_path 对应的 exact crate 目录**取材料；不扫描别的版本或从相邻 crate 补一份“看起来一样”的正文。
- 保留原始 bytes，不重新编码换行、不改版权、不按 SPDX 字符串拼出正文；每文件记录原 crate 相对路径、bundle 相对路径、字节数和 SHA-256。
- 收集 crate 内递归匹配的 LICENSE/LICENCE/COPYING、COPYRIGHT、NOTICE、AUTHORS、THIRD-PARTY-NOTICES 类文件，以及 LICENSES 目录所有文件、metadata `license_file` 指定文件。只带 AUTHORS/NOTICE 不算已有许可正文；空文件 blocked。
- `license_file` 必须为 crate 内合法相对路径；`../`、绝对盘符、ADS/非法 Windows 文件名、链接/重解析点/junction、硬链接、case collision 和越界路径均失败关闭。对发现但未准备复制的链接同样拒绝；访问错误不得静默跳过。
- `license-file` 独有声明、未知 SPDX/custom exception/未支持 WITH 表达式、缺正文均显式 blocked。它是保守门禁，不将“脚本未知”歪写成“法律禁止”。

### OR/AND

- 声明原式与本次选择分列；没有把第一项、最宽松项或所有 OR 分支自动当成产品现用许可。
- Slint 包声明中存在独立 `LicenseRef-Slint-Royalty-free-2.0` 分支时明确选择该分支，并要求对应的 Royalty-free 原文。保留 GPL/商业备选文本仅作原始材料归档，**不表示产品采用 GPL**。
- 其他 OR（含旧式 `/`）需要以完整 package ID 显式提供 `--choices`；可以是审阅决定，也可以是明确策略下标注待审的机械预选（见第 6 节），不得混称人工认证。支持括号和 AND，选择必须保留完整 AND 义务。
- `--choices` 为 JSON 对象：键是 metadata 原样完整 package ID，值为 `{ "expression": "MIT", "files": ["LICENSE-MIT"] }`。`files` 是 exact crate 内已收集的非空许可正文候选路径；不得指向相邻 crate、缺文件或单独 AUTHORS。
- 未出现 OR 的已知表达式保留全部 AND 条件，并列出可用正文候选；文件名识别和 choices **不能证明正文真的完整实现每条法律义务**，仍需人工阅读。不会复制所有合适文件就声称穷尽嵌入声明。

### 精确来源

逐组件记录 metadata source/repository、Cargo.lock checksum、manifest 路径/hash、本地 `.cargo_vcs_info.json` 原内容及 hash、存在时的 `.cargo-checksum.json`（包校验值与锁不符会 blocked）。标准 crates.io 源另提供精确 name/version 下载入口，例如 option-ext 的可用源包地址可由版本产生；git source 必须含完整 commit，path/未知来源要求额外对应源审阅。

这是 MPL 对应源说明的**素材**，不是“已核验完整对应源码”的承诺：本工具不下载源码、不校验源包与本地整个源树等价、不保证上游 URL 可达，也不替调用方决定是否修改/是否需额外补丁。生成报告保留相关 known gaps。

## 4. CLI 与安全写入

Python 3.11+，仅标准库。本机验证环境为 DSH bundled Python 3.12.14。

### 调用模板（已有证据，不会触发构建）

以下 PowerShell 变量需由集成人员替换为同次候选的实际路径。`--out` 必须指向新的隔离目录，不是上层 licenses 目录；不接受把源证据放在 out 内。

```powershell
$python = 'C:\Users\16781\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe'
$metaPath = '<本次metadata.json绝对路径>'
$meta = Get-Content -Raw -LiteralPath $metaPath | ConvertFrom-Json
$appId = ($meta.packages | Where-Object { $_.name -eq 'nanostat-native-prototype' -and $_.id -in $meta.workspace_members }).id
# 必须确认恰好一个 ID，不要手拼 Cargo 的 opaque package ID。
$collectorArgs = @(
  '-B', 'native-prototype/scripts/build-third-party-licenses.py',
  '--build-log', '<本次build.jsonl绝对路径>',
  '--metadata', $metaPath,
  '--lock', 'native-prototype/Cargo.lock',
  '--app-package-id', $appId,
  '--app-target', 'nanostat-native-prototype',
  '--exe', '<本次release应用EXE绝对路径>',
  '--out', '<新隔离bundle绝对路径>'
)
& $python @collectorArgs --write
# 审阅 OR blockers 后，用 --choices <新choices.json> 和另一个新 out 生成审阅版。
# 同一组输入和 out 的只读验证；省略 --check 效果相同。
& $python @collectorArgs --check
```

- 无参数：显示参数错误，不写文件。
- 默认 / `--check`：重算并逐字节检查 bundle 全部预期文件；缺失、过期、篡改或额外文件失败。不会补文件。
- `--write`：先 preflight 全部路径/现存内容。只创建缺失文件，内容相同幂等，存在不同内容拒绝覆盖；不删除、移动、清理旧文件。异常中断可能留下部分 bundle，下次以完全相同输入补齐，或另用新目录。无法抵御并发恶意换链的文件系统 race，运行时需冻结输入/输出目录。
- 返回码：`0` = 此收集/校验范围内无机器识别 blocker，**不是发行放行**；`1` = 已生成或核验一份显式 blocked 报告，含组件缺口；`2` = 参数/安全/证据硬错误或 bundle 缺失/漂移。
- 不再提供旧的“`--check` 看 MPL/Apache 两文件即通过”。也不修改上层任何许可正文。

输出目录结构：

```text
<out>/
  SOURCES.json                 # 局部 Rust manifest；非上层 SOURCES.json
  THIRD-PARTY-RUST.md           # 本轮组件、原式/选择、正文/来源/gaps
  evidence/build.jsonl
  evidence/metadata.json
  evidence/Cargo.lock
  evidence/choices.json         # 仅指定 --choices 时
  components/<sha256(package_id)>/<原crate相对许可或通知路径>
```

报告包含本机绝对路径和完整 Cargo JSON，交付前应审阅是否暴露不宜公开的本机信息；不要手改已哈希 bundle 冒充仍通过 check。需要脱敏时另设计明确的导出层。

## 5. 测试与尚待集成

```powershell
& 'C:\Users\16781\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' -B native-prototype/scripts/test_third_party_licenses.py
```

最新复跑 **54/54 测试通过，0.546s、exit 0**（Python 3.12.14），见 [测试日志](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/unit-tests-final.log>)。覆盖同名多版本/不同源、fresh/build/proc、失败或缺失结束、空集、不匹配 app/manifest/lock、非 release/test、未知/OR/AND/Slint、逐字节与通知/license-file/LICENSES、缺/空正文、链接/越界、来源 checksum/VCS、默认只读、拒覆盖/多余文件、EXE/日志/metadata/锁/正文过期检测；额外用真实合成硬链接验证“Cargo EXE 允许、许可正文禁止”。fixture 保留在唯一命名 `.runtime/rust-license-unit-*`，不清理别人输出。

剩余集成工作：

1. 真实源码回归证据已收集；最终冻结候选若再编译或换输入，必须重新保全日志/metadata/锁/EXE 并生成新 bundle。本 agent 未触发 Cargo build/test、运行产品、下载或全局安装。
2. 为第 6 节列出的 16 个无正文组件取得**精确版本及来源可验证**的原文；继续审阅 67 个 OR 和所有正文/归属。不能从邻居 crate、其他版本或通用模板冒充原材料。
3. 核验 MPL 对应源获取、是否修改、crate 内嵌第三方及 header-only 归属；文件名候选和机械匹配均不是 322 项人工认证。
4. 与独立桥/NuGet、字体、Lucide、PresentMon、About/runtime 验收和最终候选 manifest 合并后，另行判断发行门禁。单独 Rust bundle 不消除 [整体缺口清单](<NATIVE-LICENSE-GAPS.md>)中其余阻断。

## 6. 本次真实运行结果（2026-12-12）

### 6.1 输入与独立产物

证据来自 [统一回归 baseline](<../native-prototype/.runtime/new-baselines-20261212-1336/baseline.json>) 与 [编译输入清单](<../native-prototype/.runtime/new-baselines-20261212-1336/compile-inputs.json>)。baseline 自身明确为 `Source regression only; not frozen candidate or hardware/GUI acceptance`；本节没有扩大这一口径。EXE 17,306,624 bytes，app package ID 按 metadata 原样使用，release 优化级别 2、`profile.test=false`、`fresh=true`。

**快照时效：本节只绑定 13:36 源码回归的旧 EXE 哈希，不给后续重建背书。**本轮读取已结束；集成人员计划继续修订源码并另行构建。同路径 EXE 换成新字节后，旧 bundle 的 check 理应失败。届时应以新的日志/metadata/锁/EXE 和仍适用的 exact v2 choices 收集到新 out，而不是覆盖或手改这份历史快照。

- 无选择原始包：[raw manifest](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/raw/SOURCES.json>)、[raw 组件表](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/raw/THIRD-PARTY-RUST.md>)。
- 机械选择审阅包：[mechanical-v2 manifest](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-v2/SOURCES.json>)、[mechanical-v2 组件表](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-v2/THIRD-PARTY-RUST.md>)。
- 逐 exact package ID 的分支/原路径映射：[mechanical-choices-v2.json](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-choices-v2.json>)；全文匹配结果、版权候选原文、每文件 hash、未决理由及来源：[choice-audit-v2.json](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/choice-audit-v2.json>)。
- 可追溯派生脚本：[derive-choices.py](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/derive-choices.py>)；计数/哈希/缺失组件/来源汇总：[review-summary.json](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/review-summary.json>)。
- 上述是本机 `.runtime` 隔离证据，不是自动随 Git 或产品交付的许可目录。没有修改上层 SOURCES/NOTICE、也没有拷贝 EXE。正式打包和公开导出仍需单独设计及隐私审阅。

### 6.2 真实计数与机器门禁

| 项目 | 结果 | 解释 |
|---|---:|---|
| 本轮第三方构建组件 | 322 | 含 build/proc/fresh，非静态链接全集 |
| 有复制文本的组件 | 306 | 另 16 项完全没有匹配候选文本 |
| 原始许可/通知文件副本 | 576 | 原 bytes 与 hash 保留；不是 576 项法律审阅 |
| 文件名识别的正文候选 | 564 | 其余 12 份为通知/作者类；候选不保证正文完整 |
| raw blockers | 240 | 缺正文 16 + 未决 OR 224 |
| 机械预选 OR | 157 | MIT 123、Apache-2.0 34；归属完整性仍待人工审阅 |
| mechanical-v2 blockers | 83 | 缺正文 16 + 未决 OR 67，涉及 74 个组件（有重叠） |
| Slint Royalty-free | 10 | 均 1.19.1，未采用 GPL/商业分支 |
| MPL 声明组件 | 1 | option-ext 0.2.0；对应源可获取性仍待核验 |

raw 与 mechanical-v2 的 `--write` / `--check` **均 exit 1**。两个 check 已逐字节核验输入与输出一致，未报告漂移/缺文件/额外文件硬错误；exit 1 是显式未解决库存，不是成功放行。见 [raw check](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/raw-check.log>)、[审阅包 write](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-v2-write.log>)、[审阅包 check](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-v2-check.log>)。所有包的 `distribution_status` 仍为 `blocked-not-a-legal-certification`。

### 6.3 机械选择不是人工认证

1. 从本轮 exact crate 已复制的原文读取，先校验原 hash。以已阅读的 autocfg 1.5.1 原始 MIT/Apache 文本作**比较模板**，不是拿它补其他组件缺失的文本。
2. 仅折叠空白与字母大小写，匹配完整 MIT 授权/保留声明/免责声明；或完整 Apache 标题、1–9 条及附录尾段。**不以文件名判定内容。**条件过严而未匹配的变体仍保留未决，不等于宣称其法律无效。
3. 同文件还必须检出非占位的版权候选（有 copyright 符号或明确年份）。Apache 条款内的 `copyright notice` / `copyright license` 句子和 `[yyyy] [name...]` 不算归属。六个断言覆盖此类误判。未确认版权的完整 MIT 模板（如 serde 1.0.229）不强行选定。
4. 仅选择声明中独立可用的 MIT，次选独立 Apache-2.0；不丢掉 AND。`unicode-ident@1.0.27` 的 `(MIT OR Apache-2.0) AND Unicode-3.0` 保持未决，未被简化成 MIT。原 `dpi@0.1.2` 的 `Apache-2.0 AND MIT` 保持完整。
5. 版权正则只识别候选，不能证明所有作者/嵌入代码归属完整。其余单分支正文也未得到全面人工认证。**157 是机械预选数，不是认证数。**
6. 探索性 v1 输出曾有版权正则过宽问题，**从未输入收集器，已被 v2 明确撤销**。不要使用 [旧机械选项](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-choices.json>) 或 [旧审计](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/choice-audit.json>)；未删除以保留过程。有效入口仅是上面的 v2 文件与其哈希。

### 6.4 缺口清单

没有匹配候选许可/通知文本的 **16** 个 exact 组件：

```text
accesskit@0.25.2                  MIT OR Apache-2.0
accesskit_consumer@0.39.2         MIT OR Apache-2.0
accesskit_windows@0.35.2          MIT OR Apache-2.0
accesskit_winit@0.34.2            Apache-2.0
clipboard-win@5.4.3              BSL-1.0
gl_generator@0.14.0              Apache-2.0
khronos_api@3.1.0                Apache-2.0
lyon_algorithms@1.0.22           MIT OR Apache-2.0
lyon_extra@1.1.0                 MIT OR Apache-2.0
lyon_geom@1.0.20                 MIT OR Apache-2.0
lyon_path@1.0.19                 MIT OR Apache-2.0
nvml-wrapper-sys@0.8.0           MIT OR Apache-2.0
nvml-wrapper@0.10.0              MIT OR Apache-2.0
rspolib@0.1.2                    MIT
systemstat@0.2.8                 Unlicense
taffy@0.15.1                     MIT
```

每项 manifest SHA-256、锁 checksum、精确版本源包 URL 与 VCS 记录均保留在 [缺口来源汇总](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/review-summary.json>)，没有自行下载、借用别版本或拼造正文。67 项未决 OR 的完整列表和每份文本匹配/版权情况见 [v2 审计](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/choice-audit-v2.json>)。这一集合包括缺正文、无明确版权、条款格式/内容不匹配严格模板及 AND 需另审的情况，不能概括为“67 项许可证无效”。

### 6.5 Slint 与 MPL 精确素材

- Slint：`i-slint-backend-selector`、`i-slint-backend-winit`、`i-slint-common`、`i-slint-compiler`、`i-slint-core-macros`、`i-slint-core`、`i-slint-renderer-femtovg`、`slint-build`、`slint-macros`、`slint`，均 1.19.1。10 份 Royalty-free 原文各 3,620 bytes、SHA-256 `5167f5056e850419106ab6265efbdca7cba4d99c849d1445ca0bbf6a1e2315fe`。原文要求的 AboutSlint 或公开网页 badge 路径、禁止嵌入式等条件仍由产品验收审阅；本收集没有运行 GUI，不宣称已满足。
- MPL：`option-ext@0.2.0`，本 crate [原始 LICENSE 副本](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-v2/components/a5abeaa0f4729bc4c12bf6b7aeb43ca73015a1eee8deea4278149fb05a2d4c9f/LICENSE.txt>) 16,727 bytes，SHA-256 `66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172`。精确源包入口：<https://crates.io/api/v1/crates/option-ext/0.2.0/download>；锁 checksum `04744f49eae99ab78e0d5c0b603ab218f515ea8cfe5a456d7629ad883a3b6e7d`；本地 VCS 记录 commit `272f22fc9ea1ac6b08f01704af52c4ac338df4e2`、仓库 <https://github.com/soc/option-ext.git>。没有联网核验可达性，也没有证明本地整个源树未修改；不能据此宣称完整对应源义务已完成。

### 6.6 关键 SHA-256

| 对象 | SHA-256 |
|---|---|
| [EXE](<../native-prototype/target/release/nanostat-native-prototype.exe>) | `1ff74f78f24467fcaf9ac12166b96f66dd164d9d2a1a14e0250864685c1c7196` |
| [build JSONL](<../native-prototype/.runtime/new-baselines-20261212-1336/cargo-build.jsonl>) | `8a946e5921059d9d5a60a2e6082279f0bf02aec6529042ace0c91ab7fccedf36` |
| [metadata](<../native-prototype/.runtime/new-baselines-20261212-1336/cargo-metadata.json>) | `52c7d927f505f06439973d769472a45ffaf42565062537f57aa711146461a066` |
| [Cargo.lock](<../native-prototype/Cargo.lock>) | `c291542d895d537002a2dc05a745bbf2785934e9dfd43412a643ee9f87324f4d` |
| [收集器](<../native-prototype/scripts/build-third-party-licenses.py>) | `d13ede1ea23dc3c95b7d7c786cecabc241a1d54b4dbf454659ad35b5994aa9e5` |
| [raw manifest](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/raw/SOURCES.json>) | `6450a6663da59c9f887cc412f6f2f7b3e72cc9a4b476d3ad4e0fd99eee0240cc` |
| [mechanical-v2 manifest](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-v2/SOURCES.json>) | `4e30b5205fc7547c8a676c710de70384d822a759d34f9dd28e3a0f465ae4bcaa` |
| [v2 选项](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-choices-v2.json>) | `4864666077ad8bfc8b8debe90e2db5cb241bc3f325818ef83cc3e9ad9b323395` |
| [v2 审计](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/choice-audit-v2.json>) | `64da492f870e1bbbe2c93e7b42b1f3c3107483bb628bd3d23e298045299432e9` |
| [机械派生脚本](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/derive-choices.py>) | `b0c27e8551d917a4814600ed6f5851fcc0e3d68c49f902822f0667ceb956db9c` |

### 6.7 本次实际参数与复核命令

下列 PowerShell 与本次执行参数一致；所有写入仅位于独立 `.runtime` 目录。已有相同输入的 `--write` 幂等，不覆盖差异文件；只复核时仅执行两条 `--check`。四条收集命令本次都是预期的 exit 1，不能用最后一条 shell 成功掩盖这些 blocker。

```powershell
$python = 'C:\Users\16781\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe'
$evidence = 'native-prototype/.runtime/new-baselines-20261212-1336'
$base = 'native-prototype/.runtime/rust-license-real-20261212-1338-a4b9'
$common = @(
  '-B', 'native-prototype/scripts/build-third-party-licenses.py',
  '--build-log', "$evidence/cargo-build.jsonl",
  '--metadata', "$evidence/cargo-metadata.json",
  '--lock', 'native-prototype/Cargo.lock',
  '--app-package-id', 'path+file:///C:/Users/16781/Documents/GitHub/nano-stat/native-prototype#nanostat-native-prototype@1.5.0',
  '--app-target', 'nanostat-native-prototype',
  '--exe', 'native-prototype/target/release/nanostat-native-prototype.exe'
)
& $python @common --out "$base/raw" --write
& $python @common --out "$base/raw" --check
& $python @common --choices "$base/mechanical-choices-v2.json" --out "$base/mechanical-v2" --write
& $python @common --choices "$base/mechanical-choices-v2.json" --out "$base/mechanical-v2" --check
```

机械派生脚本使用排他创建输出以保护历史，不应在同目录重新运行覆盖 v2；下一候选应另开唯一目录，重新生成 raw 和审计。

## 7. 最新源码回归快照：13:50 最终输入重收集

**第 1–6 节的旧快照及其产物保留为历史；本节是当前最新的 Rust 收集结果。仍不是发行放行。**输入来自 [最终源码回归 baseline](<../native-prototype/.runtime/new-baselines-final-20261212-1350/baseline.json>)（`2026-12-12T13:50:48.7676356+08:00`）和 [编译输入清单](<../native-prototype/.runtime/new-baselines-final-20261212-1350/compile-inputs.json>)。baseline 记录 87 项输入，范围仍为 `Source regression only; not a frozen candidate or hardware/GUI acceptance`。

### 7.1 独立输出与实际退出码

新 [bundle manifest](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json>) 与 [组件表](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/THIRD-PARTY-RUST.md>) 位于全新的 `.runtime/rust-license-final-20261212-1350-b79c/bundle`，没有覆盖旧包。归档的 [新汇总](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/review-summary.json>) 包含输入及报告哈希、缺口与兼容性结果。

| 操作 | 实际结果 |
|---|---|
| 当前收集器纯合成测试 | **54/54，0.533s，exit 0**；[日志](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/unit-tests.log>) |
| 新包 `--write` | **exit 1**；已生成显式 blocked 库存，[日志](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/write.log>) |
| 新包 `--check` | **exit 1**；全部预期字节一致，仍有库存 blocker，[日志](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/check.log>) |
| 新旧精确选项/文本证据兼容性比对 | **通过**；157 选项未重新派生，全部对应文件记录一致 |

计数不变：**322 个构建组件；306 个有复制文本；576 份许可/通知副本，其中 564 个文件名正文候选、12 份其他通知/作者材料；机械预选 157 项（MIT 123、Apache-2.0 34）**。仍有 **16 个缺正文组件 + 67 个未决 OR = 83 条 blocker，涉及 74 个组件**。完整缺口与第 6 节一致，列于 [最新汇总](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/review-summary.json>)。

`inventory_status=blocked`、`distribution_status=blocked-not-a-legal-certification`。数字没有变小不代表收集失败；它表示没有把缺材料转换成虚假放行。

### 7.2 复用范围与适用性核对

- 原样复用 [旧 v2 选项](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-choices-v2.json>)，SHA-256 仍为 `4864666077ad8bfc8b8debe90e2db5cb241bc3f325818ef83cc3e9ad9b323395`；生成器已把同一原始字节归档进 [新包 choices](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/evidence/choices.json>)。
- [前置核对](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/choices-preflight.json>)确认 157 个 exact package ID 仍出现在新构建 artifacts/metadata 内，声明和完整分支选择仍匹配；本轮 322 个第三方 package ID 集合与上轮完全一致。
- 收集后再次比较 322 组件的声明、选中分支、正文候选列表、manifest、源 provenance、blockers，以及 **全部 576 份复制文件的路径/字节数/SHA-256**，均与旧 v2 相同。因此复用 [旧 v2 全文与版权候选审计](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/choice-audit-v2.json>)，其 hash 仍为 `64da492f870e1bbbe2c93e7b42b1f3c3107483bb628bd3d23e298045299432e9`。
- 没有重新扫描/推导许可选择，没有联网补正文；没有修改生成器、测试脚本、旧快照或产品源码，没有 Cargo build/test、产品/硬件运行。Slint 10 项 Royalty-free、MPL 的 option-ext 0.2.0 及所有待审限制照旧，不能把兼容性比较叫作新增法律认证。

### 7.3 最新关键 SHA-256

| 对象 | SHA-256 |
|---|---|
| [当前 EXE](<../native-prototype/target/release/nanostat-native-prototype.exe>)，17,304,064 bytes | `075283530f9fa0a22250db44d56e3da243a5d95c03c31898fa532663045c25bc` |
| [最终 build JSONL](<../native-prototype/.runtime/new-baselines-final-20261212-1350/cargo-build.jsonl>) | `f1c0699dd7a203ee16620bbecc21e4fe4ea12f908f672b096d08a17604ed7ed2` |
| [最终 metadata](<../native-prototype/.runtime/new-baselines-final-20261212-1350/cargo-metadata.json>) | `52c7d927f505f06439973d769472a45ffaf42565062537f57aa711146461a066` |
| [Cargo.lock](<../native-prototype/Cargo.lock>) | `c291542d895d537002a2dc05a745bbf2785934e9dfd43412a643ee9f87324f4d` |
| [当前收集器](<../native-prototype/scripts/build-third-party-licenses.py>) | `d13ede1ea23dc3c95b7d7c786cecabc241a1d54b4dbf454659ad35b5994aa9e5` |
| [新包 manifest](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json>) | `173c76a0c8f0febd1da1cb570dada04a2a3b68fd2c84e552e1b7548760613b6f` |
| [新包组件表](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/THIRD-PARTY-RUST.md>) | `49c56ffd17c8ca2c280a1ed74e5d4ac88e6268dfc1d25ca2dad358ac4c27c0b9` |
| [新汇总](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/review-summary.json>) | `17855416d431eca4c89bf5125164458335e804fb58964d32259ee6f5fd94df27` |

### 7.4 最新实际参数与只读复核

```powershell
$python = 'C:\Users\16781\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe'
$source = 'native-prototype/.runtime/new-baselines-final-20261212-1350'
$out = 'native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle'
$collectorArgs = @(
  '-B', 'native-prototype/scripts/build-third-party-licenses.py',
  '--build-log', "$source/cargo-build.jsonl",
  '--metadata', "$source/cargo-metadata.json",
  '--lock', 'native-prototype/Cargo.lock',
  '--app-package-id', 'path+file:///C:/Users/16781/Documents/GitHub/nano-stat/native-prototype#nanostat-native-prototype@1.5.0',
  '--app-target', 'nanostat-native-prototype',
  '--exe', 'native-prototype/target/release/nanostat-native-prototype.exe',
  '--choices', 'native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-choices-v2.json',
  '--out', $out
)
& $python -B native-prototype/scripts/test_third_party_licenses.py
& $python @collectorArgs --write   # 本次 exit 1；不要视为放行
& $python @collectorArgs --check   # 本次 exit 1；只读核验保持 blocked
```

本轮结束后不再读取当前 EXE；如果之后重建或更换任何证据，须再开新快照。新包仍是本机隔离材料，不自动构成公开分发目录。

## 8. UNLICENSE 文件名遗漏修正（14:36）

上述 16 个“缺正文”实际指收集器没有匹配候选，并不能概括为上游或本地绝对不存在正文。后续只读追溯发现 exact `systemstat@0.2.8` 缓存内有完整 `UNLICENSE`；旧文件名正则未包含它。本轮只增加 `unlicense` 名称及原有边界识别，不变更许可分支策略，不下载或借用其他版本正文。

新增三个合成用例：UNLICENSE 原字节与正文候选保留；大小写/后缀与 UNLICENSED 等负例边界；空 UNLICENSE 继续 blocked。[57 项测试](<../native-prototype/.runtime/rust-license-unlicense-20261212-1436/tests.log>)全部通过。

沿用第 7 节主程序/JSONL/metadata/锁与 v2 choices，但使用新收集器，输出到全新 [bundle](<../native-prototype/.runtime/rust-license-unlicense-20261212-1436/bundle/SOURCES.json>)；未重建产品，未覆盖旧快照。[write](<../native-prototype/.runtime/rust-license-unlicense-20261212-1436/write.log>)和 [check](<../native-prototype/.runtime/rust-license-unlicense-20261212-1436/check.log>)均 exit 1，字节一致且库存仍 blocked。

- 组件仍 **322**；文本副本 **576 → 579**。
- 仅 `byteorder-lite@0.1.0`、`memchr@2.8.3`、`systemstat@0.2.8` 的文件库存发生变化，各补收其自身 UNLICENSE。原 157 项选择映射未更改。
- 缺候选正文 **16 → 15**；未决 OR 仍 **67**；总阻塞 **83 → 82**，涉及组件 **74 → 73**。另外两个组件已有其他正文，因此不是每增加一份文本就减少一个阻塞。
- 新 manifest SHA-256：`7FC95D08A1AE7A2B631BADA554ACCC91285ADAC388BDF952787DB43EE188DD62`。
- 新收集器 SHA-256：`17F862D80777F6A54B31A26652D5157B6FA47A8F53B2A3C47D265F2C65B5E1B9`。旧章节的脚本 hash 仅描述旧快照，不可用于当前脚本 check。

本次修复的是文件发现完整性，不代表新收文本已完成法律审查；`distribution_status` 仍为 `blocked-not-a-legal-certification`。其余缺项上游来源继续单独取证，不把来源 URL 自动当成交付正文。

## 9. 外部许可审阅输入集成（15:26）

新增可选成对 `--supplement` / `--supplement-root`，精确规则见 [schema](<RUST-SUPPLEMENT-SCHEMA.md>)。无补充输入时保留既有字段/选择逻辑；脚本 hash 改变，旧快照仍不覆盖。外部原文独立归档，不冒充 crate 原件、不自动成为 choices 候选。

真实输入为六项 [SUPPLEMENT.json](<../native-prototype/licenses/upstream-rust/SUPPLEMENT.json>)，SHA-256 `4C6B1D6C45A6E2CFC9261325073813106CB4D92B8539C3557213270CC17BDBE0`；root 为仓库内 `native-prototype/licenses/upstream-rust` 的绝对路径。第 7 节 build/metadata/锁/EXE 及 v2 choices 沿用未改，额外材料的适用性仍待人工审阅。

- root [78 项合成测试](<../native-prototype/.runtime/rust-supplement-20261212-1526/tests.log>)全部通过，exit 0，1.504 秒。包含严格身份/类型/重复 key/路径/链接/哈希/URL/输出源保护/漂移/不自动选许可等负例。
- 新 [库存 manifest](<../native-prototype/.runtime/rust-supplement-20261212-1526/bundle/SOURCES.json>) SHA-256 `00496B4018621B72EF881B8A401AC80F8C48B1B31D85E91CB286F166B98B6DD5`；[write](<../native-prototype/.runtime/rust-supplement-20261212-1526/write.log>)、[check](<../native-prototype/.runtime/rust-supplement-20261212-1526/check.log>)均 **exit 1**，按预期保持 blocked，不是输入错误或发行成功。
- 322 组件、579 份 crate 原始文本保持不变；逐组件比较原生 files、selected_license、selected_body_candidates 与第 8 节一致。
- 六个组件新增 **25 份按包归档的外部副本（17 份去重原文）**；root 对全部外部副本重新计算 SHA-256，与清单一致。
- 现在为 **88 条阻塞、73 个组件**：9 项仍缺正文候选，6 项有外部正文待审，6 项新增外部适用/归属审阅，67 项 OR 未决。第 8 节的 82 是未接入外部审阅维度的历史计数；本轮不是增加六个缺失组件，也没有把找到材料伪装成通过。虽另已为 NVML 两精确版本完成固定提交来源审阅并验证缓存原包 checksum 与 Cargo.lock 一致（详见 [NVML 来源绑定](<NVML-SOURCE-BINDING.md>)），NVML 材料未纳入本次 `SUPPLEMENT.json`；来源线索并非原始包内许可正文，9 项“本地未匹配正文”计数不变。

复核可在第 7 节命令基础上将 out 改为本节独占 bundle，并追加：

```powershell
--supplement native-prototype/licenses/upstream-rust/SUPPLEMENT.json `
--supplement-root (Resolve-Path native-prototype/licenses/upstream-rust).Path
```

只读检查使用 `--check`；任何输入/脚本变化应新建快照。未执行 Cargo、桥、硬件/UI、发行 ZIP 或安装。完整分发仍 blocked。

## 10. 外部文本的报告展示保护（16:00）

独立静态审查发现 `applicability` 直接拼接 Markdown，可用换行与未闭合 HTML 注释遮蔽后续报告；这是展示完整性问题，不改变 JSON blocker 或退出码，也未证明 XSS。现将外部适用说明和路径链接的显示文字逐字符编码为十进制字符引用，JSON 保留原值。依据 [CommonMark 0.31.2 §2.5](https://spec.commonmark.org/0.31.2/#entity-and-numeric-character-references)，字符引用不能代替结构标记，换行引用也不会分割 Markdown 块；不保证非兼容渲染器或二次解码重解析安全。

- [79 项纯合成测试](<../native-prototype/.runtime/rust-supplement-render-20261212-1600/tests.log>)通过，1.579 秒；新增用例覆盖未闭合注释、标题、围栏、链接、HTML、已有实体与危险路径显示。测试验证输出编码、原值保留及往返，不冒称已在真实查看器执行渲染测试。
- 新 [bundle](<../native-prototype/.runtime/rust-supplement-render-20261212-1600/bundle/SOURCES.json>) manifest SHA-256 `6DF6EDC2EE087F3A8655AE96CB4C8A1094B0C0A26C9264263F459CDDE1CBDF4A`；collector SHA-256 `F092A1E5D6A0D725CFF7D67518DFB452A9E0EFC1A7696676C0FF4F59ACA0DE84`。
- [write](<../native-prototype/.runtime/rust-supplement-render-20261212-1600/write.log>) / [check](<../native-prototype/.runtime/rust-supplement-render-20261212-1600/check.log>)均按预期 exit 1。root 逐项比较 components、blockers、inputs 与第 9 节相同；322/579/25、88 条阻塞和 73 个组件均不变。旧 bundle 不覆盖。
- 修复后独立代理复核未完成（代理失败），不计为二次审查通过；root 已核官方规范、差异和回归。未运行产品或改变发布模式。

## 11. 当前源码回归重绑（22:24）

桥协议 JSONL 回放测试随后进入 `build-support.rs`，所以第 10 节沿用的 13:50 源码/EXE 绑定不是本轮产物的身份凭据。本轮在干净 `HEAD=5ccd8f533792cb5f185a0434adf0c84a007401a9` 上执行 `cargo test --release --locked --offline` 与 release build，生成新的 Cargo JSONL/metadata，并以同一新 EXE 与现有 v2 choices/supplement 重新收集。输出位于独占 [回归目录](<../native-prototype/.runtime/final-regression-20261212-2225/>); 老 bundle 未覆盖。

- 新 [SOURCES.json](<../native-prototype/.runtime/final-regression-20261212-2225/license-bundle/SOURCES.json>) SHA-256 `565F7DF4043EBB96B22EC565219CC54EA7004F4E94B5DD961648F98170596336`；collector SHA-256 `F092A1E5D6A0D725CFF7D67518DFB452A9E0EFC1A7696676C0FF4F59ACA0DE84`。
- 仍是 **322** 个构建组件、**579** 份 Cargo 文本及 **25** 份外部 supplemental 文件；**88 条阻塞 / 73 个组件**（9 缺候选正文、6 外部正文待审、6 外部适用/归属待审、67 未决 OR）。新旧 inventory 的 package 身份、组件正文/选择、supplement paths 和 blockers 逐项相同。变化来自当前 build JSONL、少量 artifact 顺序、metadata 路径与新 EXE 的身份绑定；metadata 原始 SHA、Cargo.lock、choices、SUPPLEMENT SHA 均不变。
- 独立只读复核完成：新旧各 **610** 项 bundle_files 均匹配实际 bytes/SHA；新快照 6 个文件输入、25 个补充原件及应用 manifest 也匹配。实际每包 611 个文件，额外仅清单自身。全清单只有 17 个叶子差异，其中 12 个来自两个包 artifact 顺序交换；多重集相同。新旧 JSONL 均 604 行、完整行多重集相同，仅顺序改变，510 条 compiler-artifact 全部 `fresh=true`。本次 build 成功包含缓存复用，不是无缓存重编译或字节可复现证明；仅靠清单无法解释新旧 EXE SHA 不同的原因，也不能证明输入同步捕获。此复核不等于第 10 节报告显示防护的渲染测试或法律审查。
- 新 EXE 为 17,304,064 bytes，SHA-256 `5B1608358F0015A35DA19A599CF58ACC9CD4E041EA4952FA68B70437474001D8`；manifest 输入记录同一 SHA。完整输入列表在 [SOURCES.json 的 inputs](<../native-prototype/.runtime/final-regression-20261212-2225/license-bundle/SOURCES.json#L35622>)；逐文件 bytes/SHA 与 bundle_files 的核验结果在 [license-verification.json](<../native-prototype/.runtime/final-regression-20261212-2225/license-verification.json>)。
- [write](<../native-prototype/.runtime/final-regression-20261212-2225/license-write.log>) / [check](<../native-prototype/.runtime/final-regression-20261212-2225/license-check.log>) 均 exit 1，表示清单保持 `inventory_status=blocked`；`distribution_status=blocked-not-a-legal-certification`。机械选择不构成法律审查，不能作为发行放行。

## 12. OpenGL / Lyon 固定材料的新隔离库存（2026-12-13）

第 11 节历史快照保留不变。此次使用新文件 [RUST-REVIEW-SUPPLEMENT.json](<../native-prototype/licenses/review-inputs/RUST-REVIEW-SUPPLEMENT.json>) 和新输出目录 [bundle-final](<../native-prototype/.runtime/r13-review-20261213-0051/bundle-final/SOURCES.json>)；不覆盖旧 `SUPPLEMENT.json`、旧 bundle、`choices`、Cargo cache 或收集器。完整上游背景、固定 gitlink、嵌入输入和移植来源见 [RUST-GL-LYON-MATERIALS.md](<RUST-GL-LYON-MATERIALS.md>)。本节是证据完整性记录，不是法律意见或发行许可。

- 输入清单 v1 有 12 个精确 package：原六包的 25 条引用只将 path 迁至 `upstream-rust/` 子目录；新六包为 41 条按包引用。总计 **66 条 package-file 引用 / 50 个路径去重原文**。重复引用按包单独归档；数字不是 HTTP 下载数。supplement root 是 licenses 目录，但 schema 只读取显式列出的文件，不递归快照整个 root。
- 新六包的 package ID、license declaration、Cargo.lock checksum 与本地 crate manifest hash 逐项取自[来源身份表](<../native-prototype/licenses/upstream-rust-gl-lyon/SOURCES.json>)；44 个已归档原文均在此前来源收据中校验，新增 33 个路径去重原文经本轮实际字节 hash 绑定。完整目录另有 11 项未进入 bundle：10 个 commit 与 package upstream_commit 不同的子模块原文；以及 Git tree API 响应——其目标 commit 与 khronos_api 相同，但 API host/query 超出 v1 固定 raw.githubusercontent.com URL 规则。两种排除原因不同；11 项仍留在独立材料目录，未伪装身份或当作义务豁免。
- 角色只描述**清单明确引用的文件**：完整 gl-rs Apache 与 Lyon MIT 归为 `license`；Lyon `LICENSE-APACHE` 只是短 notice，归为 `notice`；该清单内的源码、manifest、README/build metadata 等归 `evidence`。本轮 supplement 未包含 XML/IDL；它们及 gitlink 子模块仍在独立来源材料中。未选 Lyon 的 MIT OR Apache 分支。gl-rs Apache 附录仍有模板占位；README 的 MPL 提及不扩展精确 package 声明；Khronos XML/IDL、ANGLE BSD、WebGL extension 与 Lyon 三类移植/派生来源都仍需适用范围/归属/生成物审阅。
- [新 SOURCES.json](<../native-prototype/.runtime/r13-review-20261213-0051/bundle-final/SOURCES.json>) SHA-256 `A0B5EB0464467A73B3B54FEB1F6AE1AB47DE1DFE46E4D4B3F04CE0BC6E71D162`；输入清单 36,483 bytes，SHA-256 `4C6A4CAB92A1786F368E7D29705DA996E6EB9A53C1EB2D1CE3B577D692E782AC`。旧清单及旧 bundle 的 611 个文件均逐字节不变；322 个第三方构建组件上界（其中 73 个组件含阻塞）、应用身份、579 份 Cargo 原生文本、选择和五项构建输入与上一快照一致。新 bundle 651 个显式 bundle_files 加 SOURCES.json 共 652 个文件，实际集合与 manifest 完全一致。
- 阻塞变为 **94 条 / 73 个组件**：67 `license-choice-required`、12 `external-license-review-required`、12 `external-material-applicability-attribution-review-required`、3 `license-body-missing`。剩余三个本地原生正文缺项是 nvml-wrapper-sys 0.8.0、nvml-wrapper 0.10.0、rspolib 0.1.2。六个先前有外部正文线索的包不再报正文完全缺失，但以外部许可复核 blocker 保持 blocked；六个新包同理。新增 blocker 是审阅工作被显式追踪，不等于新增依赖或自动许可选择。
- **验证**：79 项许可收集器合成测试通过。隔离 write/check 返回预期 exit 1；新输入负例确认不同 commit 的子模块 URL 被拒、真实材料 hash 偏移被拒。独立脚本核验新 bundle 所有 651 项哈希/大小及精确文件集合、旧 bundle 611 项保持原字节、全部 274 个 Git 跟踪源文件在本次文档编辑前与快照一致；原生组件字段和 choices 未变。首次手写负例曾因重复文件冲突先于哈希校验而触发断言，随后将 fixture 移至唯一文件并重跑通过；失败日志保留，不计作通过。
- **证据时序限制**：未重建 Cargo。复用 2026-12-12 22:24 build JSONL/metadata/lock/EXE 与 mechanical choices，只在新 supplement 下重新生成许可 bundle。故不证明这些输入同步采集、原始材料法律适用、子模块完整源交付、实际生成/链接保留字节，也不构成新的产品测试或发行放行。

## 13. NVML / rspolib 精确归档对照与新增来源材料（2026-12-13）

历史第 11、12 节保留原计数与输入；本节记录新增只读来源材料以及在第 12 节 OpenGL/Lyon supplement 上的独立下游快照。见 [完整审阅报告](<RUST-NVML-RSPOLIB-MATERIALS.md>)、[材料目录说明](<../native-prototype/licenses/upstream-rust-nvml-rspolib/README.md>)与 [NVML/Rspolib review input](<../native-prototype/licenses/review-inputs/RUST-REVIEW-NVML-RSPOLIB.json>)。

- 精确对象为 `nvml-wrapper@0.10.0`、`nvml-wrapper-sys@0.8.0`（commit `940354559b6131b23734a97050c929483c9b4ad0`）及 `rspolib@0.1.2`（commit `8170d99ebad29d894712ccb3dc6d0be2198d3055`, `path_in_vcs=rust`）。三个缓存 `.crate` SHA-256 均与 Cargo.lock checksum 相符；113 个普通归档成员逐字节与本地 registry 展开树一致。固定上游 12 个文件取样可与归档成员作字节/换行规范比较。NVML 两份 `Cargo.toml.orig` 为 CRLF、固定上游 manifest 为 LF：解析与 CRLF→LF 比较一致，但 raw bytes 不同；rspolib raw bytes 一致。**没有证明 crates.io 包与上游 Git 完整树等价。**
- 新输入共 15 个 package、100 个引用、71 个去重路径；SHA-256 `6E0BB2CC85609F849ECD6285A7A0C759243C4EAF37B58E52550541B0663ED53E`，52,954 bytes。三项正文缺失线索不再按 `license-body-missing` 报告，但外部正文与适用性仍待人工审阅，没有任何 OR 自动选择。
- 绑定 2026-12-12 22:24 同一 build JSONL/metadata/lock/EXE/mechanical choices 的新隔离 inventory：322 个构建组件上界、97 条 blocker / 73 个组件（67 `license-choice-required`、15 `external-license-review-required`、15 `external-material-applicability-attribution-review-required`），没有已通过的发行状态。bundle 685 个 `bundle_files` 加 SOURCES.json 共 686 文件；清单 SHA-256 `5644178C7671F91760294EB0D4412EF3AE6ECF8880797A1771B2C0E8E4995D28`。上一轮 652 文件 bundle 未变。
- 来源边界：NVML 根 MIT/Apache 为候选；sys README 相对正文链接断裂，根正文对 sys 的完整适用范围未知。固定 sys changelog 称 NVML 12.2 / bindgen 0.68.1，`nvml.h` 带 NVIDIA 版权与用户文档/内部注释 notice；wrapper 代码另称部分文档复制自 NVIDIA。rspolib 的直接 MIT manifest 与固定根 MIT 正文强相关，但 Python Polib 移植来源、Django 标记测试 fixture 仍需审阅。收集器不会把这些记录转为法律结论。
- 隔离 `.crate` 成员核验、外部来源下载和新的许可快照均没有运行 bridge、产品或硬件，也未改 `choices`、Cargo cache、产品源码；没有重建 Cargo。79 项许可收集器合成测试通过，write/check 为预期 exit 1。独立 Git index 检出 28 个来源/属性文件后逐字节一致；首轮发现新 JSON 不在既有精确字节规则内并发生 CRLF 转换，补充该文件规则及本地属性文件 LF 后重跑通过，旧清单规则与全局配置未改。完整错误/成功日志与口径见 [Round 14 运行记录](<../native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/bundle-verification.json>)及 [检出核验](<../native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/git-checkout-success.json>)。发行仍 blocked。

## 14. R78 同轮隔离 Cargo 记录与许可快照（2026-12-14）

本节把许可收集器实际接入新的隔离构建回执；不回写 R73，也不将 build/test 回执冒充候选验收。对应实现位于 `tools/build-remapped.ts`，源码检查点为 `6b33c8e1d534d93bc0fc0e9f7edc8f05c73cabc0` 与后续 `601176511aef92cb9da48ea2a826a67ada6a082e`。首个目录因未过滤 metadata 平台而在离线状态索要无关目标缓存 `arc-swap v1.9.5`；只修改工具参数为 `--filter-platform=x86_64-pc-windows-msvc`，历史失败现场保留，随后 metadata 与构建均完成。

- 新构建隔离目录为 [remap-58d1dc3d](<../native-prototype/.runtime/remap-58d1dc3d-237b-4e46-b1f9-b0c56c8a7164/>)，输入收据 `revision=601176511aef92cb9da48ea2a826a67ada6a082e`、343 tracked inputs，`metadata/build/test` exit 均为 0。metadata 过滤后有 381 packages；原始 metadata SHA-256 `7CB6D7FFB1E764612696F8E8306F3ADA5B1CCD0A52CDF8E9B224E84FABF336B4`，单次 `build.stdout.log` JSONL 598,122 bytes、SHA-256 `6348A56581A292BAC57EC661C8A799F9B67487E51644037AD18DF76A132E8384`。对应锁 SHA-256 `C291542D895D537002A2DC05A745BBF2785934E9DFD43412A643EE9F87324F4D`。
- 同轮主 EXE 17,307,648 bytes，SHA-256 `71ADE6608EA4EB92FF4F29323C1F0FBF9254D7BC36A2C67373F57BD9005FF328`；app ID 由 Cargo metadata 原样取得：`path+file:///C:/Users/16781/Documents/GitHub/nano-stat/native-prototype#nanostat-native-prototype@1.5.0`。包含资源清单的构建 receipt SHA-256 `8F8E5B5F8AC2AF7F40CB5C56EE88B0294CD006692F94B604353BDBBD65E69FEC`。构建脚本只检查 PE 资源及路径泄漏，没有启动 EXE。
- 使用同轮 build JSONL、metadata、锁、EXE，及已有 exact-ID mechanical choices 与 supplement，在新目录 [r78-rust-license-6011765](<../native-prototype/.runtime/r78-rust-license-6011765/>) 生成并再次只读 check。报告 SHA-256 `A8DA2AA474FE822DBF6822E795FE84D3D1993C4F3DEF5D6116298259D4F996A7`；bundle 685 个哈希/字节计数对象，另含 SOURCES.json，共 686 个文件，所有 payload 实测摘要与清单一致。
- 当前构建上界仍为 322 components；收集 685 个 bundle payload references。阻塞为 **97 条 / 73 个组件**：67 `license-choice-required`、15 `external-license-review-required`、15 `external-material-applicability-attribution-review-required`。write/check 都按预期 exit 1；`distribution_status=blocked-not-a-legal-certification`。与第 13 节相比，阻塞类别/数量相同；这是新的 metadata/build/EXE 与许可输入哈希绑定，不是法律审阅进展。
- 同轮完整 Bun 回归 **709 pass / 1 skip / 0 fail，1547 expects**；重映射构建专项 19 pass；TypeScript typecheck、79 项 Python 收集器合成测试通过。均未运行产品/桥/驱动、安装包或硬件验收。最终发布与同候选 17 项验收仍 blocked；本机路径和证据目录不应未经隐私审阅公开。

## 15. 当前 5480e6e 重新构建与精简后的 Rust 许可快照（2026-12-18）

本节只刷新当前提交的 Rust 构建证据与库存，不改产品源码、字体、.NET 桥、旧快照或旧 choices，也不构成发行放行。此前 15 节全部保留为历史。

- 输入从 `Cargo.toml`/`Cargo.lock` 及当前 `HEAD=5480e6e077d4b8bd92fea7162f00ea7b029723f9` 的同轮 release 构建捕获；仅并行修改了文档和 `tools/` 证据脚本，不改变 Rust crate 或 EXE。工具链：`rustc 1.99.1 (58cf8f9c3 2026-10-13)`、`cargo 1.99.1 (5f94df478 2026-08-27)`。
- 实际执行 `cargo build --release --locked --offline --message-format=json`（exit 0，`{"reason":"build-finished","success":true}`）与 `cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc`（exit 0）；构建前后 `Cargo.lock` SHA-256 均为 `157CFA09725AF12D368E24B96D4CA795DC4249E601AC22596E178164DF484D46`，未被改写。
- 构建输入：build JSONL 486,180 bytes / SHA-256 `86BAC77B5B11D252601B392F8389F1963575C220E80149632694769AEA5812A7`；metadata 1,816,025 bytes / `EC120BEA8FD86A0BB6771A570CC9E297F8A9B6EDE4A24D7691D7D6EB44652010`；主 EXE 15,971,328 bytes / `AEAB7D2839E4705E46F3302E4AF2E18EDEB8719CCD72A8339FA48565BBF9965C`。app ID 为 `path+file:///C:/Users/16781/Documents/GitHub/nano-stat/native-prototype#nanostat-native-prototype@1.5.0`。
- 由于 `6110cfa` 移除了 systemstat/tokio 等依赖，本次构建组件上界由 322 降为 **307**。沿用原有 exact-ID mechanical choices，但按当前构建集合精确过滤：保留 148 项、删去不再出现的 9 项（其余 15 个被移除包原本无 choice）；新 choices 文件 22,731 bytes / SHA-256 `605E5B14A2867B1C46312CAB848CC9040338D2C01511E32C162854BCC72A10E0`。这不是新增许可选择或人工审阅。
- 输出目录 [r137-rust-license-5480e6e](<../native-prototype/.runtime/r137-rust-license-5480e6e/>)。`--write` 与随后只读 `--check` 都返回预期 exit 1：收集到 307 个组件、555 份 crate 内许可/通知文件、100 条外部审阅材料引用，bundle 内共 662 个文件。`SOURCES.json` 1,476,529 bytes / SHA-256 `00EF4D35BB539EB917FD2AED5B218F1D72871E5568286761A7C962B5D8331CA0`；收集器当前 SHA-256 `F092A1E5D6A0D725CFF7D67518DFB452A9E0EFC1A7696676C0FF4F59ACA0DE84`。
- 阻塞仍为 **97 条 / 73 个组件**：67 `license-choice-required`、15 `external-license-review-required`、15 `external-material-applicability-attribution-review-required`；`inventory_status=blocked`、`distribution_status=blocked-not-a-legal-certification`。精简掉的 15 个包都不是阻塞组件；组件数和随包正文减少，但法律审阅项未减少，不能把本次快照称为许可进展或放行。
- 本次只运行 release 构建、metadata 和许可 collector 的 write/check；未运行产品、桥、驱动、安装包或硬件测试，未修改旧 bundle 与既有许可证正文。

## 16. 所有者委托许可决定与最终无阻塞库存（2026-12-18）

本节在第 15 节同一构建、metadata、锁与 EXE 上记录所有者的发行许可决定；不修改历史快照，也不把工程清关说成独立法律意见。清关记录见 [RELEASE-LICENSE-CLEARANCE.md](<RELEASE-LICENSE-CLEARANCE.md>)。

- 生成脚本 [record-license-decisions.py](<../native-prototype/scripts/record-license-decisions.py>) 保留既有 148 项 choices，针对 58 个仍有 OR 的纯 crate 组件按“MIT 优先、缺失则 Apache-2.0、AND 义务完整保留”生成选择；对 15 个正文来自固定 commit 外部材料的组件生成带精确正文路径的审阅决定。新增文件 [CHOICES-COMPLETE-20261218.json](<../native-prototype/licenses/review-inputs/CHOICES-COMPLETE-20261218.json>)（32,711 bytes / SHA-256 `67F513B7…50C825`）与 [OWNER-DECISIONS-20261218.json](<../native-prototype/licenses/review-inputs/OWNER-DECISIONS-20261218.json>)（8,627 bytes / SHA-256 `653CF23F…51271`）。
- 收集器新增严格 `--decisions`：只接受带 schema、日期、权限来源、精确 package_id、完整声明分支和补充清单中 `role=license` 路径的决定；仍需 `--supplement`/`--supplement-root` 的固定 commit 证据。收集器 SHA-256 `D7C77542…63ACF`，既有 79 项合成测试全部通过。
- 最终隔离库存位于 [r138-rust-license-final-v2/bundle](<../native-prototype/.runtime/r138-rust-license-final-v2/bundle/SOURCES.json>) 并同步到 [licenses/rust](<../native-prototype/licenses/rust/SOURCES.json>)：**307 个组件、0 条阻塞**、`inventory_status=ready-for-manual-review`；`SOURCES.json` 1,458,221 bytes / SHA-256 `930CFA5A…57DC33`。`--write` 与只读 `--check` 均 exit 0，库存与清单逐字节一致。
- 663 个库存文件（组件许可/通知正文、固定 commit 外部材料和证据）随发行载荷放入 `licenses/rust/`；根级 `licenses/THIRD-PARTY-RUST.md` 为链接前缀指向 `rust/` 的完整渲染版。
- `distribution_status` 字段仍保留 `blocked-not-a-legal-certification`，表示收集器不做法律认证；发行清关由所有者决定记录 [RELEASE-CLEARANCE.json](<../native-prototype/licenses/RELEASE-CLEARANCE.json>) 与更新后的 `verify:assets`（`release = license-cleared`）校验。

## 17. 1.5.0 r146 软件渲染依赖图的最终刷新（2026-12-20）

本节把许可库存绑定到当前发行构建：源码基线 `7c905fa`，界面切换为 Slint `renderer-software` 后的 `Cargo.toml` / `Cargo.lock`（锁 SHA-256 `4AC48EF1F94F6F16B2E29D0016F80952A57CE565C57602FBC587F0F7CC227FDB`）。

- 输入从同轮 `cargo build --release --locked --message-format=json`（exit 0）和 `cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc`（exit 0）捕获：build JSONL 470,409 bytes / SHA-256 `E87D2135C09943D1485E560EA9EB91A56E85A7AD910F5AC6ECC15D5965C8B62A`；metadata 1,788,878 bytes / SHA-256 `67B0B723738130CCB32F64120128D6263F6854D483F86F70639EBD9ABA996B4B`；主 EXE 16,275,968 bytes / SHA-256 `C358B0F56E1F927130B8F8001E900E3A174857654CF97DEDA0E6703AA1FE7BA8`。`Cargo.lock` 在构建前后未改写。
- 相比第 16 节，Femtovg/GL 路径的 10 个包退出构建集合，新增 `i-slint-renderer-software 1.19.1` 与 `softbuffer 0.4.8`；第三方构建组件上界由 307 变为 **299**。在精确过滤旧输入后，删去失效的 `femtovg`/`glow` 两项 OR 选择以及 `gl_generator`/`khronos_api` 两项外部决定，并为 `softbuffer` 增加 MIT 选择。
- 本次输入文件保存在 `review-inputs/`：[CHOICES-COMPLETE-20261220.json](<../native-prototype/licenses/review-inputs/CHOICES-COMPLETE-20261220.json>)（205 项，31,330 bytes / SHA-256 `4541C292B851BB7DCB861FE3343689FE95D6D52CF508FA0C7D8CA973DCC7C4F7`）、[OWNER-DECISIONS-20261220.json](<../native-prototype/licenses/review-inputs/OWNER-DECISIONS-20261220.json>)（13 项，7,488 bytes / SHA-256 `2DC008536F8ADF52872DA45AE6FDDFF26619FE86D67B82697774AC45A3C1CBC1`）及 [RUST-REVIEW-NVML-RSPOLIB-20261220.json](<../native-prototype/licenses/review-inputs/RUST-REVIEW-NVML-RSPOLIB-20261220.json>)（45,168 bytes / SHA-256 `77E0218C30B163A3FC1FA60D431F45F00649194AA82997DF606258245D448CEE`）。原始 2026-12-18 文件保留作历史记录。
- 最终 bundle 同步到 [licenses/rust](<../native-prototype/licenses/rust/SOURCES.json>)：**299 个组件、0 条阻塞**；`SOURCES.json` 1,409,520 bytes / SHA-256 `343BFCC7B633047F1E2F79E66FB6201A8A7ECBEEC7F0355A36F2240BEB50B4BC`；`licenses/rust/` 共 641 个文件，`--write` 与只读 `--check` 均 exit 0。根级 `licenses/THIRD-PARTY-RUST.md` 已按 `rust/` 前缀重新渲染，安装载荷中的 `licenses/RELEASE-CLEARANCE.json` 同步记录新摘要与 EXE 哈希。
