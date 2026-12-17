//! Windows 的圖示、版本資訊與 manifest 事先編成 assets/windows.res（見 tools/make_res.sh），這裡只負責連結。
fn main() {
    println!("cargo:rerun-if-changed=assets/windows.res");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo 一定會給");
        println!("cargo:rustc-link-arg-bins={dir}/assets/windows.res");
    }
}
