//! Phigros / In Falsus のリザルト画面スクリーンショットから最大単曲評価を読み取り、
//! CSV に追記するコンソールアプリ。
//!
//! 使い方:
//!   infalsus_rating.exe --image <png> [--csv out.csv] [--songs songs.json]
//!   infalsus_rating.exe [--csv out.csv] [--songs songs.json] [--gui]   (常時監視 / GUI)

mod csvout;
mod glyph;
mod gui;
mod ocr;
mod parse;
mod roi;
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

/// タイトル ROI の元画像で市松模様かを判定する (SPEC §3.1)。
/// 明色ピクセル比率 >= 0.7 かつ 孤立明色ブロック(8x8) >= 120 のとき true。
fn checkerboard_title(img: &RgbaImage) -> bool {
    let (x, y, w, h) = roi::to_absolute(roi::ROI_TITLE, img.width(), img.height());
    if w <= 0 || h <= 0 {
        return false;
    }
    let crop = image::imageops::crop_imm(img, x.max(0) as u32, y.max(0) as u32, w.max(1) as u32, h.max(1) as u32).to_image();
    let luma = |p: &image::Rgba<u8>| {
        (p.0[0] as u32 * 299 + p.0[1] as u32 * 587 + p.0[2] as u32 * 114) / 1000
    };
    let total: u32 = crop.pixels().count() as u32;
    if total == 0 {
        return false;
    }
    let light: u32 = crop.pixels().filter(|p| luma(*p) >= 200).count() as u32;
    if (light as f64) / (total as f64) < 0.7 {
        return false;
    }
    // 8x8 ブロック: 明色比率 >= 0.7 かつ隣接ブロックが明色でない = 孤立明色ブロック
    let bw = crop.width() / 8;
    let bh = crop.height() / 8;
    let mut isolated = 0u32;
    for by in 0..bh {
        for bx in 0..bw {
            let mut n = 0u32;
            let mut t = 0u32;
            for yy in 0..8 {
                for xx in 0..8 {
                    let px = crop.get_pixel(bx * 8 + xx, by * 8 + yy);
                    if luma(px) >= 200 {
                        n += 1;
                    }
                    t += 1;
                }
            }
            if t == 0 || (n as f64) / (t as f64) < 0.7 {
                continue;
            }
            let mut neighbor_light = false;
            for (dy, dx) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let nx = bx as i32 + dx;
                let ny = by as i32 + dy;
                if nx < 0 || ny < 0 || nx >= bw as i32 || ny >= bh as i32 {
                    continue;
                }
                let mut m = 0u32;
                for yy in 0..8 {
                    for xx in 0..8 {
                        let px = crop.get_pixel((nx as u32) * 8 + xx, (ny as u32) * 8 + yy);
                        if luma(px) >= 200 {
                            m += 1;
                        }
                    }
                }
                if m as f64 / 64.0 >= 0.7 {
                    neighbor_light = true;
                    break;
                }
            }
            if !neighbor_light {
                isolated += 1;
            }
        }
    }
    isolated >= 120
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
    master: &[SongEntry],
    _use_bits: bool,
    _crop_dir: &str,
) -> Result<Record, String> {
    let base = normalize_to_base(img);
    let templates = glyph::Templates::load(Path::new("templates")).ok_or("templates load failed")?;

    let mut rec = Record::default();
    rec.source = "manual".to_string();

    // 曲名・アーティスト名 -> songId
    let mut title = ocr_title_line(&base, roi::ROI_TITLE);
    let artist = ocr_title_line(&base, roi::ROI_ARTIST);
    if title.is_empty() && artist.is_empty() && checkerboard_title(img) {
        title = "\u{2593}".to_string();
    }
    if let Some(id) = songs::find_song_id(master, &title, &artist) {
        rec.song_id = id.to_string();
    }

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

    // バナー -> clear / clearType
    if let Some((clear, clear_type)) = read_banner(&base) {
        rec.clear = clear.to_string();
        rec.clear_type = clear_type.to_string();
    }

    // 残HP: clearType 1/2 のみ (SPEC §3.6)
    if rec.clear_type == "1" || rec.clear_type == "2" {
        rec.clear_hp = read_missgauge(&base, &templates);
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

    Ok(rec)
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
    let gui_mode = args.iter().any(|a| a == "--gui");

    // 曲マスタ読み込み（失敗時は空マスタで続行）
    let master = match songs::load_songs(songs_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("warning: song master load failed ({songs_path}): {e}");
            Vec::new()
        }
    };

    // GUI モード: FLTK ウィンドウで単発解析・ログ表示
    if gui_mode {
        gui::run_gui(csv_path, songs_path, master);
        return;
    }

    let Some(image_path) = image_path else {
        // 引数なし: クリップボード常時監視モード
        watch::run_watch(csv_path, master);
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
    match analyze(&img, &master, false, "crops") {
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