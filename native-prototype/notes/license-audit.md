# 分发许可审计 — native-prototype

审计对象：`dist/NanoStat-native-ui-parity-20261126-r8-win-x64/`（最新制品）
审计方式：只读静态核对（源码、Cargo.lock、指纹目录、NuGet 缓存、官方文本）；未运行 cargo/GUI，未改任何代码。
审计时间：2026-11-26

---

## 一、必须补齐（最小可执行清单）

1. **缺 MPL-2.0 许可证正文** → 新增 `licenses/MPL-2.0.txt`（全文）。依据 MPL-2.0 §3.1「必须告知接收者源码受本许可约束，以及如何取得本许可副本」；现有 `licenses/LibreHardwareMonitorLib.nuspec` 只有 `<license type="expression">MPL-2.0</license>` 与一个 URL，不是许可副本。证据：全包检索 `Mozilla Public License` 在 `dist/.../licenses/` 下 0 命中。

2. **缺另外 3 个 MPL-2.0 组件的源码获取信息** → 在 `NOTICE.md` 增补 DiskInfoToolkit 1.1.2、RAMSPDToolkit-NDD 1.4.2、BlackSharp.Core 1.0.7 的仓库地址 + commit。依据 MPL-2.0 §3.2(a)「以可执行形式分发时，须同时使源码可获取，并以合理方式告知接收者如何取得」。证据：`%USERPROFILE%\.nuget\packages\{diskinfotoolkit,ramspdtoolkit-ndd,blacksharp.core}\*\*.nuspec` 三者的 `license` 均为 `MPL-2.0`；`lhm-bridge.exe` 字符串检索同时命中 `DiskInfoToolkit` / `RAMSPDToolkit` / `BlackSharp`（NativeAOT 静态链接进同一 exe）。

3. **缺 option-ext 0.2.0（MPL-2.0）的源码获取信息** → 在 `NOTICE.md` 增补 `https://github.com/soc/option-ext`。依据同 §3.2(a)。证据：`Cargo.lock` 中 `option-ext 0.2.0` 为唯一 `MPL-2.0` crate；经 `dirs-sys 0.4.1` 依赖被编译（`target/release/.fingerprint/option-ext-*` 存在），随 `nanostat-native-prototype.exe` 静态链接。

4. **缺 MIT 许可正文与版权行（约 239 个 crate）** → 新增 `licenses/THIRD-PARTY-RUST.md`，收录 MIT 全文 + 各 crate 的 copyright 行。依据 MIT 条款「上述版权声明与本许可声明应包含于软件的所有副本或实质部分中」。证据：`Cargo.lock` 中 MIT 选项 535 个（编译集 239 个）；现有 `licenses/NanoStat-MIT.txt` 只覆盖 Evan Lau 自有代码，`Lucide-LICENSE.txt` 只覆盖 Feather 部分。

5. **缺 Apache-2.0 许可正文与 NOTICE 汇总（207 个 crate，其中 10 个仅 Apache-2.0 无 MIT 备选）** → 同一 `licenses/THIRD-PARTY-RUST.md` 内收录 Apache-2.0 全文 + 组件清单。依据 Apache-2.0 §4(a)「须向接收者提供本许可副本」、§4(d)「若作品含 NOTICE 文件须一并复制」。证据：仅 Apache 无备选者为 accesskit_winit、bytesize、gl_generator、glutin、glutin_egl_sys、glutin_wgl_sys、khronos_api、unicode-linebreak、winit（`target/release/.fingerprint/` 均有编译记录）。

6. **缺 Unicode-3.0 许可正文（26 个 ICU4X crate）** → 同一文件收录 Unicode License v3 全文。证据：编译集中 `fixed_decimal`/`icu_*`/`litemap`/`tinystr`/`writeable`/`yoke`/`zerovec` 等 26 个 `license = "Unicode-3.0"` 且无 MIT 备选。

7. **缺 BSD / ISC / Zlib / BSL-1.0 / CC0 / 0BSD 正文** → 同一文件收录。证据：编译集中 BSD 系 7 个（仅 BSD 无备选 3 个：`arrayref` BSD-2、`tiny-skia`/`tiny-skia-path` BSD-3）、ISC 1 个（`libloading`）、Zlib 11 个（仅 Zlib 2 个：`foldhash`、`slotmap`）、BSL-1.0 2 个（`clipboard-win`、`error-code`）、CC0 1 个（`imgref`）、0BSD 1 个（`adler2`）。

8. **`NOTICE.md` 完全未提及随包的 `libMonoPosixHelper.dll` 与 `MonoPosixHelper.dll`** → 增补一条：Mono.Posix.NETStandard 1.0.0（Mono 项目，MIT 为主，部分 BSD-3），并附 MIT 正文。证据：`dist/.../NOTICE.md` 第 3–9 行无任何 Mono 条目；两 DLL 由 `src-tauri/lhm-bridge/bin/Release/net8.0/win-x64/publish/` 拷入（`scripts/package-native.ps1:57-59`）。许可证链：`Mono.Posix.NETStandard.nuspec` 仅 `licenseUrl` → `https://go.microsoft.com/fwlink/?linkid=869050` → 重定向至 `https://github.com/mono/mono/blob/main/LICENSE`（"runtime and its class libraries are licensed under the terms of the MIT license"）。

9. **`NOTICE.md` 未提及 HidSharp 2.6.4（Apache-2.0）** → 增补组件与 Apache-2.0 覆盖说明。依据 Apache-2.0 §4(a)。证据：`hidsharp.nuspec` `license type="file"` → `LICENSE.txt`（"Licensed under the Apache License, Version 2.0"）；`lhm-bridge.exe` 字符串命中 `HidSharp`。

10. **`NOTICE.md` 未提及 NativeAOT 运行时的 .NET 组件** → 增补一行说明 `lhm-bridge.exe` 由 .NET 8 NativeAOT 发布（ILCompiler 8.0.33），并附 Microsoft .NET Library 许可指向。证据：`lhm-bridge.csproj:12` `<PublishAot>true</PublishAot>`；`obj/project.assets.json` 含 `Microsoft.DotNet.ILCompiler/8.0.33`、`runtime.win-x64.Microsoft.DotNet.ILCompiler/8.0.33`；`C:\Program Files\dotnet\LICENSE.txt` 与 `ThirdPartyNotices.txt` 存在。

11. **Slint 归属展示位置未按许可措辞落位** → 把 `EngineWindow`（当前标题「NanoStat · 界面引擎」）显式呈现为「关于 / About」对话框，或在托盘菜单增加「关于」项并复用同一窗口。依据 Royalty-free 2.0 §2(a)「在 Application 顶层菜单可达的 About 屏幕或对话框中显示 AboutSlint 部件；若无此屏幕/对话框，则显示在启动画面（Splash Screen）」。证据：`ui/main.slint:135-146` 该窗口标题为 `"NanoStat · 界面引擎"`，内容含 `AboutSlint { }`（:142）；入口为 `F1` 键（`ui/main.slint:74`）与托盘菜单项「界面引擎」（`ui/main.slint:153`）；全工程无 MenuBar，托盘菜单是唯一顶层菜单。

---

## 二、已合规（简述）

- **Slint Royalty-free 2.0 文本一致**：`licenses/Slint-Royalty-free-2.0.md` 与官方 `https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md` 逐字节相同（归一化后均 3619 字符，`-ceq` 为 True），也与 crate 内 `slint-1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`（3620 字节）一致。无需更新。
- **LibreHardwareMonitorLib 源码 commit 链接真实有效**：`NOTICE.md:7` 的 `.../tree/3d331e3370efb858411f19511373eff65a218701` 返回 HTTP 200；GitHub API 确认该 sha 即 tag `v0.9.6`，提交信息 "Bump version from 0.9.5 to 0.9.6"（2026-02-14）。与 nuspec `repository commit` 字段一致。
- **无 GPL / LGPL 附加义务**：`Cargo.lock` 中 13 个 Slint crate 为 `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` 三选一，本包选择 Royalty-free 路径，不触发 GPL-3.0-only 的源码义务。唯一含 LGPL 的是 `r-efi 6.0.0`（`MIT OR Apache-2.0 OR LGPL-2.1-or-later`），未被 win-x64 编译（无对应 fingerprint）。
- **字体再分发义务已解除**：包内 `*.ttf/*.otf/*.ttc/*.woff*` 0 个文件；exe 内不含 `Noto` / `nanostat-sans` 字符串；字体族名在运行期由 `SystemParametersInfoW(SPI_GETNONCLIENTMETRICS)` 的 `lfMessageFont` 决定（`src/native_ui.rs:99-120`、`src/osd.rs:1320-1330`）。保留 `Noto-Sans-SC-OFL.txt` 属溯源说明，非义务。
- **PresentMon 2.6.0**：`tools/PresentMon-LICENSE.txt`（Intel，MIT 体）+ `tools/PresentMon-THIRD-PARTY.txt` 均在包内。
- **Lucide 图标**：`licenses/Lucide-LICENSE.txt` 同时含 ISC 正文与 Feather 的 MIT 正文（两段均在）。图标以 `@image-url("icons/*.svg")` 内联，无独立字体。
- **MPL 组件未修改**：桥接源码 `source/lhm-bridge/Program.cs` + `lhm-bridge.csproj` 随包，`NOTICE.md:7` 声明「未修改该库源码」。

---

## 三、需人工 / 法务确认

- **托盘菜单是否构成 §2(a) 的「top level menu」**：Slint 文本只说 "top level menu of the Application"，未定义托盘上下文菜单是否算。依据 §2(a)；证据同「必须补齐」第 11 条。保守做法是同时补一个窗口内可见的「关于」入口。
- **「界面引擎」窗口是否可视为 About 对话框**：文本要求 "an 'About' screen or dialog"，当前窗口名与用途是渲染引擎信息，措辞不匹配。依据同上。
- **未公开发布时 §2(b) 分支不可用**：`NOTICE.md:11` 与 `README.md:72` 均声明「不公开发布」。若未来公开，需在下载页放 `MadeWithSlint` 徽章，或维持 §2(a) 路线。
- **`libMonoPosixHelper.dll` 在 Windows 上是否为实际加载项**：Mono.Posix 的 helper 通常仅 POSIX 平台使用，但包内确实分发。若确认 Windows 路径不加载，可考虑移除而非补许可；属产品决策，非许可文本问题。
- **.NET NativeAOT 产物是否需随包附 `ThirdPartyNotices.txt`**：`C:\Program Files\dotnet\ThirdPartyNotices.txt` 覆盖 .NET Runtime 的第三方组件；Microsoft .NET Library 许可允许以 object code 形式再分发（"You may copy and distribute the object code form of the software"），但是否需随附该 notices 文件，文本未明确要求，需法务判断。
- **`Noto-Sans-SC-OFL.txt` 是否保留**：无字体分发时该文件无对应标的。保留无害（仅溯源），删除亦可，属仓库整洁度选择。
- **`build-dependencies`（`slint-build` 等）是否需署名**：构建期依赖不进入二进制，通常不需随二进制署名；本次统计已把 `target/release/.fingerprint` 中 297 项作为上界（含构建期与过程宏），实际链接集更小。若要求严格，可由 `cargo metadata` 在具备构建环境时复核。

---

## 四、数量统计（Q3 依据）

### Cargo.lock（全部目标，610 个第三方 name@version）

| 许可证类别（含备选） | 数量 |
|---|---|
| MIT 选项 | 535 |
| Apache-2.0 选项 | 414 |
| Unicode-3.0 | 28 |
| Zlib | 24 |
| Slint 三选一（GPL-3.0-only / Royalty-free 2.0 / Commercial） | 13 |
| BSD-3-Clause | 9 |
| Unlicense | 8 |
| BSD-2-Clause | 4 |
| BSL-1.0 | 2 |
| ISC | 1 |
| MPL-2.0 | 1 |
| CC0-1.0 | 1 |
| 0BSD | 1 |
| LGPL-2.1-or-later（备选，未编译） | 1 |

需要随二进制再分发署名的（MIT / Apache-2.0 / BSD / ISC / Zlib / Unicode-3.0 / BSL-1.0 / MPL-2.0 任一项）：**608 / 610**。无需署名的仅 2 个：`ksni 0.3.7`、`systemstat 0.2.8`（均 Unlicense）。

### 本机 win-x64 实际编译集（`target/release/.fingerprint`，297 个第三方 crate，含构建期与过程宏，为上界）

MIT 239 · Apache-2.0 207 · Unicode-3.0 26 · Zlib 11 · BSD-3-Clause 6 · BSD-2-Clause 1 · ISC 1 · BSL-1.0 2 · MPL-2.0 1 · Unlicense 3 · CC0-1.0 1 · 0BSD 1 · Slint 三选一 10。

- 仅 Apache-2.0（无 MIT 备选）：10 个。
- 仅 BSD（无 MIT/Apache 备选）：3 个。
- 仅 Zlib：2 个。仅 ISC：1 个。仅 Unicode-3.0：26 个。
- GPL/LGPL 需额外动作：**0**（Slint 走 Royalty-free 分支；`r-efi` 未编译）。

---

## 五、方法学备注

- crate 许可证取自本地 registry 源码 `Cargo.toml` 的 `license` 字段（`D:\DevTools\cargo\registry\src\index.crates.io-1949cf8c6b5b557f\`），605/610 命中；未解包的 5 个（`arc-swap 1.9.5`、`crossbeam-queue 0.3.14`、`ksni 0.3.7`、`pastey 0.2.3`、`task-local 0.1.1`）取自 crates.io API 对应版本的 `license` 字段。
- 「实际编译」以 `target/release/.fingerprint/*-<16hex>` 目录名为准；该目录同时包含构建脚本与过程宏，故为链接集上界。
- 二进制内容核对用 ASCII + UTF-16LE 双编码字符串检索，避免漏掉宽字符段。
