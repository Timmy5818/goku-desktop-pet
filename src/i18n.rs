//! 選單用的文字。設定視窗的翻譯在 app/assets/i18n.json。

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Zh,
    Ja,
    En,
}

impl Lang {
    pub fn pick(setting: &str) -> Lang {
        match setting {
            "zh" => Lang::Zh,
            "ja" => Lang::Ja,
            "en" => Lang::En,
            _ => crate::platform::languages()
                .iter()
                .find_map(|l| match l.get(..2)? {
                    "zh" => Some(Lang::Zh),
                    "ja" => Some(Lang::Ja),
                    "en" => Some(Lang::En),
                    _ => None,
                })
                .unwrap_or(Lang::En),
        }
    }

    pub fn t(self, zh: &'static str) -> &'static str {
        let Some((_, ja, en)) = TABLE.iter().find(|r| r.0 == zh) else {
            debug_assert!(self == Lang::Zh, "沒有翻譯：{zh}");
            return zh;
        };
        match self {
            Lang::Zh => zh,
            Lang::Ja => ja,
            Lang::En => en,
        }
    }

    /// 內建狀態的名稱
    pub fn state(self, key: &str) -> Option<&'static str> {
        Some(self.t(match key {
            "working" => "工作中",
            "happy" => "開心",
            "sleeping" => "睡著",
            "waiting" => "等待",
            "idle" => "閒置",
            _ => return None,
        }))
    }
}

const TABLE: &[(&str, &str, &str)] = &[
    ("工作中", "作業中", "Working"),
    ("開心", "うれしい", "Happy"),
    ("睡著", "睡眠中", "Asleep"),
    ("等待", "待機中", "Waiting"),
    ("閒置", "ひま", "Idle"),
    ("顯示層級", "表示レベル", "Window level"),
    (
        "最上層（蓋住所有視窗）",
        "最前面（すべてのウィンドウの上）",
        "Always on top",
    ),
    (
        "一般視窗（會被蓋住）",
        "通常（ほかのウィンドウに隠れる）",
        "Normal window",
    ),
    (
        "最底層（貼在桌面上）",
        "最背面（デスクトップに貼り付く）",
        "On the desktop",
    ),
    ("大小", "サイズ", "Size"),
    ("小", "小", "Small"),
    ("中", "中", "Medium"),
    ("大", "大", "Large"),
    ("特大", "特大", "Extra large"),
    ("自動置右", "自動で右に寄せる", "Keep to the right"),
    ("回到右下角", "右下に戻す", "Move to bottom right"),
    (
        "跟著 Claude Code 自動切換狀態",
        "AI に合わせて自動で切り替える",
        "Follow AI activity",
    ),
    (
        "連動 Claude Code（安裝通知）",
        "Claude Code と連携（通知を設定）",
        "Connect Claude Code",
    ),
    ("手動指定狀態", "状態を手動で指定", "Set state manually"),
    ("自動", "自動", "Automatic"),
    ("點一下會說話", "クリックでしゃべる", "Talk when clicked"),
    ("開機自動啟動", "ログイン時に起動", "Start at login"),
    ("設定…", "設定…", "Settings…"),
    ("開啟聊天…", "チャットを開く…", "Open Chat…"),
    (
        "顯示桌面寵物",
        "デスクトップペットを表示",
        "Show desktop pet",
    ),
    (
        "點人物打開聊天",
        "クリックでチャットを開く",
        "Click pet to open chat",
    ),
    (
        "快捷鍵 ⌥Space 打開聊天",
        "⌥Space でチャットを開く",
        "⌥Space opens chat",
    ),
    ("版本", "バージョン", "Version"),
    ("有新版本", "新しいバージョン", "Update available"),
    ("結束", "終了", "Quit"),
    ("（手動）", "（手動）", " (manual)"),
    ("筋斗雲", "筋斗雲", "Kintoun"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_missing() {
        for (zh, ja, en) in TABLE {
            assert!(!ja.is_empty() && !en.is_empty(), "{zh}");
        }
        assert_eq!(Lang::En.state("working"), Some("Working"));
        assert_eq!(Lang::pick("ja"), Lang::Ja);
    }
}
