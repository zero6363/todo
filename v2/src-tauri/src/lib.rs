use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use qingdaiban_core::db;
use qingdaiban_core::model::{Bootstrap, Parsed, Settings, Task, TaskPatch};
use rusqlite::Connection;
use serde::Serialize;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, UserAttentionType, WebviewUrl, WebviewWindowBuilder};

/// 托盘角标当前显示的数字，避免每 15 秒重画一遍图标
static LAST_BADGE: AtomicI64 = AtomicI64::new(-1);

/// 提醒窗宽（逻辑像素），要和前端 ReminderPanel 的宽度一致
const REMINDER_WIDTH: f64 = 428.0;
/// 距屏幕工作区右下角留多大空
const REMINDER_MARGIN: f64 = 16.0;

/// 托盘快捷添加小窗（逻辑像素），要和前端 QuickAddPanel 的尺寸对得上
const QUICK_WIDTH: f64 = 420.0;
const QUICK_HEIGHT: f64 = 148.0;

/// 开机自启时带这个参数：启动后只留托盘，不弹主窗
const AUTOSTART_ARG: &str = "--autostart";
#[cfg(windows)]
const AUTOSTART_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const AUTOSTART_VALUE: &str = "LightTodo";

fn launched_at_login() -> bool {
    std::env::args().any(|arg| arg == AUTOSTART_ARG)
}

/// 写进 Run 项的命令：带引号的可执行文件路径 + 自启参数
#[cfg(windows)]
fn autostart_command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(err)?;
    Ok(format!("\"{}\" {AUTOSTART_ARG}", exe.display()))
}

#[cfg(windows)]
fn autostart_enabled() -> Result<bool, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey_with_flags(AUTOSTART_KEY, KEY_READ) {
        Ok(key) => match key.get_value::<String, _>(AUTOSTART_VALUE) {
            // 值存在就算开着；如果路径是旧安装留下的，下次保存会重写成当前 exe
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("读取开机自启失败: {e}")),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("读取开机自启失败: {e}")),
    }
}

#[cfg(windows)]
fn write_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(AUTOSTART_KEY)
        .map_err(|e| format!("打开启动项失败: {e}"))?;
    if enabled {
        let command = autostart_command()?;
        key.set_value(AUTOSTART_VALUE, &command)
            .map_err(|e| format!("写入开机自启失败: {e}"))?;
    } else {
        match key.delete_value(AUTOSTART_VALUE) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("取消开机自启失败: {e}")),
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn autostart_enabled() -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(windows))]
fn write_autostart(_enabled: bool) -> Result<(), String> {
    Err("开机自启目前只支持 Windows".into())
}

#[tauri::command]
fn get_autostart() -> Result<bool, String> {
    autostart_enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<(), String> {
    write_autostart(enabled)
}

/// 打开数据目录，方便用户自己拷贝/查看。
#[tauri::command]
fn open_data_dir(state: State<AppState>) -> Result<(), String> {
    let db_path = Path::new(&state.db_path);
    let dir = db_path.parent().ok_or_else(|| "找不到数据目录".to_string())?;
    open_dir(dir)
}

fn open_dir(dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("打开数据目录失败：{e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("打开数据目录失败：{e}"))?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("打开数据目录失败：{e}"))?;
        Ok(())
    }
}

/// 用 SQLite 的 VACUUM INTO 导出一份一致快照，放到数据库同级的 backups 目录。
#[tauri::command]
fn backup_database(state: State<AppState>) -> Result<String, String> {
    let db_path = Path::new(&state.db_path);
    let dir = db_path
        .parent()
        .ok_or_else(|| "找不到数据目录".to_string())?
        .join("backups");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败：{e}"))?;

    let stamp = db::now().format("%Y%m%d-%H%M%S");
    let mut target = dir.join(format!("LightTodo-{stamp}.db"));
    let mut n = 1;
    while target.exists() {
        target = dir.join(format!("LightTodo-{stamp}-{n}.db"));
        n += 1;
    }

    let escaped = target.to_string_lossy().replace('\'', "''");
    let conn = state.db.lock().map_err(|e| format!("数据库正忙：{e}"))?;
    conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
        .map_err(|e| format!("备份失败：{e}"))?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
fn list_backups(state: State<AppState>) -> Result<Vec<BackupInfo>, String> {
    list_backup_files(&state.db_path)
}

#[tauri::command]
fn restore_backup(app: tauri::AppHandle, state: State<AppState>, path: String) -> Result<(), String> {
    let backup = PathBuf::from(&path);
    let dir = backups_dir(&state.db_path);
    let ok = backup.exists()
        && backup
            .canonicalize()
            .ok()
            .zip(dir.canonicalize().ok())
            .map(|(a, b)| a.starts_with(b))
            .unwrap_or(false);
    if !ok {
        return Err("备份文件不在数据目录的 backups 文件夹里".into());
    }
    std::fs::write(restore_marker(&state.db_path), path)
        .map_err(|e| format!("写入恢复标记失败：{e}"))?;
    // 先让当前进程退出，下次启动时在打开数据库前替换文件。
    app.restart();
}

#[tauri::command]
fn export_database(state: State<AppState>) -> Result<String, String> {
    let dir = Path::new(&state.db_path)
        .parent()
        .ok_or_else(|| "找不到数据目录".to_string())?
        .join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建导出目录失败：{e}"))?;
    let stamp = db::now().format("%Y%m%d-%H%M%S");
    let target = dir.join(format!("LightTodo-export-{stamp}.json"));
    let conn = state.db.lock().map_err(|e| format!("数据库正忙：{e}"))?;
    let data = db::bootstrap(&conn, &state.db_path).map_err(err)?;
    let json = serde_json::to_string_pretty(&data).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&target, json).map_err(|e| format!("写导出文件失败：{e}"))?;
    Ok(target.to_string_lossy().to_string())
}

struct AppState {
    db: Mutex<Connection>,
    db_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackupInfo {
    path: String,
    name: String,
    size: u64,
    modified: String,
}

fn backups_dir(db_path: &str) -> PathBuf {
    Path::new(db_path)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("backups")
}

fn vacuum_backup(conn: &Connection, target: &Path) -> rusqlite::Result<()> {
    let escaped = target.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
}

/// 启动时每天留一份自动备份，并按文件名只保留最近 7 份。
fn auto_backup(db_path: &str, conn: &Connection) -> Result<(), String> {
    let dir = backups_dir(db_path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败：{e}"))?;
    let stamp = db::now().format("%Y%m%d").to_string();
    let target = dir.join(format!("LightTodo-auto-{stamp}.db"));
    if !target.exists() {
        vacuum_backup(conn, &target).map_err(|e| format!("自动备份失败：{e}"))?;
    }

    let mut autos: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("读取备份目录失败：{e}"))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("LightTodo-auto-") && s.ends_with(".db"))
                .unwrap_or(false)
        })
        .collect();
    autos.sort();
    while autos.len() > 7 {
        if let Some(old) = autos.first().cloned() {
            let _ = std::fs::remove_file(old);
            autos.remove(0);
        } else {
            break;
        }
    }
    Ok(())
}

fn list_backup_files(db_path: &str) -> Result<Vec<BackupInfo>, String> {
    let dir = backups_dir(db_path);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("读取备份目录失败：{e}"))? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".db") {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let modified = meta
            .modified()
            .ok()
            .map(|t| {
                let dt: chrono::DateTime<chrono::Local> = t.into();
                dt.format("%Y-%m-%d %H:%M").to_string()
            })
            .unwrap_or_default();
        out.push(BackupInfo {
            path: path.to_string_lossy().to_string(),
            name,
            size: meta.len(),
            modified,
        });
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
    Ok(out)
}

fn restore_marker(db_path: &str) -> PathBuf {
    PathBuf::from(format!("{db_path}.restore"))
}

/// 在打开数据库之前应用待恢复标记：先把当前库留一份，再用备份替换。
fn apply_pending_restore(target: &Path) {
    let marker = PathBuf::from(format!("{}.restore", target.to_string_lossy()));
    if !marker.exists() {
        return;
    }
    let Ok(raw) = std::fs::read_to_string(&marker) else {
        return;
    };
    let source = PathBuf::from(raw.trim());
    let backup_dir = backups_dir(&target.to_string_lossy());
    let source_ok = source.exists()
        && source
            .canonicalize()
            .ok()
            .zip(backup_dir.canonicalize().ok())
            .map(|(a, b)| a.starts_with(b))
            .unwrap_or(false);
    if !source_ok {
        let _ = std::fs::remove_file(&marker);
        return;
    }
    let stamp = db::now().format("%Y%m%d-%H%M%S");
    let before = target.with_extension(format!("db.before-restore-{stamp}"));
    if target.exists() {
        let _ = std::fs::copy(target, &before);
    }
    for suffix in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", target.to_string_lossy())));
    }
    if std::fs::copy(&source, target).is_ok() {
        let _ = std::fs::remove_file(&marker);
    }
}

fn user_db_path() -> PathBuf {
    // 数据统一放用户目录：%APPDATA%\LightTodo\todo.db
    let base = std::env::var("APPDATA").unwrap_or_else(|_| {
        std::env::var("USERPROFILE")
            .map(|h| format!("{h}\\AppData\\Roaming"))
            .unwrap_or_else(|_| ".".into())
    });
    let dir = PathBuf::from(base).join("LightTodo");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("todo.db")
}

/// 老版本把库放在 exe 同目录 data\todo.db。首次启动时把它搬到用户目录，
/// 搬完旧文件留在原地不删，方便回退。
fn migrate_legacy_db(target: &PathBuf) {
    // 如果用户把 v1 的 todo.db 直接盖到新库上，旧的 -wal 里可能还是空库的页；
    // 先检查主库本身有没有任务，有就丢掉不匹配的 WAL，避免“复制了旧库却看不到数据”。
    repair_stale_wal(target);

    let target_has_tasks = if target.exists() {
        db_task_count(target)
    } else {
        None
    };

    let target_missing_or_empty = !target.exists()
        || std::fs::metadata(target)
            .map(|m| m.len() == 0)
            .unwrap_or(false);

    // 新库已经有任务就绝不覆盖，避免把用户后来记的东西冲掉。
    if target_has_tasks == Some(0) || target_missing_or_empty {
        // 空库 / 0 字节库可以接收旧数据；非空库但读不出来时保持原样。
        if target.exists() && std::fs::metadata(target).map(|m| m.len() == 0).unwrap_or(false) {
            let _ = std::fs::remove_file(target);
        }
        if let Some(old) = find_legacy_db(target) {
            if db_task_count(&old).unwrap_or(0) > 0 {
                let _ = import_db_snapshot(&old, target);
            }
        }
    }
}

fn db_task_count(path: &Path) -> Option<i64> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))
        .ok()
}

/// 主库被外部替换、但旁边还躺着旧 WAL 时，SQLite 可能优先读 WAL 里的旧页。
/// 做法：只复制主 db 文件到一个没有 WAL 的临时文件，看看里面是否有任务；
/// 有的话就用这份主库快照替换目标库，并把旧 WAL 留一份备份。
fn repair_stale_wal(target: &Path) {
    if !target.exists() {
        return;
    }
    let wal = PathBuf::from(format!("{}-wal", target.to_string_lossy()));
    if !wal.exists() {
        return;
    }
    // 正常打开时已经能看到任务，说明 WAL 和主库是一致的，不要动
    if db_task_count(target).unwrap_or(0) > 0 {
        return;
    }

    let main_only = target.with_extension("mainonly");
    let main_wal = PathBuf::from(format!("{}-wal", main_only.to_string_lossy()));
    let main_shm = PathBuf::from(format!("{}-shm", main_only.to_string_lossy()));
    let _ = std::fs::remove_file(&main_wal);
    let _ = std::fs::remove_file(&main_shm);
    let _ = std::fs::remove_file(&main_only);
    if std::fs::copy(target, &main_only).is_err() {
        return;
    }
    let main_tasks = db_task_count(&main_only).unwrap_or(0);
    if main_tasks > 0 {
        let stamp = db::now().format("%Y%m%d-%H%M%S");
        let wal_backup = target.with_extension(format!("db.wal.bak-{stamp}"));
        let _ = std::fs::copy(&wal, &wal_backup);
        let _ = import_db_snapshot(&main_only, target);
    }
    let _ = std::fs::remove_file(&main_only);
    let _ = std::fs::remove_file(&main_wal);
    let _ = std::fs::remove_file(&main_shm);
}

fn find_legacy_db(target: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
    {
        candidates.push(dir.join("data").join("todo.db"));
        candidates.push(dir.join("todo.db"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("data").join("todo.db"));
        candidates.push(cwd.join("todo.db"));
    }
    candidates.retain(|p| p != target && p.exists());
    candidates.into_iter().find(|p| db_task_count(p).unwrap_or(0) > 0)
}

fn import_db_snapshot(old: &Path, target: &Path) -> bool {
    let tmp = target.with_extension("importing");
    let tmp_wal = PathBuf::from(format!("{}-wal", tmp.to_string_lossy()));
    let tmp_shm = PathBuf::from(format!("{}-shm", tmp.to_string_lossy()));
    let _ = std::fs::remove_file(&tmp_wal);
    let _ = std::fs::remove_file(&tmp_shm);
    let _ = std::fs::remove_file(&tmp);

    // 优先用 SQLite 自己导出一份干净快照（会把 WAL 里的内容也算进去）
    let snapshotted = if let Ok(conn) =
        Connection::open_with_flags(old, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    {
        let escaped = tmp.to_string_lossy().replace('\'', "''");
        conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
            .is_ok()
    } else {
        false
    };
    if !snapshotted {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }

    // 保留旧的新库，导入失败还能找回来
    let mut backup: Option<PathBuf> = None;
    if target.exists() {
        let stamp = db::now().format("%Y%m%d-%H%M%S");
        let mut backup_path = target.with_extension(format!("db.bak-{stamp}"));
        let mut n = 1;
        while backup_path.exists() {
            backup_path = target.with_extension(format!("db.bak-{stamp}-{n}"));
            n += 1;
        }
        if std::fs::rename(target, &backup_path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return false;
        }
        backup = Some(backup_path);
    }
    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", target.to_string_lossy()));
        let _ = std::fs::remove_file(sidecar);
    }
    if std::fs::rename(&tmp, target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        if let Some(old_target) = backup {
            let _ = std::fs::rename(old_target, target);
        }
        return false;
    }
    true
}

fn resolve_db_path() -> PathBuf {
    let path = user_db_path();
    apply_pending_restore(&path);
    migrate_legacy_db(&path);
    path
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
fn bootstrap(state: State<'_, AppState>) -> Result<Bootstrap, String> {
    let conn = state.db.lock().map_err(err)?;
    db::bootstrap(&conn, &state.db_path).map_err(err)
}

#[tauri::command]
fn parse_preview(state: State<'_, AppState>, text: String) -> Parsed {
    // 预览和落库走同一套「默认钟点」规则，避免 chip 显示和结果对不上
    match state.db.lock() {
        Ok(conn) => db::preview_parse(&conn, &text, db::now()),
        Err(_) => qingdaiban_core::parser::parse(&text, db::now()),
    }
}

/// 详情页「一句话改时间」用：只解析用户明确写出的日期/钟点，
/// 不补默认钟点，避免只输入「明天」时把原有时间也改成 14:00。
#[tauri::command]
fn parse_schedule(text: String) -> Parsed {
    qingdaiban_core::parser::parse(&text, db::now())
}

#[tauri::command]
fn add_task(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    text: String,
    due_date: Option<String>,
    due_time: Option<String>,
    list_id: Option<i64>,
) -> Result<i64, String> {
    let conn = state.db.lock().map_err(err)?;
    let id = db::create_task_with_timing_in_list(
        &conn,
        &text,
        due_date.as_deref(),
        due_time.as_deref(),
        list_id,
        db::now(),
    )
    .map_err(err)?;
    refresh_from_conn(&app, &conn);
    Ok(id)
}

#[tauri::command]
fn update_task(app: tauri::AppHandle, state: State<'_, AppState>, patch: TaskPatch) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::update_task(&conn, &patch, db::now()).map_err(err)?;
    refresh_from_conn(&app, &conn);
    Ok(())
}

#[tauri::command]
fn toggle_task(app: tauri::AppHandle, state: State<'_, AppState>, id: i64, done: bool) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::set_completed(&conn, id, done, db::now()).map_err(err)?;
    refresh_from_conn(&app, &conn);
    Ok(())
}

#[tauri::command]
fn delete_task(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::delete_task(&conn, id, db::now()).map_err(err)?;
    refresh_from_conn(&app, &conn);
    Ok(())
}

#[tauri::command]
fn restore_task(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::restore_task(&conn, id, db::now()).map_err(err)?;
    refresh_from_conn(&app, &conn);
    Ok(())
}

#[tauri::command]
fn create_list(app: tauri::AppHandle, state: State<'_, AppState>, name: String, color: String) -> Result<i64, String> {
    let conn = state.db.lock().map_err(err)?;
    let id = db::create_list(&conn, &name, &color).map_err(err)?;
    drop(conn);
    let _ = app.emit("tasks-changed", ());
    Ok(id)
}

#[tauri::command]
fn update_list(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: i64,
    name: String,
    color: String,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::update_list(&conn, id, &name, &color).map_err(err)?;
    drop(conn);
    let _ = app.emit("tasks-changed", ());
    Ok(())
}

#[tauri::command]
fn delete_list(app: tauri::AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::delete_list(&conn, id).map_err(err)?;
    drop(conn);
    let _ = app.emit("tasks-changed", ());
    Ok(())
}

#[tauri::command]
fn snooze_task(state: State<'_, AppState>, id: i64, minutes: i64) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::snooze(&conn, id, minutes, db::now()).map_err(err)
}

#[tauri::command]
fn reschedule_task(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: i64,
    date: Option<String>,
    time: Option<String>,
) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::reschedule(&conn, id, date, time, db::now()).map_err(err)?;
    refresh_from_conn(&app, &conn);
    Ok(())
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    let conn = state.db.lock().map_err(err)?;
    db::save_settings(&conn, &settings).map_err(err)
}

/// 冷启动补课：把关窗期间错过的提醒一次性取出来
#[tauri::command]
fn pending_reminders(state: State<'_, AppState>) -> Result<Vec<Task>, String> {
    let conn = state.db.lock().map_err(err)?;
    let now = db::now();
    let settings = db::get_settings(&conn);
    let list = db::due_reminders(&conn, now).map_err(err)?;
    for t in &list {
        let _ = db::mark_fired(&conn, t.id, now, settings.nag_on, settings.nag_every);
    }
    Ok(list)
}

/* ── 独立提醒窗：屏幕右下角、叠着放、不抢焦点 ───────────────── */

/// 屏幕工作区（不含任务栏），物理像素；拿不到就退回整块屏幕
#[cfg(windows)]
fn work_area() -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut r as *mut _ as *mut core::ffi::c_void,
            0,
        )
    };
    if ok != 0 {
        Some((r.left, r.top, r.right, r.bottom))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn work_area() -> Option<(i32, i32, i32, i32)> {
    None
}

fn monitor_area(win: &tauri::WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let m = win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| win.primary_monitor().ok().flatten())?;
    let p = m.position();
    let s = m.size();
    Some((p.x, p.y, p.x + s.width as i32, p.y + s.height as i32))
}

/// 显示/挪动窗口但不抢前台焦点
#[cfg(windows)]
fn show_without_activate(
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    };
    let hwnd = win.hwnd().map_err(err)?.0 as windows_sys::Win32::Foundation::HWND;
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

#[cfg(not(windows))]
fn show_without_activate(
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), String> {
    win.set_size(tauri::PhysicalSize::new(w as u32, h as u32))
        .map_err(err)?;
    win.set_position(tauri::PhysicalPosition::new(x, y)).map_err(err)?;
    win.show().map_err(err)
}

/// 快捷添加窗：要抢焦点，输入框才能直接敲字
#[cfg(windows)]
fn show_and_activate(
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_SHOWWINDOW, SW_SHOW,
    };
    let hwnd = win.hwnd().map_err(err)?.0 as windows_sys::Win32::Foundation::HWND;
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

#[cfg(not(windows))]
fn show_and_activate(
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), String> {
    win.set_size(tauri::PhysicalSize::new(w as u32, h as u32))
        .map_err(err)?;
    win.set_position(tauri::PhysicalPosition::new(x, y)).map_err(err)?;
    win.show().map_err(err)?;
    win.set_focus().map_err(err)
}

/// 收起窗口。注意：显示走的是 SetWindowPos，tao 内部仍以为窗口是隐藏的，
/// 用它自带的 hide() 会被判成「已经是隐藏」而直接返回，所以这里也走 Win32。
#[cfg(windows)]
fn hide_raw(win: &tauri::WebviewWindow) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    let hwnd = win.hwnd().map_err(err)?.0 as windows_sys::Win32::Foundation::HWND;
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
    Ok(())
}

#[cfg(not(windows))]
fn hide_raw(win: &tauri::WebviewWindow) -> Result<(), String> {
    win.hide().map_err(err)
}

/// 前端量完内容高度调这里：窗口贴到工作区右下角，高度跟着卡片走
#[tauri::command]
fn layout_reminder(window: tauri::WebviewWindow, height: f64) -> Result<(), String> {
    if window.label() != "reminder" {
        return Ok(());
    }
    let scale = window.scale_factor().map_err(err)?;
    let (_, top, right, bottom) =
        work_area().or_else(|| monitor_area(&window)).ok_or("拿不到屏幕工作区")?;
    let margin = (REMINDER_MARGIN * scale).round() as i32;
    let w = (REMINDER_WIDTH * scale).round() as i32;
    let max_h = ((bottom - top) - margin * 2).max((120.0 * scale) as i32);
    let min_h = (80.0 * scale) as i32;
    let h = ((height * scale).round() as i32).clamp(min_h, max_h);
    let x = right - w - margin;
    let y = bottom - h - margin;
    show_without_activate(&window, x, y, w, h)
}

#[tauri::command]
fn hide_reminder(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() == "reminder" {
        let _ = hide_raw(&window);
    }
    Ok(())
}

#[tauri::command]
fn hide_quick(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() == "quick" {
        hide_raw(&window)?;
    }
    Ok(())
}

fn ping_user(app: &tauri::AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.request_user_attention(Some(UserAttentionType::Informational));
    }
    #[cfg(windows)]
    unsafe {
        // MB_ICONASTERISK：系统提示音，不阻塞提醒卡片
        let _ = windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x0000_0040);
    }
}

fn scan_and_emit(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Ok(conn) = state.db.lock() else { return };
    let now = db::now();
    let settings = db::get_settings(&conn);
    let Ok(list) = db::due_reminders(&conn, now) else {
        return;
    };
    for t in &list {
        let _ = db::mark_fired(&conn, t.id, now, settings.nag_on, settings.nag_every);
    }
    let count = db::today_open_count(&conn, &now.format("%Y-%m-%d").to_string()).ok();
    drop(conn);
    // 顺带刷新托盘角标（也兜住跨零点后「今天」变了的情况）
    if let Some(n) = count {
        refresh_tray_badge(app, n);
    }
    if !list.is_empty() {
        // 提示音 + 任务栏注意力；提醒卡片本身仍然贴右下角、不抢焦点
        ping_user(app);
        // 只发给独立提醒窗；窗口还没建好时才全局广播兜底
        if app.emit_to("reminder", "reminder", &list).is_err() {
            let _ = app.emit("reminder", &list);
        }
    }
}

fn spawn_reminder_loop(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        // 启动稍等，等前端挂好监听
        std::thread::sleep(Duration::from_secs(2));
        loop {
            scan_and_emit(&app);
            std::thread::sleep(Duration::from_secs(15));
        }
    });
}

fn show_main(app: &tauri::AppHandle) {
    // 主窗出来了，快捷小窗就收掉，避免两个输入框同时挂着
    if let Some(q) = app.get_webview_window("quick") {
        let _ = hide_raw(&q);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// 托盘右键「添加任务」：弹一个居中的小输入窗。
/// 主窗开着就摆到主窗正中央，主窗收在托盘里就摆到屏幕工作区正中央。
fn show_quick(app: &tauri::AppHandle) {
    let Some(w) = app.get_webview_window("quick") else {
        show_main(app);
        return;
    };
    let scale = w.scale_factor().unwrap_or(1.0);
    let Some((left, top, right, bottom)) = work_area().or_else(|| monitor_area(&w)) else {
        show_main(app);
        return;
    };
    let width = (QUICK_WIDTH * scale).round() as i32;
    let height = (QUICK_HEIGHT * scale).round() as i32;

    // 默认摆在工作区正中；主窗可见时，改摆到主窗正中
    let mut x = left + ((right - left - width).max(0)) / 2;
    let mut y = top + ((bottom - top - height).max(0)) / 2;
    if let Some(main) = app.get_webview_window("main") {
        if main.is_visible().unwrap_or(false) && !main.is_minimized().unwrap_or(false) {
            if let (Ok(mp), Ok(ms)) = (main.outer_position(), main.outer_size()) {
                x = mp.x + (ms.width as i32 - width) / 2;
                y = mp.y + (ms.height as i32 - height) / 2;
            }
        }
    }
    x = x.clamp(left, (right - width).max(left));
    y = y.clamp(top, (bottom - height).max(top));

    if show_and_activate(&w, x, y, width, height).is_err() {
        show_main(app);
        return;
    }
    let _ = app.emit_to("quick", "quick-open", ());
}

/* ── 托盘角标：红底白字，显示「今天还有几件没完成」 ───────────── */

/// 3x5 点阵数字，最后一行是「+」
const BADGE_GLYPHS: [[u8; 5]; 11] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
    [0b000, 0b010, 0b111, 0b010, 0b000],
];

fn set_px(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, color: [u8; 4]) {
    if x < 0 || y < 0 || x >= w || y >= h {
        return;
    }
    let i = ((y * w + x) * 4) as usize;
    if i + 3 < px.len() {
        px[i..i + 4].copy_from_slice(&color);
    }
}

fn badge_icon(base: &Image<'_>, count: i64) -> Image<'static> {
    let w = base.width() as i32;
    let h = base.height() as i32;
    let mut px = base.rgba().to_vec();
    if count <= 0 || w < 12 || h < 12 {
        return Image::new_owned(px, w.max(1) as u32, h.max(1) as u32);
    }
    let unit = (w.min(h) as f32 / 32.0).max(1.0);
    let r = (10.0 * unit).round() as i32;
    let pad = (1.5 * unit).round() as i32;
    let cx = w - r - pad;
    let cy = h - r - pad;

    // 白描边 + 红圆
    for y in (cy - r - 2)..=(cy + r + 2) {
        for x in (cx - r - 2)..=(cx + r + 2) {
            let (dx, dy) = (x - cx, y - cy);
            let d2 = dx * dx + dy * dy;
            if d2 <= (r + 1) * (r + 1) {
                let color = if d2 <= r * r {
                    [217, 58, 58, 255]
                } else {
                    [255, 255, 255, 240]
                };
                set_px(&mut px, w, h, x, y, color);
            }
        }
    }

    // 数字：一位时放大两倍，两位/99+ 用原尺寸
    let text = if count > 99 { "99+".to_string() } else { count.to_string() };
    let n = text.chars().count() as i32;
    let scale = if n <= 1 {
        (2.0 * unit).round().max(1.0) as i32
    } else {
        (1.0 * unit).round().max(1.0) as i32
    };
    let dw = 3 * scale;
    let gap = scale;
    let total_w = n * dw + (n - 1) * gap;
    let total_h = 5 * scale;
    let x0 = cx - total_w / 2;
    let y0 = cy - total_h / 2;
    for (i, ch) in text.chars().enumerate() {
        let g = if ch == '+' {
            10
        } else {
            ch.to_digit(10).unwrap_or(0) as usize
        };
        let ox = x0 + i as i32 * (dw + gap);
        for row in 0..5usize {
            for col in 0..3i32 {
                if BADGE_GLYPHS[g][row] & (1 << (2 - col)) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            set_px(
                                &mut px,
                                w,
                                h,
                                ox + col * scale + sx,
                                y0 + row as i32 * scale + sy,
                                [255, 255, 255, 255],
                            );
                        }
                    }
                }
            }
        }
    }
    Image::new_owned(px, w as u32, h as u32)
}

fn refresh_tray_badge(app: &tauri::AppHandle, count: i64) {
    if LAST_BADGE.load(Ordering::Relaxed) == count {
        return;
    }
    LAST_BADGE.store(count, Ordering::Relaxed);
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    if let Some(base) = app.default_window_icon() {
        let _ = tray.set_icon(Some(badge_icon(base, count)));
    }
    let tip = if count > 0 {
        format!("轻待办 · 今天还有 {count} 件未完成")
    } else {
        "轻待办 · 今天都做完了".to_string()
    };
    let _ = tray.set_tooltip(Some(tip));
}

fn refresh_from_conn(app: &tauri::AppHandle, conn: &Connection) {
    let today = db::now().format("%Y-%m-%d").to_string();
    if let Ok(n) = db::today_open_count(conn, &today) {
        refresh_tray_badge(app, n);
    }
}

fn build_reminder_window(app: &tauri::AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    WebviewWindowBuilder::new(app, "reminder", WebviewUrl::App("index.html".into()))
        .title("轻待办提醒")
        .inner_size(REMINDER_WIDTH, 200.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .visible(false)
        .shadow(false)
        .build()
}

/// 托盘快捷添加窗：独立小窗，平时藏着，菜单点了才弹
fn build_quick_window(app: &tauri::AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("index.html".into()))
        .title("添加任务")
        .inner_size(QUICK_WIDTH, QUICK_HEIGHT)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .visible(false)
        .shadow(false)
        .build()
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let add = MenuItem::with_id(app, "add", "添加任务", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "打开轻待办", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let data = MenuItem::with_id(app, "data", "打开数据目录", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&add, &show, &settings, &data, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main-tray")
        .tooltip("轻待办")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "add" => show_quick(app),
            "show" => show_main(app),
            "settings" => {
                show_main(app);
                let _ = app.emit("open-settings", ());
            }
            "data" => {
                let state = app.state::<AppState>();
                if let Some(dir) = Path::new(&state.db_path).parent() {
                    let _ = open_dir(dir);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        tray = tray.icon(icon);
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // 只能开一个实例；再次双击时把已经在跑的主窗叫出来
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_main(app);
        }))
        .setup(|app| {
            let launched_at_login = launched_at_login();
            let path = resolve_db_path();
            let conn = db::open(&path.to_string_lossy())
                .map_err(|e| format!("打不开数据库 {}: {e}", path.display()))?;
            let db_path = path.to_string_lossy().to_string();
            // 启动时留一份当天的自动备份；失败不阻塞启动。
            if let Err(e) = auto_backup(&db_path, &conn) {
                eprintln!("自动备份失败: {e}");
            }
            app.manage(AppState {
                db: Mutex::new(conn),
                db_path,
            });

            // 独立提醒窗：先建好藏起来，到点再摆到右下角
            if let Err(e) = build_reminder_window(app.handle()) {
                eprintln!("提醒窗创建失败: {e}");
            }

            // 托盘快捷添加窗：同样先建好藏着
            if let Err(e) = build_quick_window(app.handle()) {
                eprintln!("快捷添加窗创建失败: {e}");
            } else if let Some(q) = app.get_webview_window("quick") {
                let w = q.clone();
                q.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = hide_raw(&w);
                    }
                });
            }

            // 关窗不退出，缩到托盘；提醒照常弹
            if let Some(main) = app.get_webview_window("main") {
                // 配置里主窗默认隐藏：正常双击才显示；开机自启只留托盘
                if !launched_at_login {
                    let _ = main.show();
                    let _ = main.set_focus();
                }
                let w = main.clone();
                main.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = w.hide();
                    }
                });
            }

            if let Err(e) = build_tray(app) {
                eprintln!("托盘创建失败: {e}");
            }
            // 首屏先把角标数字摆上
            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(conn) = state.db.lock() {
                    refresh_from_conn(app.handle(), &conn);
                }
            }

            spawn_reminder_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            parse_preview,
            parse_schedule,
            add_task,
            update_task,
            toggle_task,
            delete_task,
            restore_task,
            create_list,
            update_list,
            delete_list,
            snooze_task,
            reschedule_task,
            save_settings,
            get_autostart,
            set_autostart,
            open_data_dir,
            backup_database,
            list_backups,
            restore_backup,
            export_database,
            pending_reminders,
            layout_reminder,
            hide_reminder,
            hide_quick
        ])
        .run(tauri::generate_context!())
        .expect("启动失败");
}
