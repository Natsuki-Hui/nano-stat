# winget 清单

这里保存 [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) 中 `NanoStat.NanoStat` 包的清单源文件与维护说明。

当前 1.5.0 清单已通过本地 `winget validate`；曾提交为 [microsoft/winget-pkgs#512075](https://github.com/microsoft/winget-pkgs/pull/512075)，该 PR 已关闭且未合并，目前未收录到 winget 公共源。未来若重新提交并合并，安装命令：

```powershell
winget install --id NanoStat.NanoStat -e
```

## 文件说明

```text
packaging/winget/NanoStat.NanoStat/1.5.0/
  NanoStat.NanoStat.yaml                 版本清单（ManifestVersion 1.28.0）
  NanoStat.NanoStat.installer.yaml       安装器：Inno Setup / machine scope / x64 / 管理员提权 / 静默参数
  NanoStat.NanoStat.locale.en-US.yaml    英文默认区域信息、描述与标签
```

清单指向 GitHub Release 的正式安装包（r148，MITNC-1.0，静默安装不再弹出 PawnIO 阻塞提示）：

- URL：`https://github.com/Natsuki-Hui/nano-stat/releases/download/v1.5.0/NanoStat-Setup-1.5.0.exe`
- SHA-256：`C660F4992F9EC8103763BB6150879926D3C5DA830F99ADD725748680CA9B9C0B`
- 安装目录：`%LOCALAPPDATA%\NanoStatNative`（`Scope: machine`；卸载信息实际写入 HKLM，与 Inno Setup `PrivilegesRequired=admin` 及清单中的 `ElevationRequirement: elevationRequired` 一致）

清单声明的 Inno Setup `ProductCode` 来自 `native-prototype/installer/NanoStat.iss` 的 AppId：`{1A09431A-66FA-47FD-800B-B9639FE441A1}_is1`，与安装后的卸载注册表项一致，便于 winget 正确识别已安装版本。

## 本地校验

```powershell
winget validate --manifest packaging\winget\NanoStat.NanoStat\1.5.0 --disable-interactivity
```

## 发布新版本时更新

1. 先完成本地许可清关、生成并上传新的正式安装包到 GitHub Release，取得安装包 SHA-256。
2. 复制上一版本目录并改名，更新三份 YAML 中的 `PackageVersion`、`InstallerUrl`、`InstallerSha256`、`ReleaseDate`、`AppsAndFeaturesEntries.DisplayName` 与 `ReleaseNotesUrl`（如 DisplayName 含修订号）。
3. 重新运行 `winget validate`。
4. 提交到 winget-pkgs（`wingetcreate` 已安装，也可以用官方仓库的 `wingetcreate update`）：

   ```powershell
   wingetcreate submit --prtitle "Add NanoStat.NanoStat <版本>" --no-open packaging\winget\NanoStat.NanoStat\<版本>
   ```

   或在 `winget-pkgs` 中手动提交同目录结构到 `manifests/n/NanoStat/NanoStat/<版本>/`。

注意：首次向 `microsoft/winget-pkgs` 提交 PR 时，Microsoft CLA 机器人可能要求 GitHub 账号 `Natsuki-Hui` 的持有人本人签署 CLA；这是 GitHub 账号侧的确认，无法由 CI 或脚本代替签署。

当前 `1.5.0` 安装包已重建为 r148：`License: LicenseRef-MITNC-1.0`、版权行同时注明 Hui 与原上游 Evan Lau，并指向 `main` 的 `LICENSE`；安装包内置同一份 MITNC-1.0 与上游 MIT 许可文本。