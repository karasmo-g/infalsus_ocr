//! OCR結果からの値抽出・変換ルール。

use crate::roi::JUDGE_COL_CENTERS;

/// 数字のみ・符号のみ・区切りを除去して整数値を取り出す
pub fn parse_int(text: &str) -> Option<i64> {
    let t: String = text.chars().filter(|c| c.is_ascii_digit() || *c == '-').collect();
    if t.is_empty() || t == "-" {
        return None;
    }
    t.parse::<i64>().ok()
}

/// SCORE欄の文字列（例: 098'472'584）から整数値を取り出す
pub fn parse_score(text: &str) -> Option<i64> {
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok()
}

/// 判定行ごとの整数 (値, 中心x基準座標) から簡易/詳細を判別しセルへ割り当てる。
/// 簡易表示: 列0のみ。詳細表示: tap/hold/field/flick の4列。
pub fn classify_judge(rows: &[Vec<(i64, f32)>]) -> (bool, Vec<Vec<Option<i64>>>) {
    // 詳細判別: 1行に2個以上の整数(離れ方)がある、または整数中心が列中心に近い
    let mut detailed = false;
    for row in rows {
        if row.len() >= 2 {
            let mut min_x = f32::MAX;
            let mut max_x = f32::MIN;
            for &(_, x) in row {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
            }
            if max_x - min_x >= 60.0 {
                detailed = true;
            }
        }
        for &(_, x) in row {
            for c in JUDGE_COL_CENTERS {
                if (x - c as f32).abs() <= 15.0 {
                    detailed = true;
                }
            }
        }
    }
    let ncols = if detailed { 4 } else { 1 };
    let mut cells: Vec<Vec<Option<i64>>> = vec![vec![None; ncols]; 4];
    for (ri, row) in rows.iter().enumerate() {
        for &(v, x) in row {
            if detailed {
                let mut best = 0usize;
                let mut bestd = f32::MAX;
                for (ci, c) in JUDGE_COL_CENTERS.iter().enumerate() {
                    let d = (x - *c as f32).abs();
                    if d < bestd {
                        bestd = d;
                        best = ci;
                    }
                }
                if bestd <= 25.0 {
                    cells[ri][best] = Some(v);
                }
            } else {
                cells[ri][0] = Some(v);
            }
        }
    }
    (detailed, cells)
}

/// 左上タイトルのOCRテキストからリザルト画面かを判定する
pub fn is_result_screen_text(text: &str) -> bool {
    let norm: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    // OCR が末尾の T を I と誤読みするケースがあるため DIVERESUL までで判定する
    norm.contains("DIVERESUL")
}

/// クリアバナー文字列から (clear, clearType) を判定する。
/// OCR の空白・句読点の揺れに強いようキーワードで判定する（バナー文言は相互排他）。
pub fn parse_banner(text: &str) -> Option<(i32, i32)> {
    let norm: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    if norm.contains("FAILED") {
        Some((1, 1))
    } else if norm.contains("PERFECT") {
        Some((2, 4))
    } else if norm.contains("LINK") {
        Some((2, 3))
    } else if norm.contains("CLEARED") {
        Some((2, 2))
    } else {
        None
    }
}

/// 判定数からクリア状況を推定する（バナー OCR 失敗時のフォールバック）。
/// (j_exactPlus, j_exact, j_near, j_break, clearHp)。
/// 判定合計が 0（未読取）なら None。BREAK が 0 で全 EXACT+ なら PERFECT DIVE、
/// BREAK が 0 なら FULL LINK、それ以外は clearHp の符号で FAILED / CLEARED。
pub fn infer_clear_from_judgments(
    ep: i64,
    e: i64,
    n: i64,
    b: i64,
    hp: Option<i64>,
) -> Option<(i32, i32)> {
    if ep + e + n + b <= 0 {
        return None;
    }
    if b == 0 && e == 0 && n == 0 {
        Some((2, 4))
    } else if b == 0 {
        Some((2, 3))
    } else {
        hp.map(|v| if v < 0 { (1, 1) } else { (2, 2) })
    }
}

/// 難易度バッジの平均色(HSV hue)から難易度値を返す
pub fn difficulty_from_hue(hue: f32, sat: f32, val: f32) -> Option<i32> {
    if sat < 0.25 || val < 0.2 {
        return None;
    }
    let h = if hue < 0.0 { hue + 360.0 } else { hue };
    if h >= 320.0 || h < 15.0 {
        Some(8) // 赤 = FBD
    } else if h >= 245.0 && h < 320.0 {
        Some(4) // 紫 = ULT
    } else if h >= 195.0 && h < 245.0 {
        Some(1) // 青 = MIN
    } else if h >= 160.0 && h < 195.0 {
        Some(2) // 青緑 = EVO
    } else {
        None
    }
}

/// RGB(0-255)からHSVへ変換
pub fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let hue = if d <= 0.0 {
        0.0
    } else if mx == r {
        let mut h = ((g - b) / d) % 6.0;
        if h < 0.0 {
            h += 6.0;
        }
        60.0 * h
    } else if mx == g {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let sat = if mx <= 0.0 { 0.0 } else { d / mx };
    (hue, sat, mx / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_banner_keywords() {
        assert_eq!(parse_banner("DIVE FAILED"), Some((1, 1)));
        assert_eq!(parse_banner("DIVE CLEARED"), Some((2, 2)));
        assert_eq!(parse_banner("FULL LINK"), Some((2, 3)));
        assert_eq!(parse_banner("PERFECT DIVE"), Some((2, 4)));
        // 空白・句読点の揺れ・OCR の分割読みにも強い
        assert_eq!(parse_banner("DIVE  CLEARED!"), Some((2, 2)));
        assert_eq!(parse_banner("FULL-LINK"), Some((2, 3)));
        assert_eq!(parse_banner("PERFECTDIVE"), Some((2, 4)));
        assert_eq!(parse_banner(""), None);
        assert_eq!(parse_banner("DIVE"), None);
    }

    #[test]
    fn infer_clear_from_judgments_cases() {
        // 全 EXACT+ -> PERFECT DIVE
        assert_eq!(infer_clear_from_judgments(100, 0, 0, 0, None), Some((2, 4)));
        // BREAK 0 で EXACT/NEAR あり -> FULL LINK
        assert_eq!(infer_clear_from_judgments(50, 10, 5, 0, None), Some((2, 3)));
        // BREAK あり: clearHp の符号で FAILED / CLEARED
        assert_eq!(infer_clear_from_judgments(50, 10, 5, 3, Some(-13)), Some((1, 1)));
        assert_eq!(infer_clear_from_judgments(50, 10, 5, 3, Some(15)), Some((2, 2)));
        assert_eq!(infer_clear_from_judgments(50, 10, 5, 3, Some(0)), Some((2, 2)));
        // clearHp 未読取 -> None
        assert_eq!(infer_clear_from_judgments(50, 10, 5, 3, None), None);
        // 判定合計 0（未読取）-> None
        assert_eq!(infer_clear_from_judgments(0, 0, 0, 0, Some(-1)), None);
    }
}
