# NanoStat 发布流程

本文说明如何从源码生成可发布的 NanoStat 1.5.0 Windows 安装包，以及推送到 GitHub 前的检查项。适用于 `migration/native-bun` 分支（发行时快进到 `main`）。

## 1. 环境要求

- Windows 10/11 x64；
- Rust MSVC 工具链（`x86_64-pc-windows-msvc`）与 MSVC C++ 构建工具；
- Windows SDK（需要 `rc.exe`）；
- Bun（仅开发检查，不进入产品）；
- Inno Setup 6（`ISCC.exe`，默认安装在 `Program Files (x86)\Inno Setup 6`）；
- 按 [BRIDGE-NET10-DISTRIBUTION.md](BRIDGE-NET10-DISTRIBUTION.md) 构建好的 .NET 10 桥发布目录（203 个文件，含 PDB）；
- `native/app/tools/` 下的 PresentMon 2.6.0 文件及其许可文本。

## 2. 回归检查

在仓库根目录打开 PowerShell：

```powershell
$env:__COMPAT_LAYER = 'RunAsInvoker'   # 本地非提权运行 cargo test 时使用
cargo test --release --locked --manifest-path native-prototype/Cargo.toml
cargo build --release --locked --manifest-path native-prototype/Cargo.toml

bun install --ignore-scripts --frozen-lockfile
bun run typecheck
bun test tools/tests
bun run verify:assets
```

发布前要求：Rust 测试全部通过（当前 205 passed / 3 ignored + 集成 12 / 5 / 11），`verify:assets` 通过且 `release = "license-cleared"`。

## 3. 安装载荷内容

载荷目录（例如 `.runtime/release-r148/payload`）必须平铺放置以下内容：

- `native-prototype/target/release/nanostat-native-prototype.exe`；
- .NET 10 桥发布目录的全部 203 个文件（`lhm-bridge.exe`、`lhm-bridge.dll`、运行时 DLL、PDB 等）；
- `native/app/tools/PresentMon-2.6.0-x64.exe`、`PresentMon-LICENSE.txt`、`PresentMon-THIRD-PARTY.txt` 到 `tools/`；
- `native-prototype/assets/app.ico`；
- `native-prototype/NOTICE.md`；
- 整个 `native-prototype/licenses/` 目录（含 `RELEASE-CLEARANCE.json`、`THIRD-PARTY-RUST.md`、`rust/`、`MSVC-RUNTIME-NOTICE.txt`、`.NET 10` 许可材料等）。

`.runtime/` 和 `dist/` 均被 `.gitignore` 排除，不要提交到仓库。

`vcruntime140.dll` 不需要手工放进载荷：`build-installer.ps1` 会在 64 位 PowerShell 中读取 `C:\Windows\System32\vcruntime140.dll`，复制到短路径暂存目录的载荷根后再交给 ISCC，避免 32 位 ISCC 被 WOW64 重定向而误打入 `SysWOW64` 的 x86 版本。

## 4. 刷新 Rust 许可库存

依赖或 Cargo 特性变化后，必须按当前构建重新收集许可并更新清关记录，不能沿用旧候选的摘要：

```powershell
$env:EVID = 'native-prototype/.runtime/release-r148/evidence'
cargo build --release --locked --manifest-path native-prototype/Cargo.toml --message-format=json 1> "$env:EVID/cargo-build.jsonl" 2> "$env:EVID/cargo-build.stderr.log"
cargo metadata --manifest-path native-prototype/Cargo.toml --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc 1> "$env:EVID/cargo-metadata.json" 2> "$env:EVID/cargo-metadata.stderr.log"
```

按当前构建的 `package_id` 集合过滤 `licenses/review-inputs/` 下的 choices、decisions 和 supplement 输入；对于新增的 OR 组件按既定原则（优先 MIT，其次 Apache-2.0，AND 义务完整保留）补充选择。然后执行收集器：

```powershell
$appId = 'path+file:///' + ((Resolve-Path native-prototype).Path -replace '\\','/') + '#nanostat-native-prototype@1.5.0'
python -B native-prototype/scripts/build-third-party-licenses.py `
  --build-log "$env:EVID/cargo-build.jsonl" `
  --metadata "$env:EVID/cargo-metadata.json" `
  --lock native-prototype/Cargo.lock `
  --app-package-id $appId `
  --app-target nanostat-native-prototype `
  --exe native-prototype/target/release/nanostat-native-prototype.exe `
  --choices native-prototype/licenses/review-inputs/CHOICES-COMPLETE-<日期>.json `
  --supplement native-prototype/licenses/review-inputs/RUST-REVIEW-NVML-RSPOLIB-<日期>.json `
  --supplement-root (Resolve-Path native-prototype/licenses).Path `
  --decisions native-prototype/licenses/review-inputs/OWNER-DECISIONS-<日期>.json `
  --out native-prototype/.runtime/release-r148/license-bundle --write
```

再对新 bundle 执行一次 `--check`，要求 exit 0。将 bundle 内容同步到 `native-prototype/licenses/rust/`，并用 `rust/` 路径前缀重新生成 `licenses/THIRD-PARTY-RUST.md`（把 `components/`、`supplemental/`、`SOURCES.json` 链接改为 `rust/...`）。最后更新 `licenses/RELEASE-CLEARANCE.json` 中 `rust` 的计数与摘要、`release_build.executable` 的大小和 SHA-256，以及 `docs/RELEASE-LICENSE-CLEARANCE.md` 与 `docs/RUST-LICENSE-BASELINE.md`。

> 当前发行记录：299 个组件 / 0 阻塞；`vcruntime140.dll` 以未修改的 Microsoft VC++ 运行库文件随安装包附带，说明见 `licenses/MSVC-RUNTIME-NOTICE.txt`。

## 5. 生成安装包

确认载荷内的 `RELEASE-CLEARANCE.json` 已更新后运行：

```powershell
pwsh native-prototype/scripts/build-installer.ps1 `
  -PayloadDir <载荷目录> `
  -OutputDir native-prototype/dist `
  -Revision r148 `
  -OutputBaseName NanoStat-Setup-1.5.0
```

脚本会校验载荷必需文件、清关决定与 EXE 哈希，调用 Inno Setup 编译 `native-prototype/installer/NanoStat.iss`，生成：

- `native-prototype/dist/NanoStat-Setup-1.5.0.exe`
- `native-prototype/dist/NanoStat-Setup-1.5.0.exe.sha256`

安装器的固定行为（由 `NanoStat.iss` 保证）：

- 安装到 `%LOCALAPPDATA%\NanoStatNative`；
- 安装前停止 NanoStat 进程并调用旧卸载程序（静默）卸载旧原生版，失败则中止；
- 不删除 `%LOCALAPPDATA%\NanoStatNativePrototype`，用户配置保留；
- 需要管理员权限；
- 不自动安装驱动；未检测到 PawnIO 时在交互式安装结束时提示到 https://pawnio.eu/ 安装，静默安装（如 winget 无人值守验证）跳过该消息框，避免阻塞。
- 桌面和开始菜单各创建一个 `NanoStat.lnk`。

## 6. 本机安装验证（可选）

在当前开发机上可静默执行新安装包并检查：

```powershell
Start-Process native-prototype/dist/NanoStat-Setup-1.5.0.exe -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Verb RunAs
```

验证项：

1. 退出码为 0，旧卸载项被新版本替换且仅保留一个 NanoStat 卸载项；
2. 已安装 exe 的 SHA-256 与 release 一致；
3. `settings.json` 内容与安装前一致；
4. 桌面与开始菜单各只有一个 `NanoStat.lnk`；
5. 进程能启动，`lhm-bridge.exe` 和 PresentMon 能随主程序运行。

## 7. GitHub 发布

1. 确认工作树干净，提交文档、许可和安装脚本变更。
2. 将原生版提交快进到 `main` 并推送（不要使用强推）：

   ```powershell
   git switch main
   git merge --ff-only migration/native-bun
   git push origin main
   ```

3. 打 tag 并推送：

   ```powershell
   git tag -a v1.5.0 -m "NanoStat 1.5.0"
   git push origin v1.5.0
   ```

4. 在 GitHub 创建 Release `v1.5.0`，上传：
   - `NanoStat-Setup-1.5.0.exe`
   - `NanoStat-Setup-1.5.0.exe.sha256`

Release 说明中应写明：Windows 10/11 x64、需管理员权限、CPU 温度需 PawnIO、当前未签名可能触发 SmartScreen、帧生成识别边界与已知限制。

## 8. 当前已知边界

- 安装包和主程序均未签名；如需消除 SmartScreen 警告，需另行配置代码签名证书和时间戳服务。
- 仓库历史文档与许可证据中保留了一些构建机的绝对路径（例如 `C:/Users/...`）；它们不是凭据，但公开仓库前应知悉。
- 帧生成识别只依据 PresentMon 官方帧标签或已知配置/状态证据，不靠 FPS 倍数猜测；驱动级/外部帧生成（NVIDIA Smooth Motion、Lossless Scaling 等）尚未可靠接入。

## 9. 自动构建、构建溯源与 winget

仓库新增了两条 GitHub Actions 工作流和两个 CI 构建脚本：

- `.github/workflows/ci.yml`：`main` 推送、Pull Request、`workflow_dispatch` 时运行 `bun run typecheck`、`bun run verify:assets`、`bun test tools/tests`、`cargo test --release --locked ... -- --test-threads=1` 和 release EXE 构建，并上传 EXE 工作流产物。
- `.github/workflows/release.yml`：`v*` tag 或 `workflow_dispatch` 时构建 release EXE，使用 `native-prototype/scripts/build-bridge-ci.ps1` 从源码在线构建 .NET 10 `lhm-bridge`（使用 `tools/lib/net10-bridge.lock.json`，203 个文件），再用 `native-prototype/scripts/build-portable-ci.ps1` 组装便携 ZIP（885 个文件，含 675 个许可文件与 x64 `vcruntime140.dll`）并输出 `.sha256`，最后用 `actions/attest-build-provenance@v2` 为 EXE 和便携 ZIP 生成 Sigstore 构建溯源证明。

边界说明：

- 正式安装包仍必须走本地许可清关流程；`build-installer.ps1` 要求载荷 EXE 的 SHA-256 等于 `RELEASE-CLEARANCE.json` 中的清关哈希，CI 重建产物的哈希不同，**不得**绕过该门禁或把它冒充为已清关安装载荷。
- 带 `v*` tag 触发时，工作流会在同名 Release 已存在的情况下把便携 ZIP 与 `.sha256` 附加到 Release；若 Release 尚未创建，则仅作为 Actions 工作流产物保留。
- `v1.5.0` tag 早于工作流上线，该 tag 不会自动重跑新工作流；可在 `main` 上手动执行 `Source build and provenance` 的 `workflow_dispatch` 验证构建与溯源证明，其产物保留在 Actions 中。后续发版按“先提交并推送 tag，再运行工作流/由 tag 自动触发”即可自动附加便携包。

校验工作流产物的构建溯源证明：

```powershell
gh attestation verify <下载的产物文件> --repo Natsuki-Hui/nano-stat
```

winget 清单保存在 `packaging/winget/NanoStat.NanoStat/<版本>/`，`1.5.0` 清单已通过 `winget validate` 并提交 PR [microsoft/winget-pkgs#512075](https://github.com/microsoft/winget-pkgs/pull/512075)。合并后用户可通过 `winget install --id NanoStat.NanoStat -e` 安装；后续版本更新步骤见 `packaging/winget/README.md`。首次贡献可能需要仓库持有人本人在 GitHub 上签署 Microsoft CLA。