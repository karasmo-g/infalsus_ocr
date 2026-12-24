//! 数字グリフのテンプレートマッチング（判定数値・MISS GAUGE・SCORE 用）。
//! 二値化 → 連結成分でグリフを切り出し、アンチエイリアス保持のグレースケール NCC で照合する。

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use image::ImageReader;
use image::RgbaImage;

const PAD: usize = 1;
const NORM_W: usize = 14;
const NORM_H: usize = 18;
const CANVAS_W: usize = NORM_W + PAD * 2;
const CANVAS_H: usize = NORM_H + PAD * 2;
const MINUS_W: usize = 14;
const MINUS_H: usize = 6;
const MINUS_CANVAS_W: usize = MINUS_W + PAD * 2;
const MINUS_CANVAS_H: usize = MINUS_H + PAD * 2;

const MIN_NCC: f64 = 0.55;
const MIN_MINUS_NCC: f64 = 0.50;
const MAX_ASPECT_DIFF: f64 = 0.30;
/// 孔重心 y の許容差（テンプレートとの距離）。0/9/6/8/4 の混同防止に用いる。
const HCY_TOL: f64 = 0.15;

/// 1 文字分のテンプレート（グレースケール切り出し＋正規化キャンバス）
#[derive(Clone)]
pub struct Template {
    pub w: u32,
    pub h: u32,
    pub gray: Vec<u8>,
    pub holes: usize,
    pub hcy: Option<f64>,
    pub hr: f64,
    pub bcx: f64,
    pub bcy: f64,
    pub bits: Vec<bool>,
    norm: Vec<f32>,
}

/// 0-9 と '-' のテンプレート集合
pub struct Templates {
    digits: HashMap<char, Template>,
    minus: Option<Template>,
}

/// 読み取られた数値（画像内のピクセル座標）
pub struct NumberRead {
    pub text: String,
    pub x0: u32,
    pub x1: u32,
}

impl Templates {
    /// `templates/` ディレクトリから d0.png..d9.png / minus.png を読み込む。
    pub fn load(dir: &Path) -> Option<Templates> {
        let mut digits = HashMap::new();
        for c in '0'..='9' {
            let path = dir.join(format!("d{}.png", c));
            let t = load_template(&path, NORM_W, NORM_H)?;
            digits.insert(c, t);
        }
        let minus = load_template(&dir.join("minus.png"), MINUS_W, MINUS_H);
        Some(Templates { digits, minus })
    }

    /// 画像から数値群を読み取る。閾値超の連結成分をグリフへ抽出し、
    /// 横間隔で数値単位にグループ化してテンプレート照合する。
    /// 1 グループでも照合に失敗したらそのグループはスキップする。
    pub fn read_numbers(&self, img: &RgbaImage) -> Vec<NumberRead> {
        self.read_with(img, detect_invert(img), otsu_thresh(img), 3, 6, 8, 16, 11, 5, false)
    }

    /// デバッグ用: read_numbers と同じ条件・同一分類経路で、各数字の照合候補スコアを出力する
    pub fn debug_read(
        &self,
        img: &RgbaImage,
        label: &str,
        invert: bool,
        thresh: u8,
        min_w: u32,
        min_bar: u32,
        min_h: u32,
        max_w: u32,
        split_min_w: u32,
        _max_gap: i64,
        use_bits: bool,
    ) {
        let comps = split_wide(components(img, thresh, invert), split_min_w);
        let glyphs: Vec<Glyph> = comps
            .into_iter()
            .filter(|g| is_glyph_candidate(g, min_w, min_bar, min_h, max_w, use_bits))
            .collect();
        println!("{label}: thresh={thresh} invert={invert} glyphs={}", glyphs.len());
        for g in &glyphs {
            let cands = classify_scores(self, g, use_bits);
            let chosen = classify_from_scores(&cands);
            let top = cands
                .iter()
                .take(4)
                .map(|(d, c)| format!("{c}:{:.3}", d))
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "  glyph {}x{} @({},{}) aspect={:.2} cands=[{}] -> {:?}",
                g.w,
                g.h,
                g.x0,
                g.y0,
                g.w as f64 / g.h.max(1) as f64,
                top,
                chosen
            );
        }
    }

    /// 各数字テンプレートの下1/3 x 重心を出力（デバッグ専用）
    pub fn debug_lower_cx(&self) {
        for c in '0'..='9' {
            if let Some(t) = self.digits.get(&c) {
                println!(
                    "tpl {c} {}x{} lower_cx={:.2}",
                    t.w,
                    t.h,
                    lower_cx(&t.bits, t.w as usize, t.h as usize)
                );
            }
        }
    }

    /// MISS GAUGE 用: 白文字(背景が赤系で暗い)は Otsu だと背景グラデーションに埋もれるため
    /// 閾値を 220 へ引き上げ、細い '1' や '-' を落とさないよう下限を締める。
    pub fn read_numbers_mg(&self, img: &RgbaImage) -> Vec<NumberRead> {
        let invert = detect_invert(img);
        let mut thresh = otsu_thresh(img);
        if !invert && thresh < 220 {
            thresh = 220;
        }
        self.read_with(img, invert, thresh, 2, 4, 8, 16, 17, 5, true)
    }

    /// SCORE 用: 数字は判定数値より大きく(基準密度で縦39px・横28px程度)、
    /// アポストロフィ(6x13 の短棒)は高さで除外する。アポストロフィ分をまたぐため
    /// グループ間隔を広く取る。
    pub fn read_numbers_score(&self, img: &RgbaImage) -> Vec<NumberRead> {
        self.read_with(img, detect_invert(img), otsu_thresh(img), 4, 999, 14, 34, 17, 18, false)
    }

    /// レベル数値用: 色タブ（難易度色）上の白数字。有色背景（輝度 ~90-160）と
    /// 分離するよう閾値を引き上げる（背景より十分高く保つ 200）。220 だと
    /// DIVE FAILED 画面の '3' などが細部で分断され誤読（中棒のみ残る）するため
    /// 200 へ下げる。数字は判定数値より大きく（基準密度で縦 ~48px・横 ~20px）
    /// するため幅・高さの上限を緩和する。
    pub fn read_numbers_level(&self, img: &RgbaImage) -> Vec<NumberRead> {
        let invert = detect_invert(img);
        let mut thresh = otsu_thresh(img);
        if !invert && thresh < 200 {
            thresh = 200;
        }
        self.read_with(img, invert, thresh, 6, 4, 20, 30, 17, 12, false)
    }

    fn read_with(
        &self,
        img: &RgbaImage,
        invert: bool,
        thresh: u8,
        min_w: u32,
        min_bar: u32,
        min_h: u32,
        max_w: u32,
        split_min_w: u32,
        max_gap: i64,
        use_bits: bool,
    ) -> Vec<NumberRead> {
        let comps = split_wide(components(img, thresh, invert), split_min_w);
        let glyphs: Vec<Glyph> = comps
            .into_iter()
            .filter(|g| is_glyph_candidate(g, min_w, min_bar, min_h, max_w, use_bits))
            .collect();
        let groups = group_numbers(&glyphs, max_gap);
        let mut out = Vec::new();
        for group in groups {
            let mut text = String::new();
            let mut ok = true;
            for g in &group {
                if let Some(c) = classify(self, g, use_bits) {
                    text.push(c);
                } else if g.h <= 6 {
                    if let Some('-') = classify_minus(self, g, use_bits) {
                        text.push('-');
                    } else {
                        ok = false;
                        break;
                    }
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && !text.is_empty() {
                let x0 = group.iter().map(|g| g.x0).min().unwrap_or(0);
                let x1 = group.iter().map(|g| g.x1).max().unwrap_or(0);
                out.push(NumberRead { text, x0, x1 });
            }
        }
        out
    }
}

fn is_glyph_candidate(
    g: &Glyph,
    min_w: u32,
    min_bar: u32,
    min_h: u32,
    max_w: u32,
    use_bits: bool,
) -> bool {
    (g.h >= min_h && g.w >= min_w && g.w <= max_w)
        || (g.h >= if use_bits { 1 } else { 3 }
            && g.h <= 6
            && g.w >= min_bar
            && g.w <= 14
            && (g.w as i64) >= if use_bits { g.h as i64 } else { 2 * g.h as i64 })
}

/// 連結成分（グリフ候補）のビットマップ
#[derive(Clone)]
struct Glyph {
    x0: u32,
    x1: u32,
    y0: u32,
    w: u32,
    h: u32,
    bits: Vec<bool>,
    gray: Vec<u8>,
    norm: Vec<f32>,
}

/// 輝度ヒストグラムから Otsu 二値化閾値を求める
pub fn otsu_thresh(img: &RgbaImage) -> u8 {
    let mut hist = [0u64; 256];
    for p in img.pixels() {
        let luma = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
        hist[luma as usize] += 1;
    }
    let total: u64 = hist.iter().sum();
    if total == 0 {
        return 128;
    }
    let mut sum = 0.0f64;
    for (i, &c) in hist.iter().enumerate() {
        sum += i as f64 * c as f64;
    }
    let mut sum_b = 0.0f64;
    let mut w_b = 0.0f64;
    let mut best = 128usize;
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
    if best_var == f64::NEG_INFINITY {
        return 128;
    }
    let mut t2 = best;
    while t2 < 255 && hist[t2 + 1] == 0 {
        t2 += 1;
    }
    t2 as u8
}

/// 二値化ビットマップから 4 近傍連結成分を全て取り出す。
/// invert=true なら閾値未満を前景とし、ROI 全体の背景中央値〜前景95パーセンタイルで [0,1] 正規化する。
fn components(img: &RgbaImage, thresh: u8, invert: bool) -> Vec<Glyph> {
    let w = img.width();
    let h = img.height();
    let luma: Vec<u8> = img
        .pixels()
        .map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8)
        .collect();
    let bits: Vec<bool> = luma
        .iter()
        .map(|&v| if invert { v < thresh } else { v >= thresh })
        .collect();

    // ROI 全体の背景中央値(bg)と前景95パーセンタイル(fg)を算出する（細い '1' の輝度潰れ防止）
    let mut bg_vals = Vec::new();
    let mut fg_vals = Vec::new();
    for (&l, &is_fg) in luma.iter().zip(bits.iter()) {
        let v = if invert { 255 - l } else { l };
        if is_fg {
            fg_vals.push(v);
        } else {
            bg_vals.push(v);
        }
    }
    bg_vals.sort_unstable();
    fg_vals.sort_unstable();
    let bg = if bg_vals.is_empty() {
        0.0f32
    } else {
        bg_vals[bg_vals.len() / 2] as f32
    };
    let fg = if fg_vals.is_empty() {
        255.0f32
    } else {
        let idx = ((fg_vals.len() - 1) * 95) / 100;
        fg_vals[idx] as f32
    };
    let denom = (fg - bg).max(1.0);

    let mut seen = vec![false; (w * h) as usize];
    let mut out = Vec::new();
    for sy in 0..h {
        for sx in 0..w {
            let si = (sy * w + sx) as usize;
            if !bits[si] || seen[si] {
                continue;
            }
            let mut stack = vec![(sx, sy)];
            seen[si] = true;
            let mut x0 = sx;
            let mut x1 = sx;
            let mut y0 = sy;
            let mut y1 = sy;
            while let Some((x, y)) = stack.pop() {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
                for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let ni = (ny as u32 * w + nx as u32) as usize;
                    if bits[ni] && !seen[ni] {
                        seen[ni] = true;
                        stack.push((nx as u32, ny as u32));
                    }
                }
            }
            let gw = x1 - x0 + 1;
            let gh = y1 - y0 + 1;
            let mut gbits = vec![false; (gw * gh) as usize];
            let mut ggray = vec![0u8; (gw * gh) as usize];
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let i = (y * w + x) as usize;
                    let j = ((y - y0) * gw + (x - x0)) as usize;
                    gbits[j] = bits[i];
                    ggray[j] = if invert { 255 - luma[i] } else { luma[i] };
                }
            }
            // 連結成分本体とその8近傍1px（アンチエイリアス縁）のみを残して正規化し、
            // 離れた隣接文字や枠線の欠片を排除する。
            let mut gnorm = vec![0.0f32; (gw * gh) as usize];
            for ly in 0..gh {
                for lx in 0..gw {
                    let j = (ly * gw + lx) as usize;
                    let mut keep = gbits[j];
                    if !keep {
                        'nb: for dy in -1i32..=1 {
                            let ny = ly as i32 + dy;
                            if ny < 0 || ny >= gh as i32 {
                                continue;
                            }
                            for dx in -1i32..=1 {
                                let nx = lx as i32 + dx;
                                if nx < 0 || nx >= gw as i32 {
                                    continue;
                                }
                                if gbits[(ny as u32 * gw + nx as u32) as usize] {
                                    keep = true;
                                    break 'nb;
                                }
                            }
                        }
                    }
                    if keep {
                        gnorm[j] = ((ggray[j] as f32 - bg) / denom).clamp(0.0, 1.0);
                    }
                }
            }
            out.push(Glyph {
                x0,
                x1,
                y0,
                w: gw,
                h: gh,
                bits: gbits,
                gray: ggray,
                norm: gnorm,
            });
        }
    }
    out
}

/// 幅超過成分（グローで隣接数字が結合したもの）を低密度列で分割する。
/// 分割後は各部分の幅が4px未満になる場合は分割せず元の成分を残す。
fn split_wide(comps: Vec<Glyph>, split_min_w: u32) -> Vec<Glyph> {
    let mut out = Vec::new();
    for g in comps {
        if g.w >= split_min_w && g.h >= 8 {
            let w = g.w as usize;
            let h = g.h as usize;
            let cols: Vec<u32> = (0..g.w)
                .map(|x: u32| {
                    (0..g.h)
                        .filter(|y: &u32| g.bits[(*y as usize) * w + (x as usize)])
                        .count() as u32
                })
                .collect();
            let mut cuts: Vec<usize> = Vec::new();
            let mut i = 0;
            while i < w {
                if cols[i] <= 3 {
                    let j0 = i;
                    while i < w && cols[i] <= 3 {
                        i += 1;
                    }
                    if j0 > 0 && i < w && (i - j0) <= 4 {
                        cuts.push(j0);
                    }
                } else {
                    i += 1;
                }
            }
            if cuts.is_empty() {
                out.push(g);
                continue;
            }
            let mut bounds: Vec<(usize, usize)> = Vec::new();
            let mut start = 0;
            for &c in &cuts {
                bounds.push((start, c - 1));
                start = c;
            }
            bounds.push((start, w - 1));
            let mut subs: Vec<Glyph> = Vec::new();
            let mut ok = true;
            for &(x0, x1) in &bounds {
                let sw = (x1 - x0 + 1) as u32;
                if sw < 4 {
                    ok = false;
                    break;
                }
                let mut y0 = h;
                let mut y1 = 0usize;
                for y in 0..h {
                    if (x0..=x1).any(|x| g.bits[y * w + x]) {
                        y0 = y0.min(y);
                        y1 = y1.max(y);
                    }
                }
                if y0 > y1 {
                    ok = false;
                    break;
                }
                let sh = (y1 - y0 + 1) as u32;
                let mut bits = vec![false; (sw * sh) as usize];
                let mut gray = vec![0u8; (sw * sh) as usize];
                let mut norm = vec![0.0f32; (sw * sh) as usize];
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let j = ((y - y0) * sw as usize + (x - x0)) as usize;
                        bits[j] = g.bits[y * w + x];
                        gray[j] = g.gray[y * w + x];
                        norm[j] = g.norm[y * w + x];
                    }
                }
                subs.push(Glyph {
                    x0: g.x0 + x0 as u32,
                    x1: g.x0 + x1 as u32,
                    y0: g.y0 + y0 as u32,
                    w: sw,
                    h: sh,
                    bits,
                    gray,
                    norm,
                });
            }
            if ok {
                out.extend(subs);
            } else {
                out.push(g);
            }
        } else {
            out.push(g);
        }
    }
    out
}

/// グリフを数値単位にグループ化する（横間隔 max_gap px 以内を同一数値とみなす）
fn group_numbers(glyphs: &[Glyph], max_gap: i64) -> Vec<Vec<Glyph>> {
    let mut sorted: Vec<&Glyph> = glyphs.iter().collect();
    sorted.sort_by_key(|g| g.x0);
    let mut groups: Vec<Vec<Glyph>> = Vec::new();
    let mut cur: Vec<Glyph> = Vec::new();
    let mut prev_x1: Option<u32> = None;
    for g in sorted {
        match prev_x1 {
            Some(px1) if g.x0 as i64 - px1 as i64 <= max_gap => cur.push(g.clone()),
            _ => {
                if !cur.is_empty() {
                    groups.push(std::mem::take(&mut cur));
                }
                cur.push(g.clone());
            }
        }
        prev_x1 = Some(g.x1);
    }
    if !cur.is_empty() {
        groups.push(cur);
    }
    groups
}

/// [0,1] グレースケール画像をバイリニア補間でリサイズし、1px ゼロ余白を付けたうえで 3x3 平滑化する。
fn build_canvas(src: &[f32], sw: usize, sh: usize, tw: usize, th: usize) -> Vec<f32> {
    let cw = tw + PAD * 2;
    let ch = th + PAD * 2;
    let mut canvas = vec![0.0f32; cw * ch];
    if sw == 0 || sh == 0 || src.len() != sw * sh {
        return canvas;
    }
    for dy in 0..th {
        let sy = ((dy as f32 + 0.5) * sh as f32 / th as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = sy - y0 as f32;
        for dx in 0..tw {
            let sx = ((dx as f32 + 0.5) * sw as f32 / tw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = sx - x0 as f32;
            let v00 = src[y0 * sw + x0];
            let v10 = src[y0 * sw + x1];
            let v01 = src[y1 * sw + x0];
            let v11 = src[y1 * sw + x1];
            let top = v00 * (1.0 - wx) + v10 * wx;
            let bot = v01 * (1.0 - wx) + v11 * wx;
            canvas[(dy + PAD) * cw + (dx + PAD)] = top * (1.0 - wy) + bot * wy;
        }
    }
    smooth3x3(&canvas, cw, ch)
}

/// 3x3 軽ガウス平滑化（境界外は 0.0）
fn smooth3x3(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    const K: [[f32; 3]; 3] = [[1.0, 2.0, 1.0], [2.0, 4.0, 2.0], [1.0, 2.0, 1.0]];
    if w == 0 || h == 0 || src.len() != w * h {
        return Vec::new();
    }
    let mut dst = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0f32;
            for ky in 0..3usize {
                let sy = y as isize + ky as isize - 1;
                if sy < 0 || sy >= h as isize {
                    continue;
                }
                for kx in 0..3usize {
                    let sx = x as isize + kx as isize - 1;
                    if sx < 0 || sx >= w as isize {
                        continue;
                    }
                    acc += src[sy as usize * w + sx as usize] * K[ky][kx];
                }
            }
            dst[y * w + x] = acc / 16.0;
        }
    }
    dst
}

/// ±1px シフト探索付きのゼロ平均正規化相互相関（NCC）最大値 [-1.0, 1.0]
fn ncc_best(glyph: &[f32], tpl: &[f32], w: usize, h: usize) -> f64 {
    let n = w * h;
    if n == 0 || glyph.len() != n || tpl.len() != n {
        return -1.0;
    }
    let t_mean = tpl.iter().map(|&v| v as f64).sum::<f64>() / n as f64;
    let t_var = tpl
        .iter()
        .map(|&v| {
            let d = v as f64 - t_mean;
            d * d
        })
        .sum::<f64>();
    if t_var < 1e-9 {
        return -1.0;
    }
    let t_norm = t_var.sqrt();

    let mut best = -1.0f64;
    let mut g_buf = vec![0.0f64; n];
    for dy in -1isize..=1 {
        for dx in -1isize..=1 {
            let mut sum = 0.0f64;
            for y in 0..h {
                let gy = y as isize - dy;
                for x in 0..w {
                    let gx = x as isize - dx;
                    let gv = if gx >= 0 && gx < w as isize && gy >= 0 && gy < h as isize {
                        glyph[gy as usize * w + gx as usize] as f64
                    } else {
                        0.0
                    };
                    g_buf[y * w + x] = gv;
                    sum += gv;
                }
            }
            let g_mean = sum / n as f64;
            let mut cov = 0.0f64;
            let mut g_var = 0.0f64;
            for i in 0..n {
                let gd = g_buf[i] - g_mean;
                let td = tpl[i] as f64 - t_mean;
                cov += gd * td;
                g_var += gd * gd;
            }
            if g_var < 1e-9 {
                continue;
            }
            let score = cov / (g_var.sqrt() * t_norm);
            if score > best {
                best = score;
            }
        }
    }
    best
}

/// ストローク核心の二値化（互換フィールド・デバッグ用）
fn core_bits(gray: &[u8], ratio: f32) -> Vec<bool> {
    let mx = gray.iter().max().copied().unwrap_or(0);
    let th = (mx as f32 * ratio) as u8;
    gray.iter().map(|&v| v >= th).collect()
}

/// 閉じ込み(孔)の背景ピクセルのマスクを返す
fn hole_mask(bits: &[bool], w: usize, h: usize) -> Vec<bool> {
    let n = w * h;
    let mut mask = vec![false; n];
    if w == 0 || h == 0 {
        return mask;
    }
    let mut seen = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            if border && !bits[i] && !seen[i] {
                seen[i] = true;
                stack.push(i);
            }
        }
    }
    while let Some(i) = stack.pop() {
        let x = i % w;
        let y = i / w;
        for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let j = (ny as usize) * w + (nx as usize);
            if !seen[j] && !bits[j] {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    for i in 0..n {
        mask[i] = !bits[i] && !seen[i];
    }
    mask
}

/// 二値ビットマップの閉じ込み穴(孔)の成分数を数える（デバッグ・互換用）
fn holes(bits: &[bool], w: usize, h: usize) -> usize {
    let mask = hole_mask(bits, w, h);
    let n = w * h;
    let mut seen = vec![false; n];
    let mut count = 0usize;
    for i in 0..n {
        if !mask[i] || seen[i] {
            continue;
        }
        count += 1;
        let mut st = vec![i];
        seen[i] = true;
        while let Some(k) = st.pop() {
            let x = k % w;
            let y = k / w;
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let j = (ny as usize) * w + (nx as usize);
                if mask[j] && !seen[j] {
                    seen[j] = true;
                    st.push(j);
                }
            }
        }
    }
    count
}

/// 孔ピクセルの重心 y (0..1)。孔が無ければ None
fn hole_cy(bits: &[bool], w: usize, h: usize) -> Option<f64> {
    let mask = hole_mask(bits, w, h);
    let mut sum = 0.0f64;
    let mut n = 0usize;
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                sum += y as f64;
                n += 1;
            }
        }
    }
    if n == 0 {
        return None;
    }
    Some(sum / n as f64 / (h as f64 - 1.0).max(1.0))
}

/// 核心ビットの重心 (x, y) を 0..1 で返す
fn centroid(bits: &[bool], w: usize, h: usize) -> (f64, f64) {
    let mut sx = 0.0f64;
    let mut sy = 0.0f64;
    let mut n = 0usize;
    for y in 0..h {
        for x in 0..w {
            if bits[y * w + x] {
                sx += x as f64;
                sy += y as f64;
                n += 1;
            }
        }
    }
    if n == 0 {
        return (0.5, 0.5);
    }
    (sx / n as f64 / (w as f64 - 1.0).max(1.0), sy / n as f64 / (h as f64 - 1.0).max(1.0))
}

/// テンプレートPNGを読み込み、最大連結成分と正規化 NCC キャンバスを生成する
fn load_template(path: &Path, target_w: usize, target_h: usize) -> Option<Template> {
    let file = File::open(path).ok()?;
    let img = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let rgba = img.to_rgba8();
    let comps = components(&rgba, otsu_thresh(&rgba), false);
    let biggest = comps
        .into_iter()
        .max_by_key(|g| g.bits.iter().filter(|b| **b).count())?;
    let c55 = core_bits(&biggest.gray, 0.55);
    let mask = hole_mask(&c55, biggest.w as usize, biggest.h as usize);
    let npx = (biggest.w as usize) * (biggest.h as usize);
    let hcount = mask.iter().filter(|b| **b).count();
    let (bcx, bcy) = centroid(&c55, biggest.w as usize, biggest.h as usize);
    let norm = build_canvas(&biggest.norm, biggest.w as usize, biggest.h as usize, target_w, target_h);
    Some(Template {
        w: biggest.w,
        h: biggest.h,
        gray: biggest.gray,
        holes: holes(&c55, biggest.w as usize, biggest.h as usize),
        hcy: hole_cy(&c55, biggest.w as usize, biggest.h as usize),
        hr: hcount as f64 / npx.max(1) as f64,
        bcx,
        bcy,
        bits: c55,
        norm,
    })
}

/// 下1/3の核心ビット x 重心 (0..1)
fn lower_cx(bits: &[bool], w: usize, h: usize) -> f64 {
    let y0 = (h as f64 * 0.66) as usize;
    let mut sx = 0.0f64;
    let mut n = 0usize;
    for y in y0..h {
        for x in 0..w {
            if bits[y * w + x] {
                sx += x as f64;
                n += 1;
            }
        }
    }
    if n == 0 {
        return 0.5;
    }
    sx / n as f64 / (w as f64 - 1.0).max(1.0)
}

fn glyph_raw(g: &Glyph, use_bits: bool) -> Vec<f32> {
    if use_bits {
        g.bits.iter().map(|&b| if b { 1.0 } else { 0.0 }).collect()
    } else {
        g.norm.clone()
    }
}

/// 各数字テンプレートとの NCC スコアを降順（同点は文字昇順）で返す
fn classify_scores(t: &Templates, g: &Glyph, use_bits: bool) -> Vec<(f64, char)> {
    let raw = glyph_raw(g, use_bits);
    let canvas = build_canvas(&raw, g.w as usize, g.h as usize, NORM_W, NORM_H);
    let ga = g.w as f64 / g.h.max(1) as f64;
    let mut cands = Vec::new();
    for (c, tpl) in &t.digits {
        let ta = tpl.w as f64 / tpl.h.max(1) as f64;
        if (ga - ta).abs() > MAX_ASPECT_DIFF {
            continue;
        }
        let score = ncc_best(&canvas, &tpl.norm, CANVAS_W, CANVAS_H);
        cands.push((score, *c));
    }
    cands.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    // トポロジ・ゲート: 孔数が一致する候補を優先し、孔重心 y が取れる場合は ±HCY_TOL で絞る。
    // 一致する候補が1つもない場合は全候補へフォールバックする（グローで孔が潰れた正常グリフの誤除外防止）。
    // 照合ビットと同一ソース（use_bits なら Otsu ビット、さもなければ核心ビット）で孔を数える。
    let c55 = if use_bits {
        g.bits.clone()
    } else {
        core_bits(&g.gray, 0.55)
    };
    let gh = holes(&c55, g.w as usize, g.h as usize);
    let gcy = hole_cy(&c55, g.w as usize, g.h as usize);
    let filtered: Vec<(f64, char)> = cands
        .iter()
        .copied()
        .filter(|&(_, c)| {
            let tpl = &t.digits[&c];
            if tpl.holes != gh {
                return false;
            }
            match (gcy, tpl.hcy) {
                (Some(gy), Some(ty)) => (gy - ty).abs() <= HCY_TOL,
                _ => true,
            }
        })
        .collect();
    if !filtered.is_empty() {
        return filtered;
    }
    cands
}

fn classify_from_scores(cands: &[(f64, char)]) -> Option<char> {
    match cands {
        [(d, c), ..] if *d >= MIN_NCC => Some(*c),
        _ => None,
    }
}

/// グリフを 0-9 テンプレートと NCC 照合して数字を返す
fn classify(t: &Templates, g: &Glyph, use_bits: bool) -> Option<char> {
    let cands = classify_scores(t, g, use_bits);
    classify_from_scores(&cands)
}

/// グリフを '-' テンプレートと NCC 照合する
fn classify_minus(t: &Templates, g: &Glyph, use_bits: bool) -> Option<char> {
    let ga = g.w as f64 / g.h.max(1) as f64;
    // '-' は細い横棒。minus.png テンプレートが実質空白でも検出するよう、先に形状で判定する。
    if g.h <= 2 && g.w >= 4 && ga >= 2.5 {
        return Some('-');
    }
    let tpl = t.minus.as_ref()?;
    let ta = tpl.w as f64 / tpl.h.max(1) as f64;
    if ga < 1.0 || (ga - ta).abs() > 1.5 {
        return None;
    }
    let raw = glyph_raw(g, use_bits);
    let canvas = build_canvas(&raw, g.w as usize, g.h as usize, MINUS_W, MINUS_H);
    let score = ncc_best(&canvas, &tpl.norm, MINUS_CANVAS_W, MINUS_CANVAS_H);
    if score >= MIN_MINUS_NCC {
        Some('-')
    } else {
        None
    }
}

/// 前景(閾値以上)が過半なら背景が明るいので反転して抜く必要がある
pub fn detect_invert(img: &RgbaImage) -> bool {
    let thresh = otsu_thresh(img);
    let total = (img.width() as u64) * (img.height() as u64);
    let fg = img
        .pixels()
        .filter(|p| {
            let l = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000;
            l >= thresh as u32
        })
        .count() as u64;
    fg * 2 > total
}

/// デバッグ用: 閾値・反転判定・連結成分数とフィルタ通過数を返す
pub fn debug_components(img: &RgbaImage) -> (u8, bool, usize, usize) {
    let th = otsu_thresh(img);
    let inv = detect_invert(img);
    let comps = components(img, th, inv);
    let n_all = comps.len();
    let boxes: Vec<String> = comps
        .iter()
        .map(|g| {
            if g.w > 16 && g.h >= 8 {
                let cols: Vec<u32> = (0..g.w)
                    .map(|x| {
                        (0..g.h)
                            .filter(|&y| g.bits[(y as usize) * g.w as usize + x as usize])
                            .count() as u32
                    })
                    .collect();
                format!(
                    "{}x{}@{},{} cols=[{}]",
                    g.w,
                    g.h,
                    g.x0,
                    g.y0,
                    cols.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",")
                )
            } else {
                format!("{}x{}@{},{}", g.w, g.h, g.x0, g.y0)
            }
        })
        .collect();
    println!("  comps: {}", boxes.join(" "));
    let n_pass = comps
        .iter()
        .filter(|g| is_glyph_candidate(g, 3, 6, 8, 16, false))
        .count();
    (th, inv, n_all, n_pass)
}

/// デバッグ用: 各グリフの bbox とテンプレート NCC スコアを出力する
pub fn debug_matrix(t: &Templates, img: &RgbaImage, invert: bool, thresh: Option<u8>) -> String {
    let comps = components(img, thresh.unwrap_or_else(|| otsu_thresh(img)), invert);
    let mut out = String::new();
    let use_bits = thresh.is_some();
    // テンプレートのトポロジ表（孔数・孔重心 y）を先頭に出力する
    for c in '0'..='9' {
        if let Some(tpl) = t.digits.get(&c) {
            out.push_str(&format!(
                "tpl {c} {}x{} holes={} hcy={}\n",
                tpl.w,
                tpl.h,
                tpl.holes,
                tpl
                    .hcy
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_else(|| "-".to_string())
            ));
        }
    }
    for g in &comps {
        if thresh.is_none() && !is_glyph_candidate(g, 3, 6, 8, 16, false) {
            continue;
        }
        let dists = classify_scores(t, g, use_bits);
        let c55 = if use_bits {
            g.bits.clone()
        } else {
            core_bits(&g.gray, 0.55)
        };
        let gh = holes(&c55, g.w as usize, g.h as usize);
        let gl = lower_cx(&c55, g.w as usize, g.h as usize);
        let gcy = hole_cy(&c55, g.w as usize, g.h as usize);
        out.push_str(&format!(
            "glyph {}x{} aspect={:.2} holes={} hcy={} gl={:.2} @({},{}) top: {}\n",
            g.w,
            g.h,
            g.w as f64 / g.h.max(1) as f64,
            gh,
            gcy
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "-".to_string()),
            gl,
            g.x0,
            g.y0,
            dists
                .iter()
                .take(4)
                .map(|(d, c)| format!("{c}:{:.3}", d))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        out.push_str(&ascii(g.w, g.h, &g.gray));
    }
    out
}

/// グレースケールを階調文字で ASCII 表示する
fn ascii(w: u32, h: u32, gray: &[u8]) -> String {
    const RAMP: &[u8] = b".:-=+*#%@";
    let mut s = String::new();
    for y in 0..h {
        for x in 0..w {
            let v = gray[(y * w + x) as usize] as usize;
            s.push(RAMP[(v * RAMP.len() / 256).min(RAMP.len() - 1)] as char);
        }
        s.push('\n');
    }
    s
}