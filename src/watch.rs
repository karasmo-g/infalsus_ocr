//! Phase3: クリップボード常駐監視。
//! 専用スレッドで `AddClipboardFormatListener` + `HWND_MESSAGE` ウィンドウの
//! `WM_CLIPBOARDUPDATE` をフックし、変化時に画像(CF_DIB)を取得する。
//! 80ms デバウンス・最大3回リトライ・ハッシュ重複排除を経た後、
//! `mpsc` チャネル経由でワーカースレッドへ送り OCR・songId+score 重複排除・CSV 書き込みを実行する。
//! 本番パスではパニックせず `Result` / 安全なスキップで処理する。

use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use image::RgbaImage;
use windows::core::w;
use windows::Win32::Foundation::{HWND, HGLOBAL, HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable,
    OpenClipboard,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_DIB;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
    RegisterClassExW, TranslateMessage, HWND_MESSAGE, MSG, PM_REMOVE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CLIPBOARDUPDATE, WNDCLASSEXW,
};

use crate::songs::SongEntry;

/// wndproc からワーカーへ送るための送信側（初期化前に届く更新は破棄する）
static SENDER: Mutex<Option<mpsc::Sender<RgbaImage>>> = Mutex::new(None);
/// 直前に処理した画像のハッシュ（重複処理しない）
static LAST_HASH: Mutex<Option<u64>> = Mutex::new(None);

/// FNV-1a 64bit ハッシュ（外部クレード不要の簡易重複排除用）
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// CF_DIB (BITMAPINFOHEADER + ピクセル) を RGBA 画像へ変換する。
/// 24/32bit・トップダウン/ボトムアップに対応、それ以外は None。
fn dib_to_rgba(ptr: *const u8, size: usize) -> Option<RgbaImage> {
    if size < 40 {
        eprintln!("watch: dib too small: {size}");
        return None;
    }
    let b = unsafe { std::slice::from_raw_parts(ptr, size) };
    let bi_size = u32::from_le_bytes(b[0..4].try_into().ok()?) as usize;
    let bi_width = i32::from_le_bytes(b[4..8].try_into().ok()?);
    let bi_height = i32::from_le_bytes(b[8..12].try_into().ok()?);
    let bi_bitcount = u16::from_le_bytes(b[14..16].try_into().ok()?);
    let bi_compression = u32::from_le_bytes(b[16..20].try_into().ok()?);
    // BI_RGB(0) と 32bit の BI_BITFIELDS(3) を許可。32bit は BGRA として扱う。
    if (bi_compression != 0 && bi_compression != 3) || bi_width <= 0 || bi_height == 0 {
        eprintln!("watch: dib header invalid: comp={bi_compression} w={bi_width} h={bi_height}");
        return None;
    }
    if bi_bitcount != 24 && bi_bitcount != 32 {
        eprintln!("watch: dib bitcount unsupported: {bi_bitcount}");
        return None;
    }
    if bi_compression == 3 && bi_bitcount != 32 {
        eprintln!("watch: dib bitfields unsupported bitcount: {bi_bitcount}");
        return None;
    }
    let w = bi_width as u32;
    let h = bi_height.unsigned_abs();
    let top_down = bi_height < 0;
    let stride = ((w * bi_bitcount as u32 + 31) / 32) * 4;
    // ヘッダ+ピクセル分が確保済みメモリ内に収まることを確認してから読む
    if bi_size.saturating_add((stride * h) as usize) > size {
        eprintln!(
            "watch: dib buffer too small: hdr={bi_size} pixels={} size={size}",
            (stride as usize) * (h as usize)
        );
        return None;
    }
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let src_row = if top_down { y } else { h - 1 - y };
        let src = &b[bi_size + src_row as usize * stride as usize..];
        for x in 0..w {
            let p = &src[x as usize * (bi_bitcount as usize / 8)..];
            let d = ((y * w + x) * 4) as usize;
            rgba[d] = p[2];
            rgba[d + 1] = p[1];
            rgba[d + 2] = p[0];
            rgba[d + 3] = if bi_bitcount == 32 { p[3] } else { 255 };
        }
    }
    RgbaImage::from_raw(w, h, rgba)
}

/// OpenClipboard → CF_DIB → RGBA を 1 回試す。失敗時は None。
fn try_fetch_dib() -> Option<RgbaImage> {
    unsafe {
        if let Err(e) = OpenClipboard(None) {
            eprintln!("watch: open clipboard failed: {e}");
            return None;
        }
        let res = (|| {
            if let Err(e) = IsClipboardFormatAvailable(CF_DIB.0 as u32) {
                eprintln!("watch: format check failed: {e}");
                return None;
            }
            let Ok(handle) = GetClipboardData(CF_DIB.0 as u32) else {
                eprintln!("watch: get clipboard data failed");
                return None;
            };
            if handle.is_invalid() {
                eprintln!("watch: clipboard handle invalid");
                return None;
            }
            let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u8;
            if ptr.is_null() {
                eprintln!("watch: global lock null");
                return None;
            }
            let size = GlobalSize(HGLOBAL(handle.0));
            let img = dib_to_rgba(ptr, size);
            let _ = GlobalUnlock(HGLOBAL(handle.0));
            img
        })();
        let _ = CloseClipboard();
        res
    }
}

/// クリップボード画像を最大3回リトライして取得する
fn fetch_clipboard_image() -> Option<RgbaImage> {
    for attempt in 0..3 {
        if let Some(img) = try_fetch_dib() {
            return Some(img);
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    None
}

/// 重複排除の判定結果
enum Dedup {
    /// 新規行として追記する
    Append,
    /// 簡易→詳細昇格: 直前に追記した行（簡易行）を詳細行へインプレース置換する
    ReplaceLast,
    /// 同一結果: スキップ
    Skip,
}

/// 直前に追記したレコード (songId, score, 詳細フラグ) を基に追記動作を判定する。
/// - songId・score がどちらも直前と一致する場合 → Skip（重複行防止）
/// - 例外: 直前が簡易表示で今回が詳細表示の場合 → ReplaceLast（簡易行を詳細行へインプレース更新）
fn dedup_action(last: Option<&(String, String, bool)>, rec: &crate::csvout::Record) -> Dedup {
    match last {
        Some((sid, score, last_detailed)) => {
            if rec.song_id == *sid && rec.score == *score {
                if rec.detailed && !*last_detailed {
                    Dedup::ReplaceLast
                } else {
                    Dedup::Skip
                }
            } else {
                Dedup::Append
            }
        }
        None => Dedup::Append,
    }
}
/// WM_CLIPBOARDUPDATE 受信後: 80ms デバウンス → 滞留メッセージ吸収 → 取得 → 重複排除 → 転送
fn handle_clipboard_update() {
    std::thread::sleep(Duration::from_millis(80));
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        if msg.message == WM_CLIPBOARDUPDATE {
            std::thread::sleep(Duration::from_millis(80));
        }
    }
    let Some(img) = fetch_clipboard_image() else {
        eprintln!("watch: fetch failed");
        return; // CF_DIB が無い / 取得失敗はスキップ
    };
    let hash = fnv1a(img.as_raw());
    {
        let mut last = LAST_HASH.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(hash) {
            return; // 直前と同じ画像は重複処理しない
        }
        *last = Some(hash);
    }
    let guard = SENDER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tx) = guard.as_ref() {
        let _ = tx.send(img);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        handle_clipboard_update();
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// ワーカーから GUI / コンソールへ送るイベント
pub enum WatchEvent {
    /// ログ1行（println!/eprintln! と対応）
    Log(String),
    /// CSV への新規追記
    Append(Box<crate::csvout::Record>),
    /// 直前行の簡易→詳細昇格置換
    ReplaceLast(Box<crate::csvout::Record>),
    /// songId+score 重複によるスキップ
    Skip(String),
}

/// 常駐監視のハンドル。stop() でリスナーとワーカーを停止する。
pub struct WatchHandle {
    stop_tx: mpsc::Sender<()>,
    listener: std::thread::JoinHandle<()>,
}

impl WatchHandle {
    /// リスナースレッドを停止し、ワーカーへの送信側を閉じる（ワーカーはループ終了する）
    pub fn stop(self) {
        let _ = self.stop_tx.send(());
        *SENDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = self.listener.join();
    }
}

/// クリップボード監視を開始する（リスナーは別スレッド）。
/// ワーカーイベントは ev_tx へ送る。GUI とコンソールの両方から利用する。
pub fn start_watch(
    csv_path: &str,
    master: std::sync::Arc<Vec<SongEntry>>,
    ev_tx: mpsc::Sender<WatchEvent>,
) -> WatchHandle {
    let (tx, rx) = mpsc::channel::<RgbaImage>();
    *SENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    let csv_path = csv_path.to_string();
    let csv_path_log = csv_path.clone();

    // ワーカー: OCR・CSV 書き込みを別スレッドで実行
    let _worker = std::thread::spawn(move || {
        let _ = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) };
        // 直前に追記した (songId, score, 詳細フラグ): songId・score が一致すると追記をスキップ（SPEC §5）
        let mut last: Option<(String, String, bool)> = None;
        for img in rx {
            // リザルト画面以外はスキップ（SPEC §2）
            if !crate::is_result_screen(&img) {
                continue;
            }
            match crate::analyze(&img, &master[..], false, "watch_crops") {
                Ok(rec) => match dedup_action(last.as_ref(), &rec) {
                    Dedup::Skip => {
                        let msg = format!(
                            "csv skipped (duplicate songId+score): songId={} score={}",
                            rec.song_id, rec.score
                        );
                        println!("{msg}");
                        let _ = ev_tx.send(WatchEvent::Skip(msg));
                    }
                    Dedup::ReplaceLast => {
                        // 簡易→詳細: 直前の簡易行を詳細行へインプレース置換（両方を残さない）
                        match crate::csvout::replace_last_record(&csv_path, &rec) {
                            Ok(()) => {
                                println!("csv row upgraded to detailed: {csv_path}");
                                let _ = ev_tx.send(WatchEvent::Log(format!(
                                    "csv row upgraded to detailed: {csv_path}"
                                )));
                                let _ = ev_tx.send(WatchEvent::ReplaceLast(Box::new(rec.clone())));
                                last = Some((rec.song_id.clone(), rec.score.clone(), true));
                            }
                            Err(e) => {
                                eprintln!("csv error: {e}");
                                let _ = ev_tx.send(WatchEvent::Log(format!("csv error: {e}")));
                            }
                        }
                    }
                    Dedup::Append => {
                        match crate::csvout::append_record(&csv_path, &rec) {
                            Ok(()) => {
                                println!("csv appended: {csv_path}");
                                let _ = ev_tx.send(WatchEvent::Log(format!(
                                    "csv appended: {csv_path}"
                                )));
                                let _ = ev_tx.send(WatchEvent::Append(Box::new(rec.clone())));
                                last = Some((rec.song_id.clone(), rec.score.clone(), rec.detailed));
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
    });

    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    // リスナー: メッセージ専用ウィンドウ + メッセージループ（停止イベントで抜ける）
    let listener = std::thread::spawn(move || {
        let class_name = w!("infalsus_rating_watch");
        let hinstance = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            lpszClassName: class_name,
            hInstance: HINSTANCE(hinstance.0),
            ..Default::default()
        };
        let atom = unsafe { RegisterClassExW(&wc) };
        if atom == 0 {
            eprintln!("watch: register class failed");
            return;
        }
        // 作成の再試行: この環境ではプロセス内の最初の CreateWindowExW が
        // E_INVALIDARG を返すことがあるため、HWND_MESSAGE を2回試み、
        // それでも失敗したら exstyle 0 の非表示ウィンドウへフォールバックする。
        let mut hwnd = HWND::default();
        let mut ok = false;
        for i in 0..3 {
            let ex = if i < 2 {
                WINDOW_EX_STYLE(HWND_MESSAGE.0 as isize as u32)
            } else {
                WINDOW_EX_STYLE(0)
            };
            let r = unsafe {
                CreateWindowExW(
                    ex,
                    class_name,
                    w!(""),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    HINSTANCE(hinstance.0),
                    None,
                )
            };
            match r {
                Ok(h) => {
                    hwnd = h;
                    ok = true;
                    break;
                }
                Err(e) => eprintln!("watch: create window attempt {i} failed: {e}"),
            }
        }
        if !ok {
            eprintln!("watch: create window failed");
            return;
        }
        if unsafe { AddClipboardFormatListener(hwnd) }.is_err() {
            eprintln!("watch: add listener failed");
            return;
        }
        println!("watch: clipboard monitoring started (csv: {csv_path_log})");
        let mut msg = MSG::default();
        loop {
            if stop_rx.try_recv().is_ok() {
                break;
            }
            // メッセージを処理しつつ 50ms ごとに停止チェックする
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = unsafe { DestroyWindow(hwnd) };
    });

    WatchHandle { stop_tx, listener }
}

/// クリップボード監視を常駐させる（戻らない）。ワーカースレッドが OCR・CSV を担当する。
pub fn run_watch(csv_path: &str, master: Vec<SongEntry>) {
    let (ev_tx, _ev_rx) = mpsc::channel::<WatchEvent>();
    let _handle = start_watch(csv_path, std::sync::Arc::new(master), ev_tx);
    // 常駐: プロセス終了までブロック
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}
#[cfg(test)]
mod tests {
    use super::{dedup_action, Dedup};
    use crate::csvout::Record;

    fn rec(song_id: &str, score: &str, detailed: bool) -> Record {
        let mut r = Record::default();
        r.song_id = song_id.to_string();
        r.score = score.to_string();
        r.detailed = detailed;
        r
    }

    #[test]
    fn dedup_rules() {
        let simple = ("68".to_string(), "97354714".to_string(), false);
        let detail = ("68".to_string(), "97354714".to_string(), true);
        // 初回は常に追記
        assert!(matches!(
            dedup_action(None, &rec("68", "97354714", false)),
            Dedup::Append
        ));
        // 同一結果（簡易→簡易 / 詳細→詳細）はスキップ
        assert!(matches!(
            dedup_action(Some(&simple), &rec("68", "97354714", false)),
            Dedup::Skip
        ));
        assert!(matches!(
            dedup_action(Some(&detail), &rec("68", "97354714", true)),
            Dedup::Skip
        ));
        // 簡易→詳細はインプレース置換（例外: 両方残さない）
        assert!(matches!(
            dedup_action(Some(&simple), &rec("68", "97354714", true)),
            Dedup::ReplaceLast
        ));
        // 詳細→簡易はスキップ
        assert!(matches!(
            dedup_action(Some(&detail), &rec("68", "97354714", false)),
            Dedup::Skip
        ));
        // score が異なる / songId が異なる場合は追記
        assert!(matches!(
            dedup_action(Some(&simple), &rec("68", "96564758", false)),
            Dedup::Append
        ));
        assert!(matches!(
            dedup_action(Some(&detail), &rec("63", "97279719", true)),
            Dedup::Append
        ));
    }
}