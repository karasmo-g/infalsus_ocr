//! FLTK GUI フロントエンド。
//! Phase1/2: 画像パスの単発解析 + 常駐監視の開始/停止とログ表示。
//! Phase3: 最近のレコード表（直近レコードのハイライト）+ エラーダイアログ + ファイル選択。
//! スレッドモデル: ワーカーはウィジェットに触れず、mpsc + repeat_timeout で
//! メインスレッドに集約する（FLTK のウィジェットはメインスレッド専用）。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use fltk::app::repeat_timeout;
use fltk::button::Button;
use fltk::dialog::{message_default, FileDialog, FileDialogType};
use fltk::draw;
use fltk::input::Input;
use fltk::output::MultilineOutput;
use fltk::prelude::*;
use fltk::table::{Table, TableContext};
use fltk::window::DoubleWindow;

use crate::csvout;
use crate::songs::SongEntry;
use crate::watch::{start_watch, WatchEvent, WatchHandle};

/// 単発解析ワーカーからメインスレッドへ送るイベント
enum GuiEvent {
    /// ログ1行を追加
    Log(String),
    /// エラー（ダイアログ表示 + ログ）
    Error(String),
}

/// レコード表に表示する列
const TABLE_COLS: [&str; 10] = [
    "songId",
    "diff",
    "clearType",
    "combo",
    "hp",
    "score",
    "j:+",
    "j=",
    "j~",
    "jx",
];
/// 表に保持する直近レコード数
const TABLE_MAX_ROWS: usize = 50;

fn record_cells(rec: &csvout::Record) -> [String; 10] {
    [
        rec.song_id.clone(),
        rec.difficulty.clone(),
        rec.clear_type.clone(),
        rec.max_combo.clone(),
        rec.clear_hp.clone(),
        rec.score.clone(),
        rec.j_exact_plus.clone(),
        rec.j_exact.clone(),
        rec.j_near.clone(),
        rec.j_break.clone(),
    ]
}

fn format_record(rec: &csvout::Record) -> String {
    format!(
        "appended: songId={} diff={} clearType={} combo={} hp={} score={} | j: +{} {} ~{} x{}",
        rec.song_id,
        rec.difficulty,
        rec.clear_type,
        rec.max_combo,
        rec.clear_hp,
        rec.score,
        rec.j_exact_plus,
        rec.j_exact,
        rec.j_near,
        rec.j_break
    )
}

/// GUI ウィンドウを起動する。ウィンドウを閉じると戻る。
pub fn run_gui(csv_path: &str, songs_path: &str, master: Vec<SongEntry>) {
    let csv_path = csv_path.to_string();
    let songs_path = songs_path.to_string();
    let master = std::sync::Arc::new(master);
    let (tx, rx) = mpsc::channel::<GuiEvent>();
    let (wtx, wrx) = mpsc::channel::<WatchEvent>();

    let mut win = DoubleWindow::new(100, 100, 880, 640, "In Falsus Rating Recorder");
    win.begin();
    let path_input = Input::new(10, 8, 400, 30, "image path");
    let mut browse_btn = Button::new(420, 8, 80, 30, "Browse...");
    let mut analyze_btn = Button::new(510, 8, 90, 30, "Analyze");
    let mut start_btn = Button::new(610, 8, 110, 30, "Start watch");
    let mut stop_btn = Button::new(730, 8, 110, 30, "Stop watch");
    let mut table = Table::new(10, 44, 860, 230, "");
    let mut log = MultilineOutput::new(10, 280, 860, 348, "");
    win.end();
    win.show();

    // テーブルの初期化（列幅 + ヘッダーは draw_cell で描画）
    table.set_rows(0);
    table.set_col_header(true);
    table.set_col_width(0, 150);
    table.set_col_width(1, 70);
    table.set_col_width(2, 90);
    for c in 3..TABLE_COLS.len() as i32 {
        table.set_col_width(c, 85);
    }

    let mut log_text = String::new();
    log.set_value(&format!(
        "ready\nimage path に入れて Analyze を押すと 1 回だけ解析し CSV に追記します。\nStart/Stop watch で常駐監視を開始/停止します。\ncsv: {csv_path}\nsongs: {songs_path}\n"
    ));

    // 直近レコードの保持（テーブル表示用）。draw_cell コールバックからも参照する
    let records: Rc<RefCell<Vec<csvout::Record>>> = Rc::new(RefCell::new(Vec::new()));

    // テーブル描画: セルは records から、ヘッダーは TABLE_COLS を draw_cell で描画
    let records_draw = records.clone();
    table.draw_cell(move |_tbl, ctx, row, col, x, y, w, h| {
        match ctx {
            TableContext::ColHeader => {
                if let Some(name) = TABLE_COLS.get(col as usize) {
                    draw::draw_text2(name, x + 2, y, w - 4, h, fltk::enums::Align::Top);
                }
            }
            TableContext::Cell => {
                let recs = records_draw.borrow();
                if let Some(rec) = recs.get(row as usize) {
                    let cells = record_cells(rec);
                    if let Some(text) = cells.get(col as usize) {
                        // 直前行（昇格）をハイライト
                        if row as usize + 1 == recs.len() {
                            draw::draw_rectf_with_rgb(x, y, w, h, 255, 230, 128);
                        }
                        draw::draw_text2(text, x + 2, y, w - 4, h, fltk::enums::Align::TopLeft);
                    }
                }
            }
            _ => {}
        }
    });

    // 常駐監視ハンドル（Start/Stop ボタン間で共有）
    let handle_slot: Rc<RefCell<Option<WatchHandle>>> = Rc::new(RefCell::new(None));

    // ポーリング: ワーカーイベントをメインスレッドで集約してログ/テーブルへ反映
    repeat_timeout(0.15, move || {
        let mut changed = false;
        let mut error_msg: Option<String> = None;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                GuiEvent::Log(s) => {
                    log_text.push_str(&s);
                    log_text.push('\n');
                    changed = true;
                }
                GuiEvent::Error(s) => {
                    error_msg = Some(s.clone());
                    log_text.push_str(&format!("ERROR: {s}\n"));
                    changed = true;
                }
            }
        }
        while let Ok(ev) = wrx.try_recv() {
            let line = match ev {
                WatchEvent::Log(s) | WatchEvent::Skip(s) => s,
                WatchEvent::Append(rec) => {
                    let mut recs = records.borrow_mut();
                    recs.push(*rec);
                    if recs.len() > TABLE_MAX_ROWS {
                        recs.remove(0);
                    }
                    format_record(&recs[recs.len() - 1])
                }
                WatchEvent::ReplaceLast(rec) => {
                    let mut recs = records.borrow_mut();
                    recs.pop();
                    recs.push(*rec);
                    format_record(&recs[recs.len() - 1])
                }
            };
            log_text.push_str(&line);
            log_text.push('\n');
            changed = true;
        }
        if changed {
            log.set_value(&log_text);
            table.set_rows(records.borrow().len() as i32);
            table.redraw();
        }
        if let Some(msg) = error_msg {
            message_default(&msg);
        }
    });

    // クロージャへ move する前に所有権を分けておく
    let master2 = master.clone();
    let csv2 = csv_path.clone();
    let wtx2 = wtx.clone();

    // 「Browse...」: ファイル選択ダイアログでパス入力に反映
    let mut path_btn = path_input.clone();
    browse_btn.set_callback(move |_| {
        let mut dlg = FileDialog::new(FileDialogType::BrowseFile);
        dlg.set_title("image file");
        dlg.set_filter("Images\0*.png;*.jpg;*.jpeg;*.bmp\0All files\0*\0");
        dlg.show();
        let p = dlg.filename();
        if !p.as_os_str().is_empty() {
            path_btn.set_value(&p.to_string_lossy());
        }
    });

    // 「Analyze」: 入力パスを単発解析スレッドへ渡す
    let tx_btn = tx.clone();
    analyze_btn.set_callback(move |_| {
        let path = path_input.value();
        if path.trim().is_empty() {
            return;
        }
        let tx = tx_btn.clone();
        let master = master.clone();
        let csv = csv_path.clone();
        thread::spawn(move || {
            // OCR はワーカーで COM 初期化が必要（watch のワーカーと同じ）
            let _ = unsafe {
                windows::Win32::System::WinRT::RoInitialize(
                    windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
                )
            };
            let img = match image::open(&path) {
                Ok(im) => im.to_rgba8(),
                Err(e) => {
                    let _ = tx.send(GuiEvent::Error(format!("open error: {path}: {e}")));
                    return;
                }
            };
            if !crate::is_result_screen(&img) {
                let _ = tx.send(GuiEvent::Log(format!("skip (not a result screen): {path}")));
                return;
            }
            match crate::analyze(&img, &master[..], false, "gui_crops") {
                Ok(rec) => {
                    let line = format_record(&rec);
                    match csvout::append_record(&csv, &rec) {
                        Ok(()) => {
                            let _ = tx.send(GuiEvent::Log(line));
                        }
                        Err(e) => {
                            let _ = tx.send(GuiEvent::Error(format!("csv error: {e}")));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(GuiEvent::Error(format!("analyze error: {path}: {e}")));
                }
            }
        });
    });

    // 「Start watch」: 常駐監視を開始（多重開始しない）
    let handle_slot2 = handle_slot.clone();
    start_btn.set_callback(move |_| {
        let mut slot = handle_slot2.borrow_mut();
        if slot.is_some() {
            return;
        }
        let handle = start_watch(&csv2, master2.clone(), wtx2.clone());
        *slot = Some(handle);
    });

    // 「Stop watch」: 常駐監視を停止
    let handle_slot3 = handle_slot.clone();
    stop_btn.set_callback(move |_| {
        let h = handle_slot3.borrow_mut().take();
        if let Some(h) = h {
            h.stop();
        }
    });

    // イベントループ: ウィンドウを閉じるまでブロックする
    let _ = fltk::app::run();
}