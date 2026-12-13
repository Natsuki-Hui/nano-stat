# NVML / rspolib 固定来源材料与隔离许可输入

日期：2026-12-13。此文档记录固定上游原文副本、精确 Cargo 归档对照与当前隔离 review input。**不是法律意见、完整第三方源码审计或发行放行。**没有选择任何 `OR` 分支，没有改 Cargo 缓存、原生 `files`/mechanical `choices`、产品源码或旧 bundle；未运行材料中的脚本、产品、桥、GPU 硬件或安装操作。

来源文件在 [`native-prototype/licenses/upstream-rust-nvml-rspolib/`](<../native-prototype/licenses/upstream-rust-nvml-rspolib/README.md>)。原始响应收据与身份在 `DOWNLOADS.json`、`ADDITIONAL-DOWNLOADS.json`、`SOURCES.json`；新 review 清单为 [`RUST-REVIEW-NVML-RSPOLIB.json`](<../native-prototype/licenses/review-inputs/RUST-REVIEW-NVML-RSPOLIB.json>)。全部新增材料为只读审阅用途，不是产品运行资源。

## 1. 三个精确 Cargo 包与源包绑定

固定版本及来源：

| package | 上游 commit / crate 路径 | Cargo.lock 与缓存 `.crate` SHA-256 | `.crate` bytes / regular members | 归档成员与本地 registry 解压树 |
|---|---|---|---:|---|
| `nvml-wrapper@0.10.0` | `940354559b6131b23734a97050c929483c9b4ad0` / `nvml-wrapper` | `0c9bff0aa1d48904a1385ea2a8b97576fbdcbc9a3cfccd0d31fe978e1c4038c5` | 77,841 / 38 | 逐普通成员相同 |
| `nvml-wrapper-sys@0.8.0` | `940354559b6131b23734a97050c929483c9b4ad0` / `nvml-wrapper-sys` | `698d45156f28781a4e79652b6ebe2eaa0589057d588d3aec1333f6466f13fcb5` | 37,707 / 7 | 逐普通成员相同 |
| `rspolib@0.1.2` | `8170d99ebad29d894712ccb3dc6d0be2198d3055` / `rust` | `4fda9a7796aff63a7b1b39ccc93fffaaf65e20042984b4843041a49ca4677535` | 54,704 / 68 | 逐普通成员相同 |

总计读取三个精确 `.crate` 的 **113 个普通归档成员**，对路径、类型、大小作约束后从归档流读取到内存逐字节比对对应 registry 解压树；未将成员解压到文件系统。每个 `.crate` SHA-256 与当前 [`Cargo.lock`](<../native-prototype/Cargo.lock>) package checksum 匹配。这证明缓存包符合当前 lock checksum，并且当前 registry 展开树与该本地归档相同；**不证明上游 Git commit 的完整 tree 与 crates.io 归档逐字节相同，也不证明该 checksum 的远端来源或发布签名。**

三个归档内均未见以 `LICENSE`、`LICENCE`、`COPYING` 或 `UNLICENSE` 开头的许可正文文件名。固定上游候选正文被作为外部审阅材料隔离提供，不伪装成 crate 原始成员。

### NVML 原始 manifest 的换行差异

两份 NVML `Cargo.toml.orig` 与各自固定 commit 的 manifest：TOML 解析结果相同，CRLF 转 LF 后字节相同；**原始字节并不相同**。`.crate` 内 NVML manifest 为 CRLF，而固定 raw GitHub 文件为 LF。rspolib 的 `Cargo.toml.orig` 与固定 crate manifest 原始字节相同。上述口径和双方 hashes 在隔离 [`SOURCES.json`](<../native-prototype/licenses/upstream-rust-nvml-rspolib/SOURCES.json>) 中逐包记录，未把规范化比较误写为原字节相等。

固定上游主依据：[NVML 根 MIT](https://raw.githubusercontent.com/rust-nvml/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/LICENSE-MIT)、[NVML 根 Apache](https://raw.githubusercontent.com/rust-nvml/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/LICENSE-APACHE)、[NVIDIA header](https://raw.githubusercontent.com/rust-nvml/nvml-wrapper/940354559b6131b23734a97050c929483c9b4ad0/nvml-wrapper-sys/nvml.h)、[rspolib 根 MIT](https://raw.githubusercontent.com/mondeja/rspolib/8170d99ebad29d894712ccb3dc6d0be2198d3055/LICENSE)、[rspolib Django 标记 fixture](https://raw.githubusercontent.com/mondeja/rspolib/8170d99ebad29d894712ccb3dc6d0be2198d3055/rust/tests-data/all.po)。这里只作固定来源引用，原文 bytes/hash 与下载记录在上述材料收据中。

## 2. NVML：固定来源候选与未决来源义务

固定 repository identity 为 `rust-nvml/nvml-wrapper`，完整 commit `940354559b6131b23734a97050c929483c9b4ad0`（历史仓库名及 tag/API 细节见 [`NVML-SOURCE-BINDING.md`](<NVML-SOURCE-BINDING.md>)）。固定根 `LICENSE-MIT` 与 `LICENSE-APACHE` 已原字节保存；前者归属 `Copyright (c) 2017 Jarek Samic`，后者完整 Apache-2.0 正文包含占位版权附录，不能用模板填造作者。固定根 README 对双许可及 crate inclusion 有声明，足以作为 `nvml-wrapper` 正文候选证据；**没有据此作 OR 选择。**

`nvml-wrapper-sys@0.8.0` manifest 直接声明 `MIT OR Apache-2.0`，但其 README 的相对链接是 `LICENSE-MIT` / `LICENSE-APACHE`，而固定 tree 中许可正文只在仓库根。其根正文对 sys 所有内容的适用范围仍需审阅，不能修补断链后声称适用已定。

新读取的固定来源补强：

- sys `CHANGELOG.md` 记录 0.8.0 于 2024-02-10 发布、使用 NVML 12.2 header 与 bindgen 0.68.1；binding 文件标明 bindgen 0.68.1 与 NVML API 常量 12。旧 README 中 “NVML 11” 不是该版本生成输入的可靠证明。
- 固定 `nvml.h` 为 540,550 bytes。文件头含 NVIDIA Corporation 1993–2023 版权、使用授权/免责声明与美国政府最终用户 notice，并要求用户文档和内部代码注释保留指定 notice。此文件被 sys manifest 的 `exclude` 排除，但生成脚本及 binding 关系显示它是来源输入；当前未复现生成过程，也未把 header 与 NVIDIA 官方 SDK 原件独立绑定。
- wrapper `src/lib.rs` 明确其部分结构/成员文档，尤其错误说明，复制自 NVIDIA 文档并建议参考 CUDA toolkit header。因此来源复核不能只看 sys 的生成绑定；被复制文档的具体覆盖、许可和通知义务仍未裁定。
- 收据保存根 MIT/Apache、workspace 与精确 crate manifests、README、wrapper/sys 核心代码、CHANGELOG、bindings、生成脚本及完整 header。没有执行 `.sh`、bindgen 或生成流程。

## 3. rspolib：MIT 正文强关联，但移植源仍待审

registry `.cargo_vcs_info.json` 记录精确 commit `8170d99ebad29d894712ccb3dc6d0be2198d3055` 与 `path_in_vcs=rust`；crate manifest 直接声明 `license = "MIT"`、`readme = "../README.md"`。固定根 README 明示这是 Python `polib` 的 Rust 移植；固定 `rust/src/lib.rs` 也说明该移植并指向 polib 仓库。固定根 `LICENSE` 为完整 MIT，版权行 `Copyright (c) 2023-2025 Álvaro Mondéjar Rubio`。直接 MIT 声明与同 commit 根 MIT 正文构成强关联，不需要依赖 `license.workspace` 继承推论。

仍未穷尽 Polib 原始版本/commit、逐段移植对应关系、原始版权/许可 notice 保留情况。归档的 `rust/tests-data/all.po` 自称与 Django package 使用同一许可证并包含翻译者署名；该 fixture 来源与条件需单独审阅，不能把整个 crates.io 包不加区分地描述成仅受根 MIT 管辖。

## 4. 新隔离库存与门禁结果

新 supplement 含 15 个精确包、100 条 package-file 引用与 71 条路径去重原文，SHA-256 `6e0bb2cc85609f849ecd6285a7a0c759243c4eaf37b58e52550541b0663ed53e`，52,954 bytes。它并入既有 12 包 OpenGL/Lyon review input，但没有改旧 12 包输入；source root 仅按清单路径读取。新 build inventory 快照位于 [`native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/bundle/SOURCES.json`](<../native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/bundle/SOURCES.json>)，其清单 SHA-256 `5644178c7671f91760294eb0d4412ef3ae6ecf8880797a1771b2c0e8e4995d28`。该快照复用 2026-12-12 22:24 的 build JSONL、metadata、lock、EXE 与 mechanical choices，并未重建 Cargo。

- 322 个第三方构建组件上界，73 个组件含阻塞；97 条 blocker：67 `license-choice-required`、15 `external-license-review-required`、15 `external-material-applicability-attribution-review-required`。同一组件可有多类 blocker，97 不等于组件数。
- 3 项本地 `license-body-missing` 已变为外部材料复核状态，但并未消除审阅阻塞或自动承认正文对包的适用性；无 OR 自动选择，inventory 与 distribution 均 blocked。
- bundle 为 685 个 manifest `bundle_files` 加 SOURCES.json 共 686 个文件；哈希、字节数、精确目录集合及旧 652 文件快照保持不变均经离线核验。322 个 package 核心库存字段、app、非 supplement 构建输入与之前快照一致。
- 历史 NVML 报告与第三方缺项表保留当时口径，不反写历史；本次更新追加了补充说明。来源快照只改善可追溯性，不证明法律适用、源包/远端仓库全树等价或发行清单完整。

验证记录、失败尝试和所有哈希见 [本轮运行目录](<../native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/assembly-verification.json>)、[完整 bundle 复核](<../native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/bundle-verification.json>)、[exit code 记录](<../native-prototype/.runtime/r14-nvml-rspolib-20261213-0112/exit-codes.json>)。首次复核曾错误假定 NVML manifest 原字节相同并失败；保留失败日志，随后将报告改为分别记录原字节、解析内容与换行统一比较后通过。该失败不是包缺失，也未覆盖任何证据文件。

原始上游 `nvml.h` 与 `all.po` 中的五处行尾空白已与下载收据字节绑定，未格式化。仅在新材料目录的 `.gitattributes` 对这两个精确路径声明 `whitespace=-blank-at-eol,-blank-at-eof`，便于保留原件；没有关闭项目文档的空白检查。独立 Git index 检出已核验 28 个新增/修改材料与属性文件逐字节相同（单次 `core.autocrlf=true`、`core.longpaths=true`）。首次检出发现新 review manifest 未被旧精确属性规则覆盖，会由 LF 转 CRLF；保留失败目录，随后仅补该 JSON 的 `-text/-filter/-ident/-working-tree-encoding` 与本地属性文件的 LF 规则。旧清单原规则不变，未改全局 Git 配置。79 项许可收集器合成测试通过，write/check 均为预期 exit 1。
