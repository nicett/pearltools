// Windows release 构建时不弹出终端窗口（debug 模式保留终端便于查看日志）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    pearltools_lib::run()
}
