// Windows 下不弹控制台；其它平台等价于普通 main
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    hi_studio_lib::run()
}
