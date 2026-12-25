//! 寵物與設定視窗之間的溝通。設定視窗是另一個程序，關掉就整個消失，不佔記憶體。
//! 兩邊用標準輸入／輸出傳一行一個 JSON；寵物結束時管線會斷，設定視窗就跟著關。

use crate::config::Config;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, Command, Stdio},
    thread,
};

/// 設定視窗 → 寵物
#[derive(Serialize, Deserialize, Debug)]
pub enum ToPet {
    Config(Box<Config>),
    /// 放到第幾個螢幕的哪個位置（可用範圍裡的比例）
    Place {
        screen: usize,
        x: f64,
        y: f64,
    },
    Autostart(bool),
}

/// 寵物 → 設定視窗
#[derive(Serialize, Deserialize, Debug)]
pub enum ToSettings {
    Config(Box<Config>),
    Status(Box<Status>),
    Focus,
    /// 跳到某一區：「chat」或「pet」
    Area(String),
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Status {
    /// 目前顯示的狀態
    pub state: String,
    pub autostart: bool,
    /// 這台電腦有沒有裝這些 AI 工具
    pub found: BTreeMap<String, bool>,
    pub busy: Vec<String>,
    /// 設定檔改不動的工具與原因
    pub errors: BTreeMap<String, String>,
    pub relay_error: Option<String>,
    pub apps: Vec<(String, String)>,
    pub screen: usize,
    pub x: f64,
    pub y: f64,
}

pub fn send<T: Serialize>(w: &mut impl Write, m: &T) -> std::io::Result<()> {
    let mut b = serde_json::to_vec(m)?;
    b.push(b'\n');
    w.write_all(&b)?;
    w.flush()
}

/// 在背景一直讀，讀到就交給 `got`；斷線時交出 None
pub fn listen<T: DeserializeOwned>(
    r: impl Read + Send + 'static,
    got: impl Fn(Option<T>) + Send + 'static,
) {
    thread::spawn(move || {
        for line in BufReader::new(r).lines().map_while(Result::ok) {
            if let Ok(m) = serde_json::from_str(&line) {
                got(Some(m));
            }
        }
        got(None);
    });
}

/// 寵物這一端：開著的設定視窗
pub struct Window {
    child: Child,
    input: ChildStdin,
}

impl Window {
    pub fn open(got: impl Fn(Option<ToPet>) + Send + 'static) -> std::io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--settings")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if cfg!(debug_assertions) {
                Stdio::inherit()
            } else {
                Stdio::null()
            })
            .spawn()?;
        let (Some(input), Some(out)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(std::io::Error::other("沒有管線"));
        };
        listen(out, got);
        Ok(Window { child, input })
    }

    pub fn send(&mut self, m: &ToSettings) {
        let _ = send(&mut self.input, m); // 失敗代表視窗正在關，稍後會收到斷線通知
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // 管線一斷，設定視窗會自己關；這裡只負責收尾，不留殭屍程序
        let _ = self.child.try_wait();
    }
}
