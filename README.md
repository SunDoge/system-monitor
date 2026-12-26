# system-monitor

Linux 系统监视器。两个 Rust 前端共用 [monitor-sys](src/sys/) 的资源采样、进程身份校验、过滤和排序逻辑。

| 前端 | 启动 | 测试 |
| --- | --- | --- |
| NSH / GPUI Fast（默认） | `just run` | `just test` |
| [Plico / wgpu](crates/plico-monitor/) | `just run-plico` | `just test-plico` |

没有安装 just 时可以直接启动 Plico。

```sh
cargo run --release --locked --manifest-path crates/plico-monitor/Cargo.toml
```

Plico 提供资源曲线、进程搜索与排序、进程详情与结束确认、文件系统和显示偏好。按 Alt+R、Alt+P、Alt+F 切换页面，Ctrl+F 搜索进程，Ctrl+, 打开首选项。曲线随采样更新，采样之间只平移缓存图像。进程树、CPU 亲和性和内存映射等高级功能仍请使用 NSH 前端。

两套前端依赖的 FreeType 绑定版本冲突，因此 Plico 使用独立的 Cargo 工作区和锁文件。开发 Plico 无需构建 NSH。

## 对比资源页 GPU 占用

[比较脚本](scripts/compare-gpu.py) 适用于 Linux i915、X11 或 XWayland，需要 Python 3.10+、xdotool 和 libxcb-present。使用同一个 GPU，确保两个窗口都能按指定尺寸浮动显示，避免遮挡、鼠标悬停和其他 GPU 负载。脚本不修改显示器刷新率。

先录下相同的真实曲线输入，再交替运行两个 release 版本。录制约需 102 秒，前 62 个采样点填满历史，只保存资源统计，不录制进程和文件路径。

```sh
cargo build --release --locked --bin system-monitor --features replay
cargo build --release --locked --manifest-path crates/plico-monitor/Cargo.toml --features replay
cargo run --locked -p monitor-sys --features replay --example capture > target/trace.json
python3 scripts/compare-gpu.py --replay target/trace.json \
  --width 1720 --height 999 --rounds 2 --warmup 4 --seconds 13 \
  target/release/system-monitor crates/plico-monitor/target/release/plico-monitor
```

路径按 Cargo 默认输出目录填写。设置了 `CARGO_TARGET_DIR` 时按实际目录调整。要测实时采样，用 `just build` 和 `just build-plico` 构建，去掉 `--replay` 并设 `--warmup 65 --seconds 20`。加 `--shots target/shots` 可用 ImageMagick 在计时结束后保存窗口截图。

脚本每次启动输出一行 JSON。两轮依次运行 NSH、Plico、Plico、NSH。

- `gpu_busy_pct` 是当前进程的 i915 render 引擎忙碌时间占比，按 DRM 客户端去重，不含合成器。GPU 会动态调频，不能据此推算功耗。
- `fps` 统计 X Present 完成事件，排除跳过的帧。`gpu_ms_per_present` 为 render 引擎总忙碌时间除以完成帧数。它们反映窗口提交结果，不测量物理屏幕延迟。
- `cpu_pct` 按一个逻辑核为 100% 计。回放只替换资源曲线，进程采样等后台工作仍正常运行。
