//! Windows.Media.Ocr による OCR と画像前処理。

use image::imageops::{resize, FilterType};
use image::{Rgba, RgbaImage};
use windows::core::HSTRING;
use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

/// OCR recognized word (rect is relative to the recognized bitmap)
#[derive(Clone, Debug)]
pub struct Word {
    pub text: String,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// RGBA画像をPNGバイト列へエンコードする
fn encode_png(img: &RgbaImage) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    let dyn_img = image::DynamicImage::ImageRgba8(img.clone());
    // エンコードに失敗しても空Vecを返すだけなので安全
    let _ = dyn_img.write_to(&mut cursor, image::ImageFormat::Png);
    buf
}

/// ROI切り出し -> 拡大 -> 二値化(Otsu) -> 必要なら反転 -> 余白付加
pub fn prepare(
    src: &RgbaImage,
    abs: (i32, i32, i32, i32),
    upscale: u32,
    pad: u32,
    dilate: u32,
    fixed: i32,
) -> RgbaImage {
    let (x, y, w, h) = abs;
    let crop = image::imageops::crop_imm(src, x.max(0) as u32, y.max(0) as u32, w.max(1) as u32, h.max(1) as u32).to_image();
    if crop.width() == 0 || crop.height() == 0 {
        return RgbaImage::new(1, 1);
    }
    // グレースケーレ
    let mut gray = image::DynamicImage::ImageRgba8(crop).to_luma8();
    // 拡大
    if upscale > 1 {
        let nw = (gray.width() as u32 * upscale).max(1);
        let nh = (gray.height() as u32 * upscale).max(1);
        gray = resize(&gray, nw, nh, FilterType::Triangle);
    }
    // Otsu二値化
    let mut hist = [0u64; 256];
    for &p in gray.as_raw() {
        hist[p as usize] += 1;
    }
    let total: u64 = hist.iter().sum();
    let mut sum = 0.0f64;
    for (i, &c) in hist.iter().enumerate() {
        sum += i as f64 * c as f64;
    }
    let mut sum_b = 0.0f64;
    let mut w_b = 0.0f64;
    let mut best = 0usize;
    let mut best_var = f64::NEG_INFINITY;
    for t in 0..256usize {
        w_b += hist[t] as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total as f64 - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += t as f64 * hist[t] as f64;
        let m_b = sum_b / w_b;
        let m_f = (sum - sum_b) / w_f;
        let var = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if var > best_var {
            best_var = var;
            best = t;
        }
    }
    // fixed >= 0 の場合は固定閾値（Otsu の代わり。数値のグロー等によるノイズ除去用）
    // fixed == -2 の場合は二値化せずグレースケールで OCR へ渡す（薄い文字用）。
    // 背景が暗い場合は明度反転して「暗文字・明背景」に揃える。
    if fixed == -2 {
        let mean: f64 = gray.as_raw().iter().map(|&p| p as f64).sum::<f64>()
            / (gray.as_raw().len().max(1) as f64);
        let invert = mean < 128.0;
        let pw = pad as u32;
        let mut out = RgbaImage::new(gray.width() + pw * 2, gray.height() + pw * 2);
        for y in 0..out.height() {
            for x in 0..out.width() {
                let inside = x >= pw && y >= pw && x < out.width() - pw && y < out.height() - pw;
                let v: u8 = if inside {
                    let g = gray.get_pixel(x - pw, y - pw).0[0];
                    if invert {
                        255 - g
                    } else {
                        g
                    }
                } else {
                    255
                };
                out.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        return out;
    }
    let thresh = if fixed >= 0 { fixed as u8 } else { best as u8 };
    // 白ピクセル比率で前景/背景を判定
    let white = hist[(thresh as usize + 1)..].iter().sum::<u64>();
    let invert = (white as f64) < (total as f64) / 2.0;
    for p in gray.iter_mut() {
        let v = if *p > thresh { 255 } else { 0 };
        *p = if invert { 255 - v } else { v };
    }
    // 数値ストロークを太くする（3x3 minフィルタを dilate 回適用）
    // 反転後は数値が暗(0)、背景が白(255)。minフィルタで暗領域を膨張させる。
    for _ in 0..dilate {
        let w = gray.width() as usize;
        let h = gray.height() as usize;
        if w == 0 || h == 0 {
            continue;
        }
        let src = gray.as_raw().clone();
        let mut dst = vec![255u8; w * h];
        for yy in 0..h {
            let y0 = if yy == 0 { 0 } else { yy - 1 };
            let y1 = if yy + 1 >= h { h - 1 } else { yy + 1 };
            for xx in 0..w {
                let x0 = if xx == 0 { 0 } else { xx - 1 };
                let x1 = if xx + 1 >= w { w - 1 } else { xx + 1 };
                let mut m = 255u8;
                for py in y0..=y1 {
                    let row = py * w;
                    for px in x0..=x1 {
                        let v = src[row + px];
                        if v < m {
                            m = v;
                        }
                    }
                }
                dst[yy * w + xx] = m;
            }
        }
        for (i, p) in gray.iter_mut().enumerate() {
            *p = dst[i];
        }
    }
    // 余白付加
    let pw = pad as u32;
    let mut out = RgbaImage::new(gray.width() + pw * 2, gray.height() + pw * 2);
    for y in 0..out.height() {
        for x in 0..out.width() {
            let inside = x >= pw && y >= pw && x < out.width() - pw && y < out.height() - pw;
            let v: u8 = if inside {
                let px = gray.get_pixel(x - pw, y - pw);
                px.0[0]
            } else {
                255
            };
            out.put_pixel(x, y, Rgba([v, v, v, 255]));
        }
    }
    out
}

/// 前処理済み画像に対して Windows OCR を実行する
pub fn recognize(img: &RgbaImage) -> windows::core::Result<Vec<Word>> {
    // 1) InMemoryRandomAccessStream へ PNG を書き込み
    let bitmap = decode_bitmap(img)?;
    // 2) OCR: 数値の誤認識(単一数字が日本語漢字扱いされる問題)を避けるため en-US を優先し、
    //    失敗時のみプロファイル言語へフォールバックする
    let engine = OcrEngine::TryCreateFromLanguage(&windows::Globalization::Language::CreateLanguage(
        &HSTRING::from("en-US"),
    )?)
    .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())?;
    recognize_engine(&bitmap, &engine)
}

/// 指定言語を優先して OCR する（日本語タイトル・アーティスト名用）
pub fn recognize_ja(img: &RgbaImage) -> windows::core::Result<Vec<Word>> {
    let bitmap = decode_bitmap(img)?;
    let engine = match windows::Globalization::Language::CreateLanguage(&HSTRING::from("ja-JP")) {
        Ok(lang) => OcrEngine::TryCreateFromLanguage(&lang)
            .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())
            .or_else(|_| {
                OcrEngine::TryCreateFromLanguage(
                    &windows::Globalization::Language::CreateLanguage(&HSTRING::from("en-US"))?,
                )
            })?,
        Err(_) => OcrEngine::TryCreateFromUserProfileLanguages()?,
    };
    recognize_engine(&bitmap, &engine)
}

/// PNG エンコード → ストリーム → SoftwareBitmap 化
fn decode_bitmap(img: &RgbaImage) -> windows::core::Result<windows::Graphics::Imaging::SoftwareBitmap> {
    let png = encode_png(img);
    let stream = InMemoryRandomAccessStream::new()?;
    let out_stream = stream.GetOutputStreamAt(0)?;
    let writer = DataWriter::CreateDataWriter(&out_stream)?;
    writer.WriteBytes(&png)?;
    let store_op = writer.StoreAsync()?;
    store_op.get()?;
    let _ = writer.DetachStream();
    let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
    decoder.GetSoftwareBitmapAsync()?.get()
}

/// エンジンに対して OCR を実行して Word 列表へする
fn recognize_engine(
    bitmap: &windows::Graphics::Imaging::SoftwareBitmap,
    engine: &OcrEngine,
) -> windows::core::Result<Vec<Word>> {
    let result = engine.RecognizeAsync(bitmap)?.get()?;
    let mut words = Vec::new();
    let lines = result.Lines()?;
    for li in 0..lines.Size()? {
        let line = lines.GetAt(li)?;
        let line_words = line.Words()?;
        for wi in 0..line_words.Size()? {
            let word = line_words.GetAt(wi)?;
            let rect = word.BoundingRect()?;
            words.push(Word {
                text: word.Text()?.to_string(),
                left: rect.X,
                top: rect.Y,
                right: rect.X + rect.Width,
                bottom: rect.Y + rect.Height,
            });
        }
    }
    Ok(words)
}