//! FLTK GUI フロントエンド。
//! Phase1/2: 画像パスの単発解析 + 常駐監視の開始/停止とログ表示。
//! Phase3: 最近のレコード一覧（直近レコードのマーク）+ エラーダイアログ + ファイル選択。
//! Phase4: 常駐監視チェックボタン（Clip watch / Screen watch、クリップボードと画面は排他）。
//! Phase5: ログペインを「直近レコード詳細ビュー」に置き換え（マスタ/OCR 曲名・アーティスト、
//!   難易度ラベル、スコア、判定数グリッド。Append / ReplaceLast / Analyze で更新）。
//! スレッドモデル: ワーカーはウィジェットに触れず、mpsc + repeat_timeout で
//! メインスレッドに集約する（FLTK のウィジェットはメインスレッド専用）。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::thread;

use fltk::app::{add_timeout3, repeat_timeout3};
use fltk::button::{Button, CheckButton};
use fltk::dialog::{message_default, FileDialog, FileDialogType};
use fltk::input::Input;
use fltk::output::MultilineOutput;
use fltk::prelude::*;
use fltk::window::DoubleWindow;

use crate::csvout;
use crate::screen::{start_screen_watch, ScreenWatchHandle};
use crate::songs::{difficulty_label, Masters, SongEntry};
use crate::watch::{start_watch, WatchEvent, WatchHandle};

/// 単発解析ワーカーからメインスレッドへ送るイベント
enum GuiEvent {
    /// エラー（ダイアログ表示）
    Error(String),
    /// 直近レコードの追加（一覧と詳細ビューの更新）
    Record(Box<csvout::Record>),
}

/// 表に保持する直近レコード数
const TABLE_MAX_ROWS: usize = 50;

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

/// 直近レコードを一覧テキストへ整形する。最終行（昇格直後）は ▶ を付ける。
/// ※ fltk-rs の Table は本ビルドで後続ウィンドウの描画を壊すため、
///   MultilineOutput によるテキスト一覧で代替している（SPEC §7 参照）。
fn render_table(recs: &[csvout::Record]) -> String {
    let mut out = String::new();
    let n = recs.len();
    if n == 0 {
        out.push_str("(no records)\n");
        return out;
    }
    for (ri, rec) in recs.iter().enumerate() {
        let marker = if ri + 1 == n { "▶ " } else { "  " };
        out.push_str(marker);
        out.push_str(&format_record(rec));
        out.push('\n');
    }
    out
}

/// 難易度数値 → リザルト画面のラベルは `songs::difficulty_label`（charts 照合と共有）。

/// 判定数グリッドの1行: ラベル左揃え幅7、以降のセルは数値右揃え幅7。
fn judge_row(cells: &[&str]) -> String {
    let mut s = format!("{:<7}", cells[0]);
    for c in &cells[1..] {
        s.push_str(&format!("{:>7}", c));
    }
    s.push('\n');
    s
}

/// 直近レコードを詳細ビューへ整形する。判定数はリザルト画面と同じレイアウト
/// （簡易: 4 行 / 詳細: TAP/HOLD/FIELD/FLICK 4列 x 4 行、SPEC §3.7）。
fn render_latest(rec: &csvout::Record, master: &[SongEntry]) -> String {
    let entry = master.iter().find(|s| s.song_id.to_string() == rec.song_id);
    let title = entry.map_or("?", |e| e.name.as_str());
    let artist = entry.map_or("?", |e| e.artist.as_str());
    let mut out = String::new();
    out.push_str(&format!("\"{title}\"\u{3000}OCR:\"{}\"\n", rec.ocr_title));
    out.push_str(&format!("\"{artist}\"\u{3000}OCR:\"{}\"\n", rec.ocr_artist));
    out.push_str(&format!("難易度：\"{}\"\n", difficulty_label(&rec.difficulty)));
    out.push_str(&format!("スコア：\"{}\"\n", rec.score));
    out.push('\n');
    if rec.detailed {
        out.push_str(&judge_row(&["", "TAP", "HOLD", "FIELD", "FLICK"]));
        out.push_str(&judge_row(&[
            "EXACT+",
            &rec.tap_exact_plus,
            &rec.hold_exact_plus,
            &rec.field_exact_plus,
            &rec.flick_exact_plus,
        ]));
        out.push_str(&judge_row(&[
            "EXACT",
            &rec.tap_early_exact,
            &rec.hold_early_exact,
            &rec.field_early_exact,
            &rec.flick_early_exact,
        ]));
        out.push_str(&judge_row(&[
            "NEAR",
            &rec.tap_early_near,
            &rec.hold_early_near,
            &rec.field_early_near,
            &rec.flick_early_near,
        ]));
        out.push_str(&judge_row(&[
            "BREAK",
            &rec.tap_break,
            &rec.hold_break,
            &rec.field_break,
            &rec.flick_break,
        ]));
    } else {
        out.push_str(&judge_row(&["EXACT+", &rec.j_exact_plus]));
        out.push_str(&judge_row(&["EXACT", &rec.j_exact]));
        out.push_str(&judge_row(&["NEAR", &rec.j_near]));
        out.push_str(&judge_row(&["BREAK", &rec.j_break]));
    }
    out
}

/// GUI ウィンドウを起動する。ウィンドウを閉じると戻る。
/// `shot_path` が Some の場合、起動 1 秒後にウィンドウを ImageSurface へ
/// オフスクリーン描画して PNG 保存し、終了する（デバッグ用）。
pub fn run_gui(csv_path: &str, _songs_path: &str, masters: Masters, shot_path: Option<&str>) {
    // 判定数グリッドの列整列のためアプリ全体のフォントを等幅（Courier）にする。
    // fltk-rs 1.5.24 にはウィジェット単位フォント API が無いためアプリ全体のみ。
    fltk::app::set_font(fltk::enums::Font::Courier);
    let csv_path = csv_path.to_string();
    let masters = std::sync::Arc::new(masters);
    let (tx, rx) = mpsc::channel::<GuiEvent>();
    let (wtx, wrx) = mpsc::channel::<WatchEvent>();

    let mut win = DoubleWindow::new(100, 100, 880, 640, "In Falsus Rating Recorder");
    win.begin();
    let path_input = Input::new(10, 8, 340, 30, "image path");
    let mut browse_btn = Button::new(360, 8, 70, 30, "Browse...");
    let mut analyze_btn = Button::new(440, 8, 80, 30, "Analyze");
    let mut clip_chk = CheckButton::new(530, 8, 110, 30, "Clip watch");
    let mut screen_chk = CheckButton::new(650, 8, 110, 30, "Screen watch");
    // レコード表: MultilineOutput のテキスト一覧で表示する
    // （fltk-rs の Table は本ビルドで Window 直下に置くと後続ウィンドウの
    //   描画が壊れるため不使用。Scroll で包んでもヘッダー行が描画されない。
    //   ウィジェット単位フォント API も無いため等幅整列はせず key=value 形式）
    let mut rec_view = MultilineOutput::new(10, 44, 860, 230, "");
    // 直近レコード詳細ビュー（旧ログペイン位置）
    let mut detail = MultilineOutput::new(10, 280, 860, 348, "");
    win.end();
    win.show();

    detail.set_value("(no records)\n");

    // 直近レコードの保持（一覧・詳細ビュー表示用）
    let records: Rc<RefCell<Vec<csvout::Record>>> = Rc::new(RefCell::new(Vec::new()));
    rec_view.set_value(&render_table(&records.borrow()));

    // 常駐監視ハンドル（Clip watch チェックボタンコールバック間で共有）
    let handle_slot: Rc<RefCell<Option<WatchHandle>>> = Rc::new(RefCell::new(None));
    // 画面監視ハンドル（Screen watch チェックボタン間で共有）
    let screen_slot: Rc<RefCell<Option<ScreenWatchHandle>>> = Rc::new(RefCell::new(None));

    // ポーリング: ワーカーイベントをメインスレッドで集約して一覧/詳細ビューへ反映。
    // repeat_timeout は 1 回限りなので、コールバック内で repeat_timeout3 により再登録する。
    let master_poll = masters.clone();
    let _poll_handle = add_timeout3(0.15, move |handle| {
        let mut changed = false;
        let mut error_msg: Option<String> = None;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                GuiEvent::Error(s) => error_msg = Some(s),
                GuiEvent::Record(rec) => {
                    let mut recs = records.borrow_mut();
                    recs.push(*rec);
                    if recs.len() > TABLE_MAX_ROWS {
                        recs.remove(0);
                    }
                    changed = true;
                }
            }
        }
        while let Ok(ev) = wrx.try_recv() {
            match ev {
                WatchEvent::Append(rec) => {
                    let mut recs = records.borrow_mut();
                    recs.push(*rec);
                    if recs.len() > TABLE_MAX_ROWS {
                        recs.remove(0);
                    }
                    changed = true;
                }
                WatchEvent::ReplaceLast(rec) => {
                    let mut recs = records.borrow_mut();
                    recs.pop();
                    recs.push(*rec);
                    changed = true;
                }
                // ログペインは廃止（詳細ビュー＋一覧＋エラーダイアログで代替）
                WatchEvent::Log(_) | WatchEvent::Skip(_) => {}
            }
        }
        if changed {
            rec_view.set_value(&render_table(&records.borrow()));
            if let Some(last) = records.borrow().last() {
                detail.set_value(&render_latest(last, &master_poll.songs));
            }
        }
        if let Some(msg) = error_msg {
            message_default(&msg);
        }
        // 次回もポーリングし続ける
        repeat_timeout3(0.15, handle);
    });

    // クロージャへ move する前に所有権を分けておく
    let master2 = masters.clone();
    let csv2 = csv_path.clone();
    let wtx2 = wtx.clone();

    // 「Browse...」: ファイル選択ダイアログでパス入力に反映
    let mut path_btn = path_input.clone();
    browse_btn.set_callback(move |_| {
        let mut dlg = FileDialog::new(FileDialogType::BrowseFile);
        dlg.set_title("image file");
        // Fl_Native_File_Chooser 形式: ラベルとパターンは \t、エントリ間は \n で区切る。
        // （旧 Fl_File_Choice の NUL 区切りだとネイティブダイアログでフィルタが
        //   効かず、Images フィルタで画像ファイルが選択できない）
        // catch-all（All Files (*.*)）は FLTK 側が自動付加するためここには書かない
        // （書くと「All Files(*.*)」が重複して表示される）
        dlg.set_filter("Images\t*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp;*.tif;*.tiff");
        dlg.show();
        let p = dlg.filename();
        if !p.as_os_str().is_empty() {
            path_btn.set_value(&p.to_string_lossy());
        }
    });

    // 「Analyze」: 入力パスを単発解析スレッドへ渡す
    // （Screen watch コールバックでも使うので先にクローンしておく）
    let csv3 = csv_path.clone();
    let master3 = masters.clone();
    let tx_btn = tx.clone();
    analyze_btn.set_callback(move |_| {
        let path = path_input.value();
        if path.trim().is_empty() {
            return;
        }
        let tx = tx_btn.clone();
        let masters = masters.clone();
        let csv = csv_path.clone();
        thread::spawn(move || {
            // OCR はワーカーで COM 初期化が必要（watch のワーカーと同じ）
            let _ = unsafe {
                windows::Win32::System::WinRT::RoInitialize(
                    windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
                )
            };
            // パニックしてもサイレントに消えず、エラーとして GUI へ通知する
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let img = match image::open(&path) {
                    Ok(im) => im.to_rgba8(),
                    Err(e) => {
                        let _ = tx.send(GuiEvent::Error(format!("open error: {path}: {e}")));
                        return;
                    }
                };
                if !crate::is_result_screen(&img) {
                    // リザルト画面以外: 静かにスキップ（ログペイン廃止のため通知しない）
                    return;
                }
                match crate::analyze(&img, &masters, false, "gui_crops") {
                    Ok(rec) => match csvout::append_record(&csv, &rec) {
                        Ok(()) => {
                            let _ = tx.send(GuiEvent::Record(Box::new(rec)));
                        }
                        Err(e) => {
                            let _ = tx.send(GuiEvent::Error(format!("csv error: {e}")));
                        }
                    },
                    Err(e) => {
                        let _ = tx.send(GuiEvent::Error(format!("analyze error: {path}: {e}")));
                    }
                }
            }));
            if result.is_err() {
                let _ = tx.send(GuiEvent::Error(format!("worker panicked: {path}")));
            }
        });
    });

    // 「Clip watch」チェックボタン: クリップボード常駐監視の on/off（多重開始しない・Screen watch と排他）
    let handle_slot2 = handle_slot.clone();
    let screen_slot_clip = screen_slot.clone();
    let mut screen_chk_clip = screen_chk.clone();
    let tx_clip = tx.clone();
    let clip_self = clip_chk.clone();
    clip_chk.set_callback(move |_| {
        if clip_self.is_checked() {
            // Screen watch 実行中: 拒否してチェックを戻す
            if screen_slot_clip.borrow().is_some() {
                clip_self.set_checked(false);
                let _ = tx_clip.send(GuiEvent::Error(
                    "Clip watch not started: Screen watch is running".to_string(),
                ));
                return;
            }
            let mut slot = handle_slot2.borrow_mut();
            if slot.is_some() {
                return;
            }
            let handle = start_watch(&csv2, master2.clone(), wtx2.clone());
            *slot = Some(handle);
            drop(slot);
            // 排他: クリップボード監視中は Screen watch チェックを無効化
            screen_chk_clip.deactivate();
        } else {
            let h = handle_slot2.borrow_mut().take();
            if let Some(h) = h {
                h.stop();
            }
            screen_chk_clip.activate();
        }
    });

    // 「Screen watch」チェックボタン: 画面キャプチャ常駐監視の on/off（1秒間隔、検知後 0.5 秒収束待ち）。
    // クリップボード監視と排他: 実行中は Clip watch を無効化し、逆方向の開始は拒否する。
    let screen_slot2 = screen_slot.clone();
    let handle_chk = handle_slot.clone();
    let mut clip_chk_self = clip_chk.clone();
    let tx_chk = tx.clone();
    let wtx3 = wtx.clone();
    let chk_self = screen_chk.clone();
    screen_chk.set_callback(move |_| {
        if chk_self.is_checked() {
            // クリップボード監視実行中: 拒否してチェックを戻す
            if handle_chk.borrow().is_some() {
                chk_self.set_checked(false);
                let _ = tx_chk.send(GuiEvent::Error(
                    "Screen watch not started: Clip watch is running".to_string(),
                ));
                return;
            }
            let handle = start_screen_watch(&csv3, master3.clone(), wtx3.clone());
            *screen_slot2.borrow_mut() = Some(handle);
            // 排他: 画面監視中は Clip watch チェックを無効化
            clip_chk_self.deactivate();
        } else {
            let h = screen_slot2.borrow_mut().take();
            if let Some(h) = h {
                h.stop();
            }
            clip_chk_self.activate();
        }
    });

    // デバッグ: 起動 1 秒後にオフスクリーン描画して PNG 保存し終了
    if let Some(path) = shot_path {
        let path = path.to_string();
        add_timeout3(1.0, move |_| {
            let sur = fltk::surface::ImageSurface::new(win.width(), win.height(), false);
            fltk::surface::ImageSurface::push_current(&sur);
            fltk::draw::set_draw_color(fltk::enums::Color::White);
            fltk::draw::draw_rectf(0, 0, win.width(), win.height());
            sur.draw(&win, 0, 0);
            if let Some(img) = sur.image() {
                // フltk の RGB データを image クレートへ変換して PNG 保存
                let (data, w, h) = unsafe { img.into_parts() };
                if let Some(out) = image::RgbImage::from_raw(w as u32, h as u32, data) {
                    let _ = out.save(&path);
                }
            }
            fltk::surface::ImageSurface::pop_current();
            std::process::exit(0);
        });
    }

    // イベントループ: ウィンドウを閉じるまでブロックする
    let _ = fltk::app::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rec(detailed: bool) -> csvout::Record {
        let mut rec = csvout::Record::default();
        rec.song_id = "51".to_string();
        rec.difficulty = "4".to_string();
        rec.score = "095192117".to_string();
        rec.ocr_title = "ygghtrasir".to_string();
        rec.ocr_artist = "ikaruqa_nex".to_string();
        rec.detailed = detailed;
        if detailed {
            rec.tap_exact_plus = "285".to_string();
            rec.hold_exact_plus = "443".to_string();
            rec.field_exact_plus = "324".to_string();
            rec.flick_exact_plus = "252".to_string();
            rec.tap_early_exact = "82".to_string();
            rec.tap_break = "0".to_string();
        } else {
            rec.j_exact_plus = "1451".to_string();
            rec.j_exact = "178".to_string();
            rec.j_near = "83".to_string();
            rec.j_break = "40".to_string();
        }
        rec
    }

    fn master() -> Vec<SongEntry> {
        vec![SongEntry {
            song_id: 51,
            name: "ygghtrasir".to_string(),
            artist: "ikaruqa_nex".to_string(),
        }]
    }

    #[test]
    fn render_latest_simple_layout() {
        let out = render_latest(&sample_rec(false), &master());
        let lines: Vec<&str> = out.lines().collect();
        assert!(
            lines[0].starts_with("\"ygghtrasir\"\u{3000}OCR:\"ygghtrasir\""),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].starts_with("\"ikaruqa_nex\"\u{3000}OCR:\"ikaruqa_nex\""),
            "{}",
            lines[1]
        );
        assert_eq!(lines[2], "難易度：\"ULT\"");
        assert_eq!(lines[3], "スコア：\"095192117\"");
        assert_eq!(lines[4], "");
        assert!(lines[5].starts_with("EXACT+"), "{}", lines[5]);
        assert!(lines[5].contains("1451"));
        assert!(lines[8].contains("40"), "{}", lines[8]);
        assert!(!out.contains("TAP"), "簡易モードでは詳細グリッドを出さない");
    }

    #[test]
    fn render_latest_detailed_layout() {
        let out = render_latest(&sample_rec(true), &master());
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[5].contains("TAP") && lines[5].contains("FLICK"), "{}", lines[5]);
        assert!(lines[6].starts_with("EXACT+"), "{}", lines[6]);
        assert!(lines[6].contains("285") && lines[6].contains("443"), "{}", lines[6]);
        assert!(lines[9].contains("0"), "{}", lines[9]);
    }

    #[test]
    fn render_latest_unknown_difficulty_and_master() {
        let mut rec = sample_rec(false);
        rec.difficulty = "9".to_string();
        rec.song_id = "999".to_string();
        let out = render_latest(&rec, &master());
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[0].starts_with("\"?\""), "{}", lines[0]);
        assert_eq!(lines[2], "難易度：\"9\"");
    }
}