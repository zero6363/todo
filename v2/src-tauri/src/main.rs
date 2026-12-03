// 调试版也走 GUI 子系统，双击不额外弹控制台黑框。
// 需要看日志时用 CDP（--remote-debugging-port=9222）或临时改回 cfg_attr。
#![windows_subsystem = "windows"]

fn main() {
    qingdaiban_lib::run()
}
