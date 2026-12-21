mod csvout;
mod glyph;
mod ocr;
mod parse;
mod roi;
mod songs;
mod watch;

use image::RgbaImage;

/// 任意解像度を基準解像度 (1920x1080) のピクセル密度へ正規化する。
/// ROI 座標変換は中央相対スケールで等価なので、全体を 1/scale 倍して
/// 前処理・グリフ照合が基準密度で動作するようにする（1080p なら無変換）。
fn normalize_to_base(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let scale = (w / roi::BASE_W).min(h / roi::BASE_H);
    if !(scale > 0.0) || (scale - 1.0).abs() < 0.001 {
        return img.clone();
    }
    let nw = (w / scale).round().max(1.0) as u32;
    let nh = (h / scale).round().max(1.0) as u32;
    image::imageops::resize(img, nw, nh, image::imageops::FilterType::Lanczos3)
}

/// Phase2: 画像がリザルト画面か判定する（左上 DIVE RESULT タイトルのOCR）
pub(crate) fn is_result_screen(img: &RgbaImage) -> bool {
    let norm = normalize_to_base(img);
    let abs = roi::to_absolute(roi::ROI_DIVERESULT, norm.width(), norm.height());
    let pre = ocr::prepare(&norm, abs, 2, 8, 0, -1);
    let Ok(words) = ocr::recognize(&pre) else {
        return false;
    };
    let text: String = words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    parse::is_result_screen_text(&text)
}

/// 平均色を計算して難易度判定に回す
fn badge_difficulty(img: &RgbaImage, abs: (i32, i32, i32, i32)) -> Option<i32> {
    let (x, y, w, h) = abs;
    if w <= 0 || h <= 0 {
        return None;
    }
    let crop = image::imageops::crop_imm(img, x.max(0) as u32, y.max(0) as u32, w as u32, h as u32).to_image();
    let mut r = 0.0f32;
    let mut g = 0.0f32;
    let mut b = 0.0f32;
    let mut n = 0.0f32;
    for p in crop.pixels() {
        r += p[0] as f32;
        g += p[1] as f32;
        b += p[2] as f32;
        n += 1.0;
    }
    if n == 0.0 {
        return None;
    }
    let (hue, sat, val) = parse::rgb_to_hsv(r / n, g / n, b / n);
    parse::difficulty_from_hue(hue, sat, val)
}

/// 市松模様(▓)判定の指標: (明色ピクセル比率, 孤立した小明色ブロックの数)
/// 元画像の解像度で判定する（基準密度へ落とすと市松模様が潰れるため）。
fn checkerboard_metrics(img: &RgbaImage, abs: (i32, i32, i32, i32)) -> (f64, usize) {
    let (x, y, w, h) = abs;
    let crop = image::imageops::crop_imm(
        img,
        x.max(0) as u32,
        y.max(0) as u32,
        w.max(1) as u32,
        h.max(1) as u32,
    )
    .to_image();
    let gray = image::DynamicImage::ImageRgba8(crop).to_luma8();
    let (gw, gh) = (gray.width() as usize, gray.height() as usize);
    let raw = gray.as_raw();
    let mut mask = vec![false; gw * gh];
    let mut bright = 0usize;
    let (mut min_x, mut min_y) = (usize::MAX, usize::MAX);
    let (mut max_x, mut max_y) = (0usize, 0usize);
    for y in 0..gh {
        for x in 0..gw {
            let i = y * gw + x;
            mask[i] = raw[i] >= 128;
            if mask[i] {
                bright += 1;
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }
    if bright == 0 || max_x < min_x || max_y < min_y {
        return (0.0, 0);
    }
    let bw = max_x - min_x + 1;
    let bh = max_y - min_y + 1;
    // 4近傍が暗い孤立ブロック（市松セル）を数える（バウンディングボックス内）
    let mut seen = vec![false; gw * gh];
    let mut stack: Vec<usize> = Vec::new();
    let mut blocks = 0usize;
    for start in 0..gw * gh {
        if seen[start] || !mask[start] {
            continue;
        }
        stack.clear();
        stack.push(start);
        seen[start] = true;
        let mut size = 0usize;
        while let Some(i) = stack.pop() {
            size += 1;
            if size > 64 {
                break;
            }
            let px = i % gw;
            let py = i / gw;
            if px > 0 && !seen[i - 1] && mask[i - 1] {
                seen[i - 1] = true;
                stack.push(i - 1);
            }
            if px + 1 < gw && !seen[i + 1] && mask[i + 1] {
                seen[i + 1] = true;
                stack.push(i + 1);
            }
            if py > 0 && !seen[i - gw] && mask[i - gw] {
                seen[i - gw] = true;
                stack.push(i - gw);
            }
            if py + 1 < gh && !seen[i + gw] && mask[i + gw] {
                seen[i + gw] = true;
                stack.push(i + gw);
            }
        }
        if size >= 2 {
            blocks += 1;
        }
    }
    let coverage = bright as f64 / (bw * bh) as f64;
    (coverage, blocks)
}

/// 1画像を解析してCSVレコードを返す
pub(crate) fn analyze(
    img: &RgbaImage,
    master: &[songs::SongEntry],
    debug: bool,
    debug_dir: &str,
) -> Result<csvout::Record, String> {
    // ▓ の市松模様判定は元画像の解像度が必要（基準密度へ落とすと潰れる）
    let orig = img;
    let title_abs_native = roi::to_absolute(roi::ROI_TITLE, orig.width(), orig.height());
    // 4K 等 high-DPI 画像を基準密度へ正規化してから解析する
    let norm = normalize_to_base(img);
    let img = &norm;
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let scale = (iw as f32 / roi::BASE_W).min(ih as f32 / roi::BASE_H);

    let save_debug = |name: &str, im: &RgbaImage| -> Result<(), String> {
        if debug {
            let path = format!("{debug_dir}/{name}.png");
            im.save(&path).map_err(|e| format!("debug save error: {e}"))?;
        }
        Ok(())
    };

    // --- 曲名 / アーティスト ---
    let title_abs = roi::to_absolute(roi::ROI_TITLE, iw as u32, ih as u32);
    let title_img = ocr::prepare(img, title_abs, 2, 8, 0, -2);
    save_debug("title", &title_img)?;
    // 漢字タイトルに対応するため日本語優先の OCR エンジンを使う
    let title_words = ocr::recognize_ja(&title_img).map_err(|e| e.to_string())?;
    let mut title: String = title_words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    let artist_abs = roi::to_absolute(roi::ROI_ARTIST, iw as u32, ih as u32);
    let artist_img = ocr::prepare(img, artist_abs, 2, 8, 0, -2);
    save_debug("artist", &artist_img)?;
    let artist_words = ocr::recognize_ja(&artist_img).map_err(|e| e.to_string())?;
    let artist: String = artist_words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // 曲名・アーティスト名がともに OCR で読めない場合のみ市松模様の記号タイトル
    // （▓ など）をブロック数で識別する（漢字タイトルはアーティスト名が読めるため誤爆しない）
    if title.is_empty() && artist.is_empty() {
        let (coverage, blocks) = checkerboard_metrics(orig, title_abs_native);
        let cb = coverage >= 0.7 && blocks >= 120;
        if debug {
            println!("checkerboard={cb} coverage={coverage:.2} blocks={blocks}");
        }
        if cb {
            title = "▓".to_string();
        }
    }

    let song_id = songs::find_song_id(master, &title, &artist);

    // --- MAX LINK ---
    let ml_abs = roi::to_absolute(roi::ROI_MAXLINK, iw as u32, ih as u32);
    let ml_img = ocr::prepare(img, ml_abs, 3, 8, 0, -1);
    save_debug("maxlink", &ml_img)?;
    let ml_words = ocr::recognize(&ml_img).map_err(|e| e.to_string())?;
    let max_combo = ml_words.iter().find_map(|w| parse::parse_int(&w.text));

    // --- SCORE: グリフ・テンプレート照合で読み取り（OCR は Glow で1桁落ちることがある） ---
    let tpl = glyph::Templates::load(std::path::Path::new("templates"));
    if debug {
        if let Some(t) = &tpl {
            t.debug_lower_cx();
        }
    }
    let sc_abs = roi::to_absolute(roi::ROI_SCORE, iw as u32, ih as u32);
    let sc_raw = image::imageops::crop_imm(
        img,
        sc_abs.0.max(0) as u32,
        sc_abs.1.max(0) as u32,
        sc_abs.2.max(1) as u32,
        sc_abs.3.max(1) as u32,
    )
    .to_image();
    save_debug("score_raw", &sc_raw)?;
    if debug {
        glyph::debug_components(&sc_raw);
        if let Some(t) = &tpl {
            t.debug_read(&sc_raw, "score", glyph::detect_invert(&sc_raw), glyph::otsu_thresh(&sc_raw), 4, 999, 14, 34, 17, 18, false);
        }
    }
    let score = tpl
        .as_ref()
        .and_then(|t| {
            let text: String = t
                .read_numbers_score(&sc_raw)
                .iter()
                .map(|n| n.text.as_str())
                .collect();
            if debug {
                println!("score glyph text: {text:?}");
            }
            parse::parse_score(&text)
        })
        .or_else(|| {
            // フォールバック: OCR
            let sc_img = ocr::prepare(img, sc_abs, 3, 8, 1, -1);
            save_debug("score", &sc_img).ok()?;
            let sc_words = ocr::recognize(&sc_img).ok()?;
            let sc_text: String = sc_words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join("");
            parse::parse_score(&sc_text)
        });

    // --- 判定: グリフ・テンプレート照合で読み取り（OCR は細い数字で不安定） ---
    // 固定閾値(130)で背景(≤40)と数値(≥150)を分離する
    let mut judge_rows: Vec<Vec<(i64, f32)>> = Vec::new();
    if let Some(tpl) = &tpl {
        for (ri, &(ry0, ry1)) in roi::JUDGE_ROWS.iter().enumerate() {
            let row_roi = roi::Roi(roi::JUDGE_X0, ry0, roi::JUDGE_X1 - roi::JUDGE_X0, ry1 - ry0);
            let r_abs = roi::to_absolute(row_roi, iw as u32, ih as u32);
            let r_img = image::imageops::crop_imm(
                img,
                r_abs.0.max(0) as u32,
                r_abs.1.max(0) as u32,
                r_abs.2.max(1) as u32,
                r_abs.3.max(1) as u32,
            )
            .to_image();
            save_debug(&format!("judge_row{ri}"), &r_img)?;
            if debug {
                let (th, inv, n_all, n_pass) = glyph::debug_components(&r_img);
                println!("judge row{ri}: otsu={th} invert={inv} comps={n_all} pass={n_pass}");
                print!("{}", glyph::debug_matrix(tpl, &r_img, false, None));
            }
            let mut ints: Vec<(i64, f32)> = Vec::new();
            for nr in tpl.read_numbers(&r_img) {
                if debug {
                    println!("judge row{ri} glyph: {:?} x={}..{}", nr.text, nr.x0, nr.x1);
                }
                if let Some(v) = parse::parse_int(&nr.text) {
                    let cx = ((r_abs.0 as u32) + (nr.x0 + nr.x1) / 2) as f32 / scale;
                    ints.push((v, cx));
                }
            }
            judge_rows.push(ints);
        }
    }
    let (detailed, cells) = parse::classify_judge(&judge_rows);

    // --- バナー ---
    let bn_abs = roi::to_absolute(roi::ROI_BANNER, iw as u32, ih as u32);
    let bn_img = ocr::prepare(img, bn_abs, 2, 8, 0, -1);
    save_debug("banner", &bn_img)?;
    let bn_words = ocr::recognize(&bn_img).map_err(|e| e.to_string())?;
    let bn_text: String = bn_words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let banner = parse::parse_banner(&bn_text);

    // --- MISS GAUGE: グリフ読み取りで数値を取得（詳細レイアウト） ---
    let mg_abs = roi::to_absolute(roi::ROI_MISSGAUGE, iw as u32, ih as u32);
    let mg_img = image::imageops::crop_imm(
        img,
        mg_abs.0.max(0) as u32,
        mg_abs.1.max(0) as u32,
        mg_abs.2.max(1) as u32,
        mg_abs.3.max(1) as u32,
    )
    .to_image();
    save_debug("missgauge", &mg_img)?;
    let mg_invert = glyph::detect_invert(&mg_img);
    let mut mg_thresh = glyph::otsu_thresh(&mg_img);
    if !mg_invert && mg_thresh < 220 {
        mg_thresh = 220;
    }
    if debug {
        let reads: Vec<String> = tpl
            .as_ref()
            .map(|t| {
                t.read_numbers_mg(&mg_img)
                    .iter()
                    .map(|n| format!("{}@{}..{}", n.text, n.x0, n.x1))
                    .collect()
            })
            .unwrap_or_default();
        println!("mg reads: {reads:?}");
        if let Some(t) = tpl.as_ref() {
            print!(
                "{}",
                glyph::debug_matrix(t, &mg_img, mg_invert, Some(mg_thresh))
            );
        }
    }
    let mg_val = tpl
        .as_ref()
        .and_then(|t| t.read_numbers_mg(&mg_img).first().map(|n| n.text.clone()))
        .and_then(|s| parse::parse_int(&s));

    // --- 難易度バッジ ---
    let bd_abs = roi::to_absolute(roi::ROI_BADGE, iw as u32, ih as u32);
    if debug {
        let crop = image::imageops::crop_imm(
            img,
            bd_abs.0.max(0) as u32,
            bd_abs.1.max(0) as u32,
            bd_abs.2.max(1) as u32,
            bd_abs.3.max(1) as u32,
        )
        .to_image();
        save_debug("badge", &crop)?;
    }
    let difficulty = badge_difficulty(img, bd_abs);

    // --- レコード構築 ---
    let mut rec = csvout::Record::default();
    // 理想出力例 (result_examples/results_*.csv) 準拠: source は manual
    rec.source = "manual".to_string();
    rec.song_id = csvout::opt_u32(song_id);
    rec.difficulty = csvout::opt_i64(difficulty.map(|d| d as i64));
    if let Some((clear, clear_type)) = banner {
        rec.clear = clear.to_string();
        rec.clear_type = clear_type.to_string();
        // clearHp は clearType 1,2 のみ読み取る
        if clear_type == 1 || clear_type == 2 {
            rec.clear_hp = csvout::opt_i64(mg_val);
        }
    }
    rec.max_combo = csvout::opt_i64(max_combo);
    rec.score = csvout::opt_i64(score);

    if detailed {
        // 行: 0=EXACT+(上段), 1=EXACT(下段), 2=NEAR, 3=BREAK
        // 列: 0=tap, 1=hold, 2=field, 3=flick
        // 期待CSV準拠: 下段EXACT->earlyExact, NEAR->earlyNear
        let set = |field: &mut String, row: usize, col: usize| {
            *field = csvout::opt_i64(cells[row][col]);
        };
        set(&mut rec.tap_exact_plus, 0, 0);
        set(&mut rec.tap_early_exact, 1, 0);
        set(&mut rec.tap_early_near, 2, 0);
        set(&mut rec.tap_break, 3, 0);
        set(&mut rec.hold_exact_plus, 0, 1);
        set(&mut rec.hold_early_exact, 1, 1);
        set(&mut rec.hold_early_near, 2, 1);
        set(&mut rec.hold_break, 3, 1);
        set(&mut rec.field_exact_plus, 0, 2);
        set(&mut rec.field_early_exact, 1, 2);
        set(&mut rec.field_early_near, 2, 2);
        set(&mut rec.field_break, 3, 2);
        set(&mut rec.flick_exact_plus, 0, 3);
        set(&mut rec.flick_early_exact, 1, 3);
        set(&mut rec.flick_early_near, 2, 3);
        set(&mut rec.flick_break, 3, 3);
        // 詳細表示時は判定種別ごとの4列(tap/hold/field/flick)の和を j_exactPlus~j_break に記載する。
        // いずれかの列が読めない(None)場合は合計が不確定のため空欄とする。
        let row_sum = |row: usize| -> Option<i64> {
            let mut sum = 0i64;
            for col in 0..4 {
                sum += cells[row][col]?;
            }
            Some(sum)
        };
        rec.j_exact_plus = csvout::opt_i64(row_sum(0));
        rec.j_exact = csvout::opt_i64(row_sum(1));
        rec.j_near = csvout::opt_i64(row_sum(2));
        rec.j_break = csvout::opt_i64(row_sum(3));
    } else {
        rec.j_exact_plus = csvout::opt_i64(cells[0][0]);
        rec.j_exact = csvout::opt_i64(cells[1][0]);
        rec.j_near = csvout::opt_i64(cells[2][0]);
        rec.j_break = csvout::opt_i64(cells[3][0]);
    }
    // 重複排除判定用の表示モード（CSV列ではない）
    rec.detailed = detailed;

    println!("title: {title:?} artist: {artist:?}");
    println!(
        "songId={} difficulty={} banner={bn_text:?} maxCombo={max_combo:?} score={score:?} missgauge={mg_val:?} detailed={detailed}",
        rec.song_id, rec.difficulty
    );
    println!("cells: {cells:?}");
    Ok(rec)
}

/// デバッグ用: 任意PNGを前処理パラメータ付きでOCRしてWordを出力する
fn probe(path: &str, upscale: u32, pad: u32, dilate: u32, fixed: i32, save: Option<&str>) {
    let Ok(img) = image::open(path) else {
        eprintln!("probe open error: {path}");
        return;
    };
    let img = img.to_rgba8();
    let pre = ocr::prepare(
        &img,
        (0, 0, img.width() as i32, img.height() as i32),
        upscale,
        pad,
        dilate,
        fixed,
    );
    if let Some(p) = save {
        let _ = pre.save(p);
    }
    match ocr::recognize(&pre) {
        Ok(words) => {
            for w in &words {
                println!("{:?} ({},{})-({},{})", w.text, w.left, w.top, w.right, w.bottom);
            }
        }
        Err(e) => println!("ocr err: {e}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut image_path: Option<String> = None;
    let mut debug = false;
    let mut debug_dir = "debug_crops".to_string();
    let mut csv_path = "infalsus_rating.csv".to_string();
    let mut songs_path = "songs.json".to_string();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--probe" => {
                // --probe <png> [upscale] [pad] [dilate] [fixed]
                let path = args.get(i + 1).cloned().unwrap_or_default();
                let upscale = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(1);
                let pad = args.get(i + 3).and_then(|s| s.parse().ok()).unwrap_or(0);
                let dilate = args.get(i + 4).and_then(|s| s.parse().ok()).unwrap_or(0);
                let fixed = args.get(i + 5).and_then(|s| s.parse().ok()).unwrap_or(-1);
                let save = args.get(i + 6).filter(|s| !s.starts_with("--")).cloned();
                probe(&path, upscale, pad, dilate, fixed, save.as_deref());
                std::process::exit(0);
            }
            "--ocr-langs" => {
                // 利用可能な OCR 言語を出力する（デバッグ用）
                let _ = unsafe {
                    windows::Win32::System::WinRT::RoInitialize(
                        windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
                    )
                };
                match windows::Media::Ocr::OcrEngine::AvailableRecognizerLanguages() {
                    Ok(langs) => match langs.Size() {
                        Ok(n) => {
                            for i in 0..n {
                                if let Ok(l) = langs.GetAt(i) {
                                    println!("ocr lang: {:?}", l.LanguageTag());
                                }
                            }
                        }
                        Err(e) => println!("ocr langs size err: {e}"),
                    },
                    Err(e) => println!("ocr langs err: {e}"),
                }
                std::process::exit(0);
            }
            "--image" => {
                image_path = args.get(i + 1).cloned();
                i += 1;
            }
            "--debug-crop" => {
                debug = true;
                if let Some(next) = args.get(i + 1) {
                    if !next.starts_with("--") {
                        debug_dir = next.clone();
                        i += 1;
                    }
                }
            }
            "--csv" => {
                csv_path = args.get(i + 1).cloned().unwrap_or(csv_path);
                i += 1;
            }
            "--songs" => {
                songs_path = args.get(i + 1).cloned().unwrap_or(songs_path);
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    let Some(image_path) = image_path else {
        // Phase3: --image 指定時は単発解析、指定なしならクリップボード常駐監視
        let master = songs::load_songs(&songs_path).unwrap_or_else(|e| {
            eprintln!("{e}");
            Vec::new()
        });
        watch::run_watch(&csv_path, master);
        return;
    };

    // WinRT 初期化（失敗しても続行）
    let _ = unsafe {
        windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
        )
    };

    let img = match image::open(&image_path) {
        Ok(im) => im.to_rgba8(),
        Err(e) => {
            eprintln!("image open error: {e}");
            std::process::exit(1);
        }
    };
    // Phase2: リザルト画面以外の画像はスキップ（CSVを書かない）
    if !is_result_screen(&img) {
        println!("skip: not a result screen");
        std::process::exit(0);
    }
    if debug {
        let _ = std::fs::create_dir_all(&debug_dir);
    }
    let master = songs::load_songs(&songs_path).unwrap_or_else(|e| {
        eprintln!("{e}");
        Vec::new()
    });

    let rec = analyze(&img, &master, debug, &debug_dir);
    let rec = match rec {
        Ok(r) => r,
        Err(e) => {
            eprintln!("analyze error: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = csvout::append_record(&csv_path, &rec) {
        eprintln!("{e}");
        std::process::exit(1);
    }
    println!("csv appended: {csv_path}");
}
