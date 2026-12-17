//! 台詞，固定兩行：第一行日文、第二行中文（用的字型不同）。新增或修改後要重跑 `tools/make_font.py`，否則新字會顯示不出來（測試會擋）。

pub const NORMAL: &[&str] = &[
    "おっす！オラ悟空！\n嘿！我是悟空！",
    "腹（はら）へったなあ…\n肚子餓了啊…",
    "もっと強（つよ）いやつと戦（たたか）いてえ！\n好想跟更強的傢伙打一場！",
    "そろそろ寝（ね）たほうがいいぞ\n差不多該去睡了喔",
];
pub const WORKING: &[&str] = &[
    "オラ、わくわくしてきたぞ！\n我開始興奮起來了！",
    "いまから本気（ほんき）出（だ）すぞ！\n現在要拿出真本事了！",
];
pub const HAPPY: &[&str] = &["やったー！\n成功啦！", "さすがだな！\n真有你的！"];

/// 隨便挑一句（不需要好的亂數，用時鐘就夠）
pub fn pick(pool: &[&'static str]) -> &'static str {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_micros() as usize);
    pool[n % pool.len()]
}
