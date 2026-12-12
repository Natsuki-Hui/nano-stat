# Rust 外部许可审阅材料 schema v1

此输入只接入**已保存的外部审阅材料**，不下载、不执行其中代码，不修改 Cargo 缓存、choices、产品或旧 bundle。外部原文不等于当前 crate 原件；通过结构/哈希校验不是法律放行。

## CLI

在原收集命令上成对添加：

```text
--supplement <manifest.json> --supplement-root <absolute-root>
```

`--supplement-root` 必须是已存在的绝对目录。manifest 可以位于该目录之外。文件路径以 root 为基准，不以 manifest 所在目录为基准。未指定这两个参数时，既有 schema_version=1、字段结构与选择行为不变；修改收集器本身仍会改变既有 collector_sha256，旧 bundle 不会自动重写。

`--check` 仍是默认只读操作；`--write` 只向显式隔离目录新建缺少的文件，拒绝覆盖不同内容。输出目录不得包含输入证据、补充源文件、已收集的 crate 原文或本次组件/app 的 crate 根目录；也不得位于第三方 crate 根内，以免污染下次收集。app 根内不包含源输入的隔离 `.runtime` 输出仍允许。

## 完整输入结构

下面使用占位内容说明全部字段；实际 hash、bytes 必须与输入吻合。

```json
{
  "version": 1,
  "packages": [
    {
      "package_id": "registry+https://github.com/rust-lang/crates.io-index#example@1.0.0",
      "declared_license": "MIT OR Apache-2.0",
      "lock_checksum": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "crate_manifest_sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
      "upstream_commit": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
      "applicability": "说明此固定提交中的许可适用范围、继承关系与尚需人工核验的归属事项。",
      "files": [
        {
          "path": "example/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/LICENSE-MIT",
          "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
          "bytes": 1023,
          "role": "license",
          "url": "https://raw.githubusercontent.com/owner/repository/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/LICENSE-MIT"
        }
      ]
    }
  ]
}
```

### 严格校验规则

- 每层对象**恰好**拥有上例所示字段，拒绝未知、缺少和重复 JSON key。
- `version` 为整数 `1`；不接受 `true`、`1.0` 或字符串。`packages`、`files` 必须是非空数组。
- `package_id`、`declared_license`、`applicability` 为非空且非全空白字符串。`package_id` 必须精确属于本轮 Cargo JSON/metadata 交集中的第三方组件，不接受 app、自称同名不同版本/来源、未参与构建的包或重复包。
- `declared_license` 精确匹配当前 metadata 与当前 crate manifest 的直接字符串声明；manifest 的 name/version 也须精确匹配 metadata 字符串身份。v1 不处理这些字段的 workspace 继承声明对象，也不接受缺失声明。
- `lock_checksum`、`crate_manifest_sha256`、`sha256` 为 64 位小写十六进制字符串；前两者分别匹配当前锁文件对应包 checksum、当前本地 crate manifest 的逐字节 SHA-256。**不是上游下载 manifest 的 hash**。v1 因此只支持有有效锁 checksum 的包。
- `upstream_commit` 为 40 位小写十六进制字符串；若本地 crate 存在 `.cargo_vcs_info.json`，其 `git.sha1` 必须与之精确匹配，格式错误亦拒绝。没有 VCS 文件时仍可归档，但这不认证提交归属。
- `path` 为规范 POSIX 相对路径：不允许绝对路径、盘符、反斜线、空段、`.`/`..`、Windows 保留名、控制字符、非法字符及段末空格/点。对文件及所有祖先执行既有 safe_path/within 检查，拒绝 symlink、junction/reparse point、文件硬链接或越界。
- 同包不得重复文件路径（含大小写变化）；所有目录前缀也不得大小写冲突，文件与目录前缀不得冲突。跨包可引用同一文件，但这条文件记录的 path/hash/bytes/role/url 必须完全相同；这仅支持共享 workspace 许可，不合并包身份。
- `bytes` 为严格正整数，不接受 bool/float/string；同时核对实际字节数、SHA-256，空文件或全 ASCII 空白文件拒绝。原文不要求 UTF-8，不转换换行、不补全许可模板、不追加归属。
- `role` 仅接受 `license`、`notice`、`evidence`。它是提供者分类，不认证文件内容或法律效力。
- `url` v1 仅接受 `https://raw.githubusercontent.com/<owner>/<repo>/<upstream_commit>/<file-path>`；owner/repo 仅 ASCII 字母、数字、`_ . -`，file-path 仅这些字符和 `/`，并通过规范相对路径检查。必须在固定路径位置使用同一完整 commit，拒绝 branch/tag、query、fragment、凭据、编码路径和其它 host。不会发起网络请求，也不验证远端当前响应、签名或仓库归属。

## 输出与阻断语义

- 输入 manifest 逐字节归档为 `evidence/supplement.json`；`inputs.supplement` 保存其绝对路径/hash/bytes。
- `inputs.supplement_root` 保存 `{ "path": "<绝对root>" }`。root 不是递归快照；仅声明文件被读取/hash绑定，未声明的兄弟文件不扫描、不归档。
- 每个适用组件新增独立 `supplement` 对象，保留输入 package 全部字段；每条 `files` 记录额外增加 `bundle_path`。
- Markdown 展示中的外部 `applicability` 与路径链接文字编码为十进制字符引用（含换行），不能作为 CommonMark 结构执行；JSON 原值不改。仅防止这些字段注入报告结构，不认证文本结论、不承诺非兼容或二次解码查看器安全。
- 原文独立归档到 `supplemental/<sha256(package_id UTF-8)>/<path>`；同一共享文件按包分别归档。其记录**没有** `crate_relative_path`，不会进入组件原生 `files` 或自动成为 `selected_body_candidates`。
- 每个补充组件始终新增 `external-material-applicability-attribution-review-required` blocker，要求人工核验适用范围、归属与完整性。
- 仅当 crate 无正文候选且补充文件中有 `role=license` 时，将 `license-body-missing` 替换为 `external-license-review-required`，**仍 blocked**。notice/evidence 不能触发替换；原生空文件、OR、Slint、来源及其它问题继续保留。
- OR 不会因补充材料自动选定。choices 只验证原生 crate 正文候选；即使显式填入外部 path，仍产生 `selected-body-missing-or-empty`，不会借外部文件消除选择正文缺失。
- `distribution_status` 永远是 `blocked-not-a-legal-certification`。正常归档且有 blocker 时返回码 `1`；输入/路径/漂移错误返回 `2`；不得把 `1` 解读为发布允许。
- `--check` 重建期望输出并比较：manifest 字节/路径、root 路径、文件字节/hash/大小、当前 manifest/metadata/lock/build/EXE 或 collector 的漂移均会报错。外部字节和声明 hash 同时改动仍会被旧 bundle 比较检测。

## 验证与边界

纯合成测试：

```powershell
py -3.12 -B native-prototype/scripts/test_third_party_licenses.py
```

测试保留在唯一 `native-prototype/.runtime/rust-license-unit-<uuid>` 中；不运行 Cargo 或产品。不使用完整外部清单自动推断许可闭包；嵌入代码、版权归属、许可完整性、归档源码等价性和实际分发义务仍需人工审阅。路径检查沿用现有可信静止本地文件系统假设，不提供针对并发恶意换链的竞态免疫。
