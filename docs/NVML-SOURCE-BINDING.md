# NVML 两项精确版本的上游来源绑定

> 后续 root 核验：两份缓存 `.crate` 原包 SHA-256 已分别匹配 [Cargo.lock:2942–2960](<../native-prototype/Cargo.lock#L2942-L2960>)：wrapper 0.10.0 为 `0C9BFF0AA1D48904A1385EA2A8B97576FBDCBC9A3CFCCD0D31FE978E1C4038C5`；sys 0.8.0 为 `698D45156F28781A4E79652B6EBE2EAA0589057D588D3AEC1333F6466F13FCB5`。这只补上“本地原包与当前锁 checksum 一致”，没有解包或验证原包/缓存源树/上游 commit 全树等价。下文保留子任务当时未计算 checksum 的历史口径；未知全树关系与分发义务仍不变。

日期：2026-12-12。nano-stat 基准：`6a1c4722d9e3f853f5c8fdf825ec68a007a1ad65`（只读 `git rev-parse HEAD` 确认）。范围仅为 `nvml-wrapper@0.10.0` 与 `nvml-wrapper-sys@0.8.0`；延续[既有 NVML 未确认项](<RUST-MISSING-LICENSE-SOURCES.md#L99-L108>)，不改写原快照。

**结论：可信的上游发布来源 commit 已定位为 `940354559b6131b23734a97050c929483c9b4ad0`，两份精确版本 manifest、release commit message 与本地文件取样相互支持；MIT/Apache 固定 commit 正文候选已读。但这不是 crates.io 发布包到 commit 的密码学等价证明，不是法律认证，更不是发行门禁放行。**

## 1. 证据分层：不能把 tag 名字当作包等价

| 层次 | 本轮结论 |
|---|---|
| 官方仓库定位 | 两个本地精确 manifest 均指向 `https://github.com/Cldfire/nvml-wrapper`；该仓库 API 当前重定向到 repository ID `84038613`，响应中的规范路径为 `rust-nvml/nvml-wrapper`。这是同一 API 仓库标识的迁移线索，不是任意寻找同名仓库 |
| tag 指针 | `refs/tags/v0.10.0` 的 `object.type=commit`，完整 SHA 为 `940354559b6131b23734a97050c929483c9b4ad0`；无需 annotated-tag 再解引用 |
| commit 发布意图 | 同 SHA commit message 明确为 `Release 0.10.0`，下一行为 ``And 0.8.0 of `nvml-wrapper-sys` ``；不是从 wrapper 的依赖版本单独推定 sys 与它同发 |
| 精确版本内容 | 同 SHA 两个 crate manifest 的 name/version/license、依赖与本地原始 manifest 可见全文一致；库文件头部及 bindings 头部取样也一致 |
| 上游路径 | 同 SHA 根 workspace 明确包含 `nvml-wrapper`、`nvml-wrapper-sys`；下述路径由固定 commit 文件和 tree 定位。它们不是本地缺失的 `path_in_vcs` 字段恢复值 |
| GitHub Release 对象 | 查询 v0.10.0 release API 返回 HTTP 404，不能声称存在对应 GitHub Release 对象或资产 |
| crates.io 包与 commit 等价 | `unknown`：没有包 checksum 验证、全树比较或发布构建证明；不能将上述来源绑定升级成发布包精确 bytes 绑定 |

## 2. 官方 API 元数据链

以下 API 均于本轮实际访问；没有下载 tarball/zipball，也没有执行返回内容。

1. [releases 列表 API](https://api.github.com/repos/Cldfire/nvml-wrapper/releases?per_page=100)：HTTP 200，返回 v0.13.0、v0.12.0、v0.11.0。后者说明包含 “Include license text in the packaged crates (#66)”，仅是后续版本的背景线索，**不能把 0.11.0 的文件借给 0.10.0**。
2. [v0.10.0 release API](https://api.github.com/repos/Cldfire/nvml-wrapper/releases/tags/v0.10.0)：HTTP 404 / `Not Found`。这只说明此次接口未返回 Release 对象，不说明没有对应 tag 或没有 crates.io 发布。
3. [tags 列表 API](https://api.github.com/repos/Cldfire/nvml-wrapper/tags?per_page=100)：HTTP 200，v0.10.0 指向目标 SHA。列表只是定位工具。
4. [v0.10.0 ref API](https://api.github.com/repos/Cldfire/nvml-wrapper/git/ref/tags/v0.10.0)：HTTP 200，`ref=refs/tags/v0.10.0`，`object.type=commit`，`object.sha=940354559b6131b23734a97050c929483c9b4ad0`。**tag 是本次观测到的可变指针；后续正文链接全部冻结在完整 commit。**
5. [固定 commit API](https://api.github.com/repos/Cldfire/nvml-wrapper/git/commits/940354559b6131b23734a97050c929483c9b4ad0)：HTTP 200；author/committer 为 Jarek Samic，时间 `2024-02-10T06:38:42Z`；message 明确同时提到两个版本；tree 为 `9e3caf86c83afd1fffdd3ed3308673cfd8271e39`。API 报告 `verification.verified=true`、`reason=valid`，但本轮未独立验签；这也不等于 crates.io 包验签。
6. [固定 tree API](https://api.github.com/repos/Cldfire/nvml-wrapper/git/trees/9e3caf86c83afd1fffdd3ed3308673cfd8271e39?recursive=1)：HTTP 200，`truncated=false`；确认两个子 crate、根许可文件与生成输入存在。下面列出的 SHA 是 API 给出的 Git blob ID，不是本轮计算的 SHA-256，也不是包 checksum。

| 固定 tree 项 | Git blob ID |
|---|---|
| 根 MIT 正文 | `9f0cfa18e599cf9f1919df0e470fa4c89e0ddd94` |
| 根 Apache 正文 | `7f8889ba59bee4fa975f14b490c2c8e438c6aa38` |
| wrapper manifest | `0b4efd3e36d084828c2aa7420eb64a4dba54789e` |
| sys manifest | `5874c7acba2ae5e5a073e56980bde5fca5b7ffe2` |
| sys bindings | `f7b2adcc67102f49a068858356c8415b33180cca` |
| sys NVIDIA header | `e37e7ee323a9e7c61719f96c4568c7562f2acb34` |

## 3. 本地精确 crate 与固定 commit 对照

本地 registry：`D:\DevTools\cargo\registry\src\index.crates.io-1949cf8c6b5b557f`。两项目录均用 glob 枚举：未发现 `.cargo_vcs_info.json` 或 MIT/Apache 正文文件；sys 目录也未发现被 manifest 排除的 NVIDIA header。缺 VCS 字段仍是事实，本轮没有伪造该字段。

| 精确包 | 本地已读证据 | 同 commit 官方证据（均 HTTP 200） | 比较结论 |
|---|---|---|---|
| nvml-wrapper@0.10.0 | [规范 manifest:12–42](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-0.10.0/Cargo.toml#L12-L42>)；[原始 manifest:1–33](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-0.10.0/Cargo.toml.orig#L1-L33>) | [wrapper manifest](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper/Cargo.toml) | 原始 manifest 可见全文一致；name/version、MIT OR Apache-2.0、edition 2021、MSRV 1.60.0、sys version 0.8.0 与相对路径均相符。不是对规范化 manifest 做 bytes 相等断言 |
| nvml-wrapper-sys@0.8.0 | [规范 manifest:12–37](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/Cargo.toml#L12-L37>)；[原始 manifest:1–23](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/Cargo.toml.orig#L1-L23>) | [sys manifest](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/Cargo.toml) | 原始 manifest 可见全文一致；name/version、MIT OR Apache-2.0、libloading 0.8.1、`exclude = ["nvml.h"]` 相符 |

额外交叉核对：

- [同 commit 根 workspace manifest](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/Cargo.toml)明确 `members = ["nvml-wrapper", "nvml-wrapper-sys"]`。没有 `[workspace.package].license`；两个 crate 都是直接声明，而非 `license.workspace = true`。
- [本地 wrapper lib.rs:1–60](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-0.10.0/src/lib.rs#L1-L60>)与[固定 commit wrapper lib.rs](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper/src/lib.rs)前 60 行可见一致；[本地 sys lib.rs:1–40](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/src/lib.rs#L1-L40>)与[固定 commit sys lib.rs](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/src/lib.rs)对应头部一致，均说明 runtime loading。
- [本地 bindings:1–20](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/src/bindings.rs#L1-L20>)与[固定 commit bindings](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/src/bindings.rs)前 20 行可见一致：`automatically generated by rust-bindgen 0.68.1`、`NVML_API_VERSION: u32 = 12`。文档声称 NVML 11，而 bindings 与下面 header 为 API 12，不能把旧说明当作输入版本的准确证明。
- [本地生成脚本:1–78](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/gen_bindings.sh#L1-L78>)与[固定 commit 生成脚本](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/gen_bindings.sh)可见文本一致：以 `nvml.h` 为输入，使用 `--no-doc-comments`、`--dynamic-loading NvmlLib` 并做后处理。**只读，没有运行 bindgen、脚本或 rustfmt。**

## 4. 已读取的固定 commit 许可正文候选

| 候选 | 实际读取与内容 | 边界 |
|---|---|---|
| [根 LICENSE-MIT](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/LICENSE-MIT) | HTTP 200；完整 MIT 授权、保留 notice 条件、免责声明；`Copyright (c) 2017 Jarek Samic` | 这是该固定 commit 根正文中的归属，不证明整个 crate/所有生成输入只有该版权人 |
| [根 LICENSE-APACHE](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/LICENSE-APACHE) | HTTP 200；Apache 2.0 第 1–9 条与附录；附录为 `Copyright {yyyy} {name of copyright owner}` 占位 | 占位不能改写成具体版权人；未作 OR 选择 |

适用范围证据强弱须分开：

- wrapper：原始 manifest 的 `readme = "../README.md"` 明确指向[同 commit 根 README](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/README.md)，其中 License 段链接根 MIT/Apache，且说 “inclusion in this crate”。[本地随包 README:93–105](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-0.10.0/README.md#L93-L105>)也有同样双许可说明。这比仅凭同仓库和相同 SPDX 更强，支持根正文作为该 wrapper 的候选。
- sys：[同 commit sys README](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/README.md)与[本地 README:61–74](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/README.md#L61-L74>)明确 “Licensed under either … at your option” 和 “inclusion in this crate”。但相对链接是 `LICENSE-APACHE` / `LICENSE-MIT`，不是 `../`；固定 tree 只有根许可文件，没有 sys 子目录同名文件。故已证实 sys 的双许可声明与同 commit 根正文候选，**根文件对 sys 全部内容的完整继承/适用性仍 `unknown`，不把断开的相对链接修补成既成证据**。
- 两者均未对所有源码、衍生片段、第三方 notices 作穷尽审阅；manifest 的 `authors=["Cldfire"]` 不是完整版权证明。

## 5. NVIDIA 生成输入：不能被双许可声明自动吞并

[同 commit nvml-wrapper-sys/nvml.h](https://raw.githubusercontent.com/Cldfire/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/nvml.h) HTTP 200，本轮读取前 100 行；其中前 34 行的 notice 完整可见：

- `Copyright 1993-2023 NVIDIA Corporation. All rights reserved.`
- 授予在 individual/commercial software 中使用代码的 nonexclusive、royalty-free license，并包含免责声明和 U.S. Government End Users Notice。
- 明确条件：`Any use of this source code in individual and commercial software must include, in the user documentation and internal comments to the code, the above Disclaimer and U.S. Government End Users Notice.`
- 约第 98–99 行声明 `NVML_API_VERSION 12` 和 `NVML_API_VERSION_STR "12"`，与生成 bindings 头部一致。

这是 **crate 上游仓库固定 commit 保存的 NVIDIA header**，不是本轮独立从 NVIDIA 官方发布渠道验证过的原始 SDK 文件。它与同 commit 生成脚本、bindings 内容构成强生成输入线索；尚未证明该 header bytes 是精确 crates.io 发布时实际输入，也未复现生成过程。

**仍为 unknown / 待审阅：**NVIDIA header 的官方分发原件绑定、完整 header 其他 notices、生成输出中哪些内容触发该 notice 条件、用户文档与内部代码注释需要如何保留，以及其他 SDK/EULA 是否涉及实际发行物。本轮不裁定具体法律适用，但不能因 header 被排除打包、注释被生成器省略、使用 runtime loading 或选择 MIT，就宣布这些问题已经消失。

## 6. 方法、未做事项与改动范围

- 先读既有 NVML 段，再读两个精确本地 manifest/原始 manifest、README、库头部与生成脚本；用 glob 检查目录内容。没有借用其他版本本地许可。
- 网络仅只读官方 GitHub API 元数据和完整 commit 固定的原始文本。较大的源码/header 经 `Invoke-WebRequest` 只在内存读取并输出头部；未落盘网络正文，未执行远程内容。没有读取浮动 branch 正文作为版本证据。
- 根 README 的首次 web_fetch、根 workspace manifest 的两次 web_fetch 出现 `TypeError: fetch failed`；前者重试成功，后者以同一固定 commit URL 的只读请求成功 HTTP 200。没有将传输错误误报为文件不存在。
- 本地缓存的 [wrapper 0.10.0 原包](<D:/DevTools/cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-0.10.0.crate>)、[sys 0.8.0 原包](<D:/DevTools/cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0.crate>)仅用 glob 确认存在；本轮未读取归档内部元数据、未解包、未计算/核验 checksum。故不对缓存原包与解包目录或远程 commit 的全树/bytes 等价作断言。
- 未运行 cargo、构建、测试、产品、生成脚本或安装；未下载程序、源包/仓库归档；未改缓存、choices、收集器、现有许可文件、bundle、门禁数字或其他文档。
- 本任务唯一写入为本文件。开始时已存在的其他未跟踪路径未触碰。本文件保留原有发行门禁状态；后续如需正文补入发行物、选择 OR 许可或宣称义务完成，须另行授权、审核并验证。

## 2026-12-13 后续固定材料对照（历史范围补充）

后续只读审阅将固定根候选、wrapper/sys README 与源码取样、CHANGELOG、bindings、生成脚本和完整 540,550-byte NVML header 保存于 [隔离材料目录](<../native-prototype/licenses/upstream-rust-nvml-rspolib/README.md>)。精确 `.crate` hashes 与 lock checksums 相等；38 + 7 个普通归档成员逐字节匹配 registry 展开树。固定 changelog 支持 sys 0.8.0 使用 NVML 12.2 header/bindgen 0.68.1。wrapper 文档另说明部分 NVIDIA API 文档复制自 NVIDIA；`nvml.h` 的完整 notice 与输出范围义务仍待复核。

这不证明 `.crate` 与 upstream commit 全树相等、NVIDIA 原始 SDK 来源完整、根 MIT/Apache 正文对 sys 全内容适用，也未选择 OR 分支。新 bundle 状态及 15 包/97 blocker 见 [RUST-NVML-RSPOLIB-MATERIALS.md](<../docs/RUST-NVML-RSPOLIB-MATERIALS.md>)与 [许可基线第 13 节](<../docs/RUST-LICENSE-BASELINE.md#L356>)；本文件上文保留当时未归档材料的历史描述。
