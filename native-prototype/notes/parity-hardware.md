# HardwarePage 原生对齐交接

## 范围与依据

- 本任务仅新增 [hardware.slint](../ui/hardware.slint) 与本文；未改 common、壳、Rust、原 WebView 源码，未运行全 crate 构建或 cargo fmt。
- 已读取 [HomePage.tsx](../../src/pages/HomePage.tsx)、[hardware 组件](../../src/components/hardware/HardwareOverviewSection.tsx)、[globals.css](../../src/styles/globals.css) 及 [common.slint](../ui/common.slint)。
- 已通过 read_image 检视 [浅色基准图](../.runtime/ui-parity/webview-home-original.png)：1727×1002 物理像素，125% 缩放，约 1380×800 逻辑像素。
- Slint 语法参照本地 `i-slint-compiler-1.19.1/widgets/fluent/scrollview.slint`、`builtin_elements.rs`（StyledText 的 default-font-*、link-clicked），另核对官方文档。

## 根壳接入

```slint
import { HardwarePage } from "hardware.slint";
HardwarePage {
    width: parent.width;
    height: parent.height;
    window-width: root.width;
}
```

唯一新接口：`in property <length> window-width: self.width + 202px`。必须传整个 Window 的逻辑宽度，而非 main panel 宽度。深浅色全部跟随 `Theme.dark` 和现有 Theme tokens。

## AppData 合同

直接使用 common 已有合同，不添加或修改全局数据字段：

- CPU：`cpu-name / cpu-cores / cpu-threads / cpu-base-frequency / cpu-profile-usage / cpu-frequency / cpu-usage / cpu-load / cpu-temp / cpu-temperature / driver-missing / cpu-chart`。
- GPU：`gpu-available / gpu-name / gpu-usage / gpu-load / vram-usage / vram-load / vram-total / vram-used / gpu-temp / gpu-power / gpu-clock / gpu-driver / gpu-bus / gpu-chart`。
- 内存、存储、显示、网络：现有 `memory-* / disks / disk-count / resolution / refresh-rate / networks / download / upload / total-rx / total-tx`。
- 状态：`loading / error / date-time / copied`。
- 动作：`copy-info()`、`refresh()`；CPU 温度缺失引导的真实 PawnIO 链接调用 `open-link("https://pawnio.eu")`。

字符串单位约定（与根代理确认）：CPU/GPU/内存/磁盘数字不带单位，UI 自行拼接 `% / °C / W / MHz / GB / Hz`；CPU 温度缺失可用 `N/A`、`--` 或空串。网络速率与累计流量由 Rust 格式化并带单位。CPU 左侧 `cpu-base-frequency` 是 overview 快照频率，右侧 `cpu-frequency` 是 live 频率；左侧占用用 `cpu-profile-usage`。

CPU 名称为空或 `--` 表示尚无 overview，显示骨架。已有 CPU 名称时，`loading=true` 只转动刷新图标和更新状态，不隐藏现有内容；错误用独立 alert 展示。

## 布局及状态保留

- 全窗口 `>1390`：页面 30px 水平/27px 顶部 padding，profile 296px、列 gap20px、图卡 gap15px。
- 全窗口 `1180 < width <=1390`：22px 水平/23px 顶部，profile260px、列 gap14px、图卡 gap11px。
- 全窗口 `<=1180`：profile235px，CPU/GPU 和内存/存储各自纵排，其余 padding/gap 与上一档相同。
- Device profile：默认完全展开；点击后正文保留260px，末端60px渐变，另保留“点击展开更多”，不是隐藏整块。
- CPU/GPU 图卡使用已有 `Image`，`image-fit: fill`，外卡80px高，8px padding加原1px边框，因此图像为内层减18px × 62px。不生成柱状/演示数据。
- CPU 本体296px，正常有完整GPU数据时由同排GPU303px高度撑齐。内存209px，四磁盘存储215px，同排自动撑齐。
- 存储右卡只展示前4项；左profile同样前4项。网络列表140px最大高度并独立滚动，整个页面用 std ScrollView 纵向滚动。
- 保留 CPU driver-missing、GPU缺失、overview加载骨架、加载sweep、复制完成态、刷新旋转、错误alert；没有硬编码真实硬件数值或演示默认数据。
- 灰字及各传感器保留项目 Tailwind4 原色的sRGB结果，不随浅色主题擅自提高对比。

## 验证边界

已完成源对照和本地API静态检查；本机 PATH 无单独 slint-viewer/slint-compiler。遵循并行编辑边界，未运行 crate。编译错误、真实窗口截图、复制/刷新交互最终验证由根统一执行；当前不宣称已经通过运行或像素验收。
