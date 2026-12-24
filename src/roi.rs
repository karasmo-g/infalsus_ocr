//! ROI定義と座標変換。
//! 基準解像度 1920x1080 の座標を定義し、任意解像度へは
//! `scale = min(W/1920, H/1080)` で画面中央からの相対オフセットに変換する。

/// 基準解像度
pub const BASE_W: f32 = 1920.0;
pub const BASE_H: f32 = 1080.0;

/// ROI: (x, y, w, h) を基準解像度座標で指定する。
#[derive(Clone, Copy, Debug)]
pub struct Roi(pub i32, pub i32, pub i32, pub i32);

/// 曲名ROI
pub const ROI_TITLE: Roi = Roi(700, 105, 520, 55);
/// アーティスト名ROI
pub const ROI_ARTIST: Roi = Roi(700, 168, 520, 37);
/// MAX LINK 数値ROI
pub const ROI_MAXLINK: Roi = Roi(770, 276, 42, 28);
/// SCORE 数値ROI
pub const ROI_SCORE: Roi = Roi(776, 336, 328, 46);
/// 判定数値領域の x 範囲（基準座標）
pub const JUDGE_X0: i32 = 840;
pub const JUDGE_X1: i32 = 1055;
/// 判定4行の数値 y バンド（基準座標・上下端。行下の台形バー・区切り線を除く）
pub const JUDGE_ROWS: [(i32, i32); 4] = [(450, 470), (484, 504), (518, 538), (552, 574)];
/// 詳細表示の4列（tap, hold, field, flick）数値中心（基準座標）
pub const JUDGE_COL_CENTERS: [i32; 4] = [859, 919, 979, 1039];
/// クリアバナーROI
pub const ROI_BANNER: Roi = Roi(740, 605, 415, 47);
/// MISS GAUGE 数値ROI（チップのみ: 周囲の白背景で反転判定が失敗するのを回避）
pub const ROI_MISSGAUGE: Roi = Roi(935, 655, 52, 27);
/// 難易度カラーバッジROI
pub const ROI_BADGE: Roi = Roi(1302, 218, 50, 50);
/// レベル数値ROI（ジャケット左の色タブ内・白数字。右端はジャケット縁を避ける）
pub const ROI_LEVEL: Roi = Roi(1290, 232, 50, 66);
/// リザルト画面判定用タイトルROI（左上 DIVE RESULT）
pub const ROI_DIVERESULT: Roi = Roi(185, 18, 120, 28);

/// 基準解像度ROIを任意解像度 (w, h) の絶対座標へ変換する。
pub fn to_absolute(roi: Roi, w: u32, h: u32) -> (i32, i32, i32, i32) {
    let scale = (w as f32 / BASE_W).min(h as f32 / BASE_H);
    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let (bx, by, bw, bh) = (roi.0 as f32, roi.1 as f32, roi.2 as f32, roi.3 as f32);
    let x = cx + (bx - BASE_W / 2.0) * scale;
    let y = cy + (by - BASE_H / 2.0) * scale;
    let rw = bw * scale;
    let rh = bh * scale;
    // 画像内へクランプ
    let x = x.max(0.0).min(w as f32 - 1.0);
    let y = y.max(0.0).min(h as f32 - 1.0);
    let rw = rw.min(w as f32 - x);
    let rh = rh.min(h as f32 - y);
    (x.round() as i32, y.round() as i32, rw.round() as i32, rh.round() as i32)
}