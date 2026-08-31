#![no_main]

//! Lua WASM 学习编辑器核心：omniLua (纯 Rust Lua 5.4) 编译为 wasm32-unknown-unknown，
//! 通过手写 glue（alloc/dealloc/run_lua）与浏览器 JS 交互。

use omnilua::{HostHooks, Lua};
use std::cell::RefCell;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

thread_local! {
    static OUTPUT: RefCell<Vec<u8>> = RefCell::new(Vec::new());
}

/// WASM 线性内存中当前动态分配的总字节数（alloc 累加 / dealloc 扣减）
static ALLOCATED: AtomicU64 = AtomicU64::new(0);

/// 捕获 Lua `print` 等标准输出
fn stdout_hook(bytes: &[u8]) -> io::Result<()> {
    OUTPUT.with(|o| o.borrow_mut().extend_from_slice(bytes));
    Ok(())
}

/// 注入到每个 Lua 实例的绘图库：canvas 表。
/// 所有绘图调用通过 io.write 输出 `\x02C\x03<指令>` 协议行，
/// 由前端 JS 解析并绘制到页面 Canvas，不影响普通文本输出。
const CANVAS_LIB: &str = r#"
canvas = {}

local function emit(cmd)
  io.write("\2C\3" .. cmd .. "\n")
end

function canvas.clear()
  emit("cls")
end

function canvas.color(c)
  emit("color:" .. tostring(c))
end

function canvas.width(w)
  emit("width:" .. tostring(w))
end

function canvas.rect(x, y, w, h)
  emit("rect:" .. tostring(x) .. "," .. tostring(y) .. "," .. tostring(w) .. "," .. tostring(h))
end

function canvas.stroke(x, y, w, h)
  emit("stroke:" .. tostring(x) .. "," .. tostring(y) .. "," .. tostring(w) .. "," .. tostring(h))
end

function canvas.line(x1, y1, x2, y2)
  emit("line:" .. tostring(x1) .. "," .. tostring(y1) .. "," .. tostring(x2) .. "," .. tostring(y2))
end

function canvas.circle(x, y, r)
  emit("circle:" .. tostring(x) .. "," .. tostring(y) .. "," .. tostring(r))
end

function canvas.text(x, y, s)
  emit("text:" .. tostring(x) .. "," .. tostring(y) .. "," .. tostring(s))
end

canvas.W = 320
canvas.H = 200
"#;

/// 执行一段 Lua 代码，返回 stdout 输出 + 错误信息
fn run_code(code: &str) -> String {
    OUTPUT.with(|o| o.borrow_mut().clear());

    let hooks = HostHooks::default().stdout(stdout_hook);
    let result = (|| -> omnilua::Result<()> {
        let lua = Lua::with_hooks(hooks)?;
        // 先注入 canvas 绘图库，再执行用户代码
        lua.load(CANVAS_LIB).exec()?;
        lua.load(code).exec()?;
        Ok(())
    })();

    let out = OUTPUT.with(|o| String::from_utf8_lossy(&o.borrow()).to_string());
    match result {
        Ok(()) => out,
        Err(e) => format!("{out}{}\n", e),
    }
}

// ───────────────────────── WASM ABI ─────────────────────────

/// 分配 len 字节（前 16 字节为 header，存容量），返回可写指针
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let total = len + 16;
    let mut v: Vec<u8> = Vec::with_capacity(total);
    let p = v.as_mut_ptr();
    unsafe {
        (p as *mut usize).write(total);
        std::mem::forget(v);
    }
    ALLOCATED.fetch_add(total as u64, Ordering::Relaxed);
    unsafe { p.add(16) }
}

/// 释放 alloc 返回的指针
#[no_mangle]
pub extern "C" fn dealloc(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let base = ptr.sub(16);
        let cap = (base as *const usize).read();
        drop(Vec::from_raw_parts(base, 0, cap));
        ALLOCATED.fetch_sub(cap as u64, Ordering::Relaxed);
    }
}

/// 释放 run_lua / lua_info 返回的结果字符串（由 Rust 侧直接构建，无 header，
/// 不参与 ALLOCATED 计数）。ptr/cap 由返回值的 u64 提供。
#[no_mangle]
pub extern "C" fn dealloc_result(ptr: *mut u8, cap: usize) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        drop(Vec::from_raw_parts(ptr, 0, cap));
    }
}

/// 当前 WASM 线性内存中动态分配的字节数
#[no_mangle]
pub extern "C" fn mem_used() -> u64 {
    ALLOCATED.load(Ordering::Relaxed)
}

/// 清零动态分配计数（每次运行前由 JS 调用，使 mem_used 反映本次运行的实时占用）
#[no_mangle]
pub extern "C" fn mem_reset() {
    ALLOCATED.store(0, Ordering::Relaxed);
}

/// 返回 Lua 引擎信息字符串（ptr<<32 | cap）
#[no_mangle]
pub extern "C" fn lua_info() -> u64 {
    let info = "omniLua 0.7.1 (Rust) · Lua 5.4 · wasm32-unknown-unknown";
    let mut bytes = info.as_bytes().to_vec();
    let cap = bytes.capacity();
    let p = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ((p as u64) << 32) | (cap as u64)
}

/// 运行 Lua 代码。入参为 JS 写入的代码字节，返回 u64：
/// 高 32 位 = 结果字符串指针，低 32 位 = 容量（长度）。
#[no_mangle]
pub extern "C" fn run_lua(ptr: *const u8, len: usize) -> u64 {
    let code = unsafe { std::slice::from_raw_parts(ptr, len) };
    let code = String::from_utf8_lossy(code).to_string();
    let out = run_code(&code);

    let mut bytes = out.into_bytes();
    let cap = bytes.capacity();
    let p = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ((p as u64) << 32) | (cap as u64)
}
