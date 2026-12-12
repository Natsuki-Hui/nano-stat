# 桥协议真实输出回放

[jit-bridge-20261212.jsonl](<jit-bridge-20261212.jsonl>) 是用户授权的单次非 AOT 桥诊断 stdout 的逐字节副本，未删改时间戳、数值、null 或换行。只包含传感器协议，不含设备名称或序列号。此固定样本不会随新运行自动刷新。

- 原始来源：[stdout.jsonl](<../../.runtime/jit-runtime-20261212-173020-bb7c0e8b/takeover-01/stdout.jsonl>)；[运行报告](<../../../docs/BRIDGE-JIT-RUNTIME.md>)记录产物、授权与退出边界。
- 3404 bytes；SHA-256 `5593FB857D5597581D4835FA0EA3D1CCF9D8E9F4B0F3A7F3059C88731D92ED98`；22条JSON（1初始化，21采样）。[属性文件](<.gitattributes>)禁止字节转换。
- [离线测试](<../support/lhm_recorded_replay.rs>)被生成消费者的 `cfg(test)` 模块包含，调用实际 `parse_bridge_message`、`apply_bridge_message`、`fresh_snapshot` 和通信超时函数；只使用局部内存状态，句柄值1是哨兵，不传入OS函数。
- 第一项逐条验证传感器数值经f64→f32转换后相同，主板/iGPU null不变、初始化不清故障而有效采样清故障。
- 第二项修改副本的wire timestamp，验证3秒遥测/60秒通信以合成接收Instant为准，及模拟退出后不提供旧数据。
- 第三项仅变异内存副本，检查缺字段/未知版本拒绝、全null不刷新有效数据时间且清除旧数值。

时间轴为合成输入，不声称复现真实管道到达时刻；没有再次启动桥、访问驱动、睡眠、使用全局采集器或创建UI。此测试不是进程/管道/Job/真实EOF生命周期集成验收，也不是传感器精度或所有硬件兼容性证明。

命令（仓库根）：

```powershell
cargo test --release --locked --offline --manifest-path native-prototype/Cargo.toml
```

本轮[日志](<../../.runtime/lhm-recorded-replay-20261212-1830/cargo-test.log>)：主测试188通过/3忽略，适配器12通过，资源5通过，总205通过/0失败/3忽略。新增3个 `recorded_jit_*` 测试通过。历史202项是此前源码快照，不反写；本轮修改build-support测试部分，没有重新认证或替换旧主程序EXE，后续冻结候选仍需同源码重建及完整门禁。
