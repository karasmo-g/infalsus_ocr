//! songs.json マスタとの照合。

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Deserialize)]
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