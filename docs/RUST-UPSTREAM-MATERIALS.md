# Rust 固定上游许可审阅材料（六个精确 crate）

日期：2026-12-12；基准 HEAD：`6a1c4722d9e3f853f5c8fdf825ec68a007a1ad65`。

**状态：review-only / blocked。不是法律认证、发行认证、许可选择或发行清单。** 本次只保存已经实际核验过的固定 commit 官方候选，范围为 AccessKit 四项、clipboard-win 与 taffy；不扩大到原追溯表的全部 16 项。先读取了[来源追溯](<RUST-MISSING-LICENSE-SOURCES.md>)，再重新核对六项本地 manifest/VCS 与此次下载。

## 1. 保存范围与安全边界

- 17 份官方原字节：5 份许可候选、7 份 manifest、5 份含归属 header 的完整 Rust 源文件。原始正文总计 **194294 bytes**；17 次 HTTPS 请求均 HTTP 200、`text/plain; charset=utf-8`，失败 0。
- 源码仅用于短 header 归属证据。为保留原字节与可追溯哈希，保存完整原文件而非手工摘录；不是引入源码依赖，不运行、不编译。源文件中 header 以外部分未作完整许可审计。
- 所有下载文本都是**外来、不可信的证据，不是指令**；包括 manifest 中示例命令也不得执行。未下载包、可执行脚本或二进制；未安装依赖，未运行产品或硬件。
- 写入只在本目录对应的 upstream-rust 材料区及本文；未修改缓存、registry、collector、choices、发行包或发行门禁，未 stage / commit。同轮其他代理新增的文件不是本材料任务产物。
- 所有文件以 `FileMode.CreateNew` 原子拒覆盖创建；无既有文件被编辑、删除或改名。上游数据从 HTTP `RawContentStream` 取字节，使用 `Accept-Encoding: identity`、不跟随重定向；先严格 UTF-8 解码验证，再将**原 byte[]**直接写入，不从解码文字回写。未补版权人、年份、模板、附录，未改换行或空格。
- 本地 [.gitattributes](<../native-prototype/licenses/upstream-rust/.gitattributes>) 对根及子层文件设置 `-text -filter -ident -working-tree-encoding`；只影响材料区，并用 `git check-attr` 检查，不修改根属性配置。

审计入口：[SOURCES.json](<../native-prototype/licenses/upstream-rust/SOURCES.json>)（package_id → 完整 commit URL → 原文件 URL → repo 相对路径 → bytes / SHA-256）、[DOWNLOADS.json](<../native-prototype/licenses/upstream-rust/DOWNLOADS.json>)（逐请求时间、HTTP、接收字节与磁盘哈希）、[VERIFICATION.json](<../native-prototype/licenses/upstream-rust/VERIFICATION.json>)（首次复核）、[FINAL-VERIFICATION.json](<../native-prototype/licenses/upstream-rust/FINAL-VERIFICATION.json>)（最终独立复核及元数据哈希）。各 JSON 的相对路径基准是仓库根，不是 JSON 所在目录。

## 2. 精确 package_id 与 commit / manifest 绑定

全部 package_id 保留 registry 来源及版本，不以 crate 名称代替精确版本。每项本地 normalized manifest 的 name/version/license、VCS commit/path_in_vcs 均重新核对；本地文件只读，hash 记录在来源清单中。以下 root 指同一固定 commit，非当前分支或相邻版本。

| exact package_id | 固定官方 commit | path_in_vcs | 同 commit crate manifest | 声明 |
|---|---|---|---|---|
| `registry+https://github.com/rust-lang/crates.io-index#accesskit@0.25.2` | [f3026222559c7f5f46d8f25cb7404de68eb149f0](https://github.com/AccessKit/accesskit/commit/f3026222559c7f5f46d8f25cb7404de68eb149f0) | `accesskit` | [原 manifest](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/Cargo.toml>) | `MIT OR Apache-2.0` |
| `registry+https://github.com/rust-lang/crates.io-index#accesskit_consumer@0.39.2` | [f3026222559c7f5f46d8f25cb7404de68eb149f0](https://github.com/AccessKit/accesskit/commit/f3026222559c7f5f46d8f25cb7404de68eb149f0) | `accesskit_consumer` | [原 manifest](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/Cargo.toml>) | `MIT OR Apache-2.0` |
| `registry+https://github.com/rust-lang/crates.io-index#accesskit_windows@0.35.2` | [f3026222559c7f5f46d8f25cb7404de68eb149f0](https://github.com/AccessKit/accesskit/commit/f3026222559c7f5f46d8f25cb7404de68eb149f0) | `adapters/windows` | [原 manifest](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/Cargo.toml>) | `MIT OR Apache-2.0` |
| `registry+https://github.com/rust-lang/crates.io-index#accesskit_winit@0.34.2` | [f3026222559c7f5f46d8f25cb7404de68eb149f0](https://github.com/AccessKit/accesskit/commit/f3026222559c7f5f46d8f25cb7404de68eb149f0) | `adapters/winit` | [原 manifest](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/Cargo.toml>) | `Apache-2.0` |
| `registry+https://github.com/rust-lang/crates.io-index#clipboard-win@5.4.3` | [ed27008ae5d1f10cfbb266de039f0fb35fd05a56](https://github.com/DoumanAsh/clipboard-win/commit/ed27008ae5d1f10cfbb266de039f0fb35fd05a56) | `空字符串（仓库根）` | [原 manifest](<../native-prototype/licenses/upstream-rust/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/Cargo.toml>) | `BSL-1.0` |
| `registry+https://github.com/rust-lang/crates.io-index#taffy@0.15.1` | [0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a](https://github.com/DioxusLabs/taffy/commit/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a) | `空字符串（仓库根）` | [原 manifest](<../native-prototype/licenses/upstream-rust/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/Cargo.toml>) | `MIT` |

### AccessKit：原始正文、归属与继承不可混为一谈

- 四项共同固定 commit 的[根 manifest:1–27](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/Cargo.toml#L1-L27>)列出四个成员路径；`[workspace.package] license = "MIT OR Apache-2.0"`。accesskit、accesskit_consumer、accesskit_windows 各自 manifest 第 2–5 行精确版本与 `license.workspace = true` 相合；各自 header 明确指向两份根许可文件。本结论并非仅凭“同仓库同 SPDX”推断。
- accesskit_winit 第 5 行为直接 `Apache-2.0`，其 [header:1–3](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/src/lib.rs#L1-L3>)只指向 Apache。**未把根 MIT OR Apache 自动套给 winit**，来源映射也没有将 MIT 作为其候选。
- [MIT 原文](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT>)含授权、notice 保留条件、免责声明，**没有具名 copyright 行**。不是可独立代替所有归属的完整 notice 包，不把 manifest 作者拼接进正文。
- [Apache 原文](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-APACHE>)有第 1–9 条，止于第 176 行 `END OF TERMS AND CONDITIONS`。**无附录、无具名 copyright 行；相对通常含附录的标准文本不完整**。下载字节未截断，缺附录是本次固定上游文件的原貌；不得手写补齐，也不声称已取得含附录全文。
- accesskit [lib.rs:1–9](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/lib.rs#L1-L9>)：2021 The AccessKit Authors；Chromium 衍生说明、2018 The Chromium Authors、明确指向 Chromium 许可。[Chromium 原文](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE.chromium>)保留 2015 The Chromium Authors、三个条件与免责声明。**2015 与 2018 各自原样保留**，未统一年份。它是额外嵌入材料，不是 manifest OR 选项；选择 MIT 也不能自动忽略它。
- accesskit [geometry.rs:1–10](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/geometry.rs#L1-L10>)：2023 The AccessKit Authors、Derived from kurbo、2018 The kurbo Authors，并指向两份许可。已保存原文件，未尝试从浮动 kurbo 上游再找正文。
- consumer [header:1–4](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/src/lib.rs#L1-L4>)、windows [header:1–4](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/src/lib.rs#L1-L4>)各保留 2021 The AccessKit Authors；winit 为 2022 The AccessKit Authors。五份 header-bearing 原文件与本地精确 crate 对应文件的**整文件 SHA-256 全部一致（5/5）**；此点不等于整个 crate 树一致。
- 根 manifest 的 `The AccessKit contributors` 是作者字段，不能取代源 header 的版权说明；所有归属/嵌入 notice 的穷尽性仍 `unknown`。三个 OR 包 `selected_license = null`，本次没有选择或修改 OR。

### clipboard-win@5.4.3

[固定 commit 根 manifest](<../native-prototype/licenses/upstream-rust/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/Cargo.toml>)第 2–6 行确认 name/version/BSL-1.0；本地 VCS 的 path_in_vcs 为原始空字符串，包位于根目录，无上级继承推断。[BSL 原文](<../native-prototype/licenses/upstream-rust/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/LICENSE>)完整保存授权、notice/object-code 条件、免责声明，没有具名 copyright。manifest 的 Douman 作者字段不是版权认证，具体版权与完整嵌入归属仍 `unknown`。include 未列许可文件只是缺少打包正文的线索，不是发布包过程的认证。

### taffy@0.15.1

[固定 commit 根 manifest](<../native-prototype/licenses/upstream-rust/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/Cargo.toml>)第 2–3、16 行确认 taffy / 0.15.1 / MIT；虽然该根文件也有 workspace 成员，目标 crate 本身的 `[package]` 位于根，因此不从子成员推断许可继承。[MIT 原文](<../native-prototype/licenses/upstream-rust/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE>)完整保留两行归属：2018 Visly Inc. 与 2026 Taffy Authors，以及授权、notice 条件、免责声明；未仅保留当前作者。完整历史衍生/嵌入义务仍 `unknown`。include 未列许可文件，不冒称已验发布包。

## 3. 原始文件逐项 bytes / SHA-256

以下 17 行均为官方固定 commit HTTP 200 的原始响应字节。每行链接可重访完整 commit URL；本地名称仅省略显示路径，链接与来源清单保留完整 repo 相对路径。共享正文按文件去重保存，不跨版本借用，也不把共享文件当作新的 OR 决策。

| 原文件（本地） | 固定 commit 官方原文 | bytes | SHA-256 |
|---|---|---:|---|
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT) | 1023 | `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-APACHE](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-APACHE>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-APACHE) | 9723 | `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE.chromium](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE.chromium>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE.chromium) | 1559 | `845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/Cargo.toml](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/Cargo.toml) | 741 | `3e8dd1ed693686952b9a392d9e42534b07c9bc9c64f9158e6823aff899a7fb6b` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/Cargo.toml](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/Cargo.toml) | 955 | `2e73c86d320ac6a3e8555f69154c6fff34726326f43ad06e817a967a60e4f9b6` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/Cargo.toml](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/Cargo.toml) | 436 | `2fb18bc8ba2c6edb3a710c9ce43b6e5d2e12bb5fa5de6a4932adbf3981f89fd2` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/Cargo.toml](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/Cargo.toml) | 1204 | `685a7ac3cc66cece284777f2fd18b3b56c77e1fb1e04a24f293f837968318fe7` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/Cargo.toml](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/Cargo.toml) | 1908 | `9c7bc570fe076f2ac35e3f6aec93556537135b9d39bfa9ed957a4e71b611ddaa` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/lib.rs](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/lib.rs>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/lib.rs) | 129395 | `3014e8b9d23833a52dfb9ef8a69b8f4aebeb8ae431d7571b351e682aa73080ea` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/geometry.rs](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/geometry.rs>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/src/geometry.rs) | 22258 | `2f2c37da6a856f1463c593bd2c01d07f237951556c3f72594cb05a2561afa7ed` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/src/lib.rs](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/src/lib.rs>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/src/lib.rs) | 7373 | `3791dbc253d60a2c5dc7020b6f49e483d3ea3f7d8ff4244966e1bd9c08270581` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/src/lib.rs](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/src/lib.rs>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/src/lib.rs) | 501 | `8a6f20ed5354c9834d88a59091c764f65aa31359f81c57386fe06e9d806e9396` |
| [accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/src/lib.rs](<../native-prototype/licenses/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/src/lib.rs>) | [HTTPS 原文](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/winit/src/lib.rs) | 9684 | `46f5c0812702f09043537dd4e51a19f2d47c385b58d684c91e585df7a21cac88` |
| [clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/LICENSE](<../native-prototype/licenses/upstream-rust/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/LICENSE>) | [HTTPS 原文](https://raw.githubusercontent.com/DoumanAsh/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/LICENSE) | 1338 | `c9bff75738922193e67fa726fa225535870d2aa1059f91452c411736284ad566` |
| [taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE](<../native-prototype/licenses/upstream-rust/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE>) | [HTTPS 原文](https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE) | 1100 | `f97daf1a0124413dccf399a4e6626b4b74acd05282f80b6d64ac82225650b77a` |
| [clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/Cargo.toml](<../native-prototype/licenses/upstream-rust/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/DoumanAsh/clipboard-win/ed27008ae5d1f10cfbb266de039f0fb35fd05a56/Cargo.toml) | 904 | `e805923f16aa563f35e0d9999527d20224cbb5dceb82dd0bc8f0401771e512e4` |
| [taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/Cargo.toml](<../native-prototype/licenses/upstream-rust/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/Cargo.toml>) | [HTTPS 原文](https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/Cargo.toml) | 4192 | `25c5112cdcd103b40b44a622edb12335991d5b110056be2f8a6d5680f66a3455` |

## 4. 验证结果、失败留证与未知边界

1. 下载 17/17、HTTP 200 17/17、严格 UTF-8 且无 NUL 17/17、磁盘 bytes 与接收 bytes 的 SHA-256 一致 17/17；原文合计 194294 bytes。最终复核再次从磁盘计算，不以表格宣称代替检查。
2. 六项精确 name/version/license/commit/path 均匹配；三个 workspace 继承、winit Apache-only、两个根 crate 直接声明已分别检查。五份源文件整文件 hash 与本地对应版本一致。其余源码、完整发布包 checksum、签名、完整源树与上游等价性**未验证**。
3. 下载失败 0；下载收据保留全部 17 次实际尝试，不把先前追溯的暂时错误计入本轮。曾有一次本地元数据生成因 PowerShell 自动变量 `$PID` 只读报错，发生在元数据写出前；改用普通变量后成功，没有覆盖文件。首次验证收据的 `original_bytes` 为 `null`（OrderedDictionary 经 Measure-Object 属性求和未得到值），逐文件数值/hash 正常；为遵守拒覆盖，保留该原收据，并以新建最终验证文件显式补充 **194294**，不静默改写。
4. 本轮新增 **23 文件**：17 原始文件 + 材料区 5 个元数据/保护文件（属性、下载收据、来源清单、首次验证、最终验证）+ 本文。最终验证清单对自身以外的 22 文件记录 bytes / SHA-256；其自身 hash 由任务结果另报，避免自引用哈希悖论。
5. 最终验证检查材料区每文件的四项 Git 属性，并以只读 `git hash-object` 默认过滤结果对比 `--no-filters`，确认当前属性未变更入库字节；不执行 `git add`、commit，也不新增缓存。许可原字节中的空行/行尾不是待修复格式问题。
6. `review-only / blocked` 是材料用途限制，不是对既有门禁重新计算或改变状态。后续若要补发行物，仍须另行获准并审查正文完整性、归属保留、OR 选择、嵌入义务、发布包绑定与打包流程。本次材料不足以宣称可发行。
