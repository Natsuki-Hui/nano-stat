# Slint 监控页 / 设置弹层接口交接

## 只读设计依据

- `src/pages/MonitorPage.tsx`、`src/components/SettingsDialog.tsx`、`src/components/MonitorBar.tsx`
- `src/styles/globals.css:151-212`
- 实际浅色参考：`native-prototype/.runtime/ui-parity/webview-monitor-light.png`、`webview-settings-light.png`（1727×1002 物理像素，约 1380×800 逻辑像素）
- 共用固定接口：`native-prototype/ui/common.slint`。本任务不改公共 UI 或 Rust。

## 导出组件

- `MonitorPage inherits Rectangle`
  - 可选 `in window-width` / `window-height`（length）：壳传全窗逻辑尺寸，用于 CSS 1390px 断点与 30vh 预览画布。
  - 不传时默认为本页宽 + 190px、高 + 48px。
- `SettingsDialog inherits Rectangle`
  - 全窗 `#00000099` 遮罩；可见性跟随 `MonitorData.settings-open`。
  - 中央宽 `min(900px, 94%)`、高不超过全窗 90%；55px header / 57px footer 固定，body 独立滚动。
- `PositionPicker` 由 monitor 导出供设置页复用，不改变 common。

## 回调合同

`MonitorData.change(field, value)` 字段一律使用原持久化模型 snake_case：

| 字段 | value |
| --- | --- |
| enabled | 0 / 1 |
| position | 0 TC / 1 BC / 2 TL / 3 TR / 4 BL / 5 BR / 6 LC / 7 RC |
| font_size | 10…20 |
| item_gap | 0…20 |
| opacity | 20…100 |
| refresh_interval | 500 / 1000 / 2000 / 5000 |

- `toggle-item(key)`：chip 或 Eye 开关。
- `move-item(key, direction)`：-1 上移 / +1 下移，按 active-row 内可见序列。
- `set-row(key, row)`：row 是 1…5。
- **`drag-item(key, target_index)`：第二参是当前 active-row 内、排除自动 FG 项后的 0-based 可见目标 index，不是完整 sensors 下标，也不是 delta。**
  - 按下 Grip 记录该项可见 index；`moved` 依据抓手局部 `mouse-y / 40px` 落入的行计算并钳制目标（不随重排移动抓手）；释放（drop）后才发送一次重排，避免 Rust 重建模型销毁仍持有指针的抓手。
- 切换五个行 tabs 仅赋值 `MonitorData.active-row`，不调用持久化回调。
- `save`、`close`、`refresh-settings` 与 `AppData.theme(0/1/2)` 直接委派给根。

## 数据与布局原则

- sensors 全序列直接用于显示项 chips；表格在 for 内以 `item.row == active-row` 条件显示，不按 enabled 过滤，不假设均在第一行。
- sensors 应由根排除 FG 自动派生项，保留关闭的项与真实顺序。
- preview 只读公共 `OsdPreview`，示例/实际值隔离由根构建模型保证；页面明确显示示例说明。
- 原表格行高约 40px；Eye、Grip、上下箭头为 Icon + 小 TouchArea，自定义 select / slider 复刻原 HTML 外观，非默认 Fluent 大按钮/复选框。
- 保存/主题错误分别显示 `MonitorData.save-error`、`AppData.theme-error`；保存期间关闭、提交、字段、排序控件禁用。
- 壳负责 Esc 与 focus 管理。弹层遮罩及 panel 均有独立输入阻挡区。

## 验证边界

未独立执行 cargo 或 fmt，避免并行干扰根编译；根统一编译并提供运行截图/错误。
