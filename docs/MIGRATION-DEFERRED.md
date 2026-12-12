# 暂缓的 11 项旧路径处置记录

日期：2026-12-12。补充 [原始逐项台账](<MIGRATION-INVENTORY.md>)，不改写最初盘点结果。

## 保全与结论

这 11 个路径在本轮开始前已从工作树缺失。首次 unverified 检查点 `7584c33a70932b5dc809e9a81210d76777838193` 暂未记录其删除，待查明恢复位置和原生范围。本次只审核把这些**既有缺失**记入迁移分支，不再删除、移动任何现存文件。

已批准退出旧 Tauri/WebView 构建，并保留历史。旧内容完整位于 `archive/pre-native-20261212` 指向的 `31689e0f2d2dd2fb9c034e49a42f3453e47710b4`，以及仓库外已验证 [历史 bundle](<../../_nano-stat-migration-backups/20261212-112353-4a077543/history.bundle>)。本轮以 `git ls-tree -rl` 再次核对下列 11 个 blob、共 79,045 字节。

| 历史路径 | 字节数 | Git blob | 本次处置依据 |
| --- | ---: | --- | --- |
| `src-tauri/lhm-bridge/Program.cs` | 10,560 | `3aaa6997dcde86b55eb6e179449919d8bbc117ba` | 已恢复至 [新桥源码](<../native/app/lhm-bridge/Program.cs>)，当前 blob 与历史完全一致 |
| `src-tauri/lhm-bridge/lhm-bridge.csproj` | 952 | `3f34426bba7c06f20cdb3addae842e8138d6f21d` | 已恢复至 [新项目文件](<../native/app/lhm-bridge/lhm-bridge.csproj>)，之后仅增加锁属性和注释 |
| `src/assets/fonts/noto-sans-sc-chinese-simplified-400-normal.woff2` | 5,868 | `cb8c99e6398ea8d86813ffbc0bb1283ce879ada0` | 退出旧 WebView 路径；原字节保留于历史，不拿当前同名字体冒充等价副本 |
| `src/assets/fonts/noto-sans-sc-chinese-simplified-500-normal.woff2` | 5,896 | `cb8af5d1533f40c3f98665e304d17d0e9028c790` | 同上 |
| `src/assets/fonts/noto-sans-sc-chinese-simplified-700-normal.woff2` | 5,880 | `bd024099efb65e7447648ed428530e8ab300e27a` | 同上 |
| `src/assets/fonts/noto-sans-sc-latin-400-normal.woff2` | 2,552 | `51a5d8046e7e8060b6589ab7955df1cc824d960f` | 同上 |
| `src/assets/fonts/noto-sans-sc-latin-500-normal.woff2` | 2,580 | `0aa23d0de1baee7836399db366b1d1735964528f` | 同上 |
| `src/assets/fonts/noto-sans-sc-latin-700-normal.woff2` | 2,572 | `bc44030355e4cc5e3f36a35f7b442043dae8e04f` | 同上 |
| `src/components/SettingsDialog.tsx` | 24,070 | `f1e9c0cb56eb78a4c4cfd697c9e5c4793093cc43` | 归档旧 React 弹窗；当前 [监控页](<../native-prototype/ui/monitor.slint>)采用内联控制，不宣称体验等价已验收 |
| `src/components/UpdateButton.tsx` | 4,631 | `cb20d76b06be2bb312d43227ac0d0db84ba25b85` | 归档旧更新入口；本计划不迁移旧 WebView 更新通道 |
| `src/components/UpdateDialog.tsx` | 13,484 | `7802923a28c368f5e9a7790d90ed6f718dbe8ff2` | 归档旧更新弹窗；原生自动更新、安装器与正式发行另行立项 |

## 不得推导的结论

- 桥源恢复和诊断编译并未证明其对应保全 EXE；五键/六键协议差异、AOT 警告与完整许可仍阻断发布，见 [桥来源记录](<../native/app/lhm-bridge/SOURCE-PROVENANCE.md>)。
- 旧 WOFF2 退出旧构建不等于已完成当前字体派生审计；当前 [原生字体输入](<../native-prototype/ui/fonts/nanostat-sans-bold.ttf>)及 [OFL 正文](<../native-prototype/licenses/Noto-Sans-SC-OFL.txt>)继续保留。
- 旧弹窗退出不等于当前 UI 已验证；以实际内联控制和独立状态回读验收，不为旧脚本恢复旧界面。
- 归档更新组件不意味着原生自动更新已实现。本次不接通旧更新器，不覆盖日常安装。

## 恢复方式

优先在**新的独占目录**从归档引用或外部 bundle 恢复所需旧路径，再按上表核验 blob；不要把旧工程原地覆盖到正在迁移的工作树，也不要用 `reset --hard` 或清理命令代替恢复。历史内容与本轮初始未提交原生成果是不同恢复对象，后者另在 [完整备份清单](<../../_nano-stat-migration-backups/20261212-112353-4a077543/file-manifest.json>)中保全。
