# NVML / rspolib 固定来源材料

本目录为许可与来源审阅用的固定上游原文副本，不是运行内容；未运行其中的 shell 脚本、源码或绑定生成器。每个文件保留收到的原始字节，下载 URL 均固定到完整 commit；哈希、长度、时间和身份见 [SOURCES.json](SOURCES.json)、[DOWNLOADS.json](DOWNLOADS.json)、[ADDITIONAL-DOWNLOADS.json](ADDITIONAL-DOWNLOADS.json)。

## 范围

- NVML：`nvml-wrapper@0.10.0` 与 `nvml-wrapper-sys@0.8.0`，来源 commit `940354559b6131b23734a97050c929483c9b4ad0`。保留两个根 license 候选、版本 manifest、README、wrapper/sys 关键源码、CHANGELOG、bindings、生成脚本及 540,550-byte `nvml.h`。sys 的相对 LICENSE 链接断裂；不把根许可适用性扩大为已确定。`nvml.h` 的 NVIDIA notice 及 wrapper 对 NVIDIA 文档复制的说明要求单独审阅。
- rspolib：`rspolib@0.1.2`，来源 commit `8170d99ebad29d894712ccb3dc6d0be2198d3055`，VCS 路径 `rust`。保留固定根 MIT、workspace/crate manifest、README、核心移植代码取样与 Django 标记的 `all.po` fixture。直接 MIT manifest 与根正文强相关，但 Polib 原始来源/保留义务和 fixture 条件仍待审。

## 精确包对照

每个本地 `.crate` SHA-256 与当前 Cargo.lock checksum 相等。只读 `tarfile` 枚举归档普通成员（共 113）并在内存中逐字节与本地 registry 解压树匹配；核验三个 `Cargo.toml.orig` 的解析内容与固定上游 manifest：rspolib 原始字节匹配；两个 NVML manifest 上游文本为 LF、crate 原包为 CRLF，原始 bytes 不同，TOML 解析及 CRLF→LF 比较一致。12 个上游文件取样与归档成员的比较结果逐项记于 `SOURCES.json`。此举不证明远端 Git commit 完整树等同于 crates.io 包，不能作为包完整来源认证。

## 门禁

清单 [RUST-REVIEW-NVML-RSPOLIB.json](../review-inputs/RUST-REVIEW-NVML-RSPOLIB.json) 是外部补充来源，不写入 crates.io 原生正文或 `choices`。对应许可 bundle 中 NVML/Rspolib 仍触发外部许可/范围人工审阅 blocker；不会自动选 OR 分支。整个库存与发行状态仍为 blocked，且不是法律意见。
