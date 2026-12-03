use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use qingdaiban_core::db;
use qingdaiban_core::model::{Bootstrap, Parsed, Settings, Task, TaskPatch};
use rusqlite::Connection;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

/// 托盘角标当前显示的数字，避免每 15 秒重画一遍图标
static LAST_BADGE: AtomicI64 = AtomicI64::new(-1);

/// 提醒窗宽（逻辑像素），要和前端 ReminderPanel 的宽度一致
const REMINDER_WIDTH: f64 = 428.0;
/// 距屏幕工作区右下角留多大空
const REMINDER_MARGIN: f64 = 16.0;

/// 托盘快捷添加小窗（逻辑像素），要和前端 QuickAddPanel 的尺寸对得上
const QUICK_WIDTH: f64 = 420.0;
const QUICK_HEIGHT: f64 = 148.0;

struct AppState {
    db: Mutex<Connection>,
    db_path: String,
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
    if target.exists() {
        // 正常库直接用了；0 字节多半是上次启动中途失败，当没建过重来
        if std::fs::metadata(target).map(|m| m.len() > 0).unwrap_or(false) {
            return;
        }
        let _ = std::fs::remove_file(target);
    }
    let Some(old) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .map(|d| d.join("data").join("todo.db"))
    else {
        return;
    };
    if !old.exists() || &old == target {
        return;
    }
    if let Some(dir) = target.parent() {
        let _ = std::fs::create_dir_all(dir);
    }

    // 优先用 SQLite 自己导出一份干净快照（会把 WAL 里的内容也算进去）
    if let Ok(conn) = Connection::open_with_flags(
        &old,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) {
        let escaped = target.to_string_lossy().replace('\'', "''");
        if conn.execute_batch(&format!("VACUUM INTO '{escaped}'")).is_ok() {
            return;
        }
    }

    // 兜底：连 -wal / -shm 一起拷走
    if std::fs::copy(&old, target).is_err() {
        return;
    }
    for suffix in ["-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{suffix}", old.to_string_lossy()));
        if from.exists() {
            let to = PathBuf::from(format!("{}{suffix}", target.to_string_lossy()));
            let _ = std::fs::copy(from, to);
        }
    }
}

fn resolve_db_path() -> PathBuf {
    let path = user_db_path();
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

#[tauri::command]
fn add_task(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    text: String,
    due_date: Option<String>,
    due_time: Option<String>,
) -> Result<i64, String> {
    let conn = state.db.lock().map_err(err)?;
    let id = db::create_task_with_timing(
        &conn,
        &text,
        due_date.as_deref(),
        due_time.as_deref(),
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
    db::delete_task(&conn, id).map_err(err)?;
    refresh_from_conn(&app, &conn);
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
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&add, &show, &quit])?;

    let mut tray = TrayIconBuilder::with_id("main-tray")
        .tooltip("轻待办")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "add" => show_quick(app),
            "show" => show_main(app),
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
        .setup(|app| {
            let path = resolve_db_path();
            let conn = db::open(&path.to_string_lossy())
                .map_err(|e| format!("打不开数据库 {}: {e}", path.display()))?;
            app.manage(AppState {
                db: Mutex::new(conn),
                db_path: path.to_string_lossy().to_string(),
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
            add_task,
            update_task,
            toggle_task,
            delete_task,
            snooze_task,
            reschedule_task,
            save_settings,
            pending_reminders,
            layout_reminder,
            hide_reminder,
            hide_quick
        ])
        .run(tauri::generate_context!())
        .expect("启动失败");
}
