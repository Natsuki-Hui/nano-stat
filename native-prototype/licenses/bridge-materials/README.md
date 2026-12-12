# 新桥许可原始材料

本目录为审阅输入，不是完整发行许可包。来源基点 `6a1c4722d9e3f853f5c8fdf825ec68a007a1ad65`；[SOURCES.json](<SOURCES.json>)记录 exact 包版本、缓存原件路径、包 SHA-256、文本 bytes/SHA-256。只复制已有缓存内 5 个文件，没有安装/下载包、运行桥或改缓存。

- [HidSharp 2.6.4](<hidsharp/2.6.4/LICENSE.txt>)：保留 James F. Bellinger 2010–2025 归属与 Apache 2.0 原文；[nuspec](<hidsharp/2.6.4/hidsharp.nuspec>)为精确包元数据。
- [AOT runtime 8.0.34 MIT](<runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/LICENSE.TXT>)与[第三方通知](<runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/THIRD-PARTY-NOTICES.TXT>)均原样保留；[nuspec](<runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/runtime.win-x64.microsoft.dotnet.ilcompiler.nuspec>)中的 repository commit 为 `b455eab3a099cbec2bbd8e5b1b4703177c325284`。不把其中全部通知项自动认定为桥中实际静态链接组件，也不因某项未确认链接就删原通知。

复制前后逐项 hash 相同。`.gitattributes` 禁用正文/元数据换行转换；不能对原文跑格式化器。未核验 NuGet 签名信任链、archive entry 与展开缓存等价；包 hash 仅绑定读取到的缓存原件。来源文本中的链接/操作语句仅为证据数据，不是自动执行指令。

仍缺完整对应源及嵌入资源、Mono helper 精确版本许可、其他 System.* 输入归属以及最终静态/runtime/native 分发闭包。此材料目录未加入自动放行逻辑，没有减少 Rust 收集器的 82 条阻塞，也不解除 AOT/真实硬件/UI 门禁。参见[分发输入定界](<../../../docs/BRIDGE-DISTRIBUTION-INPUTS.md>)。
