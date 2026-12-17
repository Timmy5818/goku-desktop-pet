//! 作業系統相關的部分。兩個平台提供一樣的 `Surface`，其他程式碼不用管在哪個系統上。

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;
