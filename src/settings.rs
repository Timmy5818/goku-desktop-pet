//! 使用者設定，存成 JSON。檔案壞掉或缺欄位時用預設值，不會擋住啟動。

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Top,
    Normal,
    Bottom,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Top, Level::Normal, Level::Bottom];
    pub fn label(self) -> &'static str {
        match self {
            Level::Top => "最上層（蓋住所有視窗）",
            Level::Normal => "一般視窗（會被蓋住）",
            Level::Bottom => "最底層（貼在桌面上）",
        }
    }
}

pub const SIZES: [(&str, u32); 4] = [
    ("小 (140)", 140),
    ("中 (200)", 200),
    ("大 (280)", 280),
    ("特大 (360)", 360),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub height: u32,
    pub auto_right: bool,
    pub level: Level,
    pub follow_claude: bool,
    pub talk: bool,
    /// 人物方框的左上角（螢幕座標）
    pub origin: Option<(f64, f64)>,
    /// 想改讀別的狀態檔時才需要填
    pub state_file: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            height: 280,
            auto_right: true,
            level: Level::Top,
            follow_claude: true,
            talk: true,
            origin: None,
            state_file: None,
        }
    }
}

/// 設定資料夾；測試時可用 GOKU_PET_DIR 換地方
pub fn dir() -> PathBuf {
    std::env::var_os("GOKU_PET_DIR").map_or_else(
        || {
            dirs::config_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join("GokuPet")
        },
        PathBuf::from,
    )
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Settings = fs::read(dir().join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        s.height = s.height.clamp(80, 800);
        s
    }

    pub fn save(&self) {
        let r = fs::create_dir_all(dir()).and_then(|()| {
            let json = serde_json::to_vec_pretty(self).expect("設定一定能轉成 JSON");
            fs::write(dir().join("settings.json"), json)
        });
        if let Err(e) = r {
            eprintln!("設定存不進去：{e}");
        }
    }

    pub fn state_path(&self) -> PathBuf {
        self.state_file
            .clone()
            .unwrap_or_else(|| dir().join("state"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"height":360,"level":"bottom"}"#).unwrap();
        assert_eq!(
            (s.height, s.level, s.auto_right),
            (360, Level::Bottom, true)
        );
    }
}
