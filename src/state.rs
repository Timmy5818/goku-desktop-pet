//! 寵物的狀態，以及「現在該是什麼狀態」的規則。

use std::{
    fs,
    path::Path,
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    Working,
    Waiting,
    Happy,
    Sleeping,
}

impl State {
    pub const ALL: [State; 5] = [
        State::Idle,
        State::Working,
        State::Waiting,
        State::Happy,
        State::Sleeping,
    ];

    pub fn key(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Working => "working",
            State::Waiting => "waiting",
            State::Happy => "happy",
            State::Sleeping => "sleeping",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            State::Idle => "閒置",
            State::Working => "工作中",
            State::Waiting => "等待",
            State::Happy => "開心",
            State::Sleeping => "睡著",
        }
    }

    pub fn from_key(k: &str) -> Option<State> {
        State::ALL.into_iter().find(|s| s.key() == k)
    }
}

/// 狀態檔超過這麼久沒更新就不算數（例如工作被強制中斷，沒有收到結束通知）
const STALE: Duration = Duration::from_secs(10 * 60);
/// 這麼久沒有工作就睡著
const SLEEP_AFTER: Duration = Duration::from_secs(30 * 60);
/// 睡著時被點醒，醒多久
const WAKE_FOR: Duration = Duration::from_secs(5);

/// Claude Code 是不是正在跑
pub fn is_working(state_file: &Path) -> bool {
    let fresh = fs::metadata(state_file)
        .and_then(|m| m.modified())
        .ok()
        // 時鐘往回調時 duration_since 會失敗，當作剛更新
        .is_some_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < STALE);
    fresh && fs::read_to_string(state_file).is_ok_and(|s| s.trim() == "working")
}

pub struct Brain {
    last_active: Instant,
    awake_until: Option<Instant>,
}

impl Brain {
    pub fn new(now: Instant) -> Self {
        Self {
            last_active: now,
            awake_until: None,
        }
    }

    pub fn wake(&mut self, now: Instant) {
        self.awake_until = Some(now + WAKE_FOR);
    }

    /// 工作中 → 工作；30 分鐘沒工作 → 睡著；其他 → 開心
    pub fn decide(&mut self, now: Instant, working: bool) -> State {
        if working {
            self.last_active = now;
            return State::Working;
        }
        let awake = self.awake_until.is_some_and(|t| now < t);
        if !awake && now.duration_since(self.last_active) > SLEEP_AFTER {
            State::Sleeping
        } else {
            State::Happy
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        let t = Instant::now();
        let min = |m: u64| t + Duration::from_secs(m * 60);
        let mut b = Brain::new(t);
        assert_eq!(b.decide(t, false), State::Happy);
        assert_eq!(b.decide(min(1), true), State::Working);
        assert_eq!(b.decide(min(2), false), State::Happy);
        assert_eq!(b.decide(min(30), false), State::Happy);
        assert_eq!(b.decide(min(32), false), State::Sleeping);
        b.wake(min(32));
        assert_eq!(b.decide(min(32), false), State::Happy);
        assert_eq!(b.decide(min(33), false), State::Sleeping);
    }

    #[test]
    fn reads_state_file() {
        let f = std::env::temp_dir().join(format!("goku-pet-state-{}", std::process::id()));
        assert!(!is_working(&f));
        fs::write(&f, "working\n").unwrap();
        assert!(is_working(&f));
        fs::write(&f, "happy").unwrap();
        assert!(!is_working(&f));
        fs::remove_file(f).unwrap();
    }
}
