# Lucide 图标来源与改写核验

日期：2026-12-18。范围仅 `native-prototype/ui/icons/` 下 30 个 SVG 的来源对照；不修改图标、产品源码或历史审计快照。**这不是法律意见；许可证全文及署名义务仍以随包 `Lucide-LICENSE.txt` 为准。**

## 1. 核验输入

- 上游归档：`lucide-react@0.563.0`，直接从 npm registry 下载的原始 tarball `lucide-react-0.563.0.tgz`：3,351,978 bytes，SHA-256 `9FD38F5079879613DE721189C0859D50A08AC66489655CBEA018A8229D943089`。
- 上游许可：tarball 内 `package/LICENSE`，2,004 bytes，SHA-256 `668DCC52803480E0A026B31140A4CAE668772663CD764E5991D252EEF03F98DB`，与仓库 `native-prototype/licenses/Lucide-LICENSE.txt` 逐字节一致（ISC + Feather MIT）。
- 上游图标目录：`package/dist/esm/icons/`，共 1,914 个 `.js` 图标定义（`__iconNode`）。
- 本地目录：`native-prototype/ui/icons/`，共 30 个 SVG。

## 2. 比对方法与结论

逐个解析本地 SVG 的子元素及几何属性（`tag`、`d`、`cx`、`cy`、`r`、`x`、`y`、`width`、`height`、`rx`、`ry`、`points`、`x1`、`y1`、`x2`、`y2`），与上游对应 `lucide-<name>.js` 的 `__iconNode` 属性逐项比较；忽略根 `<svg>` 的展示属性。

结果：**30/30 全部匹配，子元素数量、顺序和几何属性与 `lucide-react@0.563.0` 完全一致**，没有自定义路径、增删节点或改画。本地改写仅为生成/展示层：

- 根节点保留 `class="lucide lucide-<upstream>"` 和 `aria-hidden="true"`；
- 统一 `xmlns`、`width="24"`、`height="24"`、`viewBox="0 0 24 24"`、`fill="none"`；
- `stroke` 由上游 `currentColor` 改为固定颜色（`white` 或对应主题色），不改变几何形状。

## 3. 逐文件映射

| 本地文件 | `lucide-react` 上游图标 | 子元素数 | 本地 SVG SHA-256 |
|---|---|---:|---|
| `activity.svg` | `activity` | 1 | `73A82F5F026F40FD1F561C0AED7BAF022D1A05123F11E5D97323D76E90923E35` |
| `arrowdown.svg` | `arrow-down` | 2 | `244A12AB742B598FF2B63E4C96026CEA3C87E33268912C5E95BD974253F2FE25` |
| `check.svg` | `check` | 1 | `3C0A1A0997D212747DBA094189BBBD20808D733AFD794B1F1AEF471B844EE794` |
| `clock.svg` | `clock` | 2 | `21378A9999426BF46E3BF35C0B793D44DBD21F7C2655DC4CED7BFE4545A22979` |
| `close.svg` | `x` | 2 | `B753ECE9FFE4E628E3460D160AA91D8FAF76D042949CDA371FD3883323BD8FF6` |
| `cloud.svg` | `cloud` | 1 | `EF08E7A84D5DE6DA187237002105427A5F80F6510B98DBDEA6C623D3A4CFAE41` |
| `copy.svg` | `copy` | 2 | `014DF90AC5346BE37CE76F531001DBC6E5012154E28F0A5DC0D260FF273B5CCF` |
| `cpu.svg` | `cpu` | 14 | `B952D012C0FB10A7C408AF2C39D53727112EDABEB0A2E73792808B1E4A2F0459` |
| `disk.svg` | `hard-drive` | 4 | `5AB7F66B02F6FA252A8871E19461423A729C9CECDE21D82551EA0B9DA0410DC1` |
| `down.svg` | `chevron-down` | 1 | `B62E1974A7A77CFCEE4017CC0C3EFFCC544E3F03443A89B9F4E5734E7F6C63EF` |
| `download.svg` | `download` | 3 | `DBE066F88F395F3C6EA8C1D513C4258CC15D5E4C904321647C50E6A49E37B438` |
| `eye.svg` | `eye` | 2 | `6AE14E6C9481040A722F6BC23276AF62A7B757688CFDA8445168113129B7E54F` |
| `eyeoff.svg` | `eye-off` | 4 | `677BEB6DF596847716284988C79FFBA7FCDC6A2E6CB009D11F83AEEE036D6264` |
| `github.svg` | `github` | 2 | `A4A4ABCD4A0B39B0DE633C1A3BE1BE10015094801E1FFDBD4A670A2DB16F9CBA` |
| `gpu.svg` | `monitor-play` | 4 | `302C7DCC667158359C92254743188CECE141AD0C427FCD55E33C2D66BF760698` |
| `grip.svg` | `grip-vertical` | 6 | `EB405B3A84C77A8E84D6623E136654AD2BCA9933BA94A0B91C67466B48FAB49D` |
| `laptop.svg` | `laptop` | 2 | `2A8491090123A602055B1D4D9A08EAF7036E66B54095B118F61F3014CC6D31DB` |
| `left.svg` | `chevron-left` | 1 | `18F945439CA92331C35769892FBEF9E2B8E18B64D8061410AE8E27D00126B4BD` |
| `memory.svg` | `memory-stick` | 11 | `E6D7726DF3A3DF8F43088745BFA2C84E83103219DD1A03CCF026610BBF74D3E9` |
| `minus.svg` | `minus` | 1 | `083447F6548D47D0AD35439A2E2256C12A336162293280DC897568453EA729E5` |
| `monitor.svg` | `monitor` | 3 | `20D7D1539AF1BF92802308B9CFBAA6C40FC65B0E1CF7545344D7959013F34F3A` |
| `moon.svg` | `moon` | 1 | `1DD5C98A8D4C0FFB57160C08CA703B21C49347D9FACC6A4BDB489F0AE65024A8` |
| `package.svg` | `package` | 4 | `C0BABEF9DBF9A0427E32A7C21162DD8AEC9B500AA9814A38AEAE07B277E03564` |
| `refresh.svg` | `refresh-cw` | 4 | `60976AA7971307E11F5EBA4CBCC3B88485F813E250A2A0F96EC5587DA4ADB38B` |
| `right.svg` | `chevron-right` | 1 | `AA0623387A13F33A39A3F5890249A9AA852C17665AABD0DFD200AEE4CDFB4020` |
| `settings.svg` | `settings` | 2 | `748B0CBF7B867CFACB2E81674B41F55CF8D0E30EF70185D59F9AC2F2F43BE094` |
| `square.svg` | `square` | 1 | `5BBE85E713D8178E7E6321E5E7E51560A91EE986CFD35E197849F55F1C366E9A` |
| `sun.svg` | `sun` | 9 | `4F567CE6038D47A8B7932245A50D2110CECF4594B6F3A883AB61C0248A204652` |
| `up.svg` | `arrow-up` | 2 | `6C780ECA48F8247124E6A405AF0E8B7F56161594E8CD7A1A337A8A17744EBF25` |
| `wifi.svg` | `wifi` | 4 | `0EB93F48389D46D9167C9E3079D4777B769FD8D964D920052AE17B7350CD256C` |

## 4. 边界

- 本核验只证明本地 30 个 SVG 与 npm 下载的 `lucide-react@0.563.0` 中同名 `__iconNode` 几何一致；未验证 npm 归档签名或上游 git tag 与发布包的供应链等价性。
- 分发时仍须保留 `native-prototype/licenses/Lucide-LICENSE.txt` 的完整 ISC 与 Feather MIT 正文和版权声明；本文件不替代许可正文。
- 上游归档不随仓库提交；如重新核验，可按上述文件版本与 SHA-256 重新下载比对。