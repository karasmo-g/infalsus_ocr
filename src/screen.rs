//! Phase3: 画面キャプチャ常駐監視。
//! 1 秒間隔で GDI BitBlt によりプライマリ画面をキャプチャし、`is_result_screen`
//! （左上 DIVE RESULT の小さいROIのみをOCR、SPEC §2）でリザルト画面かを判定する。
//! リザルト画面なら 1.8 秒待って画面を収束させ、再キャプチャした全体を `analyze`
//! して共通パイプライン（pipeline.rs）経由で CSV に追記する。GUI のチェックボタンで
//! on/off する（クリップボード監視と排他、SPEC §7）。
//! 本番パスではパニックせず `Result` / 安全なスキップで処理する。

use std::sync::mpsc;
use std::time::Duration;

use image::RgbaImage;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, DIB_RGB_COLORS,
    GetDC, GetDIBits, ReleaseDC, SelectObject, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SYSTEM_METRICS_INDEX};

use crate::songs::Masters;
use crate::watch::WatchEvent;

/// プライマリ画面をキャプチャして RGBA へ変換する（32bit top-down BGRA → RGBA）。
/// 失敗時は None（パニックしない）。
pub fn capture_primary() -> Option<RgbaImage> {
    unsafe {
        let w = GetSystemMetrics(SYSTEM_METRICS_INDEX(0));
        let h = GetSystemMetrics(SYSTEM_METRICS_INDEX(1));
        if w <= 0 || h <= 0 {
            eprintln!("screen: invalid screen size {w}x{h}");
            return None;
        }
        let hdc_screen = GetDC(HWND::default());
        if hdc_screen.is_invalid() {
            eprintln!("screen: GetDC failed");
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbmp = CreateCompatibleBitmap(hdc_screen, w, h);
        if hbmp.is_invalid() {
            eprintln!("screen: CreateCompatibleBitmap failed");
            ReleaseDC(HWND::default(), hdc_screen);
            return None;
        }
        let old = SelectObject(hdc_mem, hbmp);
        let blitted = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, 0, 0, SRCCOPY).is_ok();
        // 32bit top-down (biHeight 負) で BGRA を取得する
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = if blitted {
            GetDIBits(
                hdc_mem,
                hbmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        let _ = SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);
        if lines == 0 {
            eprintln!("screen: GetDIBits failed (blitted={blitted})");
            return None;
        }
        // BGRA → RGBA
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        RgbaImage::from_raw(w as u32, h as u32, buf)
    }
}

/// 画面監視のハンドル。stop() で監視スレッドを停止する。
pub struct ScreenWatchHandle {
    stop_tx: mpsc::Sender<()>,
    thread: std::thread::JoinHandle<()>,
}

impl ScreenWatchHandle {
    /// 監視スレッドを停止する（100ms 刻みの停止待ち応答付き）
    pub fn stop(self) {
        let _ = self.stop_tx.send(());
        let _ = self.thread.join();
    }
}

/// 画面キャプチャ監視を開始する（1 秒間隔、検知後 1.5 秒の収束待ち、別スレッド）。
/// ワーカーイベントは ev_tx へ送る。GUI とコンソールの両方から利用する。
pub fn start_screen_watch(
    csv_path: &str,
    masters: std::sync::Arc<Masters>,
    ev_tx: mpsc::Sender<WatchEvent>,
) -> ScreenWatchHandle {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let csv_path = csv_path.to_string();
    let thread = std::thread::spawn(move || {
        // OCR はワーカーで COM 初期化が必要（watch のワーカーと同じ）
        let _ = unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
            )
        };
        let mut state = crate::pipeline::PipelineState::default();
        loop {
            if stop_rx.try_recv().is_ok() {
                break;
            }
            // 1 秒待つ（停止要求に 100ms 刻みで応答する）
            let mut waited_ms = 0;
            while waited_ms < 1000 {
                if stop_rx.try_recv().is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
                waited_ms += 100;
            }
            // 小さい範囲の判定: リザルト画面でなければ何もしない（SPEC §2）
            let Some(img) = capture_primary() else {
                continue;
            };
            if !crate::is_result_screen(&img) {
                state.reset_written();
                continue;
            }
            // リザルト画面検知から 1.8 秒待つ（画面の収束待ち。停止要求には
            // 100ms 刻みで応答する）
            let mut settle_ms = 0;
            while settle_ms < 1800 {
                if stop_rx.try_recv().is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
                settle_ms += 100;
            }
            // 収束後に再キャプチャした画像で全体を OCR して CSV へ
            // （重複排除はパイプライン側）
            let Some(img) = capture_primary() else {
                continue;
            };
            if !crate::is_result_screen(&img) {
                state.reset_written();
                continue;
            }
            crate::pipeline::process_result(&img, &masters, &csv_path, &ev_tx, &mut state);
        }
    });
    ScreenWatchHandle { stop_tx, thread }
}

/// 画面キャプチャ監視を常駐させる（戻らない）。コンソールモード用。
pub fn run_screen_watch(csv_path: &str, masters: Masters) {
    let (ev_tx, _ev_rx) = mpsc::channel::<WatchEvent>();
    let _handle = start_screen_watch(csv_path, std::sync::Arc::new(masters), ev_tx);
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// デバッグ: プライマリ画面を 1 回キャプチャして PNG 保存し、リザルト画面かを出力する。
pub fn screen_shot(path: &str) -> Result<(), String> {
    let img = capture_primary().ok_or("capture failed")?;
    let is_result = crate::is_result_screen(&img);
    img.save(path).map_err(|e| format!("save failed: {e}"))?;
    println!(
        "screen shot: {path} ({}x{}, result_screen={is_result})",
        img.width(),
        img.height()
    );
    Ok(())
}