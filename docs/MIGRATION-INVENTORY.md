# NanoStat 原生迁移：阶段 0 文件台账

> 记录日期：2026-12-12（Asia/Shanghai）。状态：**静态盘点完成，功能未重新验证（unverified）**。本文件不授权删除、恢复、构建、安装或发布。

## 1. 范围、基线与结论

- 仓库：`C:\Users\16781\Documents\GitHub\nano-stat`；workspace 根：`C:\Users\16781\Documents\GitHub`。
- 原始 HEAD：`31689e0f2d2dd2fb9c034e49a42f3453e47710b4`；HEAD tree：`02b8fc02c9af2093c9c25deae98f9f7d02f6dc78`。
- 已由主会话完成完整备份及校验：`C:\Users\16781\Documents\GitHub\_nano-stat-migration-backups\20261212-112353-4a077543`。本轮没有重新制作备份，也没有把现存工作树误当作完整旧版。
- 原始工作树状态为 **105 个删除、2 个修改、117 个未跟踪，共 224 项**；本台账 D001–D105、M001–M002、N001–N117 逐项覆盖。HEAD 另有未修改的 [LICENSE][license]，不计入 224 项。
- **旧 WebView 退出新构建，但历史必须可恢复。** 105 个删除路径全部列于上述 HEAD，均可恢复 HEAD 版本；这不代表旧安装制品、未提交改动、历史文档提及但不在 HEAD 的文件也一定可从该 HEAD 恢复。
- 本轮仅新增本台账；主会话并行新增的 [迁移计划][plan]、本台账本身及后续新文件不混入原始 117 项。没有运行构建、程序、测试、安装器、驱动操作，没有暂存、提交或改写 Git。
- 证据仅来自只读 `git status --porcelain=v1 --untracked-files=all`、`git ls-tree`、`git ls-files`、`git rev-parse`、`git hash-object --no-filters` 以及 `read/glob/grep`。Git 调用使用 `--no-optional-locks`；没有使用 `hash-object -w`。一次未加引号的 `HEAD^{tree}` 被 PowerShell 解释而失败，已以单引号重查成功，不作为仓库损坏证据。
- **静态找到对应文件 ≠ 功能迁移通过；相同文件名 ≠ 字节相同；历史验收文档 ≠ 本轮验收。** 本文不重复宣布历史构建、硬件/游戏测量、UI、托盘、字体或安装验证通过。
- 不摘录个人邮箱、签名密钥或公钥内容。公钥路径仅作历史追溯，不恢复到当前树。

### 分类定义与计数

每项只有一个主处置；关联风险仍须一起处理。“复用改写”包括确认逐字节复用、源码改写和新原生实现，**不暗示已经实际执行改写**。

| 主处置 | 含义 | 删除 D | 修改 M | 未跟踪 N | 合计 |
|---|---|---:|---:|---:|---:|
| 退出新构建 | 旧框架/入口/工具链不接入原生构建；HEAD 保留历史 | 24 | 0 | 0 | 24 |
| 复用改写 | 保留为原生构建/功能迁移候选；逐字节关系另标 | 43 | 1 | 89 | 133 |
| 需恢复桥源 | 必须保留恢复任务，不能因旧目录删除而丢弃 | 2 | 0 | 0 | 2 |
| 需归档 | 历史资料/旧资产保留追溯，不要求回到活跃构建 | 27 | 0 | 8 | 35 |
| 需核查 | 来源、接线、许可、路径或说明仍有明确未决项 | 9 | 1 | 20 | 30 |
| **合计** |  | **105** | **2** | **117** | **224** |

“需归档”在本阶段仅是处置记录，**没有移动文件**；删除项的历史归档依靠 HEAD 和既有备份，未跟踪资料仍原位保留。

## 2. 字节身份与迁移边界

以 HEAD 的 Git blob OID 对照当前文件的 `git hash-object --no-filters`（不经换行或 clean filter）。这是文件内容身份核对，不是功能测试。

### 2.1 已确认逐字节相同

117 个未跟踪文件中 **9 个**与 HEAD blob 相同；其中图标源有重复，覆盖 **10 个删除路径 + 1 个未修改的 LICENSE**。其余 **108 个**没有 HEAD 字节匹配，不因此认定丢失或无用。

| 新项 | HEAD 来源 | 相同 blob OID |
|---|---|---|
| N001 | `LICENSE` | `8aa24d88aaf5780d44253853e7a9934fa56030c9` |
| N020 | `src-tauri/icons/icon.ico` | `ac9a9b72d1c4d6857b787823954fb3375113f1cb` |
| N023 | `public/icons/128x128.png`、`src-tauri/icons/128x128.png` | `3774ed66052afd9e0281bd0babe1266eb7cb2797` |
| N024 | `public/icons/32x32.png`、`src-tauri/icons/32x32.png` | `d2c3ea5f40253ccd071cef67a169c4ebf5caa7f1` |
| N099 | `src-tauri/src/hardware/cpu.rs` | `a53ce9af282cb7e09215c5f51abaf61ef39da6be` |
| N101 | `src-tauri/src/hardware/display.rs` | `b91468c3b8d9aae7fade674c71910041094fe88b` |
| N106 | `src-tauri/src/hardware/gpu.rs` | `1525f73f14c85bdd32662ff5ebfe4c8d8b93efe2` |
| N108 | `src-tauri/src/hardware/memory.rs` | `ef798bcb4d26b121927b59e5bbf7e881ef64a4af` |
| N110 | `src-tauri/src/hardware/network.rs` | `0dad3890443ed0c73cb06d540f407fd5abc8c8a1` |

旧硬件模块共 11 个：上述 5 个逐字节相同；`disk/fps/game/lhm/mod/types` 共 **6 个**同名迁移文件内容不同，必须按改写审查。新增的 `api_detect/etw_sessions/frame_stats/presentmon/presentmon_data` 共 **5 个**不在本 HEAD 的旧硬件树中。

### 2.2 六个同名字体都不是逐字节搬迁

| 旧删除项 → 新项 | HEAD blob OID | 当前 blob OID |
|---|---|---|
| D063 → N008 | `cb8c99e6398ea8d86813ffbc0bb1283ce879ada0` | `99c8c932bbb29d808fdd82b45ae4ac65e37f57f7` |
| D064 → N009 | `cb8af5d1533f40c3f98665e304d17d0e9028c790` | `5801a8f273573db4953228736150b397f05b15d3` |
| D065 → N010 | `bd024099efb65e7447648ed428530e8ab300e27a` | `d4d08e2a1012a7e2115cab071f534812bdc6ea56` |
| D066 → N011 | `51a5d8046e7e8060b6589ab7955df1cc824d960f` | `334db56368fea167727a0abd88c07d30fe56ec2a` |
| D067 → N012 | `0aa23d0de1baee7836399db366b1d1735964528f` | `489fc7640d51e103756f0e54414c598cc4373a68` |
| D068 → N013 | `bc44030355e4cc5e3f36a35f7b442043dae8e04f` | `386faff7464e4100c821045ad9a1c52e8882e305` |

N063 是另一格式的 TTF；只能确认原生 OSD 源码引用它，不能由名称/文档推导它与旧 WOFF2 的字形、度量或子集完全一致。N037 当前只处理 TTF 的 name 表，不能单独重建完整的“六个 WOFF2 → TTF”来源链。

### 2.3 桥源恢复锚点

备份恢复演练中的两个源文件重新计算的 blob OID 与 HEAD 相同：

| 删除项 | HEAD / 演练副本相同 blob OID | 建议恢复目标（尚未创建） |
|---|---|---|
| D044 | `3aaa6997dcde86b55eb6e179449919d8bbc117ba` | `native/app/lhm-bridge/Program.cs` |
| D045 | `3f34426bba7c06f20cdb3addae842e8138d6f21d` | `native/app/lhm-bridge/lhm-bridge.csproj` |

演练副本位于备份根的 `restore-drill/legacy-head/src-tauri/lhm-bridge/`。D045 的 HEAD 配置为 `net8.0`、`PublishAot=true`、`LibreHardwareMonitorLib=0.9.6`。这仅证明源可恢复；**未证明该版本能重现 N097 的现存 exe**。HEAD `TempSnapshot` 不含历史进展文档所称的 `igpu_power`，必须另查现存二进制对应源码版本与构建记录。

## 3. 删除项逐项台账（105）

下表路径均为原仓库相对路径，当前已不存在；“HEAD”表示可恢复上述基线版本。替代列中的 N 编号指第 5 节现存文件；“功能”只表示源码职责映射，未验证行为等价。

### 3.1 旧入口、工具与公共资源（D001–D024）

| ID | 原路径 | 用途 / 替代位置与证据边界 | 主处置 |
|---|---|---|---|
| D001 | `.github/workflows/release.yml` | 旧发布流水线；原生没有已核验的新 CI，HEAD 留档，不照搬发布 | 退出新构建 |
| D002 | `.tauri/nanostat.key.pub` | 旧签名公钥资料；只保留 HEAD 恢复性，不公开内容、不混入原生签名链 | 需归档 |
| D003 | `.vscode/extensions.json` | 旧编辑器推荐；无运行时替代需求，HEAD 留档 | 需归档 |
| D004 | `README-zh.md` | 旧中文说明；当前入口为 M002，旧能力描述仅作历史 | 需归档 |
| D005 | `index.html` | 旧主 Web 页面入口；职责转 N055/N095，非字节迁移 | 退出新构建 |
| D006 | `overlay.html` | 旧 Web 浮层入口；职责转 N057，非 Web 文档复用 | 退出新构建 |
| D007 | `package-lock.json` | 旧 Node 锁文件；新依赖锁为 N015，不能视为等价转换 | 退出新构建 |
| D008 | `package.json` | 旧前端工具/依赖入口；原生 crate 为 N016 | 退出新构建 |
| D009 | `public/assets/show.png` | 旧展示图；新说明图为 N004–N006，未做图像等价核验 | 需归档 |
| D010 | `public/icons/128x128.png` | 图标；N023 逐字节相同 | 复用改写 |
| D011 | `public/icons/32x32.png` | 图标；N024 逐字节相同 | 复用改写 |
| D012 | `public/icons/48x48.png` | 旧尺寸图标；未发现同 blob 当前副本，HEAD 保留 | 需归档 |
| D013 | `public/tauri.svg` | 旧框架标识资源；无原生构建需求 | 退出新构建 |
| D014 | `public/vite.svg` | 旧构建工具标识资源；无原生构建需求 | 退出新构建 |
| D015 | `scripts/generate-ico.js` | 旧 ICO 生成工具；现用 N020，重生成流程另定 | 需归档 |
| D016 | `scripts/generate-icons.js` | 旧多尺寸图标生成工具；现用 N023/N024 | 需归档 |
| D017 | `scripts/subset-fonts.py` | 旧字体子集工具；不能把 N037 的 name 表修复视为完整替代 | 需归档 |
| D018 | `scripts/生成图标.md` | 旧图标生成说明；HEAD 留档 | 需归档 |
| D019 | `splash.html` | 旧 Web 启动画面；未见同等原生启动页承诺 | 退出新构建 |
| D020 | `src-tauri/.gitignore` | 旧 Tauri 输出忽略；M001/N014 接替当前忽略规则 | 退出新构建 |
| D021 | `src-tauri/Cargo.lock` | 旧后端依赖锁；N015 是新的原生锁，不等价 | 退出新构建 |
| D022 | `src-tauri/Cargo.toml` | 旧 Tauri crate；当前入口 N016，核心库尚未独立成 crate | 退出新构建 |
| D023 | `src-tauri/build.rs` | 旧 Tauri 构建入口；职责转 N025/N026，不保留旧框架入口 | 退出新构建 |
| D024 | `src-tauri/capabilities/default.json` | Tauri IPC 权限配置；不适用于 Slint/Win32 | 退出新构建 |

### 3.2 旧平台图标与桥源（D025–D045）

| ID | 原路径 | 用途 / 替代位置与证据边界 | 主处置 |
|---|---|---|---|
| D025 | `src-tauri/icons/128x128.png` | 主窗口图标；N023 逐字节相同，与 D010 同 blob | 复用改写 |
| D026 | `src-tauri/icons/128x128@2x.png` | 旧高分辨率图标；无当前同 blob，HEAD 保留 | 需归档 |
| D027 | `src-tauri/icons/32x32.png` | 托盘图标；N024 逐字节相同，与 D011 同 blob | 复用改写 |
| D028 | `src-tauri/icons/48x48.png` | 旧尺寸图标；HEAD 保留 | 需归档 |
| D029 | `src-tauri/icons/Square107x107Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D030 | `src-tauri/icons/Square142x142Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D031 | `src-tauri/icons/Square150x150Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D032 | `src-tauri/icons/Square284x284Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D033 | `src-tauri/icons/Square30x30Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D034 | `src-tauri/icons/Square310x310Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D035 | `src-tauri/icons/Square44x44Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D036 | `src-tauri/icons/Square71x71Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D037 | `src-tauri/icons/Square89x89Logo.png` | 旧平台打包尺寸资源；HEAD 保留 | 需归档 |
| D038 | `src-tauri/icons/StoreLogo.png` | 旧商店标识；HEAD 保留 | 需归档 |
| D039 | `src-tauri/icons/icon.icns` | 旧 macOS 图标；Windows 原生不消费，HEAD 保留 | 需归档 |
| D040 | `src-tauri/icons/icon.ico` | Windows 图标；N020 逐字节相同，由 N022 引用 | 复用改写 |
| D041 | `src-tauri/icons/icon.png` | 旧图标原始资源；未发现同 blob 当前副本，HEAD 保留 | 需归档 |
| D042 | `src-tauri/icons/icon.svg` | 旧矢量图标源；未发现同 blob 当前副本，HEAD 保留 | 需归档 |
| D043 | `src-tauri/installer-hooks.nsh` | 旧 NSIS 安装钩子；N040 不是等价 NSIS 安装器 | 退出新构建 |
| D044 | `src-tauri/lhm-bridge/Program.cs` | 温度/功耗 JSON Lines 桥源；建议恢复至 native/app/lhm-bridge，版本匹配待查 | 需恢复桥源 |
| D045 | `src-tauri/lhm-bridge/lhm-bridge.csproj` | .NET 8 NativeAOT/LHM 依赖声明；与 D044 一并恢复，不可只留 exe | 需恢复桥源 |

### 3.3 旧 Rust 采集与壳（D046–D059）

| ID | 原路径 | 用途 / 替代位置与证据边界 | 主处置 |
|---|---|---|---|
| D046 | `src-tauri/src/hardware/cpu.rs` | CPU 采集；N099 逐字节相同 | 复用改写 |
| D047 | `src-tauri/src/hardware/disk.rs` | 磁盘采集；N100 同职责但 blob 不同 | 复用改写 |
| D048 | `src-tauri/src/hardware/display.rs` | 主显示器模式；N101 逐字节相同 | 复用改写 |
| D049 | `src-tauri/src/hardware/fps.rs` | ETW 帧率；N103 已改写，并关联 N098/N102/N104/N111/N112 | 复用改写 |
| D050 | `src-tauri/src/hardware/game.rs` | 前台游戏识别；N105 已改写，不宣称识别等价 | 复用改写 |
| D051 | `src-tauri/src/hardware/gpu.rs` | GPU 采集；N106 逐字节相同 | 复用改写 |
| D052 | `src-tauri/src/hardware/lhm.rs` | 桥生命周期；N107 已改写且仍含 Tauri，由 N025 生成适配 | 复用改写 |
| D053 | `src-tauri/src/hardware/memory.rs` | 内存采集；N108 逐字节相同 | 复用改写 |
| D054 | `src-tauri/src/hardware/mod.rs` | 模块聚合与采样；N109 已改写，由 N025 重定向模块 | 复用改写 |
| D055 | `src-tauri/src/hardware/network.rs` | 网络采集；N110 逐字节相同 | 复用改写 |
| D056 | `src-tauri/src/hardware/types.rs` | 数据/设置契约；N113 已改写，兼容性未测试 | 复用改写 |
| D057 | `src-tauri/src/lib.rs` | 旧应用库/接线；职责拆至 N051/N052/N059；N114 仅短库入口并非等价替代 | 复用改写 |
| D058 | `src-tauri/src/main.rs` | 旧 Tauri 启动；N055 为独立原生启动入口 | 退出新构建 |
| D059 | `src-tauri/tauri.conf.json` | 旧窗口/打包/更新配置；拆至 N016/N021/N022/N095，更新未迁移验收 | 退出新构建 |

### 3.4 旧前端与资产（D060–D105）

| ID | 原路径 | 用途 / 替代位置与证据边界 | 主处置 |
|---|---|---|---|
| D060 | `src/App.tsx` | 主界面编排；功能转 N051/N095 | 复用改写 |
| D061 | `src/api/hardware.ts` | 前后端桥；功能转 N051/N052/N060，取消旧 IPC 入口 | 复用改写 |
| D062 | `src/assets/avatar.png` | 旧关于/身份图；当前无同 blob，HEAD 保留 | 需归档 |
| D063 | `src/assets/fonts/noto-sans-sc-chinese-simplified-400-normal.woff2` | 中文 400；N008 同名但字节不同，源/子集关系未知 | 需核查 |
| D064 | `src/assets/fonts/noto-sans-sc-chinese-simplified-500-normal.woff2` | 中文 500；N009 同名但字节不同 | 需核查 |
| D065 | `src/assets/fonts/noto-sans-sc-chinese-simplified-700-normal.woff2` | 中文 700；N010 同名但字节不同，不能当作 N063 等价证明 | 需核查 |
| D066 | `src/assets/fonts/noto-sans-sc-latin-400-normal.woff2` | Latin 400；N011 同名但字节不同 | 需核查 |
| D067 | `src/assets/fonts/noto-sans-sc-latin-500-normal.woff2` | Latin 500；N012 同名但字节不同 | 需核查 |
| D068 | `src/assets/fonts/noto-sans-sc-latin-700-normal.woff2` | Latin 700；N013 同名但字节不同 | 需核查 |
| D069 | `src/assets/r_alipay_qr.jpg` | 旧赞助二维码；不恢复展示、不公开图像，HEAD 保留 | 需归档 |
| D070 | `src/assets/r_wechat_qr.jpg` | 旧赞助二维码；不恢复展示、不公开图像，HEAD 保留 | 需归档 |
| D071 | `src/assets/react.svg` | 旧框架标识；无原生需求 | 退出新构建 |
| D072 | `src/components/MonitorBar.tsx` | 监控条/预览；功能转 N062/N057/N058 | 复用改写 |
| D073 | `src/components/OverlayPanel.tsx` | Web 浮层；功能转 N057/N058，非同一窗口实现 | 复用改写 |
| D074 | `src/components/SettingsDialog.tsx` | 旧详细设置；当前监控页注释明示弹窗已移除，只有部分内联设置，不能宣称完整替代 | 需核查 |
| D075 | `src/components/Sidebar.tsx` | 导航侧栏；功能转 N095 | 复用改写 |
| D076 | `src/components/TitleBar.tsx` | 窗口/主题标题栏；功能转 N095/N051/N056 | 复用改写 |
| D077 | `src/components/UpdateButton.tsx` | 旧更新入口；当前标题栏已移除，原生更新通道未交付证明 | 需核查 |
| D078 | `src/components/UpdateDialog.tsx` | 旧更新流程；无已验证的原生替代，不接旧更新器覆盖自身 | 需核查 |
| D079 | `src/components/hardware/CpuCard.tsx` | CPU 卡片；功能转 N064/N060 | 复用改写 |
| D080 | `src/components/hardware/DiskCard.tsx` | 磁盘卡片；功能转 N064/N060 | 复用改写 |
| D081 | `src/components/hardware/GpuCard.tsx` | GPU 卡片；功能转 N064/N060 | 复用改写 |
| D082 | `src/components/hardware/HardwareOverviewSection.tsx` | 设备概览；功能转 N064/N060 | 复用改写 |
| D083 | `src/components/hardware/MemoryCard.tsx` | 内存卡片；功能转 N064/N060 | 复用改写 |
| D084 | `src/components/hardware/NetworkCard.tsx` | 网络卡片；功能转 N064/N060 | 复用改写 |
| D085 | `src/components/hardware/index.ts` | TS 组件导出聚合；原生 import 不复用该入口 | 退出新构建 |
| D086 | `src/components/ui/Checkbox.tsx` | 旧复选框交互；控件职责转 N062/N096，详细设置完整性另查 | 复用改写 |
| D087 | `src/hooks/useAppVersion.ts` | 版本读取；功能转 N016/N060/N061，不证明版本口径统一 | 复用改写 |
| D088 | `src/hooks/useHardwareData.ts` | 数据轮询；功能转 N051/N052/N060 | 复用改写 |
| D089 | `src/hooks/useMonitorSettings.ts` | 设置状态与持久化；功能转 N051/N059 | 复用改写 |
| D090 | `src/hooks/useTheme.tsx` | 三态主题；功能转 N056/N062/N095 | 复用改写 |
| D091 | `src/main.tsx` | React 主入口；N055 替代应用入口而非复用 TS | 退出新构建 |
| D092 | `src/overlay.tsx` | React 浮层入口；N057 替代窗口实现 | 退出新构建 |
| D093 | `src/pages/AboutPage.tsx` | 关于页；当前 N061 新实现，非逐项/逐字节照搬 | 复用改写 |
| D094 | `src/pages/HomePage.tsx` | 硬件总览页；功能转 N064 | 复用改写 |
| D095 | `src/pages/MonitorPage.tsx` | 监控页；功能转 N096，历史详细设置不等于现状 | 复用改写 |
| D096 | `src/styles/globals.css` | Web 全局风格；设计语义转 N062/N064/N095/N096 | 复用改写 |
| D097 | `src/styles/monitor-bar.css` | 监控条布局；功能转 N062/N057/N058，未做像素验收 | 复用改写 |
| D098 | `src/styles/overlay.css` | Web 浮层样式；功能转 N057，非 CSS 复用 | 复用改写 |
| D099 | `src/types/hardware.ts` | TS 数据契约；转 Rust N113 与 Slint N062/N060，需后续契约测试 | 复用改写 |
| D100 | `src/utils/format.ts` | 格式化显示；功能转 N058/N060 | 复用改写 |
| D101 | `src/utils/overlayItems.ts` | OSD 显示项/顺序规则；功能转 N058/N059/N060 | 复用改写 |
| D102 | `src/vite-env.d.ts` | Vite 类型环境；原生无该依赖 | 退出新构建 |
| D103 | `tsconfig.json` | 前端 TypeScript 配置；原生无该编译链 | 退出新构建 |
| D104 | `tsconfig.node.json` | Node 侧 TypeScript 配置；原生无该编译链 | 退出新构建 |
| D105 | `vite.config.ts` | Vite 构建配置；原生入口 N026，不执行旧前端构建 | 退出新构建 |

## 4. 修改项台账（2）

| ID | 当前路径 | 用途 / 当前替代与待办 | 主处置 |
|---|---|---|---|
| M001 | [.gitignore][ignore] | 原生 target/dist/runtime 与密钥忽略；不能让 build/、.runtime/ 或 dist/ 的忽略规则被误读为“备份已存在”。当前 blob `6152a43daed8a7b77c8e49d7d448822a75a35566` | 复用改写 |
| M002 | [README.md][readme] | 原生入口及截图；注明开发中但仍有详细设置、无需 UAC、构建资源完整性等与现场不一致处。当前 blob `1aec344b93e094e8fa267aeca28d68e3519da172` | 需核查 |

## 5. 未跟踪项逐项台账（117）

所有 N 项都必须由主会话审查后决定 checkpoint；**未跟踪不是可丢弃**。除第 2.1 节列明的 9 项外，均无 HEAD 字节匹配。链接指向本机实际仓库完整路径，避免从 docs/、notes/、scripts/ 多级目录误算相对引用；N 编号用于本台账内部映射。

### 5.1 许可、文档与字体源（N001–N013）

| ID | 当前路径 | 用途 / 替代与处置说明 | 主处置 |
|---|---|---|---|
| N001 | [Licenses/NanoStat-MIT.txt][n001] | 上游自有代码的 MIT 许可正文；须随分发正确携带（当前项目新增与重构代码已另采用 MITNC-1.0，见根 LICENSE） | 复用改写 |
| N002 | [docs/PRESENTMON_NEXT.md][n002] | 旧 1.5.1 PresentMon 交付/归因历史；保留数据边界，失效路径不算当前验收 | 需归档 |
| N003 | [docs/PROGRESS.md][n003] | 旧 WebView 进展与历史证据索引；不要当作当前机器/当前 HEAD 的验证结果 | 需归档 |
| N004 | [docs/screenshots/game-monitor.png][n004] | README 游戏页示意；不证明真实游戏指标/当前完整功能 | 复用改写 |
| N005 | [docs/screenshots/overview.png][n005] | README 总览示意；未在本轮复核图像来源或数据 | 复用改写 |
| N006 | [docs/screenshots/settings.png][n006] | 历史详细设置示意；应与当前弹窗已移除的状态一起说明 | 复用改写 |
| N007 | [fonts/src/LICENSE][n007] | SIL OFL 1.1 正文；字体来源/分发映射不可丢弃，不能因 NOTICE 旧说法删除 | 复用改写 |
| N008 | [fonts/src/package/files/noto-sans-sc-chinese-simplified-400-normal.woff2][n008] | 中文 400 源候选；与 D063 字节不同，来源/子集关系待查 | 需核查 |
| N009 | [fonts/src/package/files/noto-sans-sc-chinese-simplified-500-normal.woff2][n009] | 中文 500 源候选；与 D064 字节不同 | 需核查 |
| N010 | [fonts/src/package/files/noto-sans-sc-chinese-simplified-700-normal.woff2][n010] | 中文 700 源候选；与 D065 字节不同，TTF 派生链未证明 | 需核查 |
| N011 | [fonts/src/package/files/noto-sans-sc-latin-400-normal.woff2][n011] | Latin 400 源候选；与 D066 字节不同 | 需核查 |
| N012 | [fonts/src/package/files/noto-sans-sc-latin-500-normal.woff2][n012] | Latin 500 源候选；与 D067 字节不同 | 需核查 |
| N013 | [fonts/src/package/files/noto-sans-sc-latin-700-normal.woff2][n013] | Latin 700 源候选；与 D068 字节不同 | 需核查 |

### 5.2 原生构建、资源和记录（N014–N035）

| ID | 当前路径 | 用途 / 替代与处置说明 | 主处置 |
|---|---|---|---|
| N014 | [native-prototype/.gitignore][n014] | 原生 target/dist/.runtime 输出忽略；保留，不能视为输出已备份 | 复用改写 |
| N015 | [native-prototype/Cargo.lock][n015] | 原生依赖锁；新锁不是 D021 的字节迁移，未执行 locked 构建 | 复用改写 |
| N016 | [native-prototype/Cargo.toml][n016] | 当前独立 crate 1.5.0，Slint=1.19.1；保留原生构建入口 | 复用改写 |
| N017 | [native-prototype/NOTICE.md][n017] | 许可/组件总说明；字体、Slint 入口与完整许可路径有过时声明，见 U02/U04 | 需核查 |
| N018 | [native-prototype/README.md][n018] | 原生说明；设置弹窗链接、helper DLL、原版保留位置等需与当前树同步 | 需核查 |
| N019 | [native-prototype/VERIFICATION.md][n019] | 历史 r11 与后续专项结果；证据目录缺失，不升级为本轮通过 | 需归档 |
| N020 | [native-prototype/assets/app.ico][n020] | Windows 资源图标；与 D040 逐字节相同 | 复用改写 |
| N021 | [native-prototype/assets/app.manifest][n021] | DPI/执行级别；requireAdministrator 与“不发 UAC”文档冲突，身份版本也不同 | 需核查 |
| N022 | [native-prototype/assets/app.rc][n022] | ICO、manifest、1.5.0.0 版本资源；保留原生资源接线，未编译验证 | 复用改写 |
| N023 | [native-prototype/assets/icons/128x128.png][n023] | 主窗口图标；与 D010/D025 逐字节相同，N095 引用 | 复用改写 |
| N024 | [native-prototype/assets/icons/32x32.png][n024] | 托盘图标；与 D011/D027 逐字节相同，N095 引用 | 复用改写 |
| N025 | [native-prototype/build-support.rs][n025] | 读采集源、生成 OUT_DIR、适配 Tauri；监听路径少 app 一级，见 U06 | 需核查 |
| N026 | [native-prototype/build.rs][n026] | 适配器+Slint 编译+rc.exe 资源入口；仅静态审阅，未执行 | 复用改写 |
| N027 | [native-prototype/licenses/Apache-2.0.txt][n027] | 第三方 Apache 许可正文；保留，当前未与上游再次逐字节核验 | 复用改写 |
| N028 | [native-prototype/licenses/MPL-2.0.txt][n028] | MPL 许可正文；保留并与源码获取说明配套 | 复用改写 |
| N029 | [native-prototype/licenses/THIRD-PARTY-RUST.md][n029] | 旧编译集/许可声明表；不是全部组件正文、版权行与 NOTICE 完整性的证明 | 需核查 |
| N030 | [native-prototype/notes/core.md][n030] | 采集适配/生命周期历史交接；保留接口意图，失效旧盘符链接需后续标注 | 需归档 |
| N031 | [native-prototype/notes/license-audit.md][n031] | 历史许可问题/判断；字体不分发结论已过时，不作删除许可依据 | 需归档 |
| N032 | [native-prototype/notes/osd.md][n032] | OSD API/历史专项验收；保留，不代表当前二进制通过 | 需归档 |
| N033 | [native-prototype/notes/parity-hardware.md][n033] | 硬件页对齐交接；旧引用/截图仅历史依据 | 需归档 |
| N034 | [native-prototype/notes/parity-monitor.md][n034] | 监控页/设置弹层历史合同；当前弹窗已移除，不能直接宣布仍全覆盖 | 需归档 |
| N035 | [native-prototype/resource_root_check.rs][n035] | 资源根检查候选；未见接入，tool_at 的 0..=up 比注释多上溯一级 | 需核查 |

### 5.3 脚本（N036–N050；全部未执行）

| ID | 当前路径 | 用途 / 替代与处置说明 | 主处置 |
|---|---|---|---|
| N036 | [native-prototype/scripts/analyze-hardware-capture.ps1][n036] | 分析尺寸/渲染/数字区域颜色；供后续验收，未产出本轮证据 | 复用改写 |
| N037 | [native-prototype/scripts/build-osd-font.py][n037] | 修复 TTF name 表；保留，不是完整字体子集生成流程 | 复用改写 |
| N038 | [native-prototype/scripts/build-third-party-licenses.py][n038] | 从锁、registry、fingerprint 生成许可表；依赖本机缓存和历史编译产物 | 需核查 |
| N039 | [native-prototype/scripts/capture-parity.ps1][n039] | UI 截图/事件证据采集；需后续对齐当前 UI，不执行 | 复用改写 |
| N040 | [native-prototype/scripts/install-native.ps1][n040] | 独立安装/快捷方式脚本；有扁平桥回退但许可复制不完整，可能覆盖现有安装，不执行 | 需核查 |
| N041 | [native-prototype/scripts/package-native.ps1][n041] | 便携打包/证据闸；桥源、许可、旧 dist 与证据路径缺失，不能称可用 | 需核查 |
| N042 | [native-prototype/scripts/paths.ps1][n042] | 多级资源定位；bridgePublish 不对应当前扁平桥，注释 build/ 归档无现场支撑 | 需核查 |
| N043 | [native-prototype/scripts/verify-drag-multi.ps1][n043] | 横向多格连续拖动验证；保留待后续测试 | 复用改写 |
| N044 | [native-prototype/scripts/verify-drag-right.ps1][n044] | 监控芯片向右拖动验证；保留待后续测试 | 复用改写 |
| N045 | [native-prototype/scripts/verify-drag.ps1][n045] | 历史设置行物理拖动验证；目标弹窗已移除，需改验收范围 | 复用改写 |
| N046 | [native-prototype/scripts/verify-failure-ui.ps1][n046] | 配置路径阻塞/失败 UI 验证；保留待后续测试 | 复用改写 |
| N047 | [native-prototype/scripts/verify-handoff.ps1][n047] | 窄窗口/主题/颜色交接验证；依赖 N036 | 复用改写 |
| N048 | [native-prototype/scripts/verify-parity-ui.ps1][n048] | 界面/保存/托盘相关交互回归；旧弹窗断言须与当前功能对齐 | 复用改写 |
| N049 | [native-prototype/scripts/verify-tray.ps1][n049] | 原生托盘/退出失败恢复验证；保留待后续测试 | 复用改写 |
| N050 | [native-prototype/scripts/verify-ui.ps1][n050] | 转调 N048 的兼容入口；不等于已验收 | 复用改写 |

### 5.4 原生源码与界面（N051–N064）

| ID | 当前路径 | 用途 / 替代与处置说明 | 主处置 |
|---|---|---|---|
| N051 | [native-prototype/src/app.rs][n051] | 应用生命周期、采样、草稿保存/回滚与窗口接线；功能迁移，未运行 | 复用改写 |
| N052 | [native-prototype/src/collector.rs][n052] | 可信资源根、桥/PresentMon 启停；读取 native/app 资源，未验证运行 | 复用改写 |
| N053 | [native-prototype/src/etw_reap.rs][n053] | 原生侧 ETW 残留会话清理接线；保留，未执行清理 | 复用改写 |
| N054 | [native-prototype/src/hardware.rs][n054] | include OUT_DIR/hardware_mod.rs；并非已独立核心库依赖 | 复用改写 |
| N055 | [native-prototype/src/main.rs][n055] | 原生入口、参数、独立配置/资源定位与诊断；不执行 | 复用改写 |
| N056 | [native-prototype/src/native_ui.rs][n056] | 系统主题/字体、剪贴板、工作区及 UI 偏好；功能迁移 | 复用改写 |
| N057 | [native-prototype/src/osd.rs][n057] | Win32 OSD 绘制/生命周期/字体；明确 include N063，行为未测 | 复用改写 |
| N058 | [native-prototype/src/presentation.rs][n058] | 数据可信度、显示项、配色/格式化与 FG 门控；功能迁移 | 复用改写 |
| N059 | [native-prototype/src/settings.rs][n059] | 设置持久化、规范化与事务；不能自动等同旧配置迁移 | 复用改写 |
| N060 | [native-prototype/src/ui_bridge.rs][n060] | Rust–Slint 模型、设备显示、格式化及传感器行同步 | 复用改写 |
| N061 | [native-prototype/ui/about.slint][n061] | 关于/版本/许可界面，含 AboutSlint；保留，不等于许可文件已齐 | 复用改写 |
| N062 | [native-prototype/ui/common.slint][n062] | Theme/AppData/MonitorData、共用控件、图标、OSD 预览 | 复用改写 |
| N063 | [native-prototype/ui/fonts/nanostat-sans-bold.ttf][n063] | 内嵌 OSD TTF；来源/完整再生成链和许可交付需核查，不可归为闲置历史 | 需核查 |
| N064 | [native-prototype/ui/hardware.slint][n064] | 硬件总览/卡片原生 UI；功能迁移，未宣称视觉等价 | 复用改写 |

### 5.5 界面图标（N065–N094；30 项）

以下 30 个 SVG 都由 N062 的图标选择表达式引用；没有 HEAD 字节匹配。用途按图标语义及引用记录，不表示每个都在当前页面可见。**全部保留为复用候选；Lucide/Feather 许可缺口 U02 共同适用，不因退出 React 而丢弃署名义务。**

| ID | 当前路径 | 用途 / 替代位置 | 主处置 |
|---|---|---|---|
| N065 | [native-prototype/ui/icons/activity.svg][n065] | 活动/产品导航图标 → N062 | 复用改写 |
| N066 | [native-prototype/ui/icons/arrowdown.svg][n066] | 下箭头图标 → N062 | 复用改写 |
| N067 | [native-prototype/ui/icons/check.svg][n067] | 勾选/确认图标 → N062 | 复用改写 |
| N068 | [native-prototype/ui/icons/clock.svg][n068] | 时间图标 → N062 | 复用改写 |
| N069 | [native-prototype/ui/icons/close.svg][n069] | 关闭图标 → N062 | 复用改写 |
| N070 | [native-prototype/ui/icons/cloud.svg][n070] | 云/兜底图标 → N062 | 复用改写 |
| N071 | [native-prototype/ui/icons/copy.svg][n071] | 复制/还原图标 → N062 | 复用改写 |
| N072 | [native-prototype/ui/icons/cpu.svg][n072] | CPU 图标 → N062 | 复用改写 |
| N073 | [native-prototype/ui/icons/disk.svg][n073] | 磁盘图标 → N062 | 复用改写 |
| N074 | [native-prototype/ui/icons/down.svg][n074] | 向下操作图标 → N062 | 复用改写 |
| N075 | [native-prototype/ui/icons/download.svg][n075] | 下载图标 → N062 | 复用改写 |
| N076 | [native-prototype/ui/icons/eye.svg][n076] | 显示图标 → N062 | 复用改写 |
| N077 | [native-prototype/ui/icons/eyeoff.svg][n077] | 隐藏图标 → N062 | 复用改写 |
| N078 | [native-prototype/ui/icons/github.svg][n078] | 仓库链接图标 → N062 | 复用改写 |
| N079 | [native-prototype/ui/icons/gpu.svg][n079] | GPU 图标 → N062 | 复用改写 |
| N080 | [native-prototype/ui/icons/grip.svg][n080] | 拖动手柄图标 → N062 | 复用改写 |
| N081 | [native-prototype/ui/icons/laptop.svg][n081] | 跟随系统主题图标 → N062 | 复用改写 |
| N082 | [native-prototype/ui/icons/left.svg][n082] | 左向/收起图标 → N062 | 复用改写 |
| N083 | [native-prototype/ui/icons/memory.svg][n083] | 内存图标 → N062 | 复用改写 |
| N084 | [native-prototype/ui/icons/minus.svg][n084] | 减少/最小化图标 → N062 | 复用改写 |
| N085 | [native-prototype/ui/icons/monitor.svg][n085] | 显示器/监控图标 → N062 | 复用改写 |
| N086 | [native-prototype/ui/icons/moon.svg][n086] | 深色主题图标 → N062 | 复用改写 |
| N087 | [native-prototype/ui/icons/package.svg][n087] | 包/版本图标 → N062 | 复用改写 |
| N088 | [native-prototype/ui/icons/refresh.svg][n088] | 刷新图标 → N062 | 复用改写 |
| N089 | [native-prototype/ui/icons/right.svg][n089] | 右向/展开图标 → N062 | 复用改写 |
| N090 | [native-prototype/ui/icons/settings.svg][n090] | 设置图标 → N062 | 复用改写 |
| N091 | [native-prototype/ui/icons/square.svg][n091] | 最大化图标 → N062 | 复用改写 |
| N092 | [native-prototype/ui/icons/sun.svg][n092] | 浅色主题图标 → N062 | 复用改写 |
| N093 | [native-prototype/ui/icons/up.svg][n093] | 向上操作图标 → N062 | 复用改写 |
| N094 | [native-prototype/ui/icons/wifi.svg][n094] | 网络图标 → N062 | 复用改写 |

### 5.6 原生页面与采集资源（N095–N117）

| ID | 当前路径 | 用途 / 替代与处置说明 | 主处置 |
|---|---|---|---|
| N095 | [native-prototype/ui/main.slint][n095] | 主窗口、侧栏、标题栏、托盘；只 import common/hardware/monitor/about | 复用改写 |
| N096 | [native-prototype/ui/monitor.slint][n096] | 监控布局预览/内联配置/芯片；注释确认旧设置弹窗已移除 | 复用改写 |
| N097 | [native/app/lhm-bridge.exe][n097] | 扁平运行桥；现存二进制需保留，来源/对应源码与可复现性未证实 | 需核查 |
| N098 | [native/app/src/hardware/api_detect.rs][n098] | API/FG 配置证据探测；本 HEAD 无同名旧文件，不推断 FG 生效 | 复用改写 |
| N099 | [native/app/src/hardware/cpu.rs][n099] | CPU 采集；与 D046 逐字节相同 | 复用改写 |
| N100 | [native/app/src/hardware/disk.rs][n100] | 磁盘采集；与 D047 不同，功能迁移需后续回归 | 复用改写 |
| N101 | [native/app/src/hardware/display.rs][n101] | 主显示模式；与 D048 逐字节相同 | 复用改写 |
| N102 | [native/app/src/hardware/etw_sessions.rs][n102] | ETW 会话回收实现；本 HEAD 无同名旧文件，未执行 | 复用改写 |
| N103 | [native/app/src/hardware/fps.rs][n103] | ETW PID Present/显示通道；与 D049 不同，不宣称实际游戏指标可信度已测 | 复用改写 |
| N104 | [native/app/src/hardware/frame_stats.rs][n104] | 纯帧间隔统计；本 HEAD 无同名旧文件，算法测试未运行 | 复用改写 |
| N105 | [native/app/src/hardware/game.rs][n105] | 同一 HWND/PID 的前台游戏启发式识别；与 D050 不同 | 复用改写 |
| N106 | [native/app/src/hardware/gpu.rs][n106] | NVML/WMI GPU 采集；与 D051 逐字节相同 | 复用改写 |
| N107 | [native/app/src/hardware/lhm.rs][n107] | 桥进程/JSON 状态；与 D052 不同且仍有 tauri::，依赖 N025 适配 | 复用改写 |
| N108 | [native/app/src/hardware/memory.rs][n108] | 内存采集；与 D053 逐字节相同 | 复用改写 |
| N109 | [native/app/src/hardware/mod.rs][n109] | 15 子模块聚合与采样入口；与 D054 不同，子模块文件均在当前树 | 复用改写 |
| N110 | [native/app/src/hardware/network.rs][n110] | 网络采集；与 D055 逐字节相同 | 复用改写 |
| N111 | [native/app/src/hardware/presentmon.rs][n111] | 固定 PresentMon 版本/哈希/PIPE 控制；仍有 tauri::，N025 适配 | 复用改写 |
| N112 | [native/app/src/hardware/presentmon_data.rs][n112] | CSV 解码/显示面归因/FG 标签门控；本 HEAD 无同名旧文件 | 复用改写 |
| N113 | [native/app/src/hardware/types.rs][n113] | 数据与监控设置契约；与 D056 不同 | 复用改写 |
| N114 | [native/app/src/lib.rs][n114] | 框架无关库意图，仅 pub mod hardware；无配套 crate/collector，文档意图尚未落地 | 需核查 |
| N115 | [native/app/tools/PresentMon-2.6.0-x64.exe][n115] | 固定版本外部工具；存在但本轮未验其 SHA-256/签名/执行，不能仅凭文件名认可来源 | 需核查 |
| N116 | [native/app/tools/PresentMon-LICENSE.txt][n116] | PresentMon 许可；必须与 N115 同步保留和交付 | 复用改写 |
| N117 | [native/app/tools/PresentMon-THIRD-PARTY.txt][n117] | PresentMon 第三方声明；不能当作冗余文本丢弃 | 复用改写 |

## 6. 明确缺失、路径问题与剩余不确定项

### U01 — 桥源缺失，但不是应退出的 WebView 专属文件

- 当前只有 N097，未见 `native/app/lhm-bridge/Program.cs`、`native/app/lhm-bridge/lhm-bridge.csproj` 或原 publish 树。
- D044/D045 可从 HEAD 恢复；必须先保全，再核对是否为 N097 的真实来源。不能用“二进制可运行”替代源码和许可闭环，本轮也没有运行二进制。
- HEAD 桥协议与 N003 历史文档存在字段差异；N097 对应的更晚桥源、依赖锁/构建记录在哪里，**未知**。

### U02 — 许可闭环仍缺项，绝不能随旧前端一起丢弃

- N017/N041 引用的 `native-prototype/licenses/Slint-Royalty-free-2.0.md`、`native-prototype/licenses/Lucide-LICENSE.txt` 当前缺失，且不在本 HEAD；恢复位置/可信来源待查。30 个 SVG 仍在原生 UI 使用。
- `native-prototype/licenses/Noto-Sans-SC-OFL.txt` 与 `native-prototype/licenses/NanoStat-MIT.txt` 当前也不存在，但正文分别有 N007、N001/[根 LICENSE][license] 可供后续正确映射；不是“所有许可全丢了”。
- N041 还依赖旧 dist 中的 `LibreHardwareMonitorLib.nuspec`；当前缺失。nuspec 不是 MPL 正文替代品；N028 正文已保留。
- N029 列出组件/许可选项，不能替代全部所需版权行、MIT/BSD/ISC/Zlib/Unicode 等正文与依赖 NOTICE；N038 也依赖缺失的 fingerprint 和本机 registry。完整性需重审，不能把旧“327 个编译 crate”当作当前已验证集合。
- .NET NativeAOT/第三方通知的具体交付要求与当前桥对应依赖版本仍待核实。本台账不提供法律合规保证。

### U03 — 打包/安装路径不闭合（多级目录逐层核算）

证据：[paths.ps1:14–20](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/paths.ps1#L14-L20>)、[package-native.ps1:57–88](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/package-native.ps1#L57-L88>)。

```text
PSScriptRoot = <repo>/native-prototype/scripts
root         = <repo>/native-prototype
original     = <repo>
bridgePublish = <repo>/native/app/lhm-bridge/bin/Release/net8.0/win-x64/publish
当前桥         = <repo>/native/app/lhm-bridge.exe
publish/../../Program.cs 实际落在：
<repo>/native/app/lhm-bridge/bin/Release/net8.0/Program.cs
不是建议恢复的 <repo>/native/app/lhm-bridge/Program.cs
```

- N041 没有 N040 的扁平桥回退，且上面的桥源相对定位本身错误；即使把源码放回项目根，也不会自动修好该复制路径。
- N041 要求 `fonts/src/assets/fonts/OFL.txt`，实际已保留的许可为 N007；还读已不存在的 `node_modules/lucide-react/LICENSE` 和旧 dist 的 Slint 许可/nuspec。
- N041 的必需 `.runtime/ui-parity/` 历史证据、target 主程序、旧 dist 内容均不在当前文件清单；不能为了让打包继续而伪造 passed JSON。
- [install-native.ps1:48–58](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/install-native.ps1#L48-L58>)只复制原生 licenses 目录现有内容，未把 N001/N007 自动映射进去；许可缺失不能被“安装脚本存在”掩盖。

### U04 — 字体来源和当前分发声明矛盾

- [osd.rs:1507](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/osd.rs#L1507>)明确 `include_bytes!("../ui/fonts/nanostat-sans-bold.ttf")`；N063 不是闲置资产。
- [NOTICE.md:11–15](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/NOTICE.md#L11-L15>)仍称字体不随包且 TTF 不参与构建，与当前源冲突；N031 的旧“字体义务解除”不能沿用。
- 六个 WOFF2 与旧版都不同，N037 只修 name 表；完整字体生成/合并/子集链、版权来源是否齐全及与旧字体实际等价关系仍未知。许可 N007 必须保留。

### U05 — 历史设置弹窗链接失效，不是当前 import 缺源

- N018 链接 `native-prototype/ui/settings-dialog.slint`，当前缺失、HEAD 无此路径。
- [monitor.slint:207](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/monitor.slint#L207>)明示“设置弹窗已移除”；[main.slint:1–5](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/main.slint#L1-L5>)没有 import 它。故**不能把该缺失判为当前构建必然缺源**。
- 但 M002/N018/N034、N006 截图及部分回归脚本仍描述详细弹窗；需确认当前功能范围与文档口径。不宣称完整详细设置已迁移，也不自动恢复已主动移除的 UI。

### U06 — 源码根与资源根须严格区分

```text
<repo>/native                         NANOSTAT_CORE_SOURCE_ROOT
<repo>/native/app                     NANOSTAT_CORE_RESOURCE_ROOT
<repo>/native/app/src/hardware        实际采集源
<repo>/native/app/tools               PresentMon 与其许可
```

- [build-support.rs:29–38](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/build-support.rs#L29-L38>)及 `prepare_at` 的读取路径指向实际采集目录；但 [build-support.rs:81–85](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/build-support.rs#L81-L85>)的 `source_root.join("src/hardware/{name}.rs")` 少 `app/`，增量重建监听有静态路径问题。没有运行构建确认表现。
- [resource_root_check.rs:18–29](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/resource_root_check.rs#L18-L29>)使用 `for _ in 0..=up`，与注释 `up=0` 表示根自身不符，多 pop 一级；全树检索未见它接入当前构建/主模块。不能把该文件的存在记作资源根“检查已通过”。

### U07 — 核心库独立化尚未由当前文件结构证明

- N114 宣称独立核心库/Workspace/collector API，但当前无根 Cargo workspace、无 `native/app/Cargo.toml`、无 `native/app/src/collector.rs`；这些不在本 HEAD。
- 实际入口是 N016→N026→N025→N054 的 OUT_DIR 适配链；N107/N111 仍含 Tauri 类型引用，再由 N025 做精确文本适配。
- 这不是“原生应用仍必须运行 WebView”的证明，但也是“核心已完全框架无关”的反证线索；源码直接依赖整理属于后续阶段，本阶段未改。

### U08 — 权限/版本说明冲突

- [app.manifest:12](<C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/assets/app.manifest#L12>)为 `requireAdministrator`；N026 会尝试把 N021 经 N022 编入程序。这与 M002/N017/N018 的“不发 UAC”叙述不一致。
- 未构建或运行，不能断言当前安装版是否嵌入该 manifest、是否实际弹 UAC。应先澄清产品要求和构建行为，不能用测试声明覆盖静态冲突。
- N016/N022 是 1.5.0/1.5.0.0，N021 identity 是 0.1.0.0，N041 元数据写 0.1.0，历史文档多为 1.5.1；版本口径待统一，不在台账阶段修改。

### U09 — 历史归档和验收证据并未随当前源码树完整出现

- `git ls-files --others --ignored --exclude-standard` 本轮没有列出忽略文件；glob 列出的原始工作树为 120 个文件（117 未跟踪 + 2 修改 + 1 不变 LICENSE）。没有据此宣称已检查外部安装/缓存目录。
- N025/N042/N114 的注释称旧壳停放于 `build/`，但当前未见其归档文件；真正已知恢复锚是 HEAD 和上述外部备份，**不能把空泛注释当作第二份完整备份**。
- N019/N030–N034 引用的 `.runtime/`、dist、旧盘符历史记录没有在当前树找到；历史截图/运行日志完整性、对应二进制是否仍存，未知。本轮没有外推为功能已丢失，也没有伪造验收通过。

### U10 — 文档提到但不在该 HEAD 的其他旧文件

明确检索后，本 HEAD 和当前工作树都未见下列文档引用的文件：

```text
src/utils/monitorSettings.ts
src/utils/monitorColors.ts
scripts/test-theme.mjs
scripts/deliver.ps1
```

它们来自 N002/N003 的较晚历史叙述；是否存在于其他提交、旧工作目录、旧制品或更早备份，**尚未核查**。不能把“105 个删除项都可恢复”扩张成这些文件也能从当前 HEAD 恢复。恢复需求应与旧 WebView 归档、测试资产保全区分，不自动放回新构建。

### U11 — 二进制来源与功能仍未验证

- N097 当前 Git blob 为 `0e3180b8f384b8004db0085d577f0abd696ebc95`；N115 为 `86e9fa7c7cc6c3676a005696af40b13f02107b25`。这是原始字节指纹，不是发行者签名或源码可复现证明。
- [presentmon.rs:32–33](<C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/presentmon.rs#L32-L33>)固定工具名与 SHA-256，但本轮只做 Git blob 哈希，**没有把二者误称为同一种哈希，也未执行资源自检**。
- 硬件采集值、FPS/FG、OSD/预览隔离、托盘、设置事务、主题/DPI、无 WebView 进程、打包和安装行为均未在本轮重新验证。历史说明只能保留为待复核线索。

## 7. 阶段交接闸门

1. 主会话复核本台账 224 项覆盖与分类；源码 checkpoint 必须标注 **unverified**，不能标为迁移/构建/许可完成。
2. 下一阶段先保全并恢复桥源、找齐许可与历史来源，再修正路径/核心依赖；不得因旧前端退出而删除桥源、字体或第三方许可。
3. 修文档时区分已移除的详细弹窗、尚未实现的原生更新、历史验证与当前源；不要为迁移完整性的叙述补造功能。
4. 只有在后续明确授权后才构建、测试、运行或安装；本阶段保持现有源码/Git不动，不触发外部系统修改。

## 文件链接索引

[license]: <C:/Users/16781/Documents/GitHub/nano-stat/LICENSE>
[plan]: <C:/Users/16781/Documents/GitHub/nano-stat/docs/MIGRATION.md>
[ignore]: <C:/Users/16781/Documents/GitHub/nano-stat/.gitignore>
[readme]: <C:/Users/16781/Documents/GitHub/nano-stat/README.md>
[n001]: <C:/Users/16781/Documents/GitHub/nano-stat/Licenses/NanoStat-MIT.txt>
[n002]: <C:/Users/16781/Documents/GitHub/nano-stat/docs/PRESENTMON_NEXT.md>
[n003]: <C:/Users/16781/Documents/GitHub/nano-stat/docs/PROGRESS.md>
[n004]: <C:/Users/16781/Documents/GitHub/nano-stat/docs/screenshots/game-monitor.png>
[n005]: <C:/Users/16781/Documents/GitHub/nano-stat/docs/screenshots/overview.png>
[n006]: <C:/Users/16781/Documents/GitHub/nano-stat/docs/screenshots/settings.png>
[n007]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/LICENSE>
[n008]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/package/files/noto-sans-sc-chinese-simplified-400-normal.woff2>
[n009]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/package/files/noto-sans-sc-chinese-simplified-500-normal.woff2>
[n010]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/package/files/noto-sans-sc-chinese-simplified-700-normal.woff2>
[n011]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/package/files/noto-sans-sc-latin-400-normal.woff2>
[n012]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/package/files/noto-sans-sc-latin-500-normal.woff2>
[n013]: <C:/Users/16781/Documents/GitHub/nano-stat/fonts/src/package/files/noto-sans-sc-latin-700-normal.woff2>
[n014]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/.gitignore>
[n015]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/Cargo.lock>
[n016]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/Cargo.toml>
[n017]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/NOTICE.md>
[n018]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/README.md>
[n019]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/VERIFICATION.md>
[n020]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/assets/app.ico>
[n021]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/assets/app.manifest>
[n022]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/assets/app.rc>
[n023]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/assets/icons/128x128.png>
[n024]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/assets/icons/32x32.png>
[n025]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/build-support.rs>
[n026]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/build.rs>
[n027]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/licenses/Apache-2.0.txt>
[n028]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/licenses/MPL-2.0.txt>
[n029]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/licenses/THIRD-PARTY-RUST.md>
[n030]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/notes/core.md>
[n031]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/notes/license-audit.md>
[n032]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/notes/osd.md>
[n033]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/notes/parity-hardware.md>
[n034]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/notes/parity-monitor.md>
[n035]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/resource_root_check.rs>
[n036]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/analyze-hardware-capture.ps1>
[n037]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/build-osd-font.py>
[n038]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/build-third-party-licenses.py>
[n039]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/capture-parity.ps1>
[n040]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/install-native.ps1>
[n041]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/package-native.ps1>
[n042]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/paths.ps1>
[n043]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-drag-multi.ps1>
[n044]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-drag-right.ps1>
[n045]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-drag.ps1>
[n046]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-failure-ui.ps1>
[n047]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-handoff.ps1>
[n048]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-parity-ui.ps1>
[n049]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-tray.ps1>
[n050]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/scripts/verify-ui.ps1>
[n051]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/app.rs>
[n052]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/collector.rs>
[n053]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/etw_reap.rs>
[n054]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/hardware.rs>
[n055]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/main.rs>
[n056]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/native_ui.rs>
[n057]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/osd.rs>
[n058]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/presentation.rs>
[n059]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/settings.rs>
[n060]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/src/ui_bridge.rs>
[n061]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/about.slint>
[n062]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/common.slint>
[n063]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/fonts/nanostat-sans-bold.ttf>
[n064]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/hardware.slint>
[n065]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/activity.svg>
[n066]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/arrowdown.svg>
[n067]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/check.svg>
[n068]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/clock.svg>
[n069]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/close.svg>
[n070]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/cloud.svg>
[n071]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/copy.svg>
[n072]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/cpu.svg>
[n073]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/disk.svg>
[n074]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/down.svg>
[n075]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/download.svg>
[n076]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/eye.svg>
[n077]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/eyeoff.svg>
[n078]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/github.svg>
[n079]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/gpu.svg>
[n080]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/grip.svg>
[n081]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/laptop.svg>
[n082]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/left.svg>
[n083]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/memory.svg>
[n084]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/minus.svg>
[n085]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/monitor.svg>
[n086]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/moon.svg>
[n087]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/package.svg>
[n088]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/refresh.svg>
[n089]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/right.svg>
[n090]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/settings.svg>
[n091]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/square.svg>
[n092]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/sun.svg>
[n093]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/up.svg>
[n094]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/icons/wifi.svg>
[n095]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/main.slint>
[n096]: <C:/Users/16781/Documents/GitHub/nano-stat/native-prototype/ui/monitor.slint>
[n097]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/lhm-bridge.exe>
[n098]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/api_detect.rs>
[n099]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/cpu.rs>
[n100]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/disk.rs>
[n101]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/display.rs>
[n102]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/etw_sessions.rs>
[n103]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/fps.rs>
[n104]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/frame_stats.rs>
[n105]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/game.rs>
[n106]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/gpu.rs>
[n107]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/lhm.rs>
[n108]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/memory.rs>
[n109]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/mod.rs>
[n110]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/network.rs>
[n111]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/presentmon.rs>
[n112]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/presentmon_data.rs>
[n113]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/hardware/types.rs>
[n114]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/src/lib.rs>
[n115]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/tools/PresentMon-2.6.0-x64.exe>
[n116]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/tools/PresentMon-LICENSE.txt>
[n117]: <C:/Users/16781/Documents/GitHub/nano-stat/native/app/tools/PresentMon-THIRD-PARTY.txt>
