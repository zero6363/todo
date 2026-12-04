//! 中文速记解析。行为对齐 v1 的 `app/utils.py::parse_quick_input`，
//! 少了几种罕见写法（如「11月20日」跨年判断的边界），核心语义一致。

use crate::model::Parsed;
use crate::repeat::{self, label as repeat_label};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use regex::Regex;
use std::sync::OnceLock;

const CN_DIGITS: &[char] = &['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const PERIODS: &str =
    "凌晨|清晨|早上|上午|中午|下午|傍晚|晚上|夜里|今晚|明晚|明早";

fn re_time() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(&format!(
            r"(?P<period>{PERIODS})?\s*(?P<hour>[0-9]{{1,2}}|[零一二两三四五六七八九十]{{1,3}})\s*(?P<sep>[:：点时])\s*(?:(?P<minute>[0-9]{{2}}|[零一二三四五六七八九十]{{1,3}})\s*分?)?(?P<half>半)?(?P<quarter>一刻|三刻)?"
        ))
        .unwrap()
    })
}

fn re_priority() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(!{1,3})").unwrap())
}

fn re_weekday() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?P<next>下)?\s*(?:周|星期|礼拜)\s*(?P<w>[一二三四五六日天])").unwrap())
}

fn re_date_full() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?P<y>\d{4})\s*[-/.年]\s*(?P<m>\d{1,2})\s*[-/.月]\s*(?P<d>\d{1,2})\s*[日号]?").unwrap()
    })
}

fn re_date_md() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?P<m>\d{1,2})\s*[-/.月]\s*(?P<d>\d{1,2})\s*[日号]?").unwrap())
}

fn re_relative() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?P<num>[0-9]{1,3}|[零一二两三四五六七八九十]{1,3}|半)\s*个?\s*(?P<unit>分钟|分|小时|钟头|天|日|周|星期|礼拜)\s*(?:之?后|以后|过后)").unwrap()
    })
}

fn re_repeat() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"每\s*(?:隔)?\s*(?P<num>[0-9]{1,3}|[零一二两三四五六七八九十]{1,3})?\s*个?\s*(?P<unit>分钟|分|小时|钟头|天|日|周|星期|礼拜|月)(?:\s*(?P<dom>[0-9]{1,2}|[一二三四五六七八九十]{1,3})\s*[日号])?\s*(?P<wd>[一二三四五六日天])?").unwrap()
    })
}

pub fn cn_number(text: &str) -> Option<i64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = t.parse::<i64>() {
        return Some(v);
    }
    if let Some(pos) = t.find('十') {
        let (left, right) = (&t[..pos], &t[pos + 3..]);
        let tens = if left.is_empty() {
            1
        } else {
            CN_DIGITS.iter().position(|c| c.to_string() == left).map(|i| i as i64)?
        };
        let ones = if right.is_empty() {
            0
        } else {
            CN_DIGITS.iter().position(|c| c.to_string() == right).map(|i| i as i64)?
        };
        return Some(tens * 10 + ones);
    }
    let mut total = 0i64;
    for ch in t.chars() {
        let v = match ch {
            '零' => 0,
            '一' => 1,
            '二' | '两' => 2,
            '三' => 3,
            '四' => 4,
            '五' => 5,
            '六' => 6,
            '七' => 7,
            '八' => 8,
            '九' => 9,
            _ => return None,
        };
        total = total * 10 + v;
    }
    Some(total)
}

fn cut(text: &str, start: usize, end: usize) -> String {
    format!("{} {}", &text[..start], &text[end..]).trim().to_string()
}

fn weekday_index(ch: &str) -> Option<u32> {
    match ch {
        "一" => Some(0),
        "二" => Some(1),
        "三" => Some(2),
        "四" => Some(3),
        "五" => Some(4),
        "六" => Some(5),
        "日" | "天" => Some(6),
        _ => None,
    }
}

fn human_date(d: NaiveDate, today: NaiveDate) -> String {
    let diff = (d - today).num_days();
    match diff {
        0 => "今天".into(),
        1 => "明天".into(),
        2 => "后天".into(),
        3 => "大后天".into(),
        _ => {
            if d.year() == today.year() {
                format!("{}月{}日", d.month(), d.day())
            } else {
                format!("{}年{}月{}日", d.year(), d.month(), d.day())
            }
        }
    }
}

/// 返回 (HH:MM, 时段词, 剩余文本)
fn extract_time(text: &str) -> (Option<String>, Option<String>, String) {
    let Some(cap) = re_time().captures(text) else {
        return (None, None, text.to_string());
    };
    let Some(hour) = cn_number(&cap["hour"]) else {
        return (None, None, text.to_string());
    };
    let mut minute = cap
        .name("minute")
        .and_then(|m| cn_number(m.as_str()))
        .unwrap_or(0);
    if cap.name("half").is_some() {
        minute = 30;
    } else if cap.name("quarter").map(|m| m.as_str()) == Some("一刻") {
        minute = 15;
    } else if cap.name("quarter").map(|m| m.as_str()) == Some("三刻") {
        minute = 45;
    }
    let period = cap.name("period").map(|m| m.as_str().to_string());
    let mut h = hour;
    match period.as_deref() {
        Some("下午") | Some("傍晚") => {
            if h < 12 {
                h += 12
            }
        }
        Some("晚上") | Some("夜里") | Some("今晚") | Some("明晚") => {
            if h < 12 {
                h += 12
            }
        }
        Some("中午") => {
            if h <= 2 {
                h += 12
            }
        }
        Some("凌晨") | Some("清晨") => {
            if h == 12 {
                h = 0
            }
        }
        _ => {}
    }
    if !(0..24).contains(&h) || !(0..60).contains(&minute) {
        return (None, None, text.to_string());
    }
    let whole = cap.get(0).unwrap();
    let rest = cut(text, whole.start(), whole.end());
    (Some(format!("{h:02}:{minute:02}")), period, rest)
}

fn extract_date(text: &str, period: Option<&str>, today: NaiveDate) -> (Option<NaiveDate>, String) {
    if let Some(p) = period {
        if p == "今晚" || p == "明早" || p == "明晚" {
            let offset = if p == "今晚" { 0 } else { 1 };
            return (Some(today + Duration::days(offset)), text.to_string());
        }
    }
    for (word, offset) in [
        ("大后天", 3i64),
        ("后天", 2),
        ("明天", 1),
        ("明日", 1),
        ("今天", 0),
        ("今日", 0),
    ] {
        if let Some(idx) = text.find(word) {
            return (
                Some(today + Duration::days(offset)),
                cut(text, idx, idx + word.len()),
            );
        }
    }
    if let Some(cap) = re_weekday().captures(text) {
        let target = weekday_index(&cap["w"]);
        if let Some(target) = target {
            let today_idx = today.weekday().num_days_from_monday();
            let delta = if cap.name("next").is_some() {
                7 - today_idx + target
            } else {
                (target + 7 - today_idx) % 7
            };
            let whole = cap.get(0).unwrap();
            return (
                Some(today + Duration::days(delta as i64)),
                cut(text, whole.start(), whole.end()),
            );
        }
    }
    if let Some(cap) = re_date_full().captures(text) {
        let y: i32 = cap["y"].parse().unwrap_or(0);
        let m: u32 = cap["m"].parse().unwrap_or(0);
        let d: u32 = cap["d"].parse().unwrap_or(0);
        if let Some(v) = NaiveDate::from_ymd_opt(y, m, d) {
            let whole = cap.get(0).unwrap();
            return (Some(v), cut(text, whole.start(), whole.end()));
        }
    }
    if let Some(cap) = re_date_md().captures(text) {
        let m: u32 = cap["m"].parse().unwrap_or(0);
        let d: u32 = cap["d"].parse().unwrap_or(0);
        if let Some(v) = NaiveDate::from_ymd_opt(today.year(), m, d) {
            let v = if v < today {
                NaiveDate::from_ymd_opt(today.year() + 1, m, d).unwrap_or(v)
            } else {
                v
            };
            let whole = cap.get(0).unwrap();
            return (Some(v), cut(text, whole.start(), whole.end()));
        }
    }
    (None, text.to_string())
}

/// 返回 (规则, 星期索引, 剩余文本)
fn extract_repeat(text: &str) -> (Option<String>, Option<u32>, String) {
    let Some(cap) = re_repeat().captures(text) else {
        return (None, None, text.to_string());
    };
    let unit = &cap["unit"];
    let num = cap.name("num").and_then(|m| cn_number(m.as_str()));
    let dom = cap.name("dom").and_then(|m| cn_number(m.as_str()));
    let weekday = cap.name("wd").and_then(|m| weekday_index(m.as_str()));

    let mut rule = if unit == "月" {
        match dom {
            Some(d) => format!("monthly:{}", d.clamp(1, 31)),
            None => "monthly".to_string(),
        }
    } else if unit == "分钟" || unit == "分" {
        format!("interval:{}:min", num.unwrap_or(1).max(1))
    } else if unit == "小时" || unit == "钟头" {
        format!("interval:{}:hour", num.unwrap_or(1).max(1))
    } else if unit == "周" || unit == "星期" || unit == "礼拜" {
        let value = num.unwrap_or(1).max(1);
        if value == 1 {
            "weekly".to_string()
        } else {
            format!("interval:{value}:week")
        }
    } else {
        let value = num.unwrap_or(1).max(1);
        if value == 1 {
            "daily".to_string()
        } else {
            format!("interval:{value}:day")
        }
    };
    if let Some(w) = weekday {
        if rule == "weekly" {
            rule = format!("weekly:{w}");
        }
    }
    let whole = cap.get(0).unwrap();
    (Some(rule), weekday, cut(text, whole.start(), whole.end()))
}

/// 返回 (日期, 时间, 剩余文本, 标签)
fn extract_relative(
    text: &str,
    now: NaiveDateTime,
) -> (Option<NaiveDate>, Option<String>, String, String) {
    let Some(cap) = re_relative().captures(text) else {
        return (None, None, text.to_string(), String::new());
    };
    let unit = &cap["unit"];
    let seconds_per_unit: i64 = match unit {
        "秒钟" | "秒" => 1,
        "分钟" | "分" => 60,
        "小时" | "钟头" => 3600,
        "星期" | "礼拜" | "周" => 604800,
        "天" | "日" => 86400,
        _ => 0,
    };
    if seconds_per_unit == 0 {
        return (None, None, text.to_string(), String::new());
    }
    let num_text = &cap["num"];
    let value: f64 = if num_text == "半" {
        0.5
    } else {
        cn_number(num_text).unwrap_or(0) as f64
    };
    if value <= 0.0 {
        return (None, None, text.to_string(), String::new());
    }
    let minutes = ((value * seconds_per_unit as f64) / 60.0).round().max(1.0) as i64;
    let target = now + Duration::minutes(minutes);
    let label = if num_text == "半" {
        format!("半{unit}后")
    } else if num_text.chars().all(|c| c.is_ascii_digit()) {
        format!("{num_text} {unit}后")
    } else {
        format!("{num_text}{unit}后")
    };
    let whole = cap.get(0).unwrap();
    (
        Some(target.date()),
        Some(format!("{:02}:{:02}", target.hour(), target.minute())),
        cut(text, whole.start(), whole.end()),
        label,
    )
}

/// 主入口。
pub fn parse(text: &str, now: NaiveDateTime) -> Parsed {
    let raw = text.trim().to_string();
    let today = now.date();
    let mut out = Parsed {
        title: raw.clone(),
        ..Default::default()
    };
    if raw.is_empty() {
        return out;
    }
    let mut working = raw.clone();

    // 1. 优先级
    if let Some(cap) = re_priority().captures(&working) {
        out.priority = cap[1].len() as i64;
        let whole = cap.get(0).unwrap();
        working = cut(&working, whole.start(), whole.end());
    }

    // 2. 循环（先剥掉，免得「每周三」被日期规则抢走）
    let (repeat_rule, repeat_weekday, rest) = extract_repeat(&working);
    working = rest;
    out.repeat_label = repeat_rule.as_deref().map(repeat_label).unwrap_or_default();

    // 3. 相对时间优先
    let (rel_date, rel_time, rest, rel_label) = extract_relative(&working, now);
    working = rest;
    let mut due_date = rel_date;
    let mut due_time = rel_time;
    let mut relative = rel_label;

    if due_date.is_none() {
        // 4. 时间 → 日期
        let (t, period, rest) = extract_time(&working);
        working = rest;
        due_time = t;
        let (d, rest) = extract_date(&working, period.as_deref(), today);
        working = rest;
        due_date = d;
        if due_time.is_none() {
            relative.clear();
        }
    }

    // 5. 「每周三」用星期定位第一次
    if let Some(wd) = repeat_weekday {
        if due_date.is_none() {
            let today_idx = today.weekday().num_days_from_monday();
            let mut delta = (wd + 7 - today_idx) % 7;
            if delta == 0 {
                if let Some(t) = &due_time {
                    let parts: Vec<i64> = t.split(':').filter_map(|x| x.parse().ok()).collect();
                    if parts.len() == 2 {
                        let (h, m) = (parts[0], parts[1]);
                        if (h, m) <= (now.hour() as i64, now.minute() as i64) {
                            delta = 7;
                        }
                    }
                }
            }
            due_date = Some(today + Duration::days(delta as i64));
        }
    }

    // 6. 循环任务至少要有日期
    if repeat_rule.is_some() && due_date.is_none() {
        due_date = Some(repeat::anchor(repeat_rule.as_deref().unwrap_or(""), today));
    }

    // 7. 只写了时间：没过就今天，过了就明天
    if due_time.is_some() && due_date.is_none() {
        let t = due_time.as_ref().unwrap();
        let parts: Vec<i64> = t.split(':').filter_map(|x| x.parse().ok()).collect();
        if parts.len() == 2 {
            let target_today = (parts[0], parts[1]) > (now.hour() as i64, now.minute() as i64);
            due_date = Some(if target_today { today } else { today + Duration::days(1) });
        } else {
            due_date = Some(today);
        }
    }

    // 8. 循环任务第一次已经过了，顺延到下一次
    if let (Some(rule), Some(date), Some(t)) = (&repeat_rule, due_date, &due_time) {
        if let Ok(time) = chrono::NaiveTime::parse_from_str(t, "%H:%M") {
            if date.and_time(time) <= now {
                let mut next = repeat::next_date(rule, date);
                let mut guard = 0;
                while next.and_time(time) <= now && guard < 400 {
                    next = repeat::next_date(rule, next);
                    guard += 1;
                }
                due_date = Some(next);
            }
        }
    }

    out.due_date = due_date.map(|d| d.format("%Y-%m-%d").to_string());
    out.due_time = due_time;
    out.title = working
        .trim_matches(|c: char| c.is_whitespace() || "，,、;；:：-".contains(c))
        .to_string();
    if out.title.is_empty() {
        out.title = raw.clone();
    }
    let mut parts: Vec<String> = Vec::new();
    if !relative.is_empty() {
        parts.push(relative.clone());
    }
    if let Some(d) = due_date {
        parts.push(human_date(d, today));
    }
    if let Some(t) = &out.due_time {
        parts.push(t.clone());
    }
    out.matched = if relative.is_empty() {
        parts.join(" ")
    } else {
        parts.join(" · ")
    };
    out.summary = [out.matched.clone(), out.repeat_label.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    out.repeat_rule = repeat_rule;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn cn_numbers() {
        assert_eq!(cn_number("十"), Some(10));
        assert_eq!(cn_number("十一"), Some(11));
        assert_eq!(cn_number("二十三"), Some(23));
        assert_eq!(cn_number("两"), Some(2));
        assert_eq!(cn_number("30"), Some(30));
    }

    #[test]
    fn repeat_minutes_and_hours() {
        let p = parse("每 30 分钟 喝水", at("2026-12-03 09:00"));
        assert_eq!(p.repeat_rule.as_deref(), Some("interval:30:min"));
        assert_eq!(p.title, "喝水");
        assert_eq!(p.repeat_label, "每 30 分钟");

        let p = parse("每隔2小时 拉伸", at("2026-12-03 09:00"));
        assert_eq!(p.repeat_rule.as_deref(), Some("interval:2:hour"));
        assert_eq!(p.title, "拉伸");

        let p = parse("每小时 起身", at("2026-12-03 09:00"));
        assert_eq!(p.repeat_rule.as_deref(), Some("interval:1:hour"));
    }

    #[test]
    fn simple_time_today() {
        let p = parse("十点开会", at("2026-12-03 09:00"));
        assert_eq!(p.title, "开会");
        assert_eq!(p.due_time.as_deref(), Some("10:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-03"));
    }

    #[test]
    fn afternoon_and_priority() {
        let p = parse("下午三点 评审 !!", at("2026-12-03 09:00"));
        assert_eq!(p.title, "评审");
        assert_eq!(p.due_time.as_deref(), Some("15:00"));
        assert_eq!(p.priority, 2);
    }

    #[test]
    fn tomorrow_evening() {
        let p = parse("明天晚上8点 聚餐", at("2026-12-03 09:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(p.due_time.as_deref(), Some("20:00"));
        assert_eq!(p.title, "聚餐");
    }

    #[test]
    fn weekday() {
        // 2026-12-03 周四，周五 = 12-04
        let p = parse("周五 15:00 交周报", at("2026-12-03 09:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-04"));
    }

    #[test]
    fn detail_schedule_phrases_keep_explicit_fields_only() {
        let p = parse("明天8点", at("2026-12-03 09:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(p.due_time.as_deref(), Some("08:00"));

        // 只写了日期时不补默认钟点，详情页据此保留任务原时间
        let p = parse("后天", at("2026-12-03 09:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-05"));
        assert_eq!(p.due_time, None);

        // 2026-12-03 周四，「下周一」= 12-07
        let p = parse("下周一 14:00", at("2026-12-03 09:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-07"));
        assert_eq!(p.due_time.as_deref(), Some("14:00"));
    }

    #[test]
    fn repeat_weekly() {
        let p = parse("每周一 十点 站会", at("2026-12-03 09:00"));
        assert_eq!(p.repeat_rule.as_deref(), Some("weekly:0"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-07"));
        assert_eq!(p.due_time.as_deref(), Some("10:00"));
    }

    #[test]
    fn relative() {
        let p = parse("1小时后 回电话", at("2026-12-03 13:40"));
        assert_eq!(p.due_time.as_deref(), Some("14:40"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(p.title, "回电话");
    }

    #[test]
    fn past_time_rolls_to_tomorrow() {
        let p = parse("9点 晨会", at("2026-12-03 13:40"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-04"));
    }

    #[test]
    fn full_date() {
        let p = parse("2026-12-05 15:00 周复盘", at("2026-12-03 09:00"));
        assert_eq!(p.due_date.as_deref(), Some("2026-12-05"));
        assert_eq!(p.title, "周复盘");
    }

    #[test]
    fn empty_stays_empty() {
        let p = parse("   ", at("2026-12-03 09:00"));
        assert_eq!(p.title, "");
        assert!(p.due_date.is_none());
        let d = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        assert_eq!(d.format("%Y-%m-%d").to_string(), "2026-12-03");
    }
}
