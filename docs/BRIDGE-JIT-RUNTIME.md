# 非 AOT 桥单次有界运行

日期：2026-12-12。输入检查点 `749850c5fa0d55c9f8bdc2884d25fef928538879`。用户明确授权一次隔离硬件诊断：最多30秒后EOF，另等10秒，必要时仅终止本次进程。不授权安装驱动、运行旧AOT/主程序/UI/游戏/ETW、切换产品发布模式或日常安装。

## 实测结果

**仅此主机、此产物的一次基本采样及EOF退出观察成功；不是整体硬件、AOT或发行验收通过。**

- 实际启动：北京时间18:06:27.937，PID 19956；空参数，无 `--once` / `--debug`，当前管理员权限。
- 自启动调用计时25,012.4864ms请求stdin EOF，25,033.0395ms观察退出，exit 0；未请求强杀。两路输出排空完成。进程启动调用返回耗时30.4296ms；以上不是精确进程创建时间基准。
- stdout：22条JSON，1条initializing、21条sample，0条retrying。样本均带v1及五遥测键和timestamp；stderr为0 bytes。
- CPU温度39–53°C，GPU温度33–34°C，CPU功率约12.924–19.703W。它们是桥返回值，未以独立仪表验证精度。
- 主板温度及iGPU功率全部为null：不补0，不推定设备不存在，也不宣称这两项通过；WMI/IPMI错误可能被上游吞掉，空stderr不能证明所有内部路径成功。
- SCM前后均458项，Name/Status/ServiceType无差异。该快照不含CIM的StartMode/Started字段，不是底层驱动资源释放证明。
- 运行后本次PID不存在；215个已跟踪文件哈希未变，199个发布文件集合/bytes/hash未变。

## 产物与证据

使用[非AOT对照产物](<BRIDGE-JIT-COMPARISON.md>)，包含.NET 8.0.34 CoreCLR/JIT，不改默认AOT。

- apphost SHA256 `BDC720727BD261953AC5566BBD4F51A30220BF809D7639D2C7B1ED6BCED9BBB2`；完整199文件以[原产物清单](<../native-prototype/.runtime/bridge-jit-compare-20261212-163454-f9c6d61e/jit-payload.json>)绑定，清单SHA256 `2732CF9C82DC8241D9AC97639F233A69E7ED9F6788A8BAE9866B2D7AC9D1E66D`。
- [运行收据](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/run-receipt.json>)、[stdout](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stdout.jsonl>)、[stderr](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stderr.log>)、[root独立复核](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/root-verification.json>)。
- [执行脚本](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/run.ps1>)、[有界进程控制](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/BoundedBridge.cs>)、[只读SCM查询](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/DriverSnapshot.cs>)仅用于此诊断；单次guard在Process.Start前CreateNew落盘。禁止重跑已有运行目录。

## 失败现场与接管

首次前置CIM Win32_SystemDriver查询超时，[失败收据](<../native-prototype/.runtime/jit-runtime-20261212-173020-bb7c0e8b/runner-failure.json>)显示停在启动之前；随后执行代理失败。root确认原目录无single-attempt、运行收据或输出流文件，未发现运行中的lhm-bridge，旧工作进程亦未见；没有声称验证WMI提供者内部请求已完全撤销。

root保留旧目录，在takeover-01复制脚本，仅替换为有5秒等待上限的SCM只读查询；若该查询失败则停止、不再次查询或轮换方法。替代查询实际成功，之后仅执行一次Process.Start。前后文件与驱动状态观察均已收集。初次Measure-Object静态预核错误和空白匹配编辑失败不属于桥运行，未据此生成通过结论。

## 未验证边界

`DriverResourceReleaseVerified=false`：进程退出、EOF正常、SCM状态相同仍不证明驱动内存/句柄全部释放；第三方同步Open/Close和系统调度也不具硬实时保证。此次未强杀，不验证强杀清理路径。

仅测试独立桥，未测试Rust消费者整合、完整UI、托盘、OSD、FPS/FG、ETW、混合DPI、长时间稳定性、干净机器部署或跨硬件兼容性。AOT的28诊断/9必抛点未修复；许可库存88条阻塞不因这次运行减少。没有发行ZIP、驱动安装或日常程序替换。后续运行需明确新的测试范围，不复用本次单次授权。
