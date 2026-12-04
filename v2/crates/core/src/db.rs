//! SQLite 数据层。表结构与 v1 完全一致，可以直接打开旧的 `data/todo.db`。

use crate::model::{Bootstrap, Parsed, Settings, Task, TaskList, TaskPatch};
use crate::parser;
use crate::repeat;
use chrono::{Duration, Local, NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::{params, Connection, OptionalExtension, Row};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS lists (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    color       TEXT NOT NULL DEFAULT '#3A6FF7',
    sort_order  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tasks (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    list_id       INTEGER,
    title         TEXT NOT NULL,
    notes         TEXT NOT NULL DEFAULT '',
    due_date      TEXT,
    due_time      TEXT,
    remind_offset INTEGER,
    remind_at     TEXT,
    reminded      INTEGER NOT NULL DEFAULT 0,
    nag_at        TEXT,
    priority      INTEGER NOT NULL DEFAULT 0,
    completed     INTEGER NOT NULL DEFAULT 0,
    completed_at  TEXT,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    defer_count   INTEGER NOT NULL DEFAULT 0,
    orig_due_date TEXT,
    repeat_rule   TEXT,
    repeat_done_count   INTEGER NOT NULL DEFAULT 0,
    repeat_last_done_at TEXT,
    repeat_next_id INTEGER,
    deleted_at    TEXT,
    snooze_until  TEXT,
    FOREIGN KEY (list_id) REFERENCES lists (id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_tasks_due    ON tasks (completed, due_date);
CREATE INDEX IF NOT EXISTS idx_tasks_remind ON tasks (reminded, remind_at);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

pub fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

pub fn fmt_dt(dt: NaiveDateTime) -> String {
    dt.format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn parse_dt(s: &str) -> Option<NaiveDateTime> {
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"] {
        if let Ok(v) = NaiveDateTime::parse_from_str(s, fmt) {
            return Some(v);
        }
        if fmt == "%Y-%m-%d" {
            if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
                return d.and_hms_opt(0, 0, 0);
            }
        }
    }
    None
}

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    init(&conn)?;
    Ok(conn)
}

pub fn init(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)?;
    ensure_task_columns(conn)?;
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM lists", [], |r| r.get(0))?;
    if n == 0 {
        conn.execute(
            "INSERT INTO lists (name, color, sort_order, created_at) VALUES (?1, ?2, 0, ?3)",
            params!["收集箱", "#6B7D7C", fmt_dt(now())],
        )?;
    }
    let _ = conn.pragma_update(None, "user_version", 2);
    Ok(())
}

/// v1 早期版本的库可能没有后加的列；先补列，后面的 SELECT 才不会整库读不出来。
fn ensure_task_columns(conn: &Connection) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare("PRAGMA table_info(tasks)")?;
    let columns: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let has = |name: &str| columns.iter().any(|c| c == name);

    if !has("nag_at") {
        conn.execute("ALTER TABLE tasks ADD COLUMN nag_at TEXT", [])?;
    }
    if !has("repeat_rule") {
        conn.execute("ALTER TABLE tasks ADD COLUMN repeat_rule TEXT", [])?;
    }
    if !has("defer_count") {
        conn.execute(
            "ALTER TABLE tasks ADD COLUMN defer_count INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }
    if !has("orig_due_date") {
        conn.execute("ALTER TABLE tasks ADD COLUMN orig_due_date TEXT", [])?;
    }
    let mut added_stats = false;
    if !has("repeat_done_count") {
        conn.execute(
            "ALTER TABLE tasks ADD COLUMN repeat_done_count INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
        added_stats = true;
    }
    if !has("repeat_last_done_at") {
        conn.execute(
            "ALTER TABLE tasks ADD COLUMN repeat_last_done_at TEXT",
            [],
        )?;
        added_stats = true;
    }
    if !has("repeat_next_id") {
        conn.execute("ALTER TABLE tasks ADD COLUMN repeat_next_id INTEGER", [])?;
    }
    if !has("deleted_at") {
        conn.execute("ALTER TABLE tasks ADD COLUMN deleted_at TEXT", [])?;
    }
    if !has("snooze_until") {
        conn.execute("ALTER TABLE tasks ADD COLUMN snooze_until TEXT", [])?;
    }
    if added_stats {
        // 老库第一次升级：按标题 + 清单把已完成的历史循环任务汇总到当前任务上。
        conn.execute_batch(
            r#"
            UPDATE tasks SET
                repeat_done_count = (
                    SELECT COUNT(*) FROM tasks c
                     WHERE c.completed = 1
                       AND c.repeat_rule IS NOT NULL
                       AND c.title = tasks.title
                       AND COALESCE(c.list_id, -1) = COALESCE(tasks.list_id, -1)
                ),
                repeat_last_done_at = (
                    SELECT MAX(c.completed_at) FROM tasks c
                     WHERE c.completed = 1
                       AND c.repeat_rule IS NOT NULL
                       AND c.title = tasks.title
                       AND COALESCE(c.list_id, -1) = COALESCE(tasks.list_id, -1)
                )
             WHERE tasks.repeat_rule IS NOT NULL;
            "#,
        )?;
    }
    Ok(())
}

fn row_to_task(row: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        list_id: row.get(1)?,
        list_name: row.get(2)?,
        title: row.get(3)?,
        notes: row.get(4)?,
        due_date: row.get(5)?,
        due_time: row.get(6)?,
        remind_offset: row.get(7)?,
        remind_at: row.get(8)?,
        reminded: row.get::<_, i64>(9)? != 0,
        nag_at: row.get(10)?,
        priority: row.get(11)?,
        completed: row.get::<_, i64>(12)? != 0,
        completed_at: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
        defer_count: row.get(16)?,
        orig_due_date: row.get(17)?,
        repeat_rule: row.get(18)?,
        repeat_done_count: row.get(19)?,
        repeat_last_done_at: row.get(20)?,
        snooze_until: row.get(21)?,
    })
}

const TASK_SELECT: &str = "SELECT t.id, t.list_id, COALESCE(l.name, '收集箱'), t.title, t.notes,
        t.due_date, t.due_time, t.remind_offset, t.remind_at, t.reminded, t.nag_at,
        t.priority, t.completed, t.completed_at, t.created_at, t.updated_at,
        t.defer_count, t.orig_due_date, t.repeat_rule,
        t.repeat_done_count, t.repeat_last_done_at, t.snooze_until
   FROM tasks t LEFT JOIN lists l ON l.id = t.list_id";

pub fn lists(conn: &Connection) -> rusqlite::Result<Vec<TaskList>> {
    let mut stmt = conn.prepare("SELECT id, name, color, sort_order FROM lists ORDER BY sort_order, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(TaskList {
            id: r.get(0)?,
            name: r.get(1)?,
            color: r.get(2)?,
            sort_order: r.get(3)?,
        })
    })?;
    rows.collect()
}

/// 新建清单，排到现有清单最后。
pub fn create_list(conn: &Connection, name: &str, color: &str) -> rusqlite::Result<i64> {
    let sort_order: i64 = conn.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM lists",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO lists (name, color, sort_order, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![name.trim(), color, sort_order, fmt_dt(now())],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 改名 / 改色。清单 id 不存在时静默返回，和 update_task 的语义一致。
pub fn update_list(conn: &Connection, id: i64, name: &str, color: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE lists SET name = ?1, color = ?2 WHERE id = ?3",
        params![name.trim(), color, id],
    )?;
    Ok(())
}

/// 删除清单：任务先回收到第一个其它清单，保证至少留一个清单。
pub fn delete_list(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM lists", [], |r| r.get(0))?;
    if total <= 1 {
        return Ok(());
    }
    let fallback: Option<i64> = conn
        .query_row(
            "SELECT id FROM lists WHERE id <> ?1 ORDER BY sort_order, id LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(fallback) = fallback else { return Ok(()) };
    conn.execute(
        "UPDATE tasks SET list_id = ?1 WHERE list_id = ?2",
        params![fallback, id],
    )?;
    conn.execute("DELETE FROM lists WHERE id = ?1", [id])?;
    Ok(())
}

pub fn tasks(conn: &Connection) -> rusqlite::Result<Vec<Task>> {
    let mut stmt = conn.prepare(&format!(
        "{TASK_SELECT} WHERE t.deleted_at IS NULL
         ORDER BY t.completed,
                  CASE WHEN t.completed = 0 AND t.snooze_until IS NOT NULL
                       THEN substr(t.snooze_until, 1, 10)
                       ELSE COALESCE(t.due_date, '9999')
                  END,
                  CASE WHEN t.completed = 0 AND t.snooze_until IS NOT NULL
                       THEN substr(t.snooze_until, 12, 5)
                       ELSE COALESCE(t.due_time, '99:99')
                  END,
                  t.priority DESC, t.id"
    ))?;
    let rows = stmt.query_map([], |r| row_to_task(r))?;
    rows.collect()
}

pub fn get_task(conn: &Connection, id: i64) -> rusqlite::Result<Option<Task>> {
    let mut stmt = conn.prepare(&format!(
        "{TASK_SELECT} WHERE t.id = ?1 AND t.deleted_at IS NULL"
    ))?;
    stmt.query_row([id], |r| row_to_task(r)).optional()
}

pub fn get_settings(conn: &Connection) -> Settings {
    let mut s = Settings::default();
    let mut stmt = match conn.prepare("SELECT key, value FROM settings") {
        Ok(v) => v,
        Err(_) => return s,
    };
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
    if let Ok(rows) = rows {
        for row in rows.flatten() {
            let (k, v) = row;
            match k.as_str() {
                "nag_on" => s.nag_on = v == "1" || v == "true",
                "nag_every" => s.nag_every = v.parse().unwrap_or(s.nag_every),
                "snooze_set" => {
                    if let Ok(list) = serde_json::from_str::<Vec<i64>>(&v) {
                        if !list.is_empty() {
                            s.snooze_set = list
                        }
                    } else if let Ok(list) = v
                        .split(',')
                        .map(|x| x.trim().parse::<i64>())
                        .collect::<Result<Vec<_>, _>>()
                    {
                        if !list.is_empty() {
                            s.snooze_set = list
                        }
                    }
                }
                "default_remind" => s.default_remind = v.parse().unwrap_or(s.default_remind),
                "default_clock" => {
                    if v.len() == 5 {
                        s.default_clock = v
                    }
                }
                "morning_clock" => {
                    if v.len() == 5 {
                        s.morning_clock = v
                    }
                }
                "accent" => {
                    if matches!(v.as_str(), "teal" | "indigo" | "ink" | "white") {
                        s.accent = v
                    }
                }
                "start_view" => {
                    if matches!(v.as_str(), "all" | "today") {
                        s.start_view = v
                    }
                }
                _ => {}
            }
        }
    }
    s
}

pub fn save_settings(conn: &Connection, s: &Settings) -> rusqlite::Result<()> {
    let items = [
        ("nag_on", if s.nag_on { "1".to_string() } else { "0".to_string() }),
        ("nag_every", s.nag_every.to_string()),
        ("snooze_set", serde_json::to_string(&s.snooze_set).unwrap_or_else(|_| "[10,30,60]".into())),
        ("default_remind", s.default_remind.to_string()),
        ("default_clock", s.default_clock.clone()),
        ("morning_clock", s.morning_clock.clone()),
        ("accent", s.accent.clone()),
        ("start_view", s.start_view.clone()),
    ];
    for (k, v) in items {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )?;
    }
    Ok(())
}

pub fn compute_remind_at(
    due_date: Option<&str>,
    due_time: Option<&str>,
    offset: Option<i64>,
    default_clock: &str,
) -> Option<String> {
    let d = due_date?;
    let off = offset?;
    let t = due_time.unwrap_or(default_clock);
    let dt = NaiveDateTime::new(
        NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?,
        NaiveTime::parse_from_str(t, "%H:%M").ok()?,
    );
    Some(fmt_dt(dt - Duration::minutes(off)))
}

pub fn bootstrap(conn: &Connection, db_path: &str) -> rusqlite::Result<Bootstrap> {
    Ok(Bootstrap {
        tasks: tasks(conn)?,
        lists: lists(conn)?,
        settings: get_settings(conn),
        db_path: db_path.to_string(),
    })
}

fn default_list_id(conn: &Connection) -> Option<i64> {
    conn.query_row("SELECT id FROM lists ORDER BY sort_order, id LIMIT 1", [], |r| r.get(0))
        .optional()
        .ok()
        .flatten()
}

/// 没写钟点的任务补上设置里的默认钟点（`default_clock`，默认 14:00）。
/// 没写日期按今天算；今天这个钟点已经过了就顺延到明天。
/// 明确写了别的日期就落在那天（哪怕已经过去），不再顺延。
/// 返回是否套用了默认钟点。
pub fn apply_default_clock(p: &mut Parsed, now: NaiveDateTime, default_clock: &str) -> bool {
    if p.due_time.is_some() {
        return false;
    }
    let clock = NaiveTime::parse_from_str(default_clock, "%H:%M")
        .unwrap_or_else(|_| NaiveTime::from_hms_opt(14, 0, 0).unwrap());
    let today = now.date();
    let date = p
        .due_date
        .as_deref()
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .unwrap_or(today);
    let date = if date == today && NaiveDateTime::new(date, clock) < now {
        today + Duration::days(1)
    } else {
        date
    };
    p.due_date = Some(date.format("%Y-%m-%d").to_string());
    p.due_time = Some(clock.format("%H:%M").to_string());
    p.defaulted = true;
    true
}

/// 分钟/小时级循环没写时间时，第一次落在「现在 + 一个间隔」，不套默认钟点；
/// 其它情况照旧补默认钟点。
fn settle_timing(p: &mut Parsed, now: NaiveDateTime, default_clock: &str) {
    if let Some(step) = p.repeat_rule.as_deref().and_then(repeat::subday_minutes) {
        if p.due_time.is_none() {
            let at = now + Duration::minutes(step);
            p.due_date = Some(at.format("%Y-%m-%d").to_string());
            p.due_time = Some(at.format("%H:%M").to_string());
            p.defaulted = false;
            return;
        }
    }
    apply_default_clock(p, now, default_clock);
}

/// 补默认钟点的任务走默认提前量；但如果从现在算提醒已经到点/过点（刚建就会弹），改成到点提醒。
fn clock_offset(settings: &Settings, date: Option<&str>, time: Option<&str>, defaulted: bool, now: NaiveDateTime) -> Option<i64> {
    let _ = time?;
    // 设置里选了「不提醒」：新任务默认不带提醒
    if settings.default_remind < 0 {
        return None;
    }
    if !defaulted {
        return Some(settings.default_remind);
    }
    let lead = settings.default_remind.max(0);
    let at = compute_remind_at(date, time, Some(lead), &settings.default_clock);
    let past = at.as_deref().and_then(parse_dt).map(|a| a <= now).unwrap_or(true);
    Some(if past { 0 } else { lead })
}

/// 输入框下方的 chip 预览：和真正落库走同一套默认钟点规则。
pub fn preview_parse(conn: &Connection, text: &str, now: NaiveDateTime) -> Parsed {
    let settings = get_settings(conn);
    let mut p = parser::parse(text, now);
    settle_timing(&mut p, now, &settings.default_clock);
    p
}

/// 「今天」还剩几件没完成：已逾期 + 今天 + 没排日期的（与前端 counts.today 一致），托盘角标用。
pub fn today_open_count(conn: &Connection, today: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM tasks
          WHERE completed = 0 AND deleted_at IS NULL
            AND (COALESCE(substr(snooze_until, 1, 10), due_date) IS NULL
                 OR COALESCE(substr(snooze_until, 1, 10), due_date) <= ?1)",
        [today],
        |r| r.get(0),
    )
}

/// 用一句话创建任务，返回新任务 id
pub fn create_task(conn: &Connection, text: &str, now: NaiveDateTime) -> rusqlite::Result<i64> {
    create_task_with_timing(conn, text, None, None, now)
}

/// 手动指定的日期/时间优先于文字解析结果。
/// 传 `None` 表示这一项仍按文字来；日期必须是 `YYYY-MM-DD`，时间必须是 `HH:mm`。
pub fn create_task_with_timing(
    conn: &Connection,
    text: &str,
    manual_date: Option<&str>,
    manual_time: Option<&str>,
    now: NaiveDateTime,
) -> rusqlite::Result<i64> {
    create_task_with_timing_in_list(conn, text, manual_date, manual_time, None, now)
}

/// 和上面一样，但允许指定清单；清单不存在时落回默认清单。
pub fn create_task_with_timing_in_list(
    conn: &Connection,
    text: &str,
    manual_date: Option<&str>,
    manual_time: Option<&str>,
    list_id: Option<i64>,
    now: NaiveDateTime,
) -> rusqlite::Result<i64> {
    let settings = get_settings(conn);
    let mut parsed = parser::parse(text, now);
    settle_timing(&mut parsed, now, &settings.default_clock);

    let mut manual = false;
    if let Some(date) = manual_date {
        if NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok() {
            parsed.due_date = Some(date.to_string());
            manual = true;
        }
    }
    if let Some(time) = manual_time {
        if NaiveTime::parse_from_str(time, "%H:%M").is_ok() {
            parsed.due_time = Some(time.to_string());
            manual = true;
        }
    }
    if manual {
        // 手动挑的时间不再算「默认钟点」，提醒按设置里的默认提前量走
        parsed.defaulted = false;
    }

    let title = if parsed.title.trim().is_empty() {
        text.trim().to_string()
    } else {
        parsed.title.clone()
    };
    // 分钟/小时级循环到点就提醒，不套提前量（否则「每 15 分钟」会一直提前响）；
    // 但设置里选了「不提醒」时，子日循环也不应该带提醒。
    let subday = parsed.repeat_rule.as_deref().and_then(repeat::subday_minutes).is_some();
    let offset = if settings.default_remind < 0 {
        None
    } else if subday {
        Some(0)
    } else {
        clock_offset(
            &settings,
            parsed.due_date.as_deref(),
            parsed.due_time.as_deref(),
            parsed.defaulted,
            now,
        )
    };
    let remind_at = compute_remind_at(
        parsed.due_date.as_deref(),
        parsed.due_time.as_deref(),
        offset,
        &settings.default_clock,
    );
    let ts = fmt_dt(now);
    // 只接受真实存在的清单；否则落默认清单。
    let target_list = list_id
        .filter(|id| {
            conn.query_row("SELECT 1 FROM lists WHERE id = ?1", [id], |_| Ok(()))
                .optional()
                .ok()
                .flatten()
                .is_some()
        })
        .or_else(|| default_list_id(conn));
    conn.execute(
        "INSERT INTO tasks (list_id, title, notes, due_date, due_time, remind_offset, remind_at,
                            reminded, priority, completed, created_at, updated_at, defer_count, repeat_rule)
         VALUES (?1, ?2, '', ?3, ?4, ?5, ?6, 0, ?7, 0, ?8, ?8, 0, ?9)",
        params![
            target_list,
            title,
            parsed.due_date,
            parsed.due_time,
            offset,
            remind_at,
            parsed.priority,
            ts,
            parsed.repeat_rule
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

fn recompute_for(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    let settings = get_settings(conn);
    if let Some(t) = get_task(conn, id)? {
        // 用户点过“稍后提醒”时，提醒时刻就是 snooze_until；
        // 修改标题/备注这类非时间字段不能把它覆盖回原提醒时间。
        let ra = t.snooze_until.clone().or_else(|| {
            compute_remind_at(
                t.due_date.as_deref(),
                t.due_time.as_deref(),
                t.remind_offset,
                &settings.default_clock,
            )
        });
        conn.execute(
            "UPDATE tasks SET remind_at = ?1, reminded = 0, nag_at = NULL WHERE id = ?2",
            params![ra, id],
        )?;
    }
    Ok(())
}

pub fn update_task(conn: &Connection, patch: &TaskPatch, now: NaiveDateTime) -> rusqlite::Result<()> {
    let Some(t) = get_task(conn, patch.id)? else {
        return Ok(());
    };
    let title = patch.title.clone().unwrap_or(t.title);
    let notes = patch.notes.clone().unwrap_or(t.notes);
    let due_date = match &patch.due_date {
        Some(v) => v.clone(),
        None => t.due_date,
    };
    let due_time = match &patch.due_time {
        Some(v) => v.clone(),
        None => t.due_time,
    };
    let priority = patch.priority.unwrap_or(t.priority);
    let list_id = patch.list_id.or(t.list_id);
    let repeat_rule = match &patch.repeat_rule {
        Some(v) => v.clone(),
        None => t.repeat_rule,
    };
    let remind_offset = match &patch.remind_offset {
        Some(v) => *v,
        None => t.remind_offset,
    };
    let timing_changed = patch.due_date.is_some() || patch.due_time.is_some() || patch.remind_offset.is_some();
    // 改时间或提醒设置时，旧的“稍后提醒”失效；只改标题/备注时保留。
    let snooze_until = if timing_changed {
        None
    } else {
        t.snooze_until.clone()
    };
    let settings = get_settings(conn);
    let remind_at = snooze_until.clone().or_else(|| {
        compute_remind_at(
            due_date.as_deref(),
            due_time.as_deref(),
            remind_offset,
            &settings.default_clock,
        )
    });
    conn.execute(
        "UPDATE tasks SET title = ?1, notes = ?2, due_date = ?3, due_time = ?4, priority = ?5,
                list_id = ?6, repeat_rule = ?7, remind_offset = ?8, remind_at = ?9,
                snooze_until = ?10, reminded = 0, nag_at = NULL, updated_at = ?11
          WHERE id = ?12",
        params![
            title, notes, due_date, due_time, priority, list_id, repeat_rule, remind_offset,
            remind_at, snooze_until, fmt_dt(now), patch.id
        ],
    )?;
    Ok(())
}

/// 软删除：保留行，列表和提醒都看不到；6 秒内可以撤销。
pub fn delete_task(conn: &Connection, id: i64, now: NaiveDateTime) -> rusqlite::Result<()> {
    // 如果删的是某一轮的「下一轮」，先把父任务的链接断开，避免撤销父任务时误删别的记录。
    conn.execute(
        "UPDATE tasks SET repeat_next_id = NULL WHERE repeat_next_id = ?1",
        [id],
    )?;
    conn.execute(
        "UPDATE tasks SET deleted_at = ?1, repeat_next_id = NULL, updated_at = ?1 WHERE id = ?2",
        params![fmt_dt(now), id],
    )?;
    Ok(())
}

pub fn restore_task(conn: &Connection, id: i64, now: NaiveDateTime) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE tasks SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2",
        params![fmt_dt(now), id],
    )?;
    Ok(())
}

/// 勾选/取消。勾选循环任务时会生成下一次；撤销时会回收还没完成的下一轮。
pub fn set_completed(conn: &Connection, id: i64, done: bool, now: NaiveDateTime) -> rusqlite::Result<()> {
    let Some(t) = get_task(conn, id)? else {
        return Ok(());
    };

    if !done {
        // 撤销完成时，如果下一轮已经生成且还没被完成，把它回收掉，
        // 同时把累计次数减回去，保证「完成 → 撤销」不留下重复任务。
        let next_id: Option<i64> = conn
            .query_row(
                "SELECT repeat_next_id FROM tasks WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        if let Some(next_id) = next_id {
            if let Some(next) = get_task(conn, next_id)? {
                if next.completed {
                    return Err(rusqlite::Error::InvalidParameterName(
                        "下一轮已经完成，无法撤销本次完成".into(),
                    ));
                }
                conn.execute(
                    "DELETE FROM tasks WHERE id = ?1 AND completed = 0",
                    [next_id],
                )?;
            }
        }
        let count = if t.repeat_rule.is_some() {
            (t.repeat_done_count - 1).max(0)
        } else {
            t.repeat_done_count
        };
        let last = if count == 0 {
            None
        } else {
            t.repeat_last_done_at.clone()
        };
        conn.execute(
            "UPDATE tasks SET completed = 0, completed_at = NULL, reminded = 0, nag_at = NULL,
                    repeat_done_count = ?1, repeat_last_done_at = ?2, repeat_next_id = NULL,
                    updated_at = ?3 WHERE id = ?4",
            params![count, last, fmt_dt(now), id],
        )?;
        recompute_for(conn, id)?;
        return Ok(());
    }

    if t.completed {
        return Ok(());
    }
    let mut repeat_done_count = t.repeat_done_count;
    let mut repeat_last_done_at = t.repeat_last_done_at.clone();
    if t.repeat_rule.is_some() {
        repeat_done_count += 1;
        repeat_last_done_at = Some(fmt_dt(now));
    }
    conn.execute(
        "UPDATE tasks SET completed = 1, completed_at = ?1, nag_at = NULL, remind_at = NULL,
                repeat_done_count = ?2, repeat_last_done_at = ?3, repeat_next_id = NULL,
                updated_at = ?1 WHERE id = ?4",
        params![fmt_dt(now), repeat_done_count, repeat_last_done_at, id],
    )?;

    if let Some(rule) = t.repeat_rule.clone() {
        let settings = get_settings(conn);
        let done_based = repeat::is_done_based(&rule);
        let next_date: String;
        let mut next_time: Option<String> = t.due_time.clone();

        if let Some(step) = repeat::subday_minutes(&rule) {
            // 分钟/小时级：按「日期 + 时间」整点推进，可能跨天
            let base_dt = if done_based {
                now
            } else {
                let d = t
                    .due_date
                    .as_deref()
                    .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                    .unwrap_or_else(|| now.date());
                let tm = t
                    .due_time
                    .as_deref()
                    .and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok())
                    .unwrap_or_else(|| now.time());
                NaiveDateTime::new(d, tm)
            };
            let mut at = base_dt + Duration::minutes(step);
            if at <= now {
                // 按日程算时可能已经错过很多轮，直接算跳到未来那一轮
                let k = (now - base_dt).num_minutes() / step + 1;
                at = base_dt + Duration::minutes(k * step);
            }
            next_date = at.format("%Y-%m-%d").to_string();
            next_time = Some(at.format("%H:%M").to_string());
        } else {
            // 按日程算：顺着原定日期推进（错过了就一路跳过）；
            // 按完成算：从今天（勾完的这一刻）起用 next_after 找下一次。
            let base = if done_based {
                now.date()
            } else {
                t.due_date
                    .as_deref()
                    .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                    .unwrap_or_else(|| now.date())
            };
            let mut next = if done_based {
                repeat::next_after(&rule, base)
            } else {
                repeat::next_date(&rule, base)
            };
            if let Some(tm) = t
                .due_time
                .as_deref()
                .and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok())
            {
                let mut guard = 0;
                while next.and_time(tm) <= now && guard < 400 {
                    next = if done_based {
                        repeat::next_after(&rule, next)
                    } else {
                        repeat::next_date(&rule, next)
                    };
                    guard += 1;
                }
            }
            next_date = next.format("%Y-%m-%d").to_string();
        }

        let remind_at = compute_remind_at(
            Some(&next_date),
            next_time.as_deref(),
            t.remind_offset,
            &settings.default_clock,
        );
        conn.execute(
            "INSERT INTO tasks (list_id, title, notes, due_date, due_time, remind_offset, remind_at,
                                reminded, priority, completed, created_at, updated_at, defer_count, repeat_rule,
                                repeat_done_count, repeat_last_done_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, 0, ?9, ?9, 0, ?10, ?11, ?12)",
            params![
                t.list_id, t.title, t.notes, next_date, next_time, t.remind_offset, remind_at,
                t.priority, fmt_dt(now), rule, repeat_done_count, repeat_last_done_at
            ],
        )?;
        let next_id = conn.last_insert_rowid();
        conn.execute(
            "UPDATE tasks SET repeat_next_id = ?1 WHERE id = ?2",
            params![next_id, id],
        )?;
    }
    Ok(())
}

/// 稍后 N 分钟：只把当前这一轮的提醒和列表显示时间推后，不改原定截止日期。
/// 这样循环任务完成时仍按原计划生成下一轮，不会被延后时间带跑。
pub fn snooze(conn: &Connection, id: i64, minutes: i64, now: NaiveDateTime) -> rusqlite::Result<()> {
    let Some(t) = get_task(conn, id)? else { return Ok(()) };
    if t.completed {
        return Ok(());
    }
    let at = fmt_dt(now + Duration::minutes(minutes.max(1)));
    conn.execute(
        "UPDATE tasks SET snooze_until = ?1, remind_at = ?1, reminded = 0, nag_at = NULL, updated_at = ?2
          WHERE id = ?3 AND completed = 0",
        params![at, fmt_dt(now), id],
    )?;
    Ok(())
}

/// 提醒里直接改日期/时间：动 due，记一次延期，重新算 remind_at
pub fn reschedule(
    conn: &Connection,
    id: i64,
    date: Option<String>,
    time: Option<String>,
    now: NaiveDateTime,
) -> rusqlite::Result<()> {
    let Some(t) = get_task(conn, id)? else { return Ok(()) };
    let offset = t.remind_offset.or(Some(0));
    let orig = if t.defer_count == 0 {
        t.due_date.clone()
    } else {
        t.orig_due_date.clone()
    };
    let settings = get_settings(conn);
    let remind_at = compute_remind_at(date.as_deref(), time.as_deref(), offset, &settings.default_clock);
    conn.execute(
        "UPDATE tasks SET due_date = ?1, due_time = ?2, remind_offset = ?3, remind_at = ?4,
                snooze_until = NULL, reminded = 0, nag_at = NULL, defer_count = defer_count + 1,
                orig_due_date = ?5, updated_at = ?6
          WHERE id = ?7",
        params![date, time, offset, remind_at, orig, fmt_dt(now), id],
    )?;
    Ok(())
}

/// 扫描该响的提醒：到点的 + 过期反复提醒的
pub fn due_reminders(conn: &Connection, now: NaiveDateTime) -> rusqlite::Result<Vec<Task>> {
    let mut stmt = conn.prepare(&format!(
        "{TASK_SELECT}
         WHERE t.completed = 0 AND t.deleted_at IS NULL AND (
             (t.reminded = 0 AND t.remind_at IS NOT NULL AND t.remind_at <= ?1)
             OR (t.nag_at IS NOT NULL AND t.nag_at <= ?1)
         )
         ORDER BY COALESCE(t.remind_at, t.nag_at)"
    ))?;
    let rows = stmt.query_map([fmt_dt(now)], |r| row_to_task(r))?;
    rows.collect()
}

/// 标记已提醒；若开着「过期反复提醒」，安排下一次
pub fn mark_fired(
    conn: &Connection,
    id: i64,
    now: NaiveDateTime,
    nag_on: bool,
    nag_every: i64,
) -> rusqlite::Result<()> {
    let nag_at: Option<String> = if nag_on {
        Some(fmt_dt(now + Duration::minutes(nag_every.max(1))))
    } else {
        None
    };
    conn.execute(
        "UPDATE tasks SET reminded = 1, nag_at = ?1 WHERE id = ?2",
        params![nag_at, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init(&conn).unwrap();
        conn
    }

    #[test]
    fn upgrades_v1_database_missing_later_columns() {
        let conn = Connection::open_in_memory().unwrap();
        // 模拟 v1 早期的 tasks 表：没有 nag_at / repeat_rule / defer_count / orig_due_date
        conn.execute_batch(
            r#"
            CREATE TABLE lists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                color TEXT NOT NULL DEFAULT '#3A6FF7',
                sort_order INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );
            CREATE TABLE tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                list_id INTEGER,
                title TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                due_date TEXT,
                due_time TEXT,
                remind_offset INTEGER,
                remind_at TEXT,
                reminded INTEGER NOT NULL DEFAULT 0,
                priority INTEGER NOT NULL DEFAULT 0,
                completed INTEGER NOT NULL DEFAULT 0,
                completed_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            INSERT INTO lists (name, color, sort_order, created_at)
                VALUES ('收集箱', '#6B7D7C', 0, '2026-12-01 09:00:00');
            INSERT INTO tasks (list_id, title, created_at, updated_at)
                VALUES (1, '老数据库里的任务', '2026-12-01 09:00:00', '2026-12-01 09:00:00');
            "#,
        )
        .unwrap();

        init(&conn).unwrap();
        let rows = tasks(&conn).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "老数据库里的任务");
        assert_eq!(rows[0].defer_count, 0);
        assert!(rows[0].nag_at.is_none());
        assert!(rows[0].repeat_rule.is_none());
    }

    #[test]
    fn create_parses_and_sets_remind() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "十点开会 !!", now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.title, "开会");
        assert_eq!(t.due_time.as_deref(), Some("10:00"));
        assert_eq!(t.priority, 2);
        // 默认提前 15 分钟
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-03 09:45:00"));
    }

    #[test]
    fn manual_timing_overrides_text() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task_with_timing(
            &conn,
            "明天十点 评审",
            Some("2026-12-20"),
            Some("18:30"),
            now,
        )
        .unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.title, "评审");
        assert_eq!(t.due_date.as_deref(), Some("2026-12-20"));
        assert_eq!(t.due_time.as_deref(), Some("18:30"));
        // 手动选的钟点不再算默认钟点，但仍按默认提前 15 分钟提醒
        assert_eq!(t.remind_offset, Some(15));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-20 18:15:00"));
    }

    #[test]
    fn manual_date_keeps_text_time() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task_with_timing(&conn, "十点开会", Some("2026-12-06"), None, now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-06"));
        assert_eq!(t.due_time.as_deref(), Some("10:00"));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-06 09:45:00"));
    }

    #[test]
    fn no_time_falls_back_to_default_clock_and_rolls_over() {
        let conn = mem();
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();

        // 上午建、没写时间：今天 14:00，按默认提前量提醒
        let id = create_task(&conn, "买牛奶", at("2026-12-03 09:00")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(t.due_time.as_deref(), Some("14:00"));
        assert_eq!(t.remind_offset, Some(15));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-03 13:45:00"));

        // 14:00 前 10 分钟建：提前量会落到此刻之前，改成到点提醒，别刚建就弹
        let id = create_task(&conn, "取快递", at("2026-12-03 13:50")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(t.remind_offset, Some(0));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-03 14:00:00"));

        // 下午建、没写时间：今天的 14:00 已过，顺延到明天
        let id = create_task(&conn, "倒垃圾", at("2026-12-03 15:00")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(t.due_time.as_deref(), Some("14:00"));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-04 13:45:00"));

        // 写了明天但没写时间：就落明天 14:00，不该再顺延
        let id = create_task(&conn, "明天 洗车", at("2026-12-03 15:00")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(t.due_time.as_deref(), Some("14:00"));

        // 写了时间：解析器说了算
        let id = create_task(&conn, "16:30 复盘", at("2026-12-03 15:00")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_time.as_deref(), Some("16:30"));
        assert_eq!(t.remind_offset, Some(15));
    }

    #[test]
    fn subday_repeat_advances_clock_and_crosses_days() {
        let conn = mem();
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();

        // 没写时间：「每 30 分钟」第一次落在现在 + 30 分钟，不套默认 14:00
        let id = create_task(&conn, "每 30 分钟 喝水", at("2026-12-03 15:10")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.title, "喝水");
        assert_eq!(t.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(t.due_time.as_deref(), Some("15:40"));
        assert_eq!(t.remind_offset, Some(0));
        assert_eq!(t.repeat_rule.as_deref(), Some("interval:30:min"));

        // 按日程算：15:41 勾掉 15:40 那轮，下一次 16:10
        set_completed(&conn, id, true, at("2026-12-03 15:41")).unwrap();
        let all = tasks(&conn).unwrap();
        let next = all.iter().find(|x| !x.completed).unwrap();
        assert_eq!(next.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(next.due_time.as_deref(), Some("16:10"));

        // 按完成算：10:05 勾掉，下一次 11:05
        let id = create_task(&conn, "每 1 小时 打卡", at("2026-12-03 09:00")).unwrap();
        update_task(
            &conn,
            &TaskPatch {
                id,
                title: None,
                notes: None,
                due_date: None,
                due_time: None,
                priority: None,
                list_id: None,
                repeat_rule: Some(Some("done:interval:1:hour".into())),
                remind_offset: None,
            },
            at("2026-12-03 09:00"),
        )
        .unwrap();
        set_completed(&conn, id, true, at("2026-12-03 10:05")).unwrap();
        let all = tasks(&conn).unwrap();
        let next = all
            .iter()
            .find(|x| !x.completed && x.title == "打卡")
            .unwrap();
        assert_eq!(next.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(next.due_time.as_deref(), Some("11:05"));

        // 跨天：23:00 建「每 2 小时」，第一次在次日 01:00
        let id = create_task(&conn, "每 2 小时 拉伸", at("2026-12-03 23:00")).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(t.due_time.as_deref(), Some("01:00"));
    }

    #[test]
    fn snooze_overrides_display_without_moving_due() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "十点开会", now).unwrap();
        snooze(&conn, id, 30, now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_time.as_deref(), Some("10:00"));
        assert_eq!(t.snooze_until.as_deref(), Some("2026-12-03 09:30:00"));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-03 09:30:00"));
        assert_eq!(t.defer_count, 0);
    }

    #[test]
    fn changing_due_time_clears_snooze() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "十点开会", now).unwrap();
        snooze(&conn, id, 30, now).unwrap();
        update_task(
            &conn,
            &TaskPatch {
                id,
                due_time: Some(Some("11:00".into())),
                ..Default::default()
            },
            now,
        )
        .unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert!(t.snooze_until.is_none());
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-03 10:45:00"));
    }

    #[test]
    fn editing_title_keeps_current_snooze() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "十点开会", now).unwrap();
        snooze(&conn, id, 30, now).unwrap();
        update_task(
            &conn,
            &TaskPatch {
                id,
                title: Some("十点开会（改标题）".into()),
                ..Default::default()
            },
            now,
        )
        .unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.title, "十点开会（改标题）");
        assert_eq!(t.snooze_until.as_deref(), Some("2026-12-03 09:30:00"));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-03 09:30:00"));
    }

    #[test]
    fn repeat_next_uses_original_plan_after_snooze() {
        let conn = mem();
        let created = NaiveDateTime::parse_from_str("2026-12-03 09:05", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "每天 10:00 站会", created).unwrap();
        let snoozed_at = NaiveDateTime::parse_from_str("2026-12-03 10:05", "%Y-%m-%d %H:%M").unwrap();
        snooze(&conn, id, 30, snoozed_at).unwrap();
        let snoozed = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(snoozed.due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(snoozed.due_time.as_deref(), Some("10:00"));
        assert_eq!(snoozed.snooze_until.as_deref(), Some("2026-12-03 10:35:00"));

        set_completed(
            &conn,
            id,
            true,
            NaiveDateTime::parse_from_str("2026-12-03 10:36", "%Y-%m-%d %H:%M").unwrap(),
        )
        .unwrap();
        let all = tasks(&conn).unwrap();
        let next = all
            .iter()
            .find(|x| !x.completed && x.id != id)
            .unwrap();
        // 下一轮仍按原定 10:00 排，不被 snooze 的 10:35 带跑。
        assert_eq!(next.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(next.due_time.as_deref(), Some("10:00"));
        assert!(next.snooze_until.is_none());
    }

    #[test]
    fn reschedule_counts_defer_and_keeps_orig() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "十点开会", now).unwrap();
        snooze(&conn, id, 10, now).unwrap();
        reschedule(&conn, id, Some("2026-12-04".into()), Some("15:00".into()), now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-04"));
        assert_eq!(t.defer_count, 1);
        assert_eq!(t.orig_due_date.as_deref(), Some("2026-12-03"));
        assert_eq!(t.remind_at.as_deref(), Some("2026-12-04 14:45:00"));
        assert!(t.snooze_until.is_none());
    }

    #[test]
    fn due_reminders_fires_once_then_nags() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "准点 09:30 报数", now).unwrap();
        let later = NaiveDateTime::parse_from_str("2026-12-03 09:31", "%Y-%m-%d %H:%M").unwrap();
        let due = due_reminders(&conn, later).unwrap();
        assert_eq!(due.len(), 1);
        mark_fired(&conn, id, later, true, 30).unwrap();
        // 立刻再扫不会重复
        assert!(due_reminders(&conn, later).unwrap().is_empty());
        // 30 分钟后会再响
        let nag = NaiveDateTime::parse_from_str("2026-12-03 10:02", "%Y-%m-%d %H:%M").unwrap();
        assert_eq!(due_reminders(&conn, nag).unwrap().len(), 1);
    }

    #[test]
    fn settings_roundtrip_accent_and_morning() {
        let conn = mem();
        let mut s = get_settings(&conn);
        s.accent = "ink".into();
        s.morning_clock = "07:30".into();
        s.snooze_set = vec![5, 15, 45];
        s.start_view = "today".into();
        save_settings(&conn, &s).unwrap();
        let back = get_settings(&conn);
        assert_eq!(back.accent, "ink");
        assert_eq!(back.morning_clock, "07:30");
        assert_eq!(back.snooze_set, vec![5, 15, 45]);
        assert_eq!(back.start_view, "today");
    }

    #[test]
    fn done_based_repeat_counts_from_completion() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 08:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "每 3 天 09:00 浇花", now).unwrap();
        // 把规则改成「完成后算」，并把原定日期改到很久以前
        update_task(
            &conn,
            &TaskPatch {
                id,
                title: None,
                notes: None,
                due_date: None,
                due_time: None,
                priority: None,
                list_id: None,
                repeat_rule: Some(Some("done:interval:3:day".into())),
                remind_offset: None,
            },
            now,
        )
        .unwrap();
        conn.execute(
            "UPDATE tasks SET due_date = '2026-11-01' WHERE id = ?1",
            [id],
        )
        .unwrap();

        set_completed(&conn, id, true, now).unwrap();
        let all = tasks(&conn).unwrap();
        let next = all.iter().find(|x| !x.completed).unwrap();
        // 按完成算：12-03 勾完 + 3 天 = 12-06（按日程算会是 12-04）
        assert_eq!(next.due_date.as_deref(), Some("2026-12-06"));
        assert_eq!(next.repeat_rule.as_deref(), Some("done:interval:3:day"));
    }

    #[test]
    fn completing_repeat_spawns_next() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 08:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "每天 09:00 背单词", now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.due_date.as_deref(), Some("2026-12-03"));
        set_completed(&conn, id, true, now).unwrap();
        let all = tasks(&conn).unwrap();
        assert_eq!(all.len(), 2);
        let next = all.iter().find(|x| !x.completed).unwrap();
        assert_eq!(next.due_date.as_deref(), Some("2026-12-04"));
    }

    #[test]
    fn repeat_completion_count_and_last_time_follow_next() {
        let conn = mem();
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "每天 09:00 背单词", at("2026-12-03 08:00")).unwrap();

        set_completed(&conn, id, true, at("2026-12-03 08:30")).unwrap();
        let all = tasks(&conn).unwrap();
        let done = all.iter().find(|x| x.id == id).unwrap();
        assert_eq!(done.repeat_done_count, 1);
        assert_eq!(done.repeat_last_done_at.as_deref(), Some("2026-12-03 08:30:00"));
        let next = all.iter().find(|x| !x.completed).unwrap();
        assert_eq!(next.repeat_done_count, 1);
        assert_eq!(next.repeat_last_done_at.as_deref(), Some("2026-12-03 08:30:00"));

        set_completed(&conn, next.id, true, at("2026-12-04 08:40")).unwrap();
        let all = tasks(&conn).unwrap();
        let done2 = all.iter().find(|x| x.id == next.id).unwrap();
        assert_eq!(done2.repeat_done_count, 2);
        assert_eq!(
            done2.repeat_last_done_at.as_deref(),
            Some("2026-12-04 08:40:00")
        );
        let next2 = all
            .iter()
            .find(|x| !x.completed && x.title == "背单词")
            .unwrap();
        assert_eq!(next2.repeat_done_count, 2);
        assert_eq!(
            next2.repeat_last_done_at.as_deref(),
            Some("2026-12-04 08:40:00")
        );
    }

    #[test]
    fn undoing_repeat_completion_reclaims_spawned_next() {
        let conn = mem();
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "每天 09:00 背单词", at("2026-12-03 08:00")).unwrap();

        set_completed(&conn, id, true, at("2026-12-03 08:30")).unwrap();
        assert_eq!(tasks(&conn).unwrap().len(), 2);
        let next_id: i64 = conn
            .query_row("SELECT repeat_next_id FROM tasks WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert!(get_task(&conn, next_id).unwrap().is_some());

        set_completed(&conn, id, false, at("2026-12-03 08:31")).unwrap();
        let all = tasks(&conn).unwrap();
        assert_eq!(all.len(), 1);
        let original = all.iter().find(|x| x.id == id).unwrap();
        assert!(!original.completed);
        assert_eq!(original.repeat_done_count, 0);
        assert!(original.repeat_last_done_at.is_none());
        let next_id: Option<i64> = conn
            .query_row("SELECT repeat_next_id FROM tasks WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        assert!(next_id.is_none());

        // 再完成一次，仍然只生成一条下一轮，计数从 1 重新开始
        set_completed(&conn, id, true, at("2026-12-03 08:32")).unwrap();
        let all = tasks(&conn).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(
            all.iter().find(|x| x.id == id).unwrap().repeat_done_count,
            1
        );
    }

    #[test]
    fn undoing_repeat_completion_refuses_when_next_is_done() {
        let conn = mem();
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "每天 09:00 背单词", at("2026-12-03 08:00")).unwrap();
        set_completed(&conn, id, true, at("2026-12-03 08:30")).unwrap();
        let next_id: i64 = conn
            .query_row("SELECT repeat_next_id FROM tasks WHERE id = ?1", [id], |r| r.get(0))
            .unwrap();
        set_completed(&conn, next_id, true, at("2026-12-04 08:30")).unwrap();
        assert!(set_completed(&conn, id, false, at("2026-12-04 08:31")).is_err());
    }

    #[test]
    fn list_crud_moves_tasks_to_fallback() {
        let conn = mem();
        let first = lists(&conn).unwrap()[0].id;
        let work = create_list(&conn, "工作", "#123456").unwrap();
        update_list(&conn, work, "工作台", "#654321").unwrap();
        let rows = lists(&conn).unwrap();
        assert!(rows.iter().any(|l| l.id == work && l.name == "工作台" && l.color == "#654321"));

        let id = create_task_with_timing_in_list(
            &conn,
            "写周报",
            None,
            None,
            Some(work),
            NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap(),
        )
        .unwrap();
        assert_eq!(get_task(&conn, id).unwrap().unwrap().list_id, Some(work));

        delete_list(&conn, work).unwrap();
        assert!(!lists(&conn).unwrap().iter().any(|l| l.id == work));
        assert_eq!(get_task(&conn, id).unwrap().unwrap().list_id, Some(first));
    }

    #[test]
    fn soft_delete_hides_task_and_restore_brings_it_back() {
        let conn = mem();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "买牛奶", now).unwrap();
        delete_task(&conn, id, now).unwrap();
        assert!(get_task(&conn, id).unwrap().is_none());
        assert!(tasks(&conn).unwrap().is_empty());
        restore_task(&conn, id, now).unwrap();
        assert!(get_task(&conn, id).unwrap().is_some());
        assert_eq!(tasks(&conn).unwrap().len(), 1);
    }

    #[test]
    fn default_remind_none_creates_task_without_reminder() {
        let conn = mem();
        let mut s = get_settings(&conn);
        s.default_remind = -1;
        save_settings(&conn, &s).unwrap();
        let now = NaiveDateTime::parse_from_str("2026-12-03 09:00", "%Y-%m-%d %H:%M").unwrap();
        let id = create_task(&conn, "十点开会", now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert!(t.remind_offset.is_none());
        assert!(t.remind_at.is_none());

        // 子日循环也不能绕过「不提醒」
        let id = create_task(&conn, "每 30 分钟 喝水", now).unwrap();
        let t = get_task(&conn, id).unwrap().unwrap();
        assert_eq!(t.repeat_rule.as_deref(), Some("interval:30:min"));
        assert!(t.remind_offset.is_none());
        assert!(t.remind_at.is_none());
    }
}
