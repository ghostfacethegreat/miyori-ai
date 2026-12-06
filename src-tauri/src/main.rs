#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    miyori_lib::desktop::run();
}
