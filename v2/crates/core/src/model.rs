//! 领域模型。字段与 v1（Python）的 SQLite 表一一对应，方便直接打开旧库。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub list_id: Option<i64>,
    pub list_name: String,
    pub title: String,
    pub notes: String,
    pub due_date: Option<String>,
    pub due_time: Option<String>,
    /// 提前多少分钟提醒；None = 不提醒
    pub remind_offset: Option<i64>,
    pub remind_at: Option<String>,
    pub reminded: bool,
    pub nag_at: Option<String>,
    pub priority: i64,
    pub completed: bool,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub defer_count: i64,
    pub orig_due_date: Option<String>,
    pub repeat_rule: Option<String>,
    /// 这条循环任务累计完成次数（跨每次生成的新任务保留）
    pub repeat_done_count: i64,
    /// 最近一次完成时间
    pub repeat_last_done_at: Option<String>,
    /// 点了“稍后提醒”后的下一次提醒时间。
    /// 只覆盖列表显示和逾期判断，不改原定截止日期，也不影响循环任务的下一轮计算。
    pub snooze_until: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskList {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// 过期没做完，是否隔一段时间再提醒
    pub nag_on: bool,
    pub nag_every: i64,
    /// 提醒卡片上「稍后」的档位（分钟），第一个是主按钮
    pub snooze_set: Vec<i64>,
    /// 新建任务的默认提前量（分钟），0 = 准点
    pub default_remind: i64,
    /// 没写时间的任务按这个钟点排（过了就顺延到明天）
    pub default_clock: String,
    /// 「明天早上」那一档的钟点
    pub morning_clock: String,
    /// 强调色：teal / indigo / ink
    pub accent: String,
    /// 启动时先打开哪个视图：all / today
    pub start_view: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            nag_on: true,
            nag_every: 30,
            snooze_set: vec![10, 30, 60],
            default_remind: 15,
            default_clock: "14:00".into(),
            morning_clock: "08:00".into(),
            accent: "teal".into(),
            start_view: "all".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub tasks: Vec<Task>,
    pub lists: Vec<TaskList>,
    pub settings: Settings,
    pub db_path: String,
}

/// 速记解析结果
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub title: String,
    pub due_date: Option<String>,
    pub due_time: Option<String>,
    pub priority: i64,
    pub repeat_rule: Option<String>,
    pub repeat_label: String,
    /// 「明天 10:00」这类给人看的摘要
    pub summary: String,
    pub matched: String,
    /// 没写钟点，日期/时间是按「默认钟点」补上的（含过点顺延到明天）
    #[serde(default)]
    pub defaulted: bool,
}

/// 编辑任务时前端传回来的补丁（None 表示不改）
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPatch {
    pub id: i64,
    pub title: Option<String>,
    pub notes: Option<String>,
    /// 三重语义：缺省=不改，null=清空，值=改成它
    #[serde(default, deserialize_with = "double_option")]
    pub due_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub due_time: Option<Option<String>>,
    pub priority: Option<i64>,
    pub list_id: Option<i64>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat_rule: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub remind_offset: Option<Option<i64>>,
}

fn double_option<'de, T, D>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(de).map(Some)
}
