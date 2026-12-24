//! In Falsus のリザルト画面スクリーンショットから最大単曲評価を読み取り、
//! CSV に追記するコンソールアプリ。
//!
//! 使い方:
//!   infalsus_rating.exe [--csv out.csv] [--songs songs.json] [--charts charts.json]  (GUI デフォルト起動)
//!   infalsus_rating.exe --nogui [--csv out.csv] [--songs songs.json]       (ターミナル: クリップボード常駐監視)
//!   infalsus_rating.exe --nogui --watch-screen [--csv out.csv] [...]       (ターミナル: 画面キャプチャ常駐監視)
//!   infalsus_rating.exe --image <png> [--csv out.csv] [--songs songs.json] (単発解析)
//! ※ インスタンスは同時に1つまで（GUI とターミナルは同時に起動できない）。

// Windows GUI サブシステムでリンクする: Explorer からのダブルクリック起動時に
// 黒いコンソール窓が別プロセス（conhost.exe）として生成されるのを防ぐ。
// ターミナルから実行した場合は親コンソールを継承するため、ターミナルモードの
// 出力は従来どおり表示される。
#![windows_subsystem = "windows"]

mod csvout;
mod glyph;
mod gui;
mod ocr;
mod parse;
mod pipeline;
mod roi;
mod screen;
mod songs;
mod watch;

use std::path::Path;

use image::imageops::{resize, FilterType};
use image::RgbaImage;

use crate::csvout::Record;
use crate::songs::SongEntry;

/// 画像全体を基準解像度 (1920x1080) のピクセル密度へ正規化する (SPEC §2)。
/// scale = min(W/1920, H/1080) なので 1/scale 倍リサイズが基準密度と等価。
fn normalize_to_base(img: &RgbaImage) -> RgbaImage {
    let w = img.width() as f32;
    let h = img.height() as f32;
    let scale = (w / roi::BASE_W).min(h / roi::BASE_H);
    if (scale - 1.0).abs() < 1e-3 {
        return img.clone();
    }
    let nw = (w / scale).round().max(1.0) as u32;
    let nh = (h / scale).round().max(1.0) as u32;
    resize(img, nw, nh, FilterType::CatmullRom)
}

/// ROI を基準座標で切り出す（normalize 済み画像用）
fn crop_base(img: &RgbaImage, r: roi::Roi) -> RgbaImage {
    let (x, y, w, h) = (r.0.max(0) as u32, r.1.max(0) as u32, r.2.max(1) as u32, r.3.max(1) as u32);
    image::imageops::crop_imm(img, x, y, w, h).to_image()
}

/// 左上 DIVE RESULT を OCR し、リザルト画面かを判定する (SPEC §2)
pub(crate) fn is_result_screen(img: &RgbaImage) -> bool {
    let base = normalize_to_base(img);
    let prep = ocr::prepare(&base, (roi::ROI_DIVERESULT.0, roi::ROI_DIVERESULT.1, roi::ROI_DIVERESULT.2, roi::ROI_DIVERESULT.3), 3, 6, 1, -1);
    let words = match ocr::recognize(&prep) {
        Ok(w) => w,
        // OCR 失敗はリザルト画面以外とみなす (SPEC §2)
        Err(_) => return false,
    };
    let text: String = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    parse::is_result_screen_text(&text)
}

/// タイトル/アーティスト名を日本語優先 OCR で読む (SPEC §3.1, fixed=-2)
fn ocr_title_line(img: &RgbaImage, r: roi::Roi) -> String {
    let prep = ocr::prepare(img, (r.0, r.1, r.2, r.3), 2, 8, 0, -2);
    match ocr::recognize_ja(&prep) {
        Ok(words) => words.iter().map(|w| w.text.as_str()).collect(),
        Err(_) => String::new(),
    }
}

/// タイトル ROI の元画像で市松模様のブロック（▓ タイトル）かを判定する (SPEC §3.1)。
/// 明色（luma >= 200）ピクセルの bbox が ROI 中央のコンパクトな領域（幅 <= 0.5 ROI、
/// 高さ >= 0.6 ROI）を占め、かつ bbox 内充填率 >= 0.5（市松の暗ドットを含む）のとき true。
/// 通常のタイトルは薄い文字ストロークで bbox 内充填率が低い（~0.3）ため除外される。
fn checkerboard_title(img: &RgbaImage) -> bool {
    let (x, y, w, h) = roi::to_absolute(roi::ROI_TITLE, img.width(), img.height());
    if w <= 0 || h <= 0 {
        return false;
    }
    let crop = image::imageops::crop_imm(img, x.max(0) as u32, y.max(0) as u32, w.max(1) as u32, h.max(1) as u32).to_image();
    let luma = |p: &image::Rgba<u8>| {
        (p.0[0] as u32 * 299 + p.0[1] as u32 * 587 + p.0[2] as u32 * 114) / 1000
    };
    let (mut bx0, mut by0, mut bx1, mut by1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut light = 0u32;
    let cw = crop.width() as usize;
    for (sy, p) in crop.pixels().enumerate() {
        if luma(p) < 200 {
            continue;
        }
        light += 1;
        let sx = (sy % cw) as u32;
        let syi = (sy / cw) as u32;
        bx0 = bx0.min(sx);
        by0 = by0.min(syi);
        bx1 = bx1.max(sx);
        by1 = by1.max(syi);
    }
    if light == 0 {
        return false;
    }
    let bw = bx1 - bx0 + 1;
    let bh = by1 - by0 + 1;
    let fill = (light as f64) / (bw as f64 * bh as f64);
    let cx = (bx0 + bx1) as f64 / 2.0;
    let roi_cx = crop.width() as f64 / 2.0;
    fill >= 0.5
        && bh as f64 >= 0.6 * crop.height() as f64
        && bw as f64 <= 0.5 * crop.width() as f64
        && (cx - roi_cx).abs() <= 0.15 * crop.width() as f64
}

/// 難易度バッジの平均色から難易度値を返す (SPEC §3.2)
fn read_difficulty(base: &RgbaImage) -> Option<i32> {
    let crop = crop_base(base, roi::ROI_BADGE);
    let (mut sr, mut sg, mut sb, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for p in crop.pixels() {
        sr += p.0[0] as f32;
        sg += p.0[1] as f32;
        sb += p.0[2] as f32;
        n += 1.0;
    }
    if n <= 0.0 {
        return None;
    }
    let (h, s, v) = parse::rgb_to_hsv(sr / n, sg / n, sb / n);
    parse::difficulty_from_hue(h, s, v)
}

/// レベル数値（色タブ内・白数字）を読み取る (SPEC §3)。1..=20 の整数が
/// 読めない場合は None（チャート照合のフィルタ無効化に使う）。
fn read_level(base: &RgbaImage, t: &glyph::Templates) -> Option<u32> {
    let crop = crop_base(base, roi::ROI_LEVEL);
    let reads = t.read_numbers_level(&crop);
    reads
        .iter()
        .filter_map(|r| r.text.parse::<u32>().ok())
        .find(|v| (1..=20).contains(v))
}

/// SCORE 欄を読み取る。グリフ照合優先、空なら OCR フォールバック (SPEC §3.3)
fn read_score(base: &RgbaImage, t: &glyph::Templates) -> Option<i64> {
    let crop = crop_base(base, roi::ROI_SCORE);
    let reads = t.read_numbers_score(&crop);
    let joined: String = reads.iter().map(|r| r.text.as_str()).collect();
    if let Some(v) = parse::parse_score(&joined) {
        return Some(v);
    }
    let prep = ocr::prepare(base, (roi::ROI_SCORE.0, roi::ROI_SCORE.1, roi::ROI_SCORE.2, roi::ROI_SCORE.3), 2, 8, 1, -1);
    let words = ocr::recognize(&prep).ok()?;
    let text: String = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join("");
    parse::parse_score(&text)
}

/// MAX LINK 欄を読み取る (SPEC §3.4)
fn read_maxlink(base: &RgbaImage, t: &glyph::Templates) -> Option<i64> {
    let crop = crop_base(base, roi::ROI_MAXLINK);
    let reads = t.read_numbers(&crop);
    let joined: String = reads.iter().map(|r| r.text.as_str()).collect();
    parse::parse_int(&joined)
}

/// クリアバナーを読み取る (SPEC §3.5)
fn read_banner(base: &RgbaImage) -> Option<(i32, i32)> {
    let prep = ocr::prepare(base, (roi::ROI_BANNER.0, roi::ROI_BANNER.1, roi::ROI_BANNER.2, roi::ROI_BANNER.3), 2, 8, 1, -1);
    let words = ocr::recognize(&prep).ok()?;
    let text: String = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    parse::parse_banner(&text)
}

/// MISS GAUGE 数値を読み取る (SPEC §3.6)
fn read_missgauge(base: &RgbaImage, t: &glyph::Templates) -> String {
    let crop = crop_base(base, roi::ROI_MISSGAUGE);
    let reads = t.read_numbers_mg(&crop);
    reads.iter().map(|r| r.text.as_str()).collect()
}

/// バナー OCR 失敗時のフォールバック: 判定数（j_*）と MISS GAUGE から推定する
fn infer_clear(rec: &Record, base: &RgbaImage, t: &glyph::Templates) -> Option<(i32, i32)> {
    let ep: i64 = rec.j_exact_plus.parse().ok()?;
    let e: i64 = rec.j_exact.parse().ok()?;
    let n: i64 = rec.j_near.parse().ok()?;
    let b: i64 = rec.j_break.parse().ok()?;
    // BREAK がある場合のみ MISS GAUGE の符号が要る
    let hp = if b != 0 {
        read_missgauge(base, t).parse().ok()
    } else {
        None
    };
    parse::infer_clear_from_judgments(ep, e, n, b, hp)
}

/// 判定4行を読み取り classify_judge へ渡す (SPEC §3.7)
fn read_judge_rows(base: &RgbaImage, t: &glyph::Templates) -> Vec<Vec<(i64, f32)>> {
    let mut rows: Vec<Vec<(i64, f32)>> = Vec::new();
    for &(y0, y1) in &roi::JUDGE_ROWS {
        let w = (roi::JUDGE_X1 - roi::JUDGE_X0).max(1) as u32;
        let h = (y1 - y0).max(1) as u32;
        let crop = image::imageops::crop_imm(base, roi::JUDGE_X0.max(0) as u32, y0.max(0) as u32, w, h).to_image();
        let reads = t.read_numbers(&crop);
        let mut row = Vec::new();
        for r in reads {
            if let Some(v) = parse::parse_int(&r.text) {
                let cx = roi::JUDGE_X0 as f32 + (r.x0 as f32 + r.x1 as f32) / 2.0;
                row.push((v, cx));
            }
        }
        rows.push(row);
    }
    rows
}

/// リザルト画面画像を 1 レコードへ解析する (SPEC §3)
pub(crate) fn analyze(
    img: &RgbaImage,
    masters: &songs::Masters,
    _use_bits: bool,
    _crop_dir: &str,
) -> Result<Record, String> {
    let base = normalize_to_base(img);
    let templates = glyph::Templates::load(Path::new("templates")).ok_or("templates load failed")?;

    let mut rec = Record::default();
    rec.source = "manual".to_string();
    // recordAt: 解析時点の現在 UNIX 時間（ミリ秒）
    rec.record_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_default();

    // 曲名・アーティスト名 -> songId
    let mut title = ocr_title_line(&base, roi::ROI_TITLE);
    let artist = ocr_title_line(&base, roi::ROI_ARTIST);
    if title.is_empty() && artist.is_empty() && checkerboard_title(img) {
        title = "\u{2593}".to_string();
    }
    // GUI の直近レコード詳細ビュー用（CSV 列ではない）
    rec.ocr_title = title.clone();
    rec.ocr_artist = artist.clone();

    // 難易度
    if let Some(d) = read_difficulty(&base) {
        rec.difficulty = d.to_string();
    }

    // SCORE / MAX LINK
    if let Some(v) = read_score(&base, &templates) {
        rec.score = v.to_string();
    }
    if let Some(v) = read_maxlink(&base, &templates) {
        rec.max_combo = csvout::opt_i64(Some(v));
    }

    // 判定数値
    let rows = read_judge_rows(&base, &templates);
    let (detailed, cells) = parse::classify_judge(&rows);
    rec.detailed = detailed;
    let get = |ri: usize, ci: usize| -> Option<i64> {
        cells.get(ri).and_then(|r| r.get(ci)).copied().flatten()
    };
    if detailed {
        // tap / hold / field / flick の4列
        for ci in 0..4usize {
            let ep = csvout::opt_i64(get(0, ci));
            let ee = csvout::opt_i64(get(1, ci));
            let en = csvout::opt_i64(get(2, ci));
            let br = csvout::opt_i64(get(3, ci));
            match ci {
                0 => { rec.tap_exact_plus = ep; rec.tap_early_exact = ee; rec.tap_early_near = en; rec.tap_break = br; }
                1 => { rec.hold_exact_plus = ep; rec.hold_early_exact = ee; rec.hold_early_near = en; rec.hold_break = br; }
                2 => { rec.field_exact_plus = ep; rec.field_early_exact = ee; rec.field_early_near = en; rec.field_break = br; }
                _ => { rec.flick_exact_plus = ep; rec.flick_early_exact = ee; rec.flick_early_near = en; rec.flick_break = br; }
            }
        }
        // j_* は4列の和（いずれか欠けていれば空欄）
        let sum = |idx: usize| -> Option<i64> {
            let mut acc = 0i64;
            for ci in 0..4 {
                acc += get(idx, ci)?;
            }
            Some(acc)
        };
        rec.j_exact_plus = csvout::opt_i64(sum(0));
        rec.j_exact = csvout::opt_i64(sum(1));
        rec.j_near = csvout::opt_i64(sum(2));
        rec.j_break = csvout::opt_i64(sum(3));
    } else {
        rec.j_exact_plus = csvout::opt_i64(get(0, 0));
        rec.j_exact = csvout::opt_i64(get(1, 0));
        rec.j_near = csvout::opt_i64(get(2, 0));
        rec.j_break = csvout::opt_i64(get(3, 0));
    }

    // クリア状況 -> clear / clearType。判定数値の後で判定する（フォールバックに使う）。
    // 1) バナー OCR（主）。2) 失敗時は判定数から推定（BREAK 0 かつ EXACT/NEAR 0 ->
    //    PERFECT DIVE(2,4)、BREAK 0 -> FULL LINK(2,3)、それ以外は MISS GAUGE の符号)。
    let pair = read_banner(&base).or_else(|| infer_clear(&rec, &base, &templates));
    if let Some((clear, clear_type)) = pair {
        rec.clear = clear.to_string();
        rec.clear_type = clear_type.to_string();
    }

    // 残HP: clearType 1/2 のみ (SPEC §3.6)
    if rec.clear_type == "1" || rec.clear_type == "2" {
        rec.clear_hp = read_missgauge(&base, &templates);
    }

    // 曲名・アーティスト名 -> songId。charts.json の (難易度, レベル, ノーツ数)
    // でマスタを絞り込んでから照合する。ノーツ数 = 判定数の和
    // (j_exactPlus〜j_break、4 種すべて読めた場合のみ)。プールは優先順に
    // (level+notes) → (level) → 全マスタ の順で試み、1 段でも後退したら警告する
    // (SPEC §3)。
    let notes_total: Option<u32> =
        match [
            rec.j_exact_plus.parse::<i64>(),
            rec.j_exact.parse::<i64>(),
            rec.j_near.parse::<i64>(),
            rec.j_break.parse::<i64>(),
        ] {
            [Ok(a), Ok(b), Ok(c), Ok(d)] if [a, b, c, d].iter().all(|v| *v >= 0) => {
                Some((a + b + c + d) as u32)
            }
            _ => None,
        };
    let label = songs::difficulty_label(&rec.difficulty);
    let level = read_level(&base, &templates);
    let pool_of = |notes: Option<u32>| -> Vec<SongEntry> {
        let Some(lv) = level else {
            return Vec::new();
        };
        let candidates = songs::filter_chart_ids(&masters.charts, &label, lv, notes);
        if candidates.is_empty() {
            return Vec::new();
        }
        masters
            .songs
            .iter()
            .filter(|s| candidates.contains(&s.song_id))
            .cloned()
            .collect()
    };
    let pools: [(&str, Vec<SongEntry>); 3] = [
        ("level+notes", pool_of(notes_total)),
        ("level", pool_of(None)),
        ("full", masters.songs.clone()),
    ];
    let mut id = None;
    let mut used = 0usize;
    for (i, (_, pool)) in pools.iter().enumerate() {
        // 空プール（フィルタ不一致）は警告せず次へ進む
        if pool.is_empty() && i > 0 {
            continue;
        }
        if let Some(v) = songs::find_song_id(pool, &title, &artist) {
            id = Some(v);
            used = i;
            break;
        }
    }
    if used > 0 {
        eprintln!("warning: song match fell back to '{}' master pool", pools[used].0);
    }
    if let Some(id) = id {
        rec.song_id = id.to_string();
    }

    Ok(rec)
}

/// シングルインスタンスロック: GUI とターミナル（コンソールモード）の同時起動を防ぐ。
/// セッションローカルな名前付きミューテックスを取得し、既に実行中のインスタンスが
/// いる場合は false を返す（取得失敗時はフェイルオープンで許可する）。
fn acquire_single_instance() -> bool {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let h = match CreateMutexW(
            None,
            false,
            windows::core::w!("Local\\infalsus_rating_instance"),
        ) {
            Ok(h) => h,
            Err(_) => return true,
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return false;
        }
        // ハンドルはクローズしない（プロセス終了時に OS が解放する）
        let _keep = h;
        true
    }
}

/// シングルインスタンスロックを取得する。競合時はモードに応じて通知して終了する。
fn ensure_single_instance(gui: bool) {
    if acquire_single_instance() {
        return;
    }
    if gui {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                None,
                windows::core::w!("既にインスタンスが実行中です。\nGUI とターミナルは同時に起動できません。"),
                windows::core::w!("In Falsus Rating Recorder"),
                windows::Win32::UI::WindowsAndMessaging::MB_OK,
            );
        }
    } else {
        eprintln!("another instance is already running (GUI and terminal cannot run simultaneously).");
    }
    std::process::exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // 引数解析: --image <path>, --csv <path>, --songs <path>, --gui
    let image_path = args
        .iter()
        .position(|a| a == "--image")
        .and_then(|i| args.get(i + 1));
    let csv_path = args
        .iter()
        .position(|a| a == "--csv")
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
        .unwrap_or("infalsus_rating.csv");
    let songs_path = args
        .iter()
        .position(|a| a == "--songs")
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
        .unwrap_or("songs.json");
    let charts_path = args
        .iter()
        .position(|a| a == "--charts")
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
        .unwrap_or("charts.json");
    let nogui = args.iter().any(|a| a == "--nogui");

    // 曲マスタ読み込み（失敗時は空マスタで続行）
    let master = match songs::load_songs(songs_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("warning: song master load failed ({songs_path}): {e}");
            Vec::new()
        }
    };
    // チャートマスタ読み込み（失敗時は空で続行＝照合フィルタ無効）
    let charts = match songs::load_charts(charts_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("warning: chart master load failed ({charts_path}): {e}");
            Vec::new()
        }
    };
    let masters = songs::Masters {
        songs: master,
        charts,
    };

    // デバッグ: プライマリ画面を 1 回キャプチャして PNG 保存し終了
    if let Some(i) = args.iter().position(|a| a == "--screen-shot") {
        if let Some(p) = args.get(i + 1) {
            if let Err(e) = screen::screen_shot(p) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
            return;
        }
    }

    let Some(image_path) = image_path else {
        // --watch-screen: 画面キャプチャ常駐監視モード（ターミナル表示）
        if args.iter().any(|a| a == "--watch-screen") {
            ensure_single_instance(false);
            screen::run_screen_watch(csv_path, masters);
            return;
        }
        // --nogui: クリップボード常駐監視モード（ターミナル表示）
        if nogui {
            ensure_single_instance(false);
            watch::run_watch(csv_path, masters);
            return;
        }
        // 引数なし: GUI デフォルト起動
        ensure_single_instance(true);
        let shot = args
            .iter()
            .position(|a| a == "--gui-shot")
            .and_then(|i| args.get(i + 1))
            .map(|s| s.as_str());
        gui::run_gui(csv_path, songs_path, masters, shot);
        return;
    };

    // 単発解析モード（既存動作を維持）
    let img = match image::open(image_path) {
        Ok(im) => im.to_rgba8(),
        Err(e) => {
            eprintln!("error: cannot open image {image_path}: {e}");
            std::process::exit(1);
        }
    };
    if !is_result_screen(&img) {
        println!("skip: {image_path} is not a result screen");
        std::process::exit(0);
    }
    match analyze(&img, &masters, false, "crops") {
        Ok(rec) => {
            if let Err(e) = csvout::append_record(csv_path, &rec) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
            println!(
                "appended: songId={} difficulty={} clearType={} score={}",
                rec.song_id, rec.difficulty, rec.clear_type, rec.score
            );
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// レベル数値読み取り: 実例画像の右上タブ（result1=12 / result_EVO=7 /
    /// result_failed=13（DIVE FAILED 画面の '3' 分断回帰） / result_▓=13）
    #[test]
    fn read_level_from_result_examples() {
        let t = glyph::Templates::load(Path::new("templates")).expect("templates load");
        for (path, expect) in [
            ("result_examples/result1.png", 12u32),
            ("result_examples/result_EVO.png", 7),
            ("result_examples/result_failed.png", 13),
            ("result_examples/result_▓.png", 13),
        ] {
            let img = match image::open(path) {
                Ok(im) => im.to_rgba8(),
                Err(e) => {
                    eprintln!("skip {path}: {e}");
                    continue;
                }
            };
            let base = normalize_to_base(&img);
            assert_eq!(read_level(&base, &t), Some(expect), "level read: {path}");
        }
    }

    /// recordAt: 解析時点の現在 UNIX 時間（ミリ秒）が写入される
    #[test]
    fn record_at_is_unix_millis() {
        let img = image::open("result_examples/result1.png")
            .expect("open")
            .to_rgba8();
        let masters = songs::Masters {
            songs: songs::load_songs("songs.json").expect("songs"),
            charts: songs::load_charts("charts.json").expect("charts"),
        };
        let rec = analyze(&img, &masters, false, "").expect("analyze");
        let ms: u128 = rec.record_at.parse().expect("record_at numeric");
        // 2020-01-01 以降
        assert!(ms >= 1_577_836_800_000, "record_at too old: {ms}");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        assert!(ms <= now, "record_at in the future: {ms} > {now}");
    }

    /// ▓ タイトル（市松ブロック）の実例: songId=71 へ照合する (SPEC §3.1)
    #[test]
    fn analyze_block_title_song() {
        let img = match image::open("result_examples/result_▓.png") {
            Ok(im) => im.to_rgba8(),
            Err(e) => {
                eprintln!("skip: {e}");
                return;
            }
        };
        // 通常タイトルの実例は市松判定されないこと
        let r1 = image::open("result_examples/result1.png").unwrap().to_rgba8();
        assert!(!checkerboard_title(&r1), "result1 must not be checkerboard");
        let masters = songs::Masters {
            songs: songs::load_songs("songs.json").expect("songs.json"),
            charts: songs::load_charts("charts.json").expect("charts.json"),
        };
        let rec = crate::analyze(&img, &masters, false, "crops").expect("analyze");
        assert_eq!(rec.ocr_title, "▓");
        assert_eq!(rec.song_id, "71", "block title must match master name ▓");
        assert_eq!(rec.difficulty, "4");
    }
}