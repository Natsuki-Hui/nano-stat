# OpenGL / Lyon 固定上游材料与嵌入归属审阅

日期：2026-12-13（北京时间）。基准提交：`1df59504f88af94c56151629ffe2cc30e8a826fd`。本轮只保存与核验许可来源材料，不改依赖、OR 选择、收集器、现有 supplement、产品源码或发行门禁；未执行产品、硬件采集、GUI、游戏或安装。

**来源报告初始结论（本地检查点 73207f4）：** 六个精确 crate 的候选正文已保存，但整包适用范围、嵌入/移植代码义务与实际生成输出尚未闭环。当时材料未接入许可库存。

**后续库存增量（同日）：** 已通过新隔离 [RUST-REVIEW-SUPPLEMENT.json](<../native-prototype/licenses/review-inputs/RUST-REVIEW-SUPPLEMENT.json>) 把六包明确列出的 41 条按包引用（33 个路径去重原文）加入新 bundle；原有六包的 25 条引用只加 `upstream-rust/` 前缀。详情见 [RUST-LICENSE-BASELINE.md 第 12 节](<RUST-LICENSE-BASELINE.md#L343>)。这没有认证十份不同 commit 的子模块原文、Git tree API 响应、整包适用性、实际生成/链接内容或法律义务；许可库存现为 **3 缺正文候选 / 94 条阻塞 / 73 个组件**，发行仍 blocked。

## 1. 保存范围与核验结果

材料位于独立目录，避免改写先前六项上游材料及历史库存：

- [来源身份](<../native-prototype/licenses/upstream-rust-gl-lyon/SOURCES.json>)：六个精确 package ID、声明、锁 checksum、本地 manifest/VCS/源文件哈希、固定上游 commit；`selected_license=null`，状态为 review-only / blocked。
- 原始收据：[首批 24 文件](<../native-prototype/licenses/upstream-rust-gl-lyon/DOWNLOADS.json>)、[三份几何源码](<../native-prototype/licenses/upstream-rust-gl-lyon/ADDITIONAL-DOWNLOADS.json>)、[Git tree 及失败记录](<../native-prototype/licenses/upstream-rust-gl-lyon/SUBMODULE-DOWNLOADS.json>)、[子模块后续 11 文件](<../native-prototype/licenses/upstream-rust-gl-lyon/SUBMODULE-CONTINUATION-DOWNLOADS.json>)、[五份生成范围证据](<../native-prototype/licenses/upstream-rust-gl-lyon/SCOPE-DOWNLOADS.json>)。
- [首批完整性快照](<../native-prototype/licenses/upstream-rust-gl-lyon/VERIFICATION.json>)与[最终核验](<../native-prototype/licenses/upstream-rust-gl-lyon/FINAL-VERIFICATION.json>)分别保留，不覆盖旧证据。
- 共 **44 份 HTTP 原始文件 / 3,559,806 bytes**；连收据、身份、核验及字节保全规则共 **53 文件**。角色为 5 license、2 notice、8 notice-evidence、29 evidence；角色只是材料分类，不是许可适用批准。
- 六个缓存 `.crate` 的 SHA-256 与当前锁逐项相符；源包内 **144 个普通文件**逐字节等于本地 registry 对应文件。六份上游精确 manifest 均逐字节等于源包的原始 manifest，且 name/version/license 一致。
- **23 份上游源码/输入**进一步与锁定源包及本地文件逐字节相同，包括六个 lib、三份 geom 来源源码、生成范围源码、README 和八个直接 XML/IDL 输入。外部 ANGLE LICENSE 不在源包中，适用链另依固定 gitlink/header，不冒称与源包内文件相等。
- 未证明整个远端树与发布包等价，也未验签；哈希一致性不能代替原作者授权、完整归属或法律审阅。

所有下载使用 HTTP identity 响应原始 bytes、排他新建、不改换行、不补作者、不替换模板；[局部字节保全规则](<../native-prototype/licenses/upstream-rust-gl-lyon/.gitattributes>)防止 Git 自动转换。外部文本只是未受信任的证据，未执行其中命令或源码。

### 精确版本与固定提交

| package | 声明 | 固定 commit | 源包普通文件数 |
|---|---|---|---:|
| gl_generator 0.14.0 | Apache-2.0 | `ea503e8d5fb6d73c6030e6191ce738cd3bf3433e` | 17 |
| khronos_api 3.1.0 | Apache-2.0 | `f150967b1c44ae888e6676f93f639ebc82771bdc` | 72 |
| lyon_algorithms 1.0.22 | MIT OR Apache-2.0 | `db98d26a1a90076a7a894262dcb51117eef643c8` | 18 |
| lyon_geom 1.0.20 | MIT OR Apache-2.0 | `db98d26a1a90076a7a894262dcb51117eef643c8` | 14 |
| lyon_extra 1.1.0 | MIT OR Apache-2.0 | `56219c95c658d4f39de7b190d98e57d5773ba241` | 9 |
| lyon_path 1.0.19 | MIT OR Apache-2.0 | `56219c95c658d4f39de7b190d98e57d5773ba241` | 14 |

两项 gl-rs 的本地 VCS **没有** `path_in_vcs` 字段；上游精确 manifest/source 路径独立建立，不能把缺字段解释为仓库根。四项 Lyon 的 VCS 路径存在并与相应 crate 目录一致。所有源包 checksum 和本地证据完整哈希见[来源身份](<../native-prototype/licenses/upstream-rust-gl-lyon/SOURCES.json>)。

## 2. gl-rs：Rust 授权不覆盖所有 XML/IDL

两个固定提交的根 LICENSE 均为 Apache 2.0 第 1–9 条及附录；附录的 `[yyyy] [name of copyright owner]` 是模板，不是具名版权。Rust [lib header](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/lib.rs#L1-L13>)有 2015 Brendan Zabarauskas and the gl-rs developers；[registry header](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/registry/mod.rs#L1-L13>)为 2015–2016，不统一篡改年份。

[gl_generator README:4](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/README.md#L4>)和[khronos_api README:4](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/khronos_api/README.md#L4>)的许可徽章显式指向根 LICENSE，是比“同仓库/相同 SPDX”更强的关联线索；但链接目标为浮动 master，不能据此把固定根正文推广成所有嵌入输入的唯一许可。

[khronos_api lib:20–47](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/khronos_api/src/lib.rs#L20-L47>)显式包含八个 XML/IDL 输入，另包含生成的 WebGL extension slice。[构建范围源码:41–54](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/khronos_api/build.rs#L41-L54>)只扫描 extensions 的直接子目录、排除 template、要求直接存在 extension.xml；不会递归把 proposals/rejected/template 全部嵌入。包内文件集合、构建输入和最终链接内容不是同一口径。

### 固定子模块来源链

[原始完整 Git tree](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/git-tree.json>)为 `truncated=false`；结合[原始子模块映射](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/f150967b1c44ae888e6676f93f639ebc82771bdc/.gitmodules>)核对四条 `mode=160000 / type=commit`：

| gl-rs 完整路径 | 外部仓库 | gitlink commit |
|---|---|---|
| khronos_api/api | KhronosGroup/OpenGL-Registry | `85d924a5165e7206f4c73c8c10307658dc2bbe10` |
| khronos_api/api_angle | google/angle | `7403dd2cd3764fe96660fe09892e764e9ae1dbca` |
| khronos_api/api_egl | KhronosGroup/EGL-Registry | `b6b558e7042d67fc7543383bb0e13a075f21d8ab` |
| khronos_api/api_webgl | KhronosGroup/WebGL | `c987f075bfdca44119175c41f547d849c08983a3` |

证据链是根 commit 的 gitlink + 仓库映射 + 外部仓库固定 SHA 原文；不把这些外部文件伪装为 gl-rs 根提交下的普通 blob。Git tree 来自[固定 repository-ID API](https://api.github.com/repositories/7655767/git/trees/f150967b1c44ae888e6676f93f639ebc82771bdc?recursive=1)，而非浮动分支。

### 已保存的额外归属

| 输入 | 已读取/保存的 notice | 边界 |
|---|---|---|
| GL/WGL/GLX XML | 2013–2018 Khronos + Apache notice；三份完整原文均与精确源包相同 | notice 不是 Apache 全文；不能推导所有输入都同许可 |
| EGL XML | [header:4–23](<../native-prototype/licenses/upstream-rust-gl-lyon/submodules/api_egl/b6b558e7042d67fc7543383bb0e13a075f21d8ab/api/egl.xml#L4-L23>)含 2013–2017 Khronos 与完整 Materials MIT-style 授权 | 保留归属/permission notice，不以 Rust Apache 声明覆盖 |
| WebGL 1/2 IDL | 两个完整输入均有 2018 Khronos Materials 授权，例如[WebGL1:6–25](<../native-prototype/licenses/upstream-rust-gl-lyon/submodules/api_webgl/c987f075bfdca44119175c41f547d849c08983a3/specs/latest/1.0/webgl.idl#L6-L25>) | 两个 IDL 的授权不能自动延伸至 extension XML |
| ANGLE 两个 XML | 各 header 指向 BSD-style/LICENSE；[固定 ANGLE LICENSE](<../native-prototype/licenses/upstream-rust-gl-lyon/submodules/api_angle/7403dd2cd3764fe96660fe09892e764e9ae1dbca/LICENSE>)含 2018 ANGLE 归属及 BSD 三条件 | 源码/二进制重现条件与禁止背书条件须保留；不是只补 Apache 即可 |
| WebGL extension XML | [固定 ANGLE_instanced_arrays 样本](<../native-prototype/licenses/upstream-rust-gl-lyon/submodules/api_webgl/c987f075bfdca44119175c41f547d849c08983a3/extensions/ANGLE_instanced_arrays/extension.xml>)有贡献者元数据，未建立其许可授予 | 文件名有 ANGLE 不证明适用 ANGLE BSD；贡献者不等于 copyright/授权，适用仍 unknown |

[生成器 API 选择源码:148–160](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/registry/mod.rs#L148-L160>)显示 ANGLE XML 仅在请求相应扩展前缀时合并；[类型模板输出源码:70–83](<../native-prototype/licenses/upstream-rust-gl-lyon/gl-rs/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/gl_generator/generators/mod.rs#L70-L83>)会把模板文本写入输出。本轮未核对产品实际生成参数/文件及链接后保留字节，**不判定 ANGLE 一定进入或一定不进入产品**，也不以 build dependency 身份自动豁免生成材料义务。

## 3. Lyon：双许可候选与移植来源分开处理

两组固定提交各自保存根 MIT、Apache notice、根 manifest/README 及精确 crate manifest/lib，不跨提交借正文。

- [MIT 原文](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT>)为完整授权及免责声明，归属为 **2013 Nicolas Silva**。
- [Apache 文件](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-APACHE>)仅 **2016 Nicolas Silva + 短 notice + 官方 URL**，不是 Apache 2.0 全文。
- 四个 crate 直接声明 MIT OR Apache；根成员关系成立，但没有继承型 license.workspace 或逐 crate 显式根正文指向的证据，根文件对整 crate 的适用仍待审。根 [README License 段](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/README.md#L99-L109>)提及 MPL，不作为四个精确 crate 的新增选项。本轮不选择 OR。

独立只读审阅找到 geom 的来源线索，完整原文已保存并与精确源包逐字节比对：

1. [cubic:377–379](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/crates/geom/src/cubic_bezier.rs#L377-L379>)指向 Raph Levien、Sedeberg CAGD notes 与 caffeineowl；[cubic:718–719](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/crates/geom/src/cubic_bezier.rs#L718-L719>)明确称代码 derived from Numerical Recipes page 184。
2. [intersections:4–8](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/crates/geom/src/cubic_bezier_intersections.rs#L4-L8>)明确移植自 paper.js，并给出固定 commit `0deddebb2c83ea2a0c848f7c8ba5e22fa7562a4e`。
3. [quadratic:819–825](<../native-prototype/licenses/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/crates/geom/src/quadratic_bezier.rs#L819-L825>)明确采用 Raph Levien 方法、移植自 kurbo，给出固定 commit `d0b956b47f219ba2303b4e2f2d904ea7b946e783`。

这些是必须继续审阅的来源证据，**不是已经判定侵权或必须新增何种义务**。paper.js/kurbo 外仓许可、论文/书籍与实现的关系、移植范围及义务满足状态本轮均保持 unknown；没有把包级双许可声明视为覆盖所有上游来源的证明。

## 4. 失败记录、未做事项与下一关卡

- 首轮 Git tree 下载成功后，本地绑定断言漏写 `khronos_api/` 前缀而失败。失败保留于[首轮收据](<../native-prototype/licenses/upstream-rust-gl-lyon/SUBMODULE-DOWNLOADS.json#L23-L27>)，没有错误归因为网络或上游不存在。修正后复用已保存 tree，不重复请求；后续固定下载完成，全部原始 bytes 与收据相符。
- 53 份材料均通过独立 Git index 检出逐字节比对（`core.autocrlf=true`）。首次检出因额外验证目录使路径超长而失败，保留部分目录；新目录使用单次 `git -c core.longpaths=true` 后全部通过，没有改仓库或全局 Git 设置。当前源材料路径本身可读取，不把验证目录路径过长误报成材料缺失。
- 全量 `git diff --check` 仅报两个原文问题：WebGL extension XML 第 35 行尾空格、WebGL2 IDL 第 603 行末空行；它们与固定上游及源包字节相同，因此保留，不“格式化修复”外部证据。两份自写文档的差异检查通过。
- 本轮仅做新材料完整性核验；没有重新执行 Cargo/Bun/产品测试，不把此前 **205 Rust / 148 Bun**结果计作本轮新测。产品 EXE 的 SHA-256 仍为 `5B1608358F0015A35DA19A599CF58ACC9CD4E041EA4952FA68B70437474001D8`。
- 未改当前 OR choices、SUPPLEMENT 或收集器，未重新生成许可 bundle；[最新库存](<RUST-LICENSE-BASELINE.md#L334>)的 88 条阻塞继续有效。不得仅因候选正文已保存就改成 passed。
- 后续可在严格补充接口中以 exact package/lock/VCS/hash 接入这些材料，保留“外部正文/适用归属待审”阻塞；但应先明确 XML/IDL/生成输出与 Lyon 移植来源的适用范围，不自动选择 OR 或忽略额外义务。
- 真实 UI/游戏/混合 DPI、便携候选验收、AOT 兼容性与完整发行许可仍未完成；没有 ZIP、安装/覆盖日常程序、驱动变更或推送。
