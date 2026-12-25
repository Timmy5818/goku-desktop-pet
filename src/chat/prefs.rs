//! 聊天的個人設定：每個來源（本機 Claude Code、VPS…）的名字、圖示、是否折疊。
//! 存在設定資料夾的 `chat.json`；圖示會複製一份到 `chat-icons/`，原檔搬走也不影響。

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Source {
    pub name: Option<String>,
    pub icon: Option<String>,
    pub collapsed: bool,
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Prefs {
    pub sources: BTreeMap<String, Source>,
    /// 釘選的對話（編號）
    pub pinned: Vec<String>,
    /// 自己改的對話名稱（編號 → 名稱）；不動 AI 工具自己的紀錄檔
    pub titles: BTreeMap<String, String>,
    /// 新對話與接著聊時用的模型、思考強度、權限模式（None = Claude Code 的預設）
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
    /// 上次啟動時 Claude Code 回報的斜線指令（下次一打開就能提示）
    pub commands: Vec<String>,
}

const MAX_ICON: u64 = 4 << 20;

impl Prefs {
    fn file() -> std::path::PathBuf {
        crate::config::dir().join("chat.json")
    }

    pub fn load() -> Self {
        fs::read(Self::file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let f = Self::file();
        if let Some(d) = f.parent() {
            let _ = fs::create_dir_all(d);
        }
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            let tmp = f.with_extension("json.tmp");
            if fs::write(&tmp, b).is_ok() {
                let _ = fs::rename(tmp, f);
            }
        }
    }

    pub fn source(&mut self, id: &str) -> &mut Source {
        self.sources.entry(id.to_owned()).or_default()
    }

    /// 換圖示：只收常見圖片、4 MB 以內，複製進設定資料夾。None = 改回預設。
    pub fn set_icon(&mut self, id: &str, path: Option<&Path>) -> Result<(), String> {
        let Some(p) = path else {
            if let Some(old) = self.source(id).icon.take() {
                let _ = fs::remove_file(old);
            }
            return Ok(());
        };
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| ["png", "jpg", "jpeg", "gif", "webp", "heic", "tiff"].contains(&e.as_str()))
            .ok_or("只能用圖片檔")?;
        let size = fs::metadata(p).map_err(|e| e.to_string())?.len();
        if size > MAX_ICON {
            return Err("圖片太大（最多 4 MB）".into());
        }
        if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("來源名稱不對".into());
        }
        let dir = crate::config::dir().join("chat-icons");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // 檔名加時間，畫面才會換成新圖
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let dest = dir.join(format!("{id}-{stamp}.{ext}"));
        fs::copy(p, &dest).map_err(|e| e.to_string())?;
        if let Some(old) = self
            .source(id)
            .icon
            .replace(dest.to_string_lossy().into_owned())
        {
            let _ = fs::remove_file(old);
        }
        Ok(())
    }
}
