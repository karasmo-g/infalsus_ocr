//! リザルト画面画像の共通パイプライン: analyze → 重複排除 → CSV 追記/置換。
//! クリップボード監視 (watch.rs) と画面キャプチャ監視 (screen.rs) の両方から使う。
//! 本番パスではパニックせず `Result` / 安全なスキップで処理する。

use std::sync::mpsc;

use image::RgbaImage;

use crate::songs::Masters;
use crate::watch::WatchEvent;

/// パイプライン状態: 直前に追記した (songId, score, 詳細フラグ)、直前の Skip メッセージ、
/// および「一度書き込んだ」ラッチ (written)。
/// 連続する同一 Skip は抑止してログspamを防ぐ（画面監視の連続表示対策）。
/// written は、書き込み後、リザルト画面以外が検知されるまで CSV への書き込みを
/// 抑止するためのラッチ（簡易→詳細のインプレース置換のみ例外）。呼び出し側が
/// is_result_screen が偽のときに reset_written() して解除する。
#[derive(Default)]
pub struct PipelineState {
    pub last: Option<(String, String, bool)>,
    pub last_skip: Option<String>,
    pub written: bool,
}

impl PipelineState {
    /// リザルト画面以外が検知されたときに書き込みラッチを解除する。
    pub fn reset_written(&mut self) {
        self.written = false;
        self.last_skip = None;
    }
}

/// 書き込みラッチ付きの追記動作ゲート: 既に書き込んでいれば、簡易→詳細の
/// ReplaceLast 以外の動作 (Append / Skip) は Skip に落とす。
/// ReplaceLast はラッチに関わらず許可する（SPEC §7 の例外）。
fn gate_action(written: bool, action: crate::watch::Dedup) -> crate::watch::Dedup {
    if written && !matches!(action, crate::watch::Dedup::ReplaceLast) {
        crate::watch::Dedup::Skip
    } else {
        action
    }
}

/// リザルト画面画像1枚を処理する: analyze → 重複排除 → CSV 追記/置換 → イベント送信。
/// 呼び出し側で `is_result_screen` 済みであること（リザルト画面以外はスキップする）。
pub fn process_result(
    img: &RgbaImage,
    masters: &Masters,
    csv_path: &str,
    ev_tx: &mpsc::Sender<WatchEvent>,
    state: &mut PipelineState,
) {
    match crate::analyze(img, masters, false, "watch_crops") {
        Ok(rec) => match gate_action(state.written, crate::watch::dedup_action(state.last.as_ref(), &rec)) {
            crate::watch::Dedup::Skip => {
                let msg = format!(
                    "csv skipped (duplicate songId+score): songId={} score={}",
                    rec.song_id, rec.score
                );
                // 直前と同じ Skip は送らない（画面がリザルト画面である間 every 1s
                // 判定が true になるため、連続表示時のログspamを防ぐ）
                if state.last_skip.as_deref() == Some(msg.as_str()) {
                    return;
                }
                state.last_skip = Some(msg.clone());
                println!("{msg}");
                let _ = ev_tx.send(WatchEvent::Skip(msg));
            }
            crate::watch::Dedup::ReplaceLast => {
                // 簡易→詳細: 直前の簡易行を詳細行へインプレース置換（両方を残さない）
                state.last_skip = None;
                match crate::csvout::replace_last_record(csv_path, &rec) {
                    Ok(()) => {
                        println!("csv row upgraded to detailed: {csv_path}");
                        let _ = ev_tx.send(WatchEvent::Log(format!(
                            "csv row upgraded to detailed: {csv_path}"
                        )));
                        let _ = ev_tx.send(WatchEvent::ReplaceLast(Box::new(rec.clone())));
                        state.last = Some((rec.song_id.clone(), rec.score.clone(), true));
                        state.written = true;
                    }
                    Err(e) => {
                        eprintln!("csv error: {e}");
                        let _ = ev_tx.send(WatchEvent::Log(format!("csv error: {e}")));
                    }
                }
            }
            crate::watch::Dedup::Append => {
                state.last_skip = None;
                match crate::csvout::append_record(csv_path, &rec) {
                    Ok(()) => {
                        println!("csv appended: {csv_path}");
                        let _ = ev_tx.send(WatchEvent::Log(format!(
                            "csv appended: {csv_path}"
                        )));
                        let _ = ev_tx.send(WatchEvent::Append(Box::new(rec.clone())));
                        state.last = Some((rec.song_id.clone(), rec.score.clone(), rec.detailed));
                        state.written = true;
                    }
                    Err(e) => {
                        eprintln!("csv error: {e}");
                        let _ = ev_tx.send(WatchEvent::Log(format!("csv error: {e}")));
                    }
                }
            }
        },
        Err(e) => {
            eprintln!("analyze error: {e}");
            let _ = ev_tx.send(WatchEvent::Log(format!("analyze error: {e}")));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::gate_action;
    use crate::watch::Dedup;
    #[test]
    fn gate_blocks_append_when_written() {
        assert!(matches!(gate_action(true, Dedup::Append), Dedup::Skip));
        assert!(matches!(gate_action(false, Dedup::Append), Dedup::Append));
    }
    #[test]
    fn gate_allows_replace_last_when_written() {
        assert!(matches!(gate_action(true, Dedup::ReplaceLast), Dedup::ReplaceLast));
        assert!(matches!(gate_action(false, Dedup::ReplaceLast), Dedup::ReplaceLast));
    }
    #[test]
    fn reset_written_clears_latch() {
        let mut state = super::PipelineState::default();
        state.written = true;
        state.last_skip = Some('x'.to_string());
        state.reset_written();
        assert!(!state.written);
        assert!(state.last_skip.is_none());
    }
}
