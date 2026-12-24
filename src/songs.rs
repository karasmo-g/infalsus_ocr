//! songs.json マスタとの照合。

use std::collections::HashMap;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Deserialize)]
pub struct SongEntry {
    #[serde(rename = "songId")]
    pub song_id: u32,
    pub name: String,
    pub artist: String,
}

/// 正規化後も保持する記号（曲名・アーティスト名に出現する数式記号など）
const KEEP_SYMBOLS: &[char] = &[
    '×', '∞', '▓', '・', '&', '+', '*', '#', '♪', '♫', '★', '☆', '♥', '◆', '◇', '●', '○', '■',
    '□',
];

/// NFKC正規化・小文字化・記号除去（▓ ∞ などの曲名記号は保持する）
pub fn normalize(s: &str) -> String {
    s.nfkc()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| c.is_alphanumeric() || KEEP_SYMBOLS.contains(c))
        .collect()
}

/// 編集距離（Levenshtein）
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 曲名・アーティスト名から songId を特定する。
/// 完全一致優先、なければアーティスト名のみの完全一致（一意な場合）、
/// 続いて正規化後「曲名のみ」で編集距離照合。
pub fn find_song_id(songs: &[SongEntry], title: &str, artist: &str) -> Option<u32> {
    let tn = normalize(title);
    let an = normalize(artist);
    if tn.is_empty() && an.is_empty() {
        return None;
    }
    // 完全一致（正規化後）。アーティスト名が読めない場合は曲名のみで照合
    if !tn.is_empty() {
        for s in songs {
            if normalize(&s.name) == tn
                && (an.is_empty() || normalize(&s.artist) == an)
            {
                return Some(s.song_id);
            }
        }
    }
    // アーティスト名のみ完全一致（曲名が読めない漢字・記号ケース用。一意な場合のみ採用）
    if !an.is_empty() {
        let mut hits: Vec<u32> = songs
            .iter()
            .filter(|s| {
                let sa = normalize(&s.artist);
                !sa.is_empty() && sa == an
            })
            .map(|s| s.song_id)
            .collect();
        hits.dedup();
        if hits.len() == 1 {
            return Some(hits[0]);
        }
    }
    // 曲名のみ編集距離
    if tn.is_empty() {
        return None;
    }
    let mut best: Option<(usize, u32)> = None;
    for s in songs {
        let sn = normalize(&s.name);
        if sn.is_empty() {
            continue;
        }
        let d = levenshtein(&tn, &sn);
        let limit = (tn.len().max(sn.len()) / 4).max(2);
        if d <= limit && best.map_or(true, |(bd, _)| d < bd) {
            best = Some((d, s.song_id));
        }
    }
    best.map(|(_, id)| id)
}

/// マスタファイルを読み込む
pub fn load_songs(path: &str) -> Result<Vec<SongEntry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("songs read error: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("songs parse error: {e}"))
}

/// 1 チャート分の情報（charts.json: 難易度ラベル → レベル・ノーツ数）
#[derive(Debug, Deserialize)]
pub struct ChartInfo {
    pub level: u32,
    /// ノーツ数合計（判定数 j_exactPlus〜j_break の和）。欠損時は None（notes 条件無効）
    #[serde(default)]
    pub notes: Option<u32>,
}

/// チャートマスタ1エントリ（charts.json）: songId → 難易度別レベル。
/// `charts` が空のエントリ（未登録曲）も存在し得る。
#[derive(Debug, Deserialize)]
pub struct ChartEntry {
    #[serde(rename = "songId")]
    pub song_id: u32,
    #[serde(default)]
    pub charts: HashMap<String, ChartInfo>,
}

/// 曲マスタ（songs.json）とチャートマスタ（charts.json）のまとめ。
/// analyze / 常駐監視 / GUI で共有する。
pub struct Masters {
    pub songs: Vec<SongEntry>,
    pub charts: Vec<ChartEntry>,
}

/// チャートマスタを読み込む
pub fn load_charts(path: &str) -> Result<Vec<ChartEntry>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("charts read error: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("charts parse error: {e}"))
}

/// (難易度ラベル, レベル[, ノーツ数]) が一致する songId を絞り込む。
/// `notes` が Some のときのみノーツ数条件も適用する（chart 側 notes 欠損は不一致）。
/// `charts` が空のエントリはどの条件でも一致しない（自動除外）。
pub fn filter_chart_ids(
    charts: &[ChartEntry],
    label: &str,
    level: u32,
    notes: Option<u32>,
) -> Vec<u32> {
    charts
        .iter()
        .filter(|e| {
            e.charts.get(label).map_or(false, |c| {
                c.level == level && notes.map_or(true, |n| c.notes == Some(n))
            })
        })
        .map(|e| e.song_id)
        .collect()
}

/// 難易度数値 → リザルト画面のラベル（SPEC §3.2）。未知の値は数値そのまま。
pub fn difficulty_label(d: &str) -> String {
    match d.trim() {
        "1" => "MIN".to_string(),
        "2" => "EVO".to_string(),
        "4" => "ULT".to_string(),
        "8" => "FBD".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_chart_ids_matches_difficulty_and_level() {
        let charts: Vec<ChartEntry> = serde_json::from_str(
            r#"[
              {"songId": 1, "charts": {}},
              {"songId": 2, "charts": {"EVO": {"level": 7, "notes": 100}, "FBD": {"level": 12, "notes": 200}}},
              {"songId": 3, "charts": {"EVO": {"level": 6, "notes": 90}}},
              {"songId": 4, "charts": {"EVO": {"level": 7}}}
            ]"#,
        )
        .unwrap();
        assert_eq!(filter_chart_ids(&charts, "EVO", 7, Some(100)), vec![2]);
        // notes 引数 None なら level のみ条件（notes 欠損の 4 も含まれる）
        assert_eq!(filter_chart_ids(&charts, "EVO", 7, None), vec![2, 4]);
        // notes 不一致は除外
        assert!(filter_chart_ids(&charts, "EVO", 7, Some(90)).is_empty());
        assert_eq!(filter_chart_ids(&charts, "FBD", 12, Some(200)), vec![2]);
        // レベル不一致・難易度ラベル不一致・空 charts は除外
        assert!(filter_chart_ids(&charts, "MIN", 7, Some(100)).is_empty());
        assert!(filter_chart_ids(&charts, "ULT", 12, Some(200)).is_empty());
        assert!(filter_chart_ids(&charts, "EVO", 12, Some(200)).is_empty());
    }

    #[test]
    fn difficulty_label_maps_values() {
        assert_eq!(difficulty_label("1"), "MIN");
        assert_eq!(difficulty_label("2"), "EVO");
        assert_eq!(difficulty_label("4"), "ULT");
        assert_eq!(difficulty_label("8"), "FBD");
        assert_eq!(difficulty_label("9"), "9");
        assert_eq!(difficulty_label(""), "");
    }
}