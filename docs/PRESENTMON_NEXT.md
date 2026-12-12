# PresentMon 接入状态与后续验收

## 当前交付

- 已交付 Windows x64 便携版 **1.5.1**：[NanoStat_1.5.1_x64-portable.zip](<../NanoStat_1.5.1_x64-portable.zip>)。ZIP SHA-256：`3C26FA32025FEEC0D4E524324C97B36F6480A457461238F1888B654201285091`；主程序 SHA-256：`E9B1613CFED7D13B98C9508C8EFDDC152417127EBEA1B17A81D59659986655B3`。交付脚本核验安装副本与包内 PresentMon、MIT LICENSE、THIRD-PARTY 文件。
- 1.5.1 通过65项 Rust 库测试、4项 D3D11 fixture 参数测试、91项前端测试、保存事务源码回归及 Tauri x64 生产构建。
- 1.5.1 原生前台验收是在正在运行的 Genshin：OSD显示 `D3D11` 与约53 FPS，见 `.checkpoint/nanostat-1.5.1-native-osd.png`。这证明该次目标进程有可显示数据，不证明 FG。
- ZZZ 场景截图 `.checkpoint/zzz-1.4.0-scene.png` 和 `.checkpoint/zzz-1.4.0-gameplay.png` 来自1.4.0，表明曾进入游戏场景并显示 OSD；它们不是1.5.1验收，不能代替当前版本回归。

## 采集与归因口径

- [PresentMon 控制器](<../src-tauri/src/hardware/presentmon.rs>)使用固定路径与哈希、有界流式 PIPE、独立 stdout/stderr、健康查询和定向 STOP。正常退出路径有真实运行证据；强杀时 ETW 全面清理仍有限制。
- [归因器](<../src-tauri/src/hardware/presentmon_data.rs>)按 PID 与交换链归因；缺少交换链时只在可验证的 `(VidPnSourceId, LayerIndex, PresentId)` 条件下归入显示面，不称为主交换链证明。
- 通用 FPS 优先使用已归因的 displayed 速率；displayed 缺测时，只有 FG 未明确开启才回退 PID Present。FG 开启且没有可靠原始帧标记时，隐藏“实际帧/实际 Low/原始帧时间”。不复制数值、不按倍数推导。
- “生成帧”当前代表总 displayed FPS；它不是 `displayed - raw` 的差值。GamePP 原生 `fps_gen` 的语义尚未证实相同。

## 证据和限制

- 独立 D3D11 fixture 通过1.4.x的真实 PIPE 探针采到交换链 `0x28C9E356730`，displayed FPS 约58.7–60.24；这是 fixture 的实测值，不是 FG 测量。
- ZZZ 的历史协议 CSV 有3608行，但 stderr报告丢失19098个 ETW 事件；该CSV只可用于解析/协议回归，不能用于无损性能结论。事件多为 `SwapChainAddress=0`、`PresentRuntime=Other`，应用帧类型 `Application` 也不能证明原始帧身份。
- 1.5.1 的原生 D3D11 小窗口没有获得可确认的前台焦点。曾在其运行时读到的约46–53 FPS来自前台 Genshin，因此已从 fixture 验收记录撤回。
- PresentMon 的 DXGI 线索不能区分主渲染路径的 DX11 与 DX12；Vulkan 常表现为 `Other`。UI 的 `DX11→D3D11`、`DX12→D3D12`、`Vulkan→VULKAN` 只是显示名映射。GamePP `dxVersion` 的实际赋值链仍未知。
- DLSS/FSR/XeSS SDK 文件存在不代表开关或运行时生成。当前配置探测只能报告明确读到的配置；不能证明游戏接受配置、FG 运行中生效或为某帧标注 original/app-generated。PresentMon CSV 的 `Application` 包含 `NotSet` 与 `Repeated`，不能作为可靠原始帧标记。
- 全系统 ETW 丢失会被发布前 QUERY 门控；PresentMon 内部 PresentEvent overflow 目前只能从退出尾部获知。Job 绑定前窗口与强杀清理仍是剩余限制，不宣称强杀后无残留。

## 待完成项

1. 当前 Genshin 仍在前台运行，未切换或关闭。ZZZ 1.5.1 的实际游玩回归待能安全启动 ZZZ 时执行，确认 OSD/API/FPS 行为并正常退出。
2. ZZZ 的真实 FG 运行和原始帧身份仍未证实；不改游戏设置来制造结果。
3. GamePP API 主版本识别算法仍需进一步取证；不要把 PresentRuntime DXGI 直接映射成 DX11/12。

源代码入口：[后端硬件采集](<../src-tauri/src/hardware/mod.rs>)、[API/配置证据](<../src-tauri/src/hardware/api_detect.rs>)、[OSD项目显隐](<../src/utils/overlayItems.ts>)、[交付脚本](<../scripts/deliver.ps1>)。