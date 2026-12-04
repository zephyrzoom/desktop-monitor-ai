fn main() {
    // 构建时间注入界面「关于」区；只在 build.rs 变化时重跑
    let build_time = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    println!("cargo:rustc-env=BUILD_TIME={build_time}");
    println!("cargo:rerun-if-changed=build.rs");
}
