//! 現在該顯示哪個狀態。純規則，不碰作業系統，所以可以直接測試。
//!
//! 順序：等你回覆 → AI 工作中 → AI 剛做完 → 開啟某個程式 → 排程 → 電腦沒人用／太久沒用 AI → 平常

use crate::{
    config::{Profile, Slot, StateCfg, Trigger},
    sessions::{Act, Summary},
};
use std::time::Duration;

/// 判斷時需要知道的外在情況
#[derive(Default)]
pub struct Facts {
    pub ai_on: bool,
    pub ai: Summary,
    /// 寵物開了多久；還沒用過 AI 時從這裡算起
    pub up: Duration,
    /// 多久沒動滑鼠鍵盤
    pub input_idle: Duration,
    /// 正在執行的程式、最前面的程式
    pub apps: Vec<String>,
    pub front: Option<String>,
    /// 0 = 星期一；從午夜起算的分鐘
    pub weekday: u8,
    pub minute: u16,
    /// 剛被點醒，先不要睡
    pub awake: bool,
}

fn day_ok(days: u8, weekday: u8) -> bool {
    match days {
        1 => weekday < 5,
        2 => weekday >= 5,
        _ => true,
    }
}

fn in_slot(s: &Slot, weekday: u8, minute: u16) -> bool {
    if s.from < s.to {
        return day_ok(s.days, weekday) && (s.from..s.to).contains(&minute);
    }
    // 跨午夜：過了 12 點之後，算的是「昨天」的排程
    (minute >= s.from && day_ok(s.days, weekday))
        || (minute < s.to && day_ok(s.days, (weekday + 6) % 7))
}

pub fn decide<'p>(p: &'p Profile, f: &Facts) -> &'p str {
    let owner = |t: Trigger| {
        p.states
            .iter()
            .find(|s| s.when.contains(&t))
            .map(|s| s.key.as_str())
    };
    let find = |t: Trigger, ok: &dyn Fn(&StateCfg) -> bool| {
        p.states
            .iter()
            .find(|s| s.when.contains(&t) && ok(s))
            .map(|s| s.key.as_str())
    };
    let mins = |m: u16| Duration::from_secs(m as u64 * 60);

    let ai = || {
        if !f.ai_on {
            return None;
        }
        match f.ai.act {
            Some(Act::Ask) => owner(Trigger::Ask),
            Some(Act::Tool) => owner(Trigger::Tool).or_else(|| owner(Trigger::Think)),
            Some(Act::Think) => owner(Trigger::Think).or_else(|| owner(Trigger::Tool)),
            _ => None,
        }
    };
    let done = || {
        let recent =
            f.ai.done_ago
                .is_some_and(|d| d < Duration::from_secs(p.done as u64));
        (f.ai_on && f.ai.act.is_none() && recent)
            .then(|| owner(Trigger::Done))
            .flatten()
    };
    let app = || {
        find(Trigger::App, &|s| {
            s.apps.iter().any(|a| {
                if p.front {
                    f.front.as_ref() == Some(&a.id)
                } else {
                    f.apps.contains(&a.id)
                }
            })
        })
    };
    let time = || {
        find(Trigger::Time, &|s| {
            s.times.iter().any(|t| in_slot(t, f.weekday, f.minute))
        })
    };
    let rest = || {
        if f.awake {
            return None;
        }
        let away = (f.input_idle >= mins(p.away))
            .then(|| owner(Trigger::Away))
            .flatten();
        let quiet = f.ai.last_ago.unwrap_or(f.up).min(f.up);
        let idle = (f.ai_on && f.ai.act.is_none() && quiet >= mins(p.idle))
            .then(|| owner(Trigger::Idle))
            .flatten();
        away.or(idle)
    };
    ai().or_else(done)
        .or_else(app)
        .or_else(time)
        .or_else(rest)
        .or_else(|| owner(Trigger::Free))
        .unwrap_or("idle")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppRef;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn working(act: Act) -> Facts {
        Facts {
            ai_on: true,
            ai: Summary {
                act: Some(act),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn follows_ai() {
        let p = Profile::default();
        assert_eq!(decide(&p, &working(Act::Think)), "working");
        assert_eq!(decide(&p, &working(Act::Tool)), "working");
        assert_eq!(decide(&p, &working(Act::Ask)), "waiting");
        assert_eq!(
            decide(
                &p,
                &Facts {
                    ai_on: false,
                    ..working(Act::Think)
                }
            ),
            "happy"
        );
    }

    #[test]
    fn done_then_back_to_normal() {
        let mut p = Profile::default();
        p.states[1].when = vec![Trigger::Done];
        p.states[4].when = vec![Trigger::Free];
        let f = |s| Facts {
            ai_on: true,
            ai: Summary {
                done_ago: Some(secs(s)),
                last_ago: Some(secs(s)),
                ..Default::default()
            },
            up: secs(9999),
            ..Default::default()
        };
        assert_eq!(decide(&p, &f(3)), "happy");
        assert_eq!(decide(&p, &f(9)), "idle");
        assert_eq!(decide(&p, &f(31 * 60)), "sleeping");
    }

    #[test]
    fn sleeps_when_nobody_is_here() {
        let p = Profile::default();
        let f = Facts {
            input_idle: secs(16 * 60),
            ..Default::default()
        };
        assert_eq!(decide(&p, &f), "sleeping");
        assert_eq!(decide(&p, &Facts { awake: true, ..f }), "happy");
        // 剛打開不久，不會因為沒用過 AI 就馬上睡著
        assert_eq!(
            decide(
                &p,
                &Facts {
                    ai_on: true,
                    up: secs(60),
                    ..Default::default()
                }
            ),
            "happy"
        );
        assert_eq!(
            decide(
                &p,
                &Facts {
                    ai_on: true,
                    up: secs(1801),
                    ..Default::default()
                }
            ),
            "sleeping"
        );
    }

    #[test]
    fn schedule_crosses_midnight_and_weekend() {
        let s = Slot {
            days: 1,
            from: 23 * 60,
            to: 7 * 60,
        };
        assert!(in_slot(&s, 4, 23 * 60 + 30)); // 星期五晚上
        assert!(in_slot(&s, 5, 60)); // 星期六凌晨，屬於星期五的排程
        assert!(!in_slot(&s, 5, 23 * 60 + 30)); // 星期六晚上
        assert!(!in_slot(&s, 0, 60)); // 星期一凌晨，屬於星期日
        assert!(!in_slot(&s, 2, 12 * 60));
    }

    #[test]
    fn app_beats_schedule_and_ai_beats_both() {
        let mut p = Profile::default();
        p.states[4].when = vec![Trigger::App];
        p.states[4].apps = vec![AppRef {
            id: "steam".into(),
            name: "Steam".into(),
        }];
        p.states[2].when.push(Trigger::Time);
        p.states[2].times = vec![Slot {
            days: 0,
            from: 0,
            to: 1439,
        }];
        let mut f = Facts {
            minute: 10,
            ..Default::default()
        };
        assert_eq!(decide(&p, &f), "sleeping");
        f.apps = vec!["steam".into()];
        assert_eq!(decide(&p, &f), "idle");
        p.front = true;
        assert_eq!(decide(&p, &f), "sleeping");
        f.ai_on = true;
        f.ai.act = Some(Act::Think);
        assert_eq!(decide(&p, &f), "working");
    }

    #[test]
    fn nothing_configured_is_still_fine() {
        let mut p = Profile::default();
        p.states.iter_mut().for_each(|s| s.when.clear());
        assert_eq!(decide(&p, &working(Act::Ask)), "idle");
    }
}
