//! Desktop GPT routing. No network classification or transcript logging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Off,
    Low,
    Medium,
    High,
}
use Level::*;

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Off => "none",
            Low => "low",
            Medium => "medium",
            High => "high",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        [Off, Low, Medium, High].into_iter().find(|x| x.name() == s)
    }
}

pub struct Policy {
    fixed: Option<Level>,
    min: Level,
    max: Level,
    retry: bool,
    fast: bool,
}

pub fn desktop() -> Option<Policy> {
    if std::env::var_os("SAYHAND_DESKTOP_PIPE").is_none() {
        return None;
    }
    let raw = std::env::var("SAYHAND_GPT_POLICY").ok()?;
    Some(Policy::read(&raw))
}

impl Policy {
    fn read(raw: &str) -> Self {
        let mut parts = raw.split(',');
        let fixed = Level::parse(parts.next().unwrap_or(""));
        let min = Level::parse(parts.next().unwrap_or("")).unwrap_or(Off);
        let max = Level::parse(parts.next().unwrap_or(""))
            .unwrap_or(High)
            .max(min);
        Self {
            fixed,
            min,
            max,
            retry: parts.next() != Some("0"),
            fast: parts.next() != Some("0"),
        }
    }

    pub fn choose(
        &self,
        words: &str,
        first: bool,
        failures: usize,
        stalled: bool,
        quick: bool,
    ) -> (Level, &'static str) {
        if let Some(level) = self.fixed {
            return (level, "fixed");
        }
        let (level, reason) = if self.retry && (failures >= 2 || stalled) {
            (High, "repeated_failure")
        } else if first
            && ["错了", "不对", "重新检查", "纠正", "算错", "没成功", "重来", "搞错"]
                .iter()
                .any(|s| words.contains(s))
        {
            (High, "correction")
        } else if self.retry && failures > 0 {
            (Medium, "retry")
        } else if quick {
            (if self.fast { Off } else { Low }, "quick")
        } else if first
            && (words.chars().count() >= 24
                || [
                    "分析",
                    "比较",
                    "对比",
                    "然后",
                    "接着",
                    "汇总",
                    "分别",
                    "依次",
                    "计算一下",
                    "帮我算",
                    "统计",
                    "排序",
                    "排查",
                    "规划",
                    "总结",
                    "核对",
                    "验证",
                    "安装",
                    "配置",
                    "整理",
                ]
                .iter()
                .any(|s| words.contains(s)))
        {
            (Medium, "planning")
        } else if self.fast {
            // Plan slow on complex first turn, act fast (zero reasoning delay) on routine follow-ups.
            (Off, if first { "simple" } else { "follow_up" })
        } else {
            (Low, "normal")
        };
        (level.clamp(self.min, self.max), reason)
    }
}

#[test]
fn routing() {
    let p = Policy::read("auto,none,high,1,1");
    assert_eq!(p.choose("打开计算器", true, 0, false, false).0, Off);
    assert_eq!(
        p.choose("打开计算器然后帮我算一下", true, 0, false, false)
            .0,
        Medium
    );
    assert_eq!(p.choose("算错了", true, 0, false, false).0, High);
    // Routine follow-up steps run at Off (none) when fast mode is on, escalating immediately on failure/stall.
    assert_eq!(p.choose("算错了", false, 0, false, false).0, Off);
    assert_eq!(p.choose("", false, 1, false, false).0, Medium);
    assert_eq!(p.choose("", false, 2, false, false).0, High);
    assert_eq!(p.choose("", false, 0, true, false).0, High);
    assert_eq!(
        Policy::read("auto,low,medium,1,1")
            .choose("", false, 2, false, false)
            .0,
        Medium
    );
    assert_eq!(
        Policy::read("auto,none,high,1,0")
            .choose("点第一个", false, 0, false, false)
            .0,
        Low
    );
    assert_eq!(
        Policy::read("auto,low,high,0,0")
            .choose("", false, 2, true, true)
            .0,
        Low
    );
    assert_eq!(
        Policy::read("medium").choose("", true, 2, true, true).0,
        Medium
    );
}
