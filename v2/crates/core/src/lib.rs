//! 轻待办内核。不依赖 Tauri，也不依赖任何 UI。
//!
//! 约定：Rust 是唯一真相源。前端只发意图（加一条、改时间、稍后），
//! 不自己算日期、不自己算提醒时间。

pub mod db;
pub mod model;
pub mod parser;
pub mod repeat;

pub use model::{Bootstrap, Parsed, Settings, Task, TaskList, TaskPatch};
