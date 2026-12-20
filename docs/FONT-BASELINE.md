# 新的可复现字体基线

建立日期：2026-12-12。工作基线：`migration/native-bun` / `7cde6d9eeaa0205fc9fa52f6aa09df184837199a`。

**这是从官方版本化输入建立的新派生基线，不是旧 TTF 的原始生成链恢复，不主张旧新字形、度量或观感相同。**正式 OSD 仍使用系统 `Microsoft YaHei`；本次没有复制、打包、改写或安装任何 Windows 系统字体，没有运行产品 EXE、Cargo、GUI 或覆盖日常安装。

## 1. 结果与范围

| 项目 | 结果 |
| --- | --- |
| 派生字体 | [nanostat-sans-bold.ttf](<../native-prototype/ui/fonts/nanostat-sans-bold.ttf>)，298,056 bytes |
| SHA-256 | `A9AE1F7D5EBCC671FF11C7A9415449972D11961005F7A76453E3294B55954C07` |
| 兼容族名 / 字重 | `NanoStat Sans Native` / `Bold`，`usWeightClass=700` |
| 新版本标识 | `Version 2.004; NanoStat baseline 1` |
| 字形 / cmap | 1,327 glyphs / 911 Unicode codepoints；静态 TrueType `glyf`，无可变轴表 |
| 原始归属 | 原始 8 条版权、商标、作者、描述、URL、许可 name 记录逐编码原样保留 |
| 两次独立生成 | 不同 `PYTHONHASHSEED`、不同外部 `SOURCE_DATE_EPOCH`，输出与仓库字体逐字节相同 |
| 测试 | 14 项纯字体测试通过，含内存 GDI 注册、族名匹配及关键中英符号无缺字 |

可提交摘要在 [BASELINE.json](<../native-prototype/ui/fonts/BASELINE.json>)，完整本机证据在[最终测试日志](<../native-prototype/.runtime/font-baseline-20261212-132139-ae91/tests-03.log>)与[GDI 记录](<../native-prototype/.runtime/font-baseline-20261212-132139-ae91/tests-03/gdi.json>)。运行期证据目录未作为产品资源，不应整体打包。

## 2. 为什么不沿用旧来源假设

现[旧源目录](<../fonts/src>)只有六个 WOFF2 与 Google 署名的 OFL 正文，未发现能绑定它们的版本 metadata；六现存 blob 与历史六 blob 不同。它们与旧 TTF 的生成链均未被本任务认证，也没有被覆盖。

旧 TTF 的 SHA-256 为 `CA8180D84DD5250FDC0EFBBA7C2EA54B146E253CF316959789926E82C6DD88E6`。替换前已复制到[独占原始备份](<../native-prototype/.runtime/font-baseline-20261212-132139-ae91/original-nanostat-sans-bold.ttf>)并复核相同哈希；原 Git 检查点与外部备份保留。本次未执行 Git add/commit/reset。旧字体的完整 name 表保存为[历史元数据](<../native-prototype/ui/fonts/legacy-name-table.json>)，其中 Adobe 2014–2020 与 Google/Noto 商标行未被篡改；它只用于历史记录和旧 cmap 覆盖集合，不作为新字形输入。

## 3. 精确来源与哈希

官方仓库：[notofonts/noto-cjk](https://github.com/notofonts/noto-cjk)。[tag Sans2.004](https://api.github.com/repos/notofonts/noto-cjk/git/ref/tags/Sans2.004) 指向 commit `523d033d6cb47f4a80c58a35753646f5c3608a78`；提交时间 `2022-01-27T06:59:44Z`。下载后同时校验 Git blob SHA-1 与本地 SHA-256。**这是官方 HTTPS/commit/blob 来源核验，不是签名发布验证**：官方 commit API 明示 unsigned。

| 输入 | 精确 URL | 校验 |
| --- | --- | --- |
| [原始可变 TTF](<../fonts/verified/noto-cjk-Sans2.004/NotoSansSC-VF.ttf>) | [固定 commit TTF](https://raw.githubusercontent.com/notofonts/noto-cjk/523d033d6cb47f4a80c58a35753646f5c3608a78/Sans/Variable/TTF/Subset/NotoSansSC-VF.ttf) | 17,773,132 bytes；SHA-256 `D68BAFCB48A2707749396AA12BBBD833CB70401F3A9A689FD2902C7E0D295964`；Git blob `5371a543be5fc670c7cdee9760c03554ee3e9b8e` |
| [完整原始 LICENSE](<../fonts/verified/noto-cjk-Sans2.004/LICENSE>) | [固定 commit LICENSE](https://raw.githubusercontent.com/notofonts/noto-cjk/523d033d6cb47f4a80c58a35753646f5c3608a78/LICENSE) | 4,301 bytes；SHA-256 `6A73F9541C2DE74158C0E7CF6B0A58EF774F5A780BF191F2D7EC9CC53EFE2BF2`；Git blob `d952d62c065f3f35fb83a173496e90b21525aef3` |
| [上游说明](<../fonts/verified/noto-cjk-Sans2.004/README.upstream.md>) | [固定 commit README](https://raw.githubusercontent.com/notofonts/noto-cjk/523d033d6cb47f4a80c58a35753646f5c3608a78/README.md) | SHA-256 `8B0A84CA9765EF7B39F947BE40B56A7D28439C6E3AE7B79099C6D5B28B96809D` |
| [原始 name 表快照](<../fonts/verified/noto-cjk-Sans2.004/name-table.json>) | 从上述 TTF 只读导出，不是独立网络来源 | SHA-256 `A7445BCC49B8A5BF6E62210F9FE1CE068DE0F84AF158C4C78C42D3B67C6DDF72` |

原始 API 响应、所有 URL/哈希、工具 wheel 和核验边界列于 [SOURCE.json](<../fonts/verified/noto-cjk-Sans2.004/SOURCE.json>)。源字体永不由生成器写入。

## 4. 工具链与确定性策略

- CPython **3.12.10**，fontTools **4.61.1**，无可选 extras。原系统 Python 与 DSH Python 均未安装 fontTools，本任务仅新建独立 venv。
- 官方纯 Python wheel：[fonttools-4.61.1-py3-none-any.whl](https://files.pythonhosted.org/packages/c7/4e/ce75a57ff3aebf6fc1f4e9d508b8e5810618a33d900ad6c19eb30b290b97/fonttools-4.61.1-py3-none-any.whl)，SHA-256 `17D2BF5D541ADD43822BCF0C43D7D847B160C9BB01D15D5007D84E2217AAA371`。来源 [PyPI 4.61.1 metadata](https://pypi.org/pypi/fonttools/4.61.1/json)。安装前已报告并核验，使用 `--no-index --no-deps` 安装已下载 wheel，不运行远程脚本、不全局安装。
- 工具锁：[requirements-build.txt](<../native-prototype/ui/fonts/requirements-build.txt>)。为复现，需与其哈希对应的纯 Python wheel；不要让 pip 自动选中同版本不同平台 wheel。
- [生成脚本](<../native-prototype/scripts/build-osd-font.py>)先检查输入 TTF、源/交付 OFL、交付归属、字符集 SHA-256 以及工具版本；不联网。
- 先 subset，再静态实例化 `wght=700`。保留布局功能闭包、`.notdef` 和推荐字形；无缺字静默忽略。保留源字形轮廓而非重新描画；不承诺与历史 TTF 等价。
- 原 31,036 glyph 源的可变轴是 `wght 100/100/900`。静态化后去掉 STAT 与可变实例 face name，只改派生身份 name ID 1/2/3/4/5/6/16/17；原始归属不动。
- 锁定 `SOURCE_DATE_EPOCH=1643266784`，`head.created=head.modified=3726111584`（OpenType 1904 epoch），`recalcTimestamp=False`。按规范重排表，关闭可选 HarfBuzz repacker；字重/粗体标志固定。
- 输出必须命中固定 SHA-256。`--check` 在内存重建并逐字节比较，不能只看名字或 cmap 数量。默认拒绝覆盖已存在文件；替换须明确 `--replace-sha256`，并单独保全原件。禁止覆盖可信输入、符号链接或输入硬链接。
- [可信源目录属性](<../fonts/verified/.gitattributes>)和[派生资产属性](<../native-prototype/ui/fonts/.gitattributes>)禁用哈希输入的自动换行转换，避免本机 `core.autocrlf=true` 破坏复现。生成脚本摘要按 LF 记录，脚本换行不参与字体生成。

## 5. 固定字符集与覆盖边界

[charset.json](<../native-prototype/ui/fonts/charset.json>) SHA-256：`4215FC5A486D4667AC57B2C04A56AA7982DAA1DDC41717D3119B3112222C2F45`。

固定集合是：旧 TTF 的 171 cmap、可打印 ASCII、当前五个 Slint UI 文件与[OSD](<../native-prototype/src/osd.rs>)、[presentation](<../native-prototype/src/presentation.rs>)、[ui_bridge](<../native-prototype/src/ui_bridge.rs>)源文本中的可打印字符及 Unicode Zs 空格的并集，**包含注释的保守超集**。各源文件当时 SHA-256 与完整 911 个 `U+xxxx` 点位写在字符集文件中。U+3000 全角空格被显式保留；Python `isprintable()` 单独使用会漏掉它。

这是一份固定快照，不在每次构建时重新扫描动态源码；测试会额外检查当前这些文件是否新增未覆盖字符。上游源覆盖全部请求点位，无需替换字形来源或补系统字体。测试样例涵盖 `CPU GPU FPS D3D11 1% Low 61°C 4177 MHz 30W 17.0G/31.8G 内存显存渲染模式帧生成类型集显功耗网络硬盘当前时间运行时长 ↑↓ ℃ × · − ⚠ — …` 和全角空格。

**不保证任意动态设备名、用户名、驱动错误信息、未来新标签或全部 Unicode。**正式 UI/OSD 并未切换到该子集；若将来启用作通用 UI 字体，必须重新确定覆盖与 fallback 策略，不得把当前子集误称完整中文字库。

## 6. 可复现命令

以下命令从仓库根运行。首次下载工具/源是单独步骤；离线生成只读已固定输入。复跑测试请选择新的唯一目录，旧证据不删除、不覆盖。

```powershell
# 本次实际隔离环境；未改全局 Python。
$run = 'native-prototype/.runtime/font-baseline-20261212-132139-ae91'
$py = "$run/venv/Scripts/python.exe"
$env:PYTHONUTF8 = '1'
$env:PYTHONDONTWRITEBYTECODE = '1'

# 本次安装命令（已先下载并核验上文 wheel SHA-256）
python -m venv "$run/venv"
& $py -m pip install --no-index --no-deps --disable-pip-version-check "$run/fonttools-4.61.1-py3-none-any.whl"

# 新目录中的独立构建；不要覆盖已有证据。
$new = 'native-prototype/.runtime/font-baseline-recheck-<timestamp>-<unique>'
New-Item -ItemType Directory $new
$env:PYTHONHASHSEED = '1'
$env:SOURCE_DATE_EPOCH = '0'
& $py -B native-prototype/scripts/build-osd-font.py --output "$new/a.ttf"
$env:PYTHONHASHSEED = '987654'
$env:SOURCE_DATE_EPOCH = '2000000000'
& $py -B native-prototype/scripts/build-osd-font.py --output "$new/b.ttf"
Get-FileHash "$new/a.ttf", "$new/b.ttf" -Algorithm SHA256
& $py -B native-prototype/scripts/build-osd-font.py --check

# 测试自动再跑两次独立进程并逐字节比较；--gdi 不创建窗口。
& $py -B native-prototype/ui/fonts/test_font_baseline.py --work-dir "$new/tests" --gdi
```

实际替换旧文件前，先核验备份，再显式允许其 `CA8180…` preimage；中间 910 cmap 候选亦保留，最终加入 U+3000 后以已备份中间候选的 `62B615…` preimage 替换。最终两次独立构建记录在 [a.ttf](<../native-prototype/.runtime/font-baseline-20261212-132139-ae91/tests-03/a.ttf>) / [b.ttf](<../native-prototype/.runtime/font-baseline-20261212-132139-ae91/tests-03/b.ttf>)，二者与仓库字体均为 `A9AE1F7D5EBCC671FF11C7A9415449972D11961005F7A76453E3294B55954C07`。

## 7. 测试、许可证与待集成边界

[纯字体测试脚本](<../native-prototype/ui/fonts/test_font_baseline.py>)的 14 项覆盖：完整 name/cmap/字重/时间戳、独立重建、只读 check、损坏与缺失输入、改动字符集、损坏输出、错误工具版本、缺字失败关闭、覆盖与源保护、OFL/归属保持、损坏许可、当前静态源码覆盖，以及进程私有内存 GDI。

GDI 结果：`AddFontMemResourceEx` 成功（1 font），`GetTextFaceW` 返回 `NanoStat Sans Native`，关键样例 `GetGlyphIndicesW` 无 `0xFFFF` 缺字；字体、DC 和内存资源均释放。依据 [Microsoft AddFontMemResourceEx 文档](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-addfontmemresourceex)，此注册仅限当前进程，不是系统字体安装。**这不等于实际 GUI/OSD 验收、像素对比或发行包验收。**

交付许可必须同时保留：

1. [OFL-1.1.txt 完整正文](<../native-prototype/ui/fonts/OFL-1.1.txt>)：与固定 commit 原文逐字节一致。
2. [ATTRIBUTION.txt 完整归属](<../native-prototype/ui/fonts/ATTRIBUTION.txt>)：含全部原始 name 归属、修改说明、精确新旧基线区分；SHA-256 `8ACA4D3C1D1EAC2ED98472F0CA4F1E19EF9FABC6D3AF9837369251925BDFE220`。

本新源版权原文为 `© 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source'.`，商标原文为 `Source is a trademark of Adobe in the United States and/or other countries.`；完整设计者/制作归属见上述归属文件与源 name 表。派生主族名不用 `Source` 或 `Noto`，不暗示 Adobe/Google/设计者背书；字体仍为 OFL-1.1，不能改用应用 MIT。旧字体的 Google/Noto 声明单独保存在历史元数据，不能移植成新源未声明的版权。

后续 root 集成已完成：两份正文原样复制为 [发行许可](<../native-prototype/licenses/OFL-1.1.txt>)及 [发行归属](<../native-prototype/licenses/FONT-ATTRIBUTION.txt>)，同步 [NOTICE](<../native-prototype/NOTICE.md>)与 [SOURCES](<../native-prototype/licenses/SOURCES.json>)；[资源工具](<../tools/verify-assets.ts>)固定新 TTF SHA-256，[证据策略 2](<../tools/evidence.ts>)强制两份正文随 payload，拒绝策略 1。旧 Google-only 正文仍保留为历史而非新源替代。[OSD 注释](<../native-prototype/src/osd.rs#L1499-L1511>)已更正为 1327 glyph / 911 cmap，正式系统字体选择未改。

root 最终 [14 项字体复测](<../native-prototype/.runtime/new-baselines-final-20261212-1350/font-tests.log>)及 [只读 check](<../native-prototype/.runtime/new-baselines-final-20261212-1350/font-check.json>)通过。最初遗漏 `PYTHONUTF8=1` 的 root 调用在 Windows GBK JSON 输出阶段失败，原 [错误记录](<../native-prototype/.runtime/new-tooling-final-20261212-1348/font-check.stderr.log>)保留；按第 6 节已有的 UTF-8 环境前提重跑成功，未改字体字节或伪装首轮通过。其他许可缺口、同候选 GUI 验收与发行放行不在此结论内。

## 8. 候选二进制的字体字节扫描（2026-12-18）

为核对“测试契约引用是否进入正式 EXE”，对两个发布二进制做了只读字节扫描（不运行程序、不修改二进制）：

| 对象 | 文件字节数 | SHA-256 | 结果 |
|---|---:|---|---|
| R136 候选/已安装主程序 `nanostat-native-prototype.exe` | 15,973,376 | `E1844FEB94F98A6CD73075162BA7106B246E5BF9DC0932486701674DA5576518` | 未找到完整 TTF、完整前 4 KiB 或后 4 KiB 连续片段 |
| R137 工作树 `5480e6e` release 构建主程序 | 15,971,328 | `AEAB7D2839E4705E46F3302E4AF2E18EDEB8719CCD72A8339FA48565BBF9965C` | 同上，均未找到 |
| R146 工作树 `7c905fa` release 构建主程序（2026-12-20 复扫） | 16,275,968 | `C358B0F56E1F927130B8F8001E900E3A174857654CF97DEDA0E6703AA1FE7BA8` | 同上，均未找到 |

扫描使用 `native-prototype/ui/fonts/nanostat-sans-bold.ttf` 原始字节（SHA-256 `A9AE1F7D5EBCC671FF11C7A9415449972D11961005F7A76453E3294B55954C07`）进行精确子串匹配。结果说明当前 release 优化构建中，仅被保留测试契约引用的 `OSD_FONT_BYTES` 已不保留在最终 EXE 内；这不改变源码里的 `include_bytes!` 测试引用，也不代表未来改代码后无需复验。

发行许可材料仍继续随包保留 OFL-1.1 与 FONT-ATTRIBUTION（仓库和源码分发也包含字体资产），不能因 EXE 扫描结果而删除。此扫描只证明这两个二进制的字节内容，不替代候选冻结与新一轮构建后的复验。
