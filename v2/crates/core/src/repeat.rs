//! 循环规则。编码与 v1 完全一致：
//! daily / weekdays / weekly / weekly:N(0=周一..6=周日) / monthly / monthly:D / interval:N:day|week
//! 本版加了：
//! - 前缀 `done:`：表示「按完成时间算」，不带前缀就是按日程算；
//! - interval:N:min / interval:N:hour：按分钟/小时循环（下一次可能跨天，时间也跟着走）。

use chrono::{Datelike, Duration, NaiveDate};

/// 是否是「按任务完成时间算」的规则
pub fn is_done_based(rule: &str) -> bool {
    rule.trim().starts_with("done:")
}

/// 去掉 done: 前缀，拿到基础规则
pub fn base_rule(rule: &str) -> &str {
    rule.trim().strip_prefix("done:").unwrap_or(rule.trim())
}

/// 分钟/小时级别的循环：返回一次推进多少分钟；其它规则返回 None。
/// 编码：interval:N:min / interval:N:hour（minute/hours 这种长写法也认）
pub fn subday_minutes(rule: &str) -> Option<i64> {
    let core = base_rule(rule);
    let rest = core.strip_prefix("interval:")?;
    let mut it = rest.splitn(2, ':');
    let n: i64 = it.next()?.parse().ok()?;
    let unit = it.next()?;
    let step = match unit {
        "min" | "minute" | "minutes" => n.max(1),
        "hour" | "hours" => n.max(1) * 60,
        _ => return None,
    };
    Some(step.max(1))
}

pub fn label(rule: &str) -> String {
    let rule = rule.trim();
    if rule.is_empty() {
        return String::new();
    }
    let done = is_done_based(rule);
    let core = base_rule(rule);
    let mut parts = core.splitn(3, ':');
    let kind = parts.next().unwrap_or("");
    let a = parts.next().unwrap_or("");
    let b = parts.next().unwrap_or("");
    let text = match kind {
        "daily" => "每天".to_string(),
        "weekdays" => "工作日".to_string(),
        "weekly" => {
            if let Ok(n) = a.parse::<usize>() {
                if n < 7 {
                    let names = ["一", "二", "三", "四", "五", "六", "日"];
                    format!("每周{}", names[n])
                } else {
                    "每周".to_string()
                }
            } else {
                "每周".to_string()
            }
        }
        "monthly" => {
            if let Ok(d) = a.parse::<u32>() {
                format!("每月 {} 号", d)
            } else {
                "每月".to_string()
            }
        }
        "interval" => {
            let num = if a.is_empty() { "1" } else { a };
            let unit = if b.is_empty() { "day" } else { b };
            let u = if unit.starts_with("week") {
                "周"
            } else if unit.starts_with("hour") {
                "小时"
            } else if unit.starts_with("min") {
                "分钟"
            } else {
                "天"
            };
            format!("每 {num} {u}")
        }
        _ => String::new(),
    };
    if text.is_empty() {
        return text;
    }
    if done {
        format!("{text} · 完成算")
    } else {
        text
    }
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

/// 下一个月里最接近 base.day() 的那天（超出当月天数就取月末）
fn next_month_day(base: NaiveDate, day: u32) -> NaiveDate {
    let (mut y, mut m) = (base.year(), base.month());
    for _ in 0..24 {
        m += 1;
        if m > 12 {
            m = 1;
            y += 1;
        }
        let d = day.min(last_day_of_month(y, m));
        if let Some(v) = NaiveDate::from_ymd_opt(y, m, d) {
            if v > base {
                return v;
            }
        }
    }
    base + Duration::days(30)
}

/// 严格晚于 base 的下一次（按日程算：顺着原定日期往后排）
pub fn next_date(rule: &str, base: NaiveDate) -> NaiveDate {
    let rule = base_rule(rule);
    let mut parts = rule.splitn(3, ':');
    let kind = parts.next().unwrap_or("");
    let a = parts.next().unwrap_or("");
    let b = parts.next().unwrap_or("");
    match kind {
        "daily" => base + Duration::days(1),
        "weekdays" => {
            let mut d = base + Duration::days(1);
            while matches!(d.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
                d += Duration::days(1);
            }
            d
        }
        "weekly" => {
            if let Ok(target) = a.parse::<u32>() {
                if target < 7 {
                    let mut d = base + Duration::days(1);
                    while d.weekday().num_days_from_monday() != target {
                        d += Duration::days(1);
                    }
                    return d;
                }
            }
            base + Duration::days(7)
        }
        "monthly" => {
            if let Ok(day) = a.parse::<u32>() {
                next_month_day(base, day.clamp(1, 31))
            } else {
                next_month_day(base, base.day())
            }
        }
        "interval" => {
            let n: i64 = a.parse().unwrap_or(1).max(1);
            if b.starts_with("week") {
                base + Duration::days(7 * n)
            } else {
                base + Duration::days(n)
            }
        }
        _ => base + Duration::days(1),
    }
}

/// 按完成时间算：从勾完那一天起，找下一个符合规则的日期。
/// 和 next_date 的区别：monthly 允许落在「本月还没到的那个号」，weekly 从完成日往后找。
pub fn next_after(rule: &str, base: NaiveDate) -> NaiveDate {
    let rule = base_rule(rule);
    let mut parts = rule.splitn(3, ':');
    let kind = parts.next().unwrap_or("");
    let a = parts.next().unwrap_or("");
    let b = parts.next().unwrap_or("");
    match kind {
        "daily" => base + Duration::days(1),
        "weekdays" => {
            let mut d = base + Duration::days(1);
            while matches!(d.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
                d += Duration::days(1);
            }
            d
        }
        "weekly" => {
            if let Ok(target) = a.parse::<u32>() {
                if target < 7 {
                    let mut d = base + Duration::days(1);
                    while d.weekday().num_days_from_monday() != target {
                        d += Duration::days(1);
                    }
                    return d;
                }
            }
            base + Duration::days(7)
        }
        "monthly" => {
            let day = a
                .parse::<u32>()
                .map(|d| d.clamp(1, 31))
                .unwrap_or_else(|_| base.day());
            let this = NaiveDate::from_ymd_opt(
                base.year(),
                base.month(),
                day.min(last_day_of_month(base.year(), base.month())),
            );
            match this {
                Some(d) if d > base => d,
                _ => next_month_day(base, day),
            }
        }
        "interval" => {
            let n: i64 = a.parse().unwrap_or(1).max(1);
            if b.starts_with("week") {
                base + Duration::days(7 * n)
            } else {
                base + Duration::days(n)
            }
        }
        _ => base + Duration::days(1),
    }
}

/// 循环任务第一次落地在哪天（「每月 15 号」要找到最近的那个 15 号）
pub fn anchor(rule: &str, today: NaiveDate) -> NaiveDate {
    let rule = base_rule(rule);
    let mut parts = rule.splitn(3, ':');
    let kind = parts.next().unwrap_or("");
    let a = parts.next().unwrap_or("");
    match kind {
        "monthly" => {
            if let Ok(day) = a.parse::<u32>() {
                let day = day.clamp(1, 31);
                let this_month = NaiveDate::from_ymd_opt(today.year(), today.month(), day.min(last_day_of_month(today.year(), today.month())));
                if let Some(d) = this_month {
                    if d >= today {
                        return d;
                    }
                }
                return next_month_day(today, day);
            }
            today
        }
        "weekly" => {
            if let Ok(target) = a.parse::<u32>() {
                if target < 7 {
                    let mut d = today;
                    for _ in 0..7 {
                        if d.weekday().num_days_from_monday() == target {
                            return d;
                        }
                        d += Duration::days(1);
                    }
                }
            }
            today
        }
        _ => today,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn daily_and_weekly() {
        assert_eq!(next_date("daily", d(2026, 12, 3)), d(2026, 12, 4));
        // 2026-12-03 是周四，weekly:0 应落到 12-07 周一
        assert_eq!(next_date("weekly:0", d(2026, 12, 3)), d(2026, 12, 7));
        assert_eq!(next_date("weekly", d(2026, 12, 3)), d(2026, 12, 10));
    }

    #[test]
    fn monthly_clamps() {
        assert_eq!(next_date("monthly:31", d(2026, 1, 31)), d(2026, 2, 28));
        assert_eq!(next_date("monthly", d(2026, 1, 15)), d(2026, 2, 15));
    }

    #[test]
    fn interval() {
        assert_eq!(next_date("interval:3:day", d(2026, 12, 3)), d(2026, 12, 6));
        assert_eq!(next_date("interval:2:week", d(2026, 12, 3)), d(2026, 12, 17));
    }

    #[test]
    fn labels() {
        assert_eq!(label("weekly:2"), "每周三");
        assert_eq!(label("interval:3:day"), "每 3 天");
        assert_eq!(label("monthly:15"), "每月 15 号");
        assert_eq!(label("done:daily"), "每天 · 完成算");
        assert!(is_done_based("done:weekly:0"));
        assert!(!is_done_based("weekly:0"));
        assert_eq!(base_rule("done:weekly:0"), "weekly:0");
    }

    #[test]
    fn subday_intervals() {
        assert_eq!(subday_minutes("interval:30:min"), Some(30));
        assert_eq!(subday_minutes("done:interval:2:hour"), Some(120));
        assert_eq!(subday_minutes("interval:3:day"), None);
        assert_eq!(label("interval:45:min"), "每 45 分钟");
        assert_eq!(label("interval:2:hour"), "每 2 小时");
    }

    #[test]
    fn done_based_next_after() {
        // 完成当天还没到这个号，就当月算；否则顺延一个月
        assert_eq!(next_after("done:monthly:15", d(2026, 12, 3)), d(2026, 12, 15));
        assert_eq!(next_after("done:monthly:15", d(2026, 12, 20)), d(2027, 1, 15));
        // 每周一：完成在周四，落到下周一
        assert_eq!(next_after("done:weekly:0", d(2026, 12, 3)), d(2026, 12, 7));
        // 工作日：周五完成 → 下周一
        assert_eq!(next_after("done:weekdays", d(2026, 12, 4)), d(2026, 12, 7));
        // 每 2 周
        assert_eq!(next_after("done:interval:2:week", d(2026, 12, 3)), d(2026, 12, 17));
    }
}
