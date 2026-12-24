//! CSVレコード構造体と example.csv 準拠の追記出力。

use serde::Serialize;

/// example.csv のヘッダー（45列固定）
pub const HEADER: &str = "source,id,gameSongIdStr,gameSongId,songId,difficulty,clear,clearType,maxCombo,clearHp,score,recordAt,tap_unPlay,tap_break,tap_earlyNear,tap_lateNear,tap_earlyExact,tap_lateExact,tap_exactPlus,hold_unPlay,hold_break,hold_earlyNear,hold_lateNear,hold_earlyExact,hold_lateExact,hold_exactPlus,field_unPlay,field_break,field_earlyNear,field_lateNear,field_earlyExact,field_lateExact,field_exactPlus,flick_unPlay,flick_break,flick_earlyNear,flick_lateNear,flick_earlyExact,flick_lateExact,flick_exactPlus,j_exactPlus,j_exact,j_near,j_break,j_unPlay";

/// 45列固定のCSVレコード
#[derive(Debug, Default, Serialize, Clone)]
pub struct Record {
    pub source: String,
    pub id: String,
    pub game_song_id_str: String,
    pub game_song_id: String,
    pub song_id: String,
    pub difficulty: String,
    pub clear: String,
    pub clear_type: String,
    #[serde(rename = "maxCombo")]
    pub max_combo: String,
    #[serde(rename = "clearHp")]
    pub clear_hp: String,
    pub score: String,
    #[serde(rename = "recordAt")]
    pub record_at: String,
    pub tap_un_play: String,
    pub tap_break: String,
    #[serde(rename = "tap_earlyNear")]
    pub tap_early_near: String,
    #[serde(rename = "tap_lateNear")]
    pub tap_late_near: String,
    #[serde(rename = "tap_earlyExact")]
    pub tap_early_exact: String,
    #[serde(rename = "tap_lateExact")]
    pub tap_late_exact: String,
    #[serde(rename = "tap_exactPlus")]
    pub tap_exact_plus: String,
    pub hold_un_play: String,
    pub hold_break: String,
    #[serde(rename = "hold_earlyNear")]
    pub hold_early_near: String,
    #[serde(rename = "hold_lateNear")]
    pub hold_late_near: String,
    #[serde(rename = "hold_earlyExact")]
    pub hold_early_exact: String,
    #[serde(rename = "hold_lateExact")]
    pub hold_late_exact: String,
    #[serde(rename = "hold_exactPlus")]
    pub hold_exact_plus: String,
    pub field_un_play: String,
    pub field_break: String,
    #[serde(rename = "field_earlyNear")]
    pub field_early_near: String,
    #[serde(rename = "field_lateNear")]
    pub field_late_near: String,
    #[serde(rename = "field_earlyExact")]
    pub field_early_exact: String,
    #[serde(rename = "field_lateExact")]
    pub field_late_exact: String,
    #[serde(rename = "field_exactPlus")]
    pub field_exact_plus: String,
    pub flick_un_play: String,
    pub flick_break: String,
    #[serde(rename = "flick_earlyNear")]
    pub flick_early_near: String,
    #[serde(rename = "flick_lateNear")]
    pub flick_late_near: String,
    #[serde(rename = "flick_earlyExact")]
    pub flick_early_exact: String,
    #[serde(rename = "flick_lateExact")]
    pub flick_late_exact: String,
    #[serde(rename = "flick_exactPlus")]
    pub flick_exact_plus: String,
    #[serde(rename = "j_exactPlus")]
    pub j_exact_plus: String,
    #[serde(rename = "j_exact")]
    pub j_exact: String,
    #[serde(rename = "j_near")]
    pub j_near: String,
    #[serde(rename = "j_break")]
    pub j_break: String,
    #[serde(rename = "j_unPlay")]
    pub j_un_play: String,
    /// 詳細表示で読み取ったか（CSV列ではなく、クリップボード重複排除の判定にのみ使用）
    #[serde(skip)]
    pub detailed: bool,
    /// OCR で読み取った曲名（CSV列ではなく、GUI の直近レコード詳細ビュー表示用）
    #[serde(skip)]
    pub ocr_title: String,
    /// OCR で読み取ったアーティスト名（CSV列ではなく、GUI の直近レコード詳細ビュー表示用）
    #[serde(skip)]
    pub ocr_artist: String,
}

/// Option<i64> をCSV用文字列へ
pub fn opt_i64(v: Option<i64>) -> String {
    match v {
        Some(v) => v.to_string(),
        None => String::new(),
    }
}

/// Option<u32> をCSV用文字列へ
pub fn opt_u32(v: Option<u32>) -> String {
    match v {
        Some(v) => v.to_string(),
        None => String::new(),
    }
}

/// レコードを1行（CRLF終端・クォートなしの45列）へシリアライズする
fn serialize_record(rec: &Record) -> Result<String, String> {
    let mut buf = Vec::new();
    {
        let mut w = csv::WriterBuilder::new().has_headers(false).from_writer(&mut buf);
        w.serialize(rec).map_err(|e| format!("csv serialize error: {e}"))?;
        w.flush().map_err(|e| format!("csv flush error: {e}"))?;
    }
    let mut out = String::from_utf8(buf).map_err(|e| format!("utf8 error: {e}"))?;
    // 改行をCRLFへ正規化
    out = out.replace("\r\n", "\n");
    out = out.replace('\n', "\r\n");
    Ok(out)
}

/// 既存ファイルがあればヘッダを書かず末尾へ追記する（UTF-8 BOM付き）
pub fn append_record(path: &str, rec: &Record) -> Result<(), String> {
    let line = serialize_record(rec)?;
    let exists = std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("csv open error: {e}"))?;
    use std::io::Write;
    if !exists {
        // BOM + ヘッダー
        file.write_all(&[0xEF, 0xBB, 0xBF])
            .map_err(|e| format!("csv write error: {e}"))?;
        file.write_all(HEADER.as_bytes())
            .map_err(|e| format!("csv write error: {e}"))?;
        file.write_all(b"\r\n")
            .map_err(|e| format!("csv write error: {e}"))?;
    }
    file.write_all(line.as_bytes())
        .map_err(|e| format!("csv write error: {e}"))?;
    Ok(())
}

/// 既存ファイルの最後のデータ行を `rec` で置き換える（簡易→詳細昇格時のインプレース更新用）。
/// ファイル不存在・データ行なしの場合は追記にフォールバックする。
pub fn replace_last_record(path: &str, rec: &Record) -> Result<(), String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => return append_record(path, rec),
    };
    // BOM を除去して本文を取り出す
    let body = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        &bytes[..]
    };
    let text = std::str::from_utf8(body).map_err(|e| format!("utf8 error: {e}"))?;
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    // 末尾の空行を除去
    while lines.last().map(|s| s.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    // ヘッダのみの場合（データ行なし）は追記へフォールバック
    if lines.len() <= 1 {
        return append_record(path, rec);
    }
    let row = serialize_record(rec)?;
    let row = row.trim_end_matches("\r\n").to_string();
    lines.pop(); // 最後のデータ行を除去
    lines.push(row);
    let mut out = Vec::new();
    out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    out.extend_from_slice(HEADER.as_bytes());
    out.extend_from_slice(b"\r\n");
    for l in &lines[1..] {
        out.extend_from_slice(l.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    std::fs::write(path, out).map_err(|e| format!("csv write error: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_last_record_updates_final_row() {
        let path = std::env::temp_dir().join("infalsus_replace_test.csv");
        let path_str = path.to_str().unwrap().to_string();
        let _ = std::fs::remove_file(&path);
        let mut r1 = Record::default();
        r1.song_id = "1".to_string();
        r1.score = "100".to_string();
        append_record(&path_str, &r1).unwrap();
        let mut r2 = Record::default();
        r2.song_id = "2".to_string();
        r2.score = "200".to_string();
        append_record(&path_str, &r2).unwrap();
        // 最終行を詳細レコードへ置き換える
        let mut r3 = Record::default();
        r3.song_id = "2".to_string();
        r3.score = "200".to_string();
        r3.detailed = true;
        r3.tap_break = "13".to_string();
        replace_last_record(&path_str, &r3).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..3], &[0xEF, 0xBB, 0xBF], "BOM must be preserved");
        let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
        let lines: Vec<&str> = text
            .split('\n')
            .map(|l| l.trim_end_matches('\r'))
            .filter(|l| !l.is_empty())
            .collect();
        assert_eq!(lines.len(), 3, "header + 2 data rows");
        assert!(lines[2].contains(",13,"), "tap_break must be filled: {}", lines[2]);
        assert!(lines[1].contains(",100"), "first data row unchanged");
        let _ = std::fs::remove_file(&path);
    }
}