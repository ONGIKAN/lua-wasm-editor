# Lua WASM Playground

浏览器内运行的 Lua 学习编辑器：纯 Rust Lua 5.4 解释器（[omniLua](https://crates.io/crates/omnilua)）编译为 WASM，无需任何后端，纯前端运行。

在线体验：**[https://ongiian.github.io/lua-wasm-editor/](https://ongiian.github.io/lua-wasm-editor/)**

## 快速开始

```powershell
# 1. 构建 WASM（需已安装 wasm32-unknown-unknown 目标）
cargo build --release --target wasm32-unknown-unknown

# 2. 复制产物到项目根目录
Copy-Item target\wasm32-unknown-unknown\release\lua_wasm_editor.wasm .

# 3. 起本地 HTTP 服务（WASM 需 http 协议加载）
python -m http.server 8000
```

浏览器打开 `http://localhost:8000`（仓库已附带构建好的 `lua_wasm_editor.wasm`，可直接使用）。

## 特性

- 实时编写并运行 Lua 5.4 代码，`Ctrl+Enter` 或点击「运行」
- Canvas 绘图：Lua 侧 `canvas` API 直接绘制到页面画布
- 性能面板：运行耗时 / 运行速度 / WASM 内存 / 动态占用等实时指标
- 基准测试：一键跑 `100×fib(22)` 测速
- 手机适配：性能面板折叠、代码/输出标签页切换、适配输入法弹出
- 行号、Tab 缩进、深色主题
- 纯前端：一个 `index.html` + `lua_wasm_editor.wasm`

## Canvas 绘图 API

| API | 说明 |
|---|---|
| `canvas.clear()` | 用当前颜色清屏 |
| `canvas.color("red")` | 设置颜色（CSS 颜色名 / hex） |
| `canvas.width(n)` | 设置线条粗细 |
| `canvas.rect(x, y, w, h)` | 填充矩形 |
| `canvas.stroke(x, y, w, h)` | 描边矩形 |
| `canvas.line(x1, y1, x2, y2)` | 画线 |
| `canvas.circle(x, y, r)` | 填充圆 |
| `canvas.text(x, y, "内容")` | 绘制文本 |
| `canvas.W` / `canvas.H` | 画布尺寸常量（320x200） |

示例：

```lua
canvas.color("skyblue")
canvas.clear()
canvas.color("yellow")
canvas.circle(160, 80, 40)
canvas.color("black")
canvas.text(120, 160, "Hello Canvas!")
```

## 技术说明

- 核心：`src/lib.rs`，omnilua 0.7.1（纯 Rust，无 C 依赖，官方支持 wasm32-unknown-unknown）
- 手动 WASM ABI：`alloc` / `dealloc` / `dealloc_result` / `run_lua` 导出，无 wasm-bindgen
- `HostHooks::stdout` 捕获 Lua 标准输出；绘图指令经 `\x02C\x03` 前缀协议由 JS 端绘制到 `<canvas>`
- 内存统计：`mem_used` / `mem_reset` 提供实时动态占用，每次运行前清零，不累积
- 镜像源：项目内 `.cargo/config.toml` 使用 rsproxy
