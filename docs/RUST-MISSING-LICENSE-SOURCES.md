# Rust 未匹配许可正文来源追溯

日期：2026-12-12。基准 checkpoint：`2b32cb4992b6e142339b2fd1f515a5dc5925ee21`（读取 Git HEAD 指向的分支引用确认）。本次只读追溯 [基线第 6.4 节](<RUST-LICENSE-BASELINE.md#L155-L178>)列出的 16 项，唯一新增本文件。创建前两次用 glob 确认本文件不存在。

**这不是法律认证，不是许可选择，也不是补齐后的发行清单。**“未匹配”专指用户指定的 [13:50 最终 bundle SOURCES.json](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json>)：16 项均 `files=[]`、`selected_body_candidates=[]`。本文件不改变该快照、收集器、choices、缓存、现有许可文件或任何门禁数字。后续其他任务的新快照不能反写为本次证据。

## 1. 结论与证据边界

- 16 个精确版本的本地 manifest 均已读取；14 个本地 VCS 文件已读取并与指定 bundle 的记录逐项核对，另 2 个 NVML crate 的 VCS 文件用 glob 确认未找到。未执行产品、脚本、安装、构建或下载 crate 包。
- **14 项有固定 commit 的官方正文候选实际读取成功（HTTP 200），2 项 NVML 的精确 commit / 正文 URL 保持 `unknown`。**读取成功仅证明此次 URL 返回了所述内容，不等于该正文可不经审阅直接补入 crate。
- **systemstat 0.2.8 在本地精确 crate 内已有完整 UNLICENSE。**旧 bundle 未匹配正文不等于上游/本地绝对无正文。已读取本地原件与同 commit 官方原文，未改名、未复制、未改收集器。
- AccessKit 前三个 crate 有同 commit `license.workspace = true` 与根 workspace 的成员/许可声明；winit 不继承 workspace 的双许可，而是自己声明 Apache-2.0，源码 header 明确指向 LICENSE-APACHE。
- Lyon 四项、rspolib 与 gl-rs 两项虽已确认同 commit 存在精确 crate 和根级许可候选，但**不能把同仓库/相同 SPDX 当作根文件继承证明**。下文保留相关 `unknown`；尤其 Lyon 的 LICENSE-APACHE 只是短授权 notice，不是 Apache 2.0 全文。
- 新发现的嵌入归属不能忽略：accesskit 的 Chromium / kurbo 衍生代码；khronos_api 的 Khronos XML 及其他嵌入输入。正文候选不是嵌入义务的穷尽列表。

### 本地与网络口径

所有本地来源均位于指定 registry：`D:\DevTools\cargo\registry\src\index.crates.io-1949cf8c6b5b557f`。下面的本地链接直接指向精确版本，不使用相邻 crate 或其他版本正文。所有访问过的网络候选均固定完整 commit，不使用 main/master/latest/tag 作为补洞来源。

本文件只记录 URL、实际读取结果、短证据与未确认项；没有把网络正文落入缓存/bundle，也没有进行远程原始 bytes 的 SHA-256 留档、包 checksum 验证或本地全源树与 commit 的等价性验证。bundle 内 manifest SHA-256 与 lock checksum 可由下表的行号入口追溯；本轮未重新计算这些 hash。

## 2. 精确版本、VCS 与本地证据

全体来源均为 `registry+https://github.com/rust-lang/crates.io-index`。完整 package ID 为该前缀接 `#` 与下表 `crate@版本`，没有用名称匹配替代版本匹配。`path_in_vcs` 空字符串与字段缺失必须区分。

| crate@版本 / 声明 | bundle 入口 | 本地 manifest / VCS（均已读，缺失另注） | VCS commit | path_in_vcs |
|---|---|---|---|---|
| accesskit@0.25.2 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L2770-L2802>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit-0.25.2/Cargo.toml#L12-L33>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit-0.25.2/.cargo_vcs_info.json>) | `f3026222559c7f5f46d8f25cb7404de68eb149f0` | `accesskit` |
| accesskit_consumer@0.39.2 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L2837-L2870>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_consumer-0.39.2/Cargo.toml#L12-L33>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_consumer-0.39.2/.cargo_vcs_info.json>) | `f3026222559c7f5f46d8f25cb7404de68eb149f0` | `accesskit_consumer` |
| accesskit_windows@0.35.2 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L2905-L2938>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_windows-0.35.2/Cargo.toml#L12-L34>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_windows-0.35.2/.cargo_vcs_info.json>) | `f3026222559c7f5f46d8f25cb7404de68eb149f0` | `adapters/windows` |
| accesskit_winit@0.34.2 / Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L2977-L3009>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_winit-0.34.2/Cargo.toml#L12-L35>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_winit-0.34.2/.cargo_vcs_info.json>) | `f3026222559c7f5f46d8f25cb7404de68eb149f0` | `adapters/winit` |
| clipboard-win@5.4.3 / BSL-1.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L4940-L4964>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/clipboard-win-5.4.3/Cargo.toml#L12-L38>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/clipboard-win-5.4.3/.cargo_vcs_info.json>) | `ed27008ae5d1f10cfbb266de039f0fb35fd05a56` | `""`（仓库根） |
| gl_generator@0.14.0 / Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L10360-L10389>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gl_generator-0.14.0/Cargo.toml#L13-L24>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gl_generator-0.14.0/.cargo_vcs_info.json>) | `ea503e8d5fb6d73c6030e6191ce738cd3bf3433e` | 字段缺失；同 commit 官方 manifest 定位到 `gl_generator`，不是从缺字段推断根目录 |
| khronos_api@3.1.0 / Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L15058-L15086>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/khronos_api-3.1.0/Cargo.toml#L13-L25>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/khronos_api-3.1.0/.cargo_vcs_info.json>) | `f150967b1c44ae888e6676f93f639ebc82771bdc` | 字段缺失；同 commit 官方 manifest 定位到 `khronos_api` |
| lyon_algorithms@1.0.22 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L16103-L16136>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_algorithms-1.0.22/Cargo.toml#L12-L34>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_algorithms-1.0.22/.cargo_vcs_info.json>) | `db98d26a1a90076a7a894262dcb51117eef643c8` | `crates/algorithms` |
| lyon_extra@1.1.0 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L16204-L16237>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_extra-1.1.0/Cargo.toml#L12-L28>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_extra-1.1.0/.cargo_vcs_info.json>) | `56219c95c658d4f39de7b190d98e57d5773ba241` | `crates/extra` |
| lyon_geom@1.0.20 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L16304-L16337>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_geom-1.0.20/Cargo.toml#L12-L34>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_geom-1.0.20/.cargo_vcs_info.json>) | `db98d26a1a90076a7a894262dcb51117eef643c8` | `crates/geom` |
| lyon_path@1.0.19 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L16404-L16437>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_path-1.0.19/Cargo.toml#L12-L28>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/lyon_path-1.0.19/.cargo_vcs_info.json>) | `56219c95c658d4f39de7b190d98e57d5773ba241` | `crates/path` |
| nvml-wrapper-sys@0.8.0 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L18037-L18057>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-sys-0.8.0/Cargo.toml#L12-L34>)；VCS 文件 glob 未找到，bundle 亦无该字段 | `unknown` | `unknown` |
| nvml-wrapper@0.10.0 / MIT OR Apache-2.0 | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L18094-L18118>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/nvml-wrapper-0.10.0/Cargo.toml#L12-L33>)；VCS 文件 glob 未找到，bundle 亦无该字段 | `unknown` | `unknown` |
| rspolib@0.1.2 / MIT | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L21794-L21822>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/rspolib-0.1.2/Cargo.toml#L12-L27>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/rspolib-0.1.2/.cargo_vcs_info.json>) | `8170d99ebad29d894712ccb3dc6d0be2198d3055` | `rust` |
| systemstat@0.2.8 / Unlicense | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L25909-L25937>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/systemstat-0.2.8/Cargo.toml#L12-L31>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/systemstat-0.2.8/.cargo_vcs_info.json>) | `71db5816f7668b706a79a7616914f52d2b9b26cd` | `""`（仓库根） |
| taffy@0.15.1 / MIT | [记录](<../native-prototype/.runtime/rust-license-final-20261212-1350-b79c/bundle/SOURCES.json#L25977-L26009>) | [Cargo.toml](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/taffy-0.15.1/Cargo.toml#L12-L45>) / [VCS](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/taffy-0.15.1/.cargo_vcs_info.json>) | `0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a` | `""`（仓库根） |

## 3. 官方正文候选、实际读取、归属与未确认项

### 3.1 AccessKit 四项

共同官方仓库：[AccessKit/accesskit](https://github.com/AccessKit/accesskit)。本节所有远程证据均固定 commit `f3026222559c7f5f46d8f25cb7404de68eb149f0`。

共同候选（均已实际 HTTP 200 读取）：

- [LICENSE-MIT 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT)：有 MIT 授权、保留 notice 条件与免责声明；**文件本身没有具体 copyright 行**。
- [LICENSE-APACHE 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-APACHE)：Apache 2.0 第 1–9 条，止于 END OF TERMS AND CONDITIONS；没有附录及具体版权归属行，不据此伪造归属。
- [根 Cargo.toml](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/Cargo.toml)：成员明确包含下面四个路径，`[workspace.package] license = "MIT OR Apache-2.0"`、`authors = ["The AccessKit contributors"]`。

| 精确 crate | 同 commit 包含 / 许可适用证据（均 HTTP 200） | 正文候选 / 实际读取 | 版权归属证据与未确认项 |
|---|---|---|---|
| accesskit@0.25.2 | [crate manifest](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/Cargo.toml)明确 name/version、`license.workspace = true`；根成员含 accesskit，继承链已建立 | 上述 MIT / Apache 均成功；另有下述 Chromium 正文 | 本地 [lib.rs:1–9](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit-0.25.2/src/lib.rs#L1-L9>)：2021 The AccessKit Authors；2018 The Chromium Authors，且明确要求 LICENSE.chromium。[geometry.rs:1–10](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit-0.25.2/src/geometry.rs#L1-L10>)：2023 The AccessKit Authors；2018 The kurbo Authors。所有文件/衍生部分的归属穷尽性仍 unknown；不能只选 MIT 就忽略 Chromium |
| accesskit_consumer@0.39.2 | [crate manifest](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/Cargo.toml)精确版本、`license.workspace = true`；根成员含 accesskit_consumer | 上述 MIT / Apache 均成功 | 本地 [lib.rs:1–4](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_consumer-0.39.2/src/lib.rs#L1-L4>)：2021 The AccessKit Authors，明确指向两份许可文件。完整归属清单 unknown；OR 未选择 |
| accesskit_windows@0.35.2 | [crate manifest](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/Cargo.toml)精确版本、`license.workspace = true`；根成员含 adapters/windows | 上述 MIT / Apache 均成功 | 本地 [lib.rs:1–4](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_windows-0.35.2/src/lib.rs#L1-L4>)：2021 The AccessKit Authors，明确指向两份许可文件。完整归属清单 unknown；OR 未选择 |
| accesskit_winit@0.34.2 | [crate manifest](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/Cargo.toml)精确版本、直接 `license = "Apache-2.0"`；不是双许可继承。[同 commit lib.rs](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/src/lib.rs)header 明确指向 LICENSE-APACHE | 仅上述 Apache 是此 crate 的声明候选；成功。MIT 不能借用给 winit | header：2022 The AccessKit Authors；本地 [lib.rs:1–3](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/accesskit_winit-0.34.2/src/lib.rs#L1-L3>)一致。全树其他归属仍 unknown |

accesskit 额外正文：[同 commit LICENSE.chromium](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE.chromium) **HTTP 200、已读**：BSD 风格三条件文本，`Copyright 2015 The Chromium Authors. All rights reserved.`；源码 header 的 2018 与该正文的 2015 均保留，不能擅自统一年份。它是额外嵌入归属材料，不能以 manifest 的 MIT OR Apache 声明覆盖。

### 3.2 clipboard-win@5.4.3

- 官方仓库：[DoumanAsh/clipboard-win](https://github.com/DoumanAsh/clipboard-win)。固定 commit `ed27008ae5d1f10cfbb266de039f0fb35fd05a56`。
- 官方正文候选：[LICENSE](https://raw.githubusercontent.com/DoumanAsh/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/LICENSE)，**HTTP 200、已读**，Boost Software License 1.0，含授权、notice/object-code 条件及免责声明。
- 同 commit [根 Cargo.toml](https://raw.githubusercontent.com/DoumanAsh/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/Cargo.toml) **HTTP 200**：name/version 5.4.3、BSL-1.0；crate 在仓库根，不需推断上级 workspace 继承。`include` 仅列 Rust 源、manifest、README，是正文未包含的线索，不等于已经核验发布包的完整打包过程。
- 归属：manifest 作者是 `Douman <douman@gmx.se>`，**作者字段不等于版权证明**。正文无具名 copyright；本地 Rust 文件按 `Copyright` 或 `copyright` 检索无命中。具体版权归属及完整嵌入 notice 保持 `unknown`。

### 3.3 gl_generator@0.14.0 与 khronos_api@3.1.0

官方仓库：[brendanzab/gl-rs](https://github.com/brendanzab/gl-rs/)。两项不能混用 commit。

| 精确 crate | 固定 commit 官方正文候选 / 实际读取 | 同 commit crate 证据 / 归属 | 未确认项 |
|---|---|---|---|
| gl_generator@0.14.0 | [根 LICENSE](https://raw.githubusercontent.com/brendanzab/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/LICENSE)，HTTP 200；Apache 2.0 第 1–9 条和附录，附录为 `[yyyy] [name of copyright owner]` 占位，不能当归属 | [gl_generator/Cargo.toml](https://raw.githubusercontent.com/brendanzab/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/Cargo.toml) HTTP 200，0.14.0 / Apache-2.0；[lib.rs](https://raw.githubusercontent.com/brendanzab/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/lib.rs) HTTP 200：`Copyright 2015 Brendan Zabarauskas and the gl-rs developers`、明确 Apache 2.0。对应本地 [header](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gl_generator-0.14.0/lib.rs#L1-L13>)已读 | `path_in_vcs` 原字段缺失但远程目录已定位；该 header 引用 Apache 官方 URL 而非根 LICENSE；根文件对完整 crate 的继承关系仍 `unknown`，只确认明确的 Apache 授权与正文候选；未穷尽源码 headers |
| khronos_api@3.1.0 | [根 LICENSE](https://raw.githubusercontent.com/brendanzab/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/LICENSE)，HTTP 200；同样有全文与占位附录 | [khronos_api/Cargo.toml](https://raw.githubusercontent.com/brendanzab/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/khronos_api/Cargo.toml) HTTP 200，3.1.0 / Apache-2.0；[src/lib.rs](https://raw.githubusercontent.com/brendanzab/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/khronos_api/src/lib.rs)重试后 HTTP 200：同上 2015 归属与 Apache 授权 | 根文件完整继承关系 `unknown`；XML/IDL 等第三方输入不能仅用 Rust 包声明概括；全体子模块 commit、headers/notice、生成输出义务未穷尽核对 |

khronos_api 本地 [api/xml/gl.xml:1–24](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/khronos_api-3.1.0/api/xml/gl.xml#L1-L24>)已读：`Copyright (c) 2013-2018 The Khronos Group Inc.` 与 Apache 2.0 notice。官方同 commit Rust 源显式 `include_bytes!` 引入 OpenGL、EGL、ANGLE、WebGL 文件；这里只取样验证 gl.xml，不声称其他所有输入归属均已审阅。

### 3.4 Lyon 四项

官方仓库：[nical/lyon](https://github.com/nical/lyon)。分两组 commit，均不得借另一组替代。

| 精确 crate | 官方正文候选（均已 HTTP 200 读取） | 同 commit 精确 crate 证据（HTTP 200） | 版权归属与未确认项 |
|---|---|---|---|
| lyon_algorithms@1.0.22 | [MIT](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT) / [Apache notice](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-APACHE) | [crates/algorithms/Cargo.toml](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/crates/algorithms/Cargo.toml)：1.0.22、`workspace = "../.."`、直接 MIT OR Apache | MIT：2013 Nicolas Silva；Apache notice：2016 Nicolas Silva。根许可继承仍 `unknown`，见下；OR 未选择 |
| lyon_geom@1.0.20 | [MIT](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT) / [Apache notice](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-APACHE) | [crates/geom/Cargo.toml](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/crates/geom/Cargo.toml)：1.0.20、相同 workspace 指向、直接 MIT OR Apache | 同上正文中的 2013 / 2016 Nicolas Silva；适用范围与完整归属 `unknown`，OR 未选择 |
| lyon_extra@1.1.0 | [MIT](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT) / [Apache notice](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-APACHE) | [crates/extra/Cargo.toml](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/crates/extra/Cargo.toml)：1.1.0、相同 workspace 指向、直接 MIT OR Apache | 同上正文中的 2013 / 2016 Nicolas Silva；适用范围与完整归属 `unknown`，OR 未选择 |
| lyon_path@1.0.19 | [MIT](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT) / [Apache notice](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-APACHE) | [crates/path/Cargo.toml](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/crates/path/Cargo.toml)：1.0.19、相同 workspace 指向、直接 MIT OR Apache | 同上正文中的 2013 / 2016 Nicolas Silva；适用范围与完整归属 `unknown`，OR 未选择 |

包含关系有证据：两份同 commit 根 manifest [db98d26…](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/Cargo.toml)、[56219c95…](https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/Cargo.toml)均 HTTP 200（后者首次连接失败、重试成功），members 包含 `crates/algorithms`、`crates/geom`、`crates/extra`、`crates/path`。但根没有 `[workspace.package].license`，子 crate 也不是 `license.workspace = true`。

[db98d26… 根 README](https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/README.md) HTTP 200，License 段链接根 MIT / Apache 文件并另提 MPL 2.0；不能把这段泛项目说明强制当作四个精确 crate 的额外许可选项。子 crate 的显式 MIT OR Apache 声明、workspace 成员身份与同仓库根文件共同构成候选线索，**本轮未取得明确逐 crate 根正文继承证据，保持 unknown**。此外两组 LICENSE-APACHE 都只是版权 + 标准短 notice + Apache 官方 URL，没有第 1–9 条，不能称“完整 Apache 正文已找到”。

### 3.5 NVML 两项

官方仓库（manifest 声明）：[Cldfire/nvml-wrapper](https://github.com/Cldfire/nvml-wrapper)。未读取浮动分支/tag 正文，不猜测发布 commit。

| 精确 crate | VCS / 正文候选 URL / 实际读取 | 版权归属 | 未确认项 |
|---|---|---|---|
| nvml-wrapper-sys@0.8.0 | `commit=unknown`、`path_in_vcs=unknown`、精确官方正文 URL=`unknown`；**未读取官方正文** | 本地 manifest `authors=["Cldfire"]`，仅作者线索；正文归属 unknown；本地 `Copyright` 或 `copyright` 检索无命中 | 缺发布 commit 绑定、根/子 crate 路径与许可继承、MIT/Apache 正文、生成 NVML bindings 对 NVIDIA 输入的归属/条件 |
| nvml-wrapper@0.10.0 | `commit=unknown`、`path_in_vcs=unknown`、精确官方正文 URL=`unknown`；**未读取官方正文** | 本地 manifest 同为 Cldfire；仅作者线索，版权 unknown；检索无命中 | 缺发布 commit 绑定、正文/继承与完整归属；依赖 nvml-wrapper-sys 0.8.0 不证明两者同一发布 commit |

精确源包入口已存在于 bundle：[sys 0.8.0](https://crates.io/api/v1/crates/nvml-wrapper-sys/0.8.0/download)、[wrapper 0.10.0](https://crates.io/api/v1/crates/nvml-wrapper/0.10.0/download)。**两链接未访问、未下载**，也不是许可正文链接。下一步需取得与该精确发布包可验证绑定的 commit；本任务不从同仓库当前文本、别版本或通用模板补洞。

### 3.6 rspolib@0.1.2

- 官方仓库：[mondeja/rspolib](https://github.com/mondeja/rspolib)。commit `8170d99ebad29d894712ccb3dc6d0be2198d3055`。
- 官方正文候选：[根 LICENSE](https://raw.githubusercontent.com/mondeja/rspolib/8170d99ebad29d894712ccb3dc6d0be2198d3055/LICENSE)，**HTTP 200、已读**，完整 MIT 授权/保留 notice/免责声明；`Copyright (c) 2023-2025 Álvaro Mondéjar Rubio`。
- [同 commit rust/Cargo.toml](https://raw.githubusercontent.com/mondeja/rspolib/8170d99ebad29d894712ccb3dc6d0be2198d3055/rust/Cargo.toml) HTTP 200：rspolib 0.1.2、直接 MIT；`readme = "../README.md"`。[根 Cargo.toml](https://raw.githubusercontent.com/mondeja/rspolib/8170d99ebad29d894712ccb3dc6d0be2198d3055/Cargo.toml) HTTP 200：members 包含 rust、rust/testing、python。
- **根正文继承仍 unknown**：成员存在及 MIT 声明已证明，但没有 `license.workspace = true`、license-file 指向根文件或其他明确逐 crate 继承语句。版权是候选根正文里的归属，不冒称已穷尽该 crate。
- [同 commit README](https://raw.githubusercontent.com/mondeja/rspolib/8170d99ebad29d894712ccb3dc6d0be2198d3055/README.md) HTTP 200 自述 `Port to Rust of the Python library polib`；移植代码的原始版权/许可保留情况本轮未穷尽审阅，保持 unknown。

### 3.7 systemstat@0.2.8：本地正文实际存在

- 官方仓库：[valpackett/systemstat](https://github.com/valpackett/systemstat)。commit `71db5816f7668b706a79a7616914f52d2b9b26cd`，crate 位于仓库根。
- **本地 [UNLICENSE:1–24](<D:/DevTools/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/systemstat-0.2.8/UNLICENSE#L1-L24>)：glob 找到，read 已读取完整 24 行。**正文含公有领域奉献、任意使用/分发授权与免责声明，不是空文件或单独作者列表。
- 官方固定 commit [UNLICENSE](https://raw.githubusercontent.com/valpackett/systemstat/71db5816f7668b706a79a7616914f52d2b9b26cd/UNLICENSE) **HTTP 200、已读**，与本地可见文字一致；本轮没有声称做过原始 bytes/hash 等价校验。
- [同 commit Cargo.toml](https://raw.githubusercontent.com/valpackett/systemstat/71db5816f7668b706a79a7616914f52d2b9b26cd/Cargo.toml) HTTP 200：systemstat 0.2.8、Unlicense、作者 Val Packett。无上级继承问题。
- 归属：manifest 是 `Val Packett <val@packett.cool>` 作者线索；UNLICENSE 以 `the author or authors` 泛称并作奉献，没有具名 copyright。具体完整作者/贡献与嵌入部分仍 unknown。
- 本次结论只纠正“没有候选”与“本地没有正文”的区别；仍以原 bundle 的 16 项作追溯范围，不在本文改成新库存计数。

### 3.8 taffy@0.15.1

- 官方仓库：[DioxusLabs/taffy](https://github.com/DioxusLabs/taffy)。commit `0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a`，crate 位于仓库根。
- 官方正文候选：[LICENSE](https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE)，**HTTP 200、已读**；完整 MIT 授权/保留 notice/免责声明。
- 原文归属两行必须同时保留：`Copyright (c) 2018 Visly Inc.`；`Copyright (c) 2026 Taffy Authors`。不能只保留当前作者。
- [同 commit 根 Cargo.toml](https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/Cargo.toml) HTTP 200：taffy 0.15.1、MIT；作者 Alice Cecile、Johnathan Kelley、Nico Burns。包 include 列表未列 LICENSE，是未打包正文的线索；仍未核验完整发布包与本地源树等价。
- 无上级 workspace 继承推断；具体历史衍生代码及所有第三方 headers/notice 是否都由这两行覆盖仍 unknown。

## 4. 实际操作与继续审阅条件

1. 本地文件使用 read / grep / glob；不修改 Cargo registry、不跨版本复制、不触发下载源包。网络仅使用只读 web_fetch 获取上述固定 commit 原文。没有运行脚本、产品、测试、构建或安装。
2. 两次临时网络错误均明确处理：Lyon `56219c95…/Cargo.toml`、khronos_api `f150967…/khronos_api/src/lib.rs` 首次 `TypeError: fetch failed`，随后同 URL HTTP 200；这是临时传输失败，不记录为 404 或永久不存在。
3. 仍需独立审阅：根正文对 Lyon / gl-rs / rspolib 的准确适用范围；NVML 两项发布 commit 绑定；AccessKit Chromium/kurbo、khronos_api 全部 XML/IDL、rspolib 移植来源及其余源码 notices；每项 OR 选择与打包义务。
4. 所有成功读取的 URL 都只是来源追溯材料。取得候选不代表已经复制到发行物；本文不授权改缓存、收集器或 choices，也不消除既有库存与整体发行门禁。

## 5. 后续 NVML 来源绑定更新（15:00）

NVML 的原有历史表格继续如实记录当时尚未知的状态。后续独立报告 [NVML-SOURCE-BINDING.md](<NVML-SOURCE-BINDING.md>) 将 nvml-wrapper 0.10.0 与 nvml-wrapper-sys 0.8.0 的可信来源定位到同一固定 commit `940354559b6131b23734a97050c929483c9b4ad0`，并读取两份精确 manifest 和 MIT/Apache 候选正文；GitHub Release API 返回 404，没有伪称存在 Release 对象。root 后续还核对本地两个 `.crate` SHA-256 与当前 [Cargo.lock:2942–2960](<../native-prototype/Cargo.lock#L2942-L2960>) checksum 一致。

这不是远端 crate 包与 commit 全树/bytes 等价证明，也未复现发布构建。sys manifest 排除 `nvml.h`；固定 commit 的头部含 NVIDIA 1993–2023 notice，生成输入绑定、生成输出义务和根许可适用范围仍须独立审阅。因此本节的“来源缺失”仅对当时快照有效；NVML 当时有来源候选材料但尚未进入 supplement，不能把 9 项缺正文统计减一。

## 后续隔离材料更新（2026-12-13）

截至新快照，[NVML / rspolib 固定来源报告](<RUST-NVML-RSPOLIB-MATERIALS.md>)与 [RUST-REVIEW-NVML-RSPOLIB.json](<../native-prototype/licenses/review-inputs/RUST-REVIEW-NVML-RSPOLIB.json>)已登记 `nvml-wrapper@0.10.0`、`nvml-wrapper-sys@0.8.0`、`rspolib@0.1.2` 的精确 package ID、lock checksum、manifest hash、commit、原始正文候选与来源证据。旧表保持历史，不反写。

三项缺正文线索已不再显示为 `license-body-missing`，但都仍保留 `external-license-review-required` 与 `external-material-applicability-attribution-review-required`；NVML sys 根正文/生成输出与 NVIDIA notices、rspolib 的 Polib 移植和 Django fixture 都需要进一步人工审阅。新库存为 97 blocker / 73 components，发行继续 blocked。取得并哈希绑定材料不构成法律适用结论或自动 OR 选择。
