# 未决许可选择：主人审阅摘要

**review-only / distributionBlocked=true。不是 collector --choices 输入，不是许可选择、通过或清阻塞报告。**

## 1. 来源与不变条件

- 父检查点：`713631bcbcb950da174d1bb95a16580cf0cdd27f`。
- [R17 SOURCES.json](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/SOURCES.json>)：1532285 bytes；SHA-256 `0c7788ed62c7da32660a15c4ccd133c9853e190532f82f7ca60904c7c9a8f594`。
- [原生 EXE](<../native-prototype/target/release/nanostat-native-prototype.exe>)：17308672 bytes；SHA-256 `3f59a651e44e8dbbc003467a3d5b8efdc8969122c7e4ec9072c13e55a1088d8f`。本轮不运行。
- [完整机器审阅 JSON](<../native-prototype/licenses/review-inputs/CHOICE-REVIEW.json>)：607932 bytes；SHA-256 `8bac99c067b82a3debeff7b1c4cd46ae991c38763123b35b1b4bc841e1718a0f`；本次瘦身保持原字节。
- 机器清单无损保存全部67个 exact package_id / 原声明 / 原组件对象、127个原生记录与70个补充记录的全部位置、SHA与范围；见 `packages[].source_component`、派生定位和 `mechanical_candidate_signals`。本文不重复逐文件身份。
- 当前 [choices 原输入](<../native-prototype/.runtime/rust-license-real-20261212-1338-a4b9/mechanical-choices-v2.json>) / [同库存字节副本](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/evidence/choices.json>)：24065 bytes；SHA-256 `4864666077ad8bfc8b8debe90e2db5cb241bc3f325818ef83cc3e9ad9b323395`。原映射157项，以下67包均无映射项；全部原 `selected_license=null`、`selected_body_candidates=[]`。**缺映射不默认选分支。**
- 全库存322 components / 97 blockers / 73 unique blocked components；问题条数为67 choice + 15 external-body + 15 applicability。本文只含精确 choice issue 筛中的67包；其中9包还有18条其它阻塞，另外6个外部阻塞包不属于该筛选。
- 原 `bundle_files` 清单685项，不含库存自身；686文件闭包与属性字节仍由根代理核验。本文不新增门禁。

## 2. 原表达式分组（不归一、不合并顺序或语法）

| 原声明 | 包数 |
| --- | ---: |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 1 |
| `0BSD OR MIT OR Apache-2.0` | 1 |
| `Apache-2.0 OR MIT` | 11 |
| `Apache-2.0/MIT` | 1 |
| `BSD-3-Clause OR MIT OR Apache-2.0` | 2 |
| `CC0-1.0 OR Apache-2.0` | 1 |
| `MIT OR Apache-2.0` | 45 |
| `MIT OR Apache-2.0 OR Zlib` | 1 |
| `MIT/Apache-2.0` | 1 |
| `Zlib OR Apache-2.0 OR MIT` | 3 |
| 合计 | **67** |

## 3. 47 + 9 机械信号：只辅助定位

- 两种纯表达式 `MIT OR Apache-2.0`（45）与 `Apache-2.0 OR MIT`（11）共56包：47包有原生record且有下述同record信号；9包无原生record，均有未审supplement和两类其它阻塞。
- 信号只观察严格UTF-8原生record：同一record含区分大小写的 `Permission is hereby granted` 与 `THE SOFTWARE IS PROVIDED`，另含不区分大小写的字面 `copyright`。UTF-8未知record=0；文件名不参与判断。
- 47信号包与未审supplement交集=0。**这是 candidate-only 子串信号，不是完整MIT正文解析、法律适用、完整版权归属、发行结论或安全批量可选证明。不得据此自动选OR。**
- 其它11包不在56包信号范围；尤其保留 `(MIT OR Apache-2.0) AND Unicode-3.0` 的AND限制。slash、括号与多分支原声明也不改写成纯两分支。

## 4. 全部67包的审阅入口

- 原生/补充列为记录数；“其它阻塞”不含每包仍在的choice阻塞。“命中/缺原生”仅用于上述56包，不能读作许可判断。
- 所有链接均为 **candidate-only**：仅给库存首条原生/补充record的定位示例，不选择正文、不按文件名或源role认定适用/完整性；完整exact IDs、全部文件身份、补充fixed commit/范围与原始blockers只见上方机器清单。
- 9个补充包的其它阻塞均为 `external-license-review-required` 与 `external-material-applicability-attribution-review-required`；外部文本不是crate原件或批准选择，适用说明仍是待审主张。

| 包与版本 | 原声明 | 原生 | 补充 | 其它阻塞 | 机械信号 | 定位示例 |
| --- | --- | ---: | ---: | ---: | --- | --- |
| `accesskit 0.25.2` | `MIT OR Apache-2.0` | 0 | 7 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/9873f428f3123f1b00984baf7a50d993cefc1d45a83025b857006c7cfc35b791/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit/Cargo.toml>) |
| `accesskit_consumer 0.39.2` | `MIT OR Apache-2.0` | 0 | 5 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/6b33f76664895e3ff7a3febdee1de331c1de69e1e20ac5e869b2df830494b752/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/accesskit_consumer/Cargo.toml>) |
| `accesskit_windows 0.35.2` | `MIT OR Apache-2.0` | 0 | 5 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/0b871a016f1b7a09a3e5fe6a18c0cf6fbd77111887bc6fd44f156f1f81cb16c1/upstream-rust/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/adapters/windows/Cargo.toml>) |
| `adler2 2.0.1` | `0BSD OR MIT OR Apache-2.0` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/238207d3c650b4dc7afaead35903b963542a7439e4b1919eac26e686857724fb/LICENSE-0BSD>) |
| `allocator-api2 0.2.21` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/7fa97af46101d5450eac49be4546e81a17788d696821fa92eb2c4d8e81f8854c/LICENSE-APACHE>) |
| `bytemuck 1.25.2` | `Zlib OR Apache-2.0 OR MIT` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/4bd37d009d8c92cf3311a1cf2b268364d5b85939b952fa4f51490bb02c888b13/LICENSE-APACHE>) |
| `bytemuck_derive 1.12.1` | `Zlib OR Apache-2.0 OR MIT` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/bce563ee0a7d1157c44bd3be75a5af819b8ea8560da61d59b1342ac46ffca65b/LICENSE-APACHE>) |
| `const-field-offset-macro 0.2.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/98dd998149e404bb08e37239ca629fa9644e785eb1ddec45b54c759c4951ffd8/LICENSES/Apache-2.0.txt>) |
| `const-field-offset 0.2.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/a30cb18b753494a27548744fed9bf0fea04715b04ed45a3ad3cdbc57b884fc7d/LICENSES/Apache-2.0.txt>) |
| `countme 3.0.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/783bc5a752764d2b266ad7f22bc10ec60b82286a9ae7745b9a9293169d1b7d97/LICENSE-APACHE>) |
| `displaydoc 0.2.7` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/ced3a1e8d91afc5147ccd2b2c5b1d3afe9ae7a2bbf769ea10fe87783830ddaf9/LICENSE-APACHE>) |
| `either 1.19.0` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/4cf215f3ff6d5feac91b120df83bab2e5283b6c42947681313700fc4f81324d8/LICENSE-APACHE>) |
| `equivalent 1.0.3` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/2193bbe775429fa54727bb31dbd533669945ced0bfb82256b1a1f419b73afc1e/LICENSE-APACHE>) |
| `fdeflate 0.3.7` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/cb6370aba64d945e852905a541c1510d42c342fdce8a1d17387cf05618468cd6/LICENSE-APACHE>) |
| `glow 0.18.0` | `MIT OR Apache-2.0 OR Zlib` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/e186ccd55c7ff1d2c611dd32b98fae8937432b8a44b96079d74884fb01982936/LICENSE-APACHE>) |
| `ident_case 1.0.1` | `MIT/Apache-2.0` | 1 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/db7646cd67eae585cbc0f4842bd945818990f8860622b8f4b09c232386762552/LICENSE>) |
| `image-webp 0.2.4` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/f1039d627523eff7a6a48e6bffede0b2a3d323f6a967bb15959e2ce0a1f42a93/LICENSE-APACHE>) |
| `image 0.25.10` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/0daf2b775b9a6b8e11c7bb6c636326ff2733a59912d120c8bc9d1ce6dabd5480/LICENSE-APACHE>) |
| `imgref 1.12.3` | `CC0-1.0 OR Apache-2.0` | 2 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/8f945bcd4783feb565156835a800b9ad7855b026a3e603d1a8f06e622e6fbeed/LICENSE-APACHE>) |
| `indexmap 2.14.2` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/a08229e1084ed6876d4431d1480d8f34a080f3ce933a9f531121b460197a5942/LICENSE-APACHE>) |
| `itertools 0.15.0` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/02bfd5c5aaf966ecaaa44444263fbda70c090f18ef31b7bae91bb6d2c4dec188/LICENSE-APACHE>) |
| `itoa 1.0.19` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/ac0ef2df783b14983bcfe9d18a677fbd1c94922477e498c3f28107c52b76c85b/LICENSE-APACHE>) |
| `lazy_static 1.5.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/ab419f55097987e118cb6df8ffef273cc971463b45ebe5a5610d8632def07c77/LICENSE-APACHE>) |
| `linebender_resource_handle 0.1.1` | `Apache-2.0 OR MIT` | 3 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/87ef808287b47bef78df98866eff094653420fc8207bb3c130bd156aace448f0/AUTHORS>) |
| `lyon_algorithms 1.0.22` | `MIT OR Apache-2.0` | 0 | 6 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/9a26a8b4d0d7bb00abbd298dd38632dbc9bb54c3f90fb71cdc382fafd29f800b/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT>) |
| `lyon_extra 1.1.0` | `MIT OR Apache-2.0` | 0 | 6 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/ba8c28898a08d2ea0d9770952163ae93abb2848cd4a3d759cb8bc078af612c45/upstream-rust-gl-lyon/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT>) |
| `lyon_geom 1.0.20` | `MIT OR Apache-2.0` | 0 | 9 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/eedc8deee35717373d8b8942905aefc6ba52fdc482068af73b34eead619cad2b/upstream-rust-gl-lyon/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT>) |
| `lyon_path 1.0.19` | `MIT OR Apache-2.0` | 0 | 6 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/63c89ae5d074e116304e228bbc7b958a1a7f570600a1dd4037e94ea4829e7710/upstream-rust-gl-lyon/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT>) |
| `ntapi 0.4.3` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/a247538758b4495ebf834041e4670a9eb5d7879478081bdaf0d0581575126127/LICENSE-APACHE>) |
| `num_enum 0.7.6` | `BSD-3-Clause OR MIT OR Apache-2.0` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/97f0ef0b6a6a3d88b0d954315b19680ccea027829a4ba815aa21c1c19dbde13c/LICENSE-APACHE>) |
| `num_enum_derive 0.7.6` | `BSD-3-Clause OR MIT OR Apache-2.0` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/f6c8ac35fa2c2e817b6c9f3b94a13bf8f0bb1476a2029f85959be0a08f22aaf2/LICENSE-APACHE>) |
| `nvml-wrapper-sys 0.8.0` | `MIT OR Apache-2.0` | 0 | 13 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/46c3b1579b6cd927b168141f3b8835c324752769926b4285947ba21db8695ae6/upstream-rust-nvml-rspolib/nvml/940354559b6131b23734a97050c929483c9b4ad0/LICENSE-MIT>) |
| `nvml-wrapper 0.10.0` | `MIT OR Apache-2.0` | 0 | 13 | 2 | 缺原生 | [补充](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/supplemental/d4964273594383cc820ee870c4fb11244159a34afa0b6e5841c9665b03f04ba5/upstream-rust-nvml-rspolib/nvml/940354559b6131b23734a97050c929483c9b4ad0/LICENSE-MIT>) |
| `once_cell 1.21.4` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/4a678fe26ea416ea43c805a4e83015e3e5516d4f91b944519ed6f69e8a0a2057/LICENSE-APACHE>) |
| `pin-project-internal 1.2.0` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/ef4ab039d34c7703c9565c8f60f72330aba6bb665763891542258c17f1241475/LICENSE-APACHE>) |
| `pin-project-lite 0.2.18` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/39ec7bfd329f35bf3baab13562eb7e8752abd90500f51153821956b96cc5f812/LICENSE-APACHE>) |
| `pin-project 1.2.0` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/81f1a891b4a75a62b4869b1349cc137671cbaefd335f490bd5ef3ef38a99ddec/LICENSE-APACHE>) |
| `portable-atomic 1.15.0` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/aab059bd832ab59f00f444296bebec91fac9493d8e6751b52bad2b2d6560d9f4/LICENSE-APACHE>) |
| `proc-macro-crate 3.5.0` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/844fc2847dcc9304be851379de5f1b5601d6ca3df8f2657eda5ac33447027ca5/LICENSE-APACHE>) |
| `proc-macro2 1.0.107` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/ccabd92ae66666212be2e9dfca6b094db23401a9f854af5f1a9c8fcb8026794e/LICENSE-APACHE>) |
| `quote 1.0.47` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/0f6442d57d05be225bb02deb09fba78d36da300d0dd328fa190d49fd772170b6/LICENSE-APACHE>) |
| `rowan 0.17.0` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/f876658278c229fd8466b4b0cf8b5e3f28834d28fe1826adff20baa2193c673f/LICENSE-APACHE>) |
| `rustc-hash 1.1.0` | `Apache-2.0/MIT` | 2 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/cba5c33a0de8c2aaf1bc26c00ae28a809d67429db2f75c94c438309dbd7e412d/LICENSE-APACHE>) |
| `rustversion 1.0.23` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/84eb0e4fb480584f9584fdaca4241893d31c0415e068c423d219aa80bf0fce0a/LICENSE-APACHE>) |
| `semver 1.0.28` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/c561b155d15120c5fdfb8eaf76d2a9fe95f01ffc51cd2809fc4d2bdb886bdf22/LICENSE-APACHE>) |
| `serde 1.0.229` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/f2b8eb6ed8331bd9c40e76832ab66dc6826024991f83b8fb488c1c92fcc24dda/LICENSE-APACHE>) |
| `serde_core 1.0.229` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/08cccc74f6fecb9f85c90d567873f18851f4f6b15e53851ce78d972be591fb0e/LICENSE-APACHE>) |
| `serde_derive 1.0.229` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/db09cb763d5d0002fb927800af552690ff0ba8ba86d4f8aa4ed170d74d262c65/LICENSE-APACHE>) |
| `serde_json 1.0.154` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/084efbf1fcd898f616f5aa28568c5d1eaaa09b9042231fcd293f003dc058e97d/LICENSE-APACHE>) |
| `siphasher 1.0.4` | `MIT OR Apache-2.0` | 3 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/daf6dee77b398f188aedef784766fcbabd68e5789e9cbae1ae291212ba198a9f/COPYING>) |
| `smol_str 0.2.2` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/e85bfacd48ae28bb665321cd1577bb73fd8cbde36279367fedd929e9065ba137/LICENSE-APACHE>) |
| `smol_str 0.3.7` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/3203bdfca49a4a277eee9e6536d841b61018f9621300caee702865c496a335de/LICENSE-APACHE>) |
| `spin_on 0.1.1` | `Apache-2.0 OR MIT` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/ecc1c61feed47dae0952a2b6120aab443d24847064d57c3afb790284cb487794/LICENSE-APACHE>) |
| `syn 2.0.119` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/1615627a100e64b9cb561ec29f744c3d236affba2eb8f40062bb7f155540ccd3/LICENSE-APACHE>) |
| `syn 3.0.10` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/6af65fae528ba35e8f4e3bbde5a25745e3eb066afc72b74c04cf2120e7f27109/LICENSE-APACHE>) |
| `text-size 1.1.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/374eef83681871ec555ebb018542743095499a3b3ba51a8cc7d9467b0425225e/LICENSE-APACHE>) |
| `thiserror-impl 1.0.69` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/6b2340c92849ba71b75e1dd30d6f52d2e196e732f689ff240258fbae5ca84507/LICENSE-APACHE>) |
| `thiserror-impl 2.0.21` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/a180cbdc09de3f2e787f1f5190bb0a08ecf2146e78efd9816dcc0aea7cc6248e/LICENSE-APACHE>) |
| `thiserror 1.0.69` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/a126bd374c6b07040f8b6f297d1f62c2e4277215328af07df6910c1ca8a9c08c/LICENSE-APACHE>) |
| `thiserror 2.0.21` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/37cdeafdaa1508a731d6be8372bc8f402831598e7ecfa4b2572450b002c09d92/LICENSE-APACHE>) |
| `tinyvec 1.13.3` | `Zlib OR Apache-2.0 OR MIT` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/500522fbe81ba4c55717e46495dd1c00ed5e68e4d2aea16a0c19337f79a72903/LICENSE-APACHE.md>) |
| `unicode-ident 1.0.27` | `(MIT OR Apache-2.0) AND Unicode-3.0` | 3 | 0 | 0 | 范围外 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/0f0691b53ef37bfd9376f1465c9ee4e62f27fcc2f9d97fbafd7840bc0588cc68/LICENSE-APACHE>) |
| `utf8_iter 1.1.0` | `Apache-2.0 OR MIT` | 3 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/d07d90f0087502614ce8b37a9a8778bfdfc95580000a6f7d024792c7b4ddef08/COPYRIGHT>) |
| `utf_types 1.0.0` | `Apache-2.0 OR MIT` | 3 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/0c562f16c97f83a2636d20728c4f24bf94b1c1b73b6d8a589b7fc1fbe23494c0/COPYRIGHT>) |
| `vtable-macro 0.5.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/f31e0dac1a6a3a7b6e7b60fdb27948c9a55a9dcd6efc0a1f7cd687736e8f87f0/LICENSES/Apache-2.0.txt>) |
| `vtable 0.5.1` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/22ff9830f9d1f58936fa8ddac1e7327094759e6e389eef5b2bb325652595bf35/LICENSES/Apache-2.0.txt>) |
| `wmi 0.14.5` | `MIT OR Apache-2.0` | 2 | 0 | 0 | 命中 | [原生](<../native-prototype/.runtime/r17-path-identity-20261213-1044/license-bundle-final/components/42ea71455a20f6cb13c166aa1d97d8407e1ccb9e073429d836cafcf2f422dd22/LICENSE-APACHE>) |

## 5. 下一步审阅边界

- 主人逐包审阅真实可采用的正文范围、版权/NOTICE、原表达式与AND等附加义务；本系统不推荐分支、不新增selected_license、不改choices、不移除任何blocker。
- 原生/补充名称、关键词、role与哈希只用于定位，不证明法律适用、完整归属、实际静态链接或其它桥/字体/图标/运行时义务已解除。
- 本次只瘦身本文；机器JSON原字节不变，旧版说明及旧日志留在独立runtime审计目录。未构建、运行产品/桥、联网、刷新索引/安装器或根Git提交。
- 本文保留67成员、10组与47+9限定；完成后停写，最终交叉核验与NEXT决策由根代理整合。
