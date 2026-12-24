# In Falsus リザルトOCR・CSV記録ツール仕様書

## 1. 技術要件
- 言語: Rust (2021 edition以降)
- 動作形態: バックグラウンド常駐（クリップボードの画像変化を検知して自動処理）
- 補助機能: `--image <path>` オプション指定時は単発で画像解析し結果を標準出力・CSV追記する（デバッグ用）
- GUI: FLTK ウィンドウフロントエンドを**デフォルト**で起動する（単発解析・常駐監視の開始/停止・ログ表示。§7）。`--nogui` 指定時のみターミナルモード（クリップボード常駐監視、`--watch-screen` で画面キャプチャ常駐監視）になる。

## 2. 入力画像仕様・座標変換ルール
- 基準解像度を `1920x1080` とし、任意解像度 `(W, H)` に対しては `scale = min(W / 1920.0, H / 1080.0)` を用いて画面中央 `(W / 2, H / 2)` からの相対オフセットでROIを切り出すこと（単純な `x / W`, `y / H` 比率は16:10やウルトラワイドで縦ズレするため禁止）。
- 解析前に画像全体を `1/scale` 倍へリサイズし、基準解像度のピクセル密度へ正規化する（`normalize_to_base`）。4K 等 high-DPI 画像でも前処理・グリフ照合が基準密度で動作するようにするため。中央相対変換と等価な変換である。
- 左上の `DIVE RESULT` 領域をOCRし、一致しない画像はリザルト画面以外とみなしスキップする（CSVを書かず終了コード0で終了する）。
  - 判定ROI: `ROI_DIVERESULT` = 基準座標 `(185, 18, 120, 28)`（左上タイトル）。OCRテキスト是大文字化・英数字のみへ正規化し `DIVERESUL` を含む場合のみリザルト画面と判定する（末尾の T を I と誤読みしても許容する）。OCR自体が失敗した場合もリザルト画面以外とみなす。
  - 負例: `result_examples/not_result_screenshot.png`（リザルト画面以外のスクリーンショット）。デバッグ時この画像はスキップされ、CSVが書かれないこと。

## 3. 抽出項目と変換ルール
1. **曲名・アーティスト名 → `songId`**:
   - 中央上部の曲名（1行目）およびアーティスト名（2行目）をOCRし、外部マスタ `songs.json` と照合（完全一致優先、なければ正規化・類似度一致）して `songId` を取得する。照合対象は `charts.json` の (難易度ラベル, レベル, ノーツ数) フィルタで絞ったマスタ（下記 §3.1・項目2）。
   - 曲名・アーティスト名は日本語優先の OCR エンジン（`ja-JP`、無ければプロファイル言語）を使用する。前処理は二値化せずグレースケール（平均輝度が暗い場合は反転）で渡す（`prepare` の `fixed = -2`）。薄い漢字タイトルに対応するため。
   - 正規化は NFKC・小文字化に加え、`▓` `∞` などの曲名記号（`KEEP_SYMBOLS`）を保持する。
   - 照合順序: (1) 曲名＋アーティスト名の完全一致（アーティスト名が空のときは曲名のみの完全一致）、(2) アーティスト名のみ完全一致（一意な場合）、(3) 曲名のみの編集距離照合。
   - 曲名・アーティスト名がともに OCR で読めない場合のみ、タイトル ROI の元画像解像度で市松ブロック判定を行い、一致時は曲名を `▓` として扱う。判定基準: 明色ピクセル（luma ≥ 200）の bbox が ROI 中央のコンパクトな領域（幅 ≤ 0.5×ROI、高さ ≥ 0.6×ROI、bbox 中心の ROI 中心からの偏移 ≤ 0.15×ROI）を占め、かつ bbox 内充填率 ≥ 0.5（市松の暗ドットを含む）。通常のタイトルは薄い文字ストロークで bbox 内充填率が低い（~0.3）ため除外される。
   - OCR した曲名・アーティスト名は `Record` の内部フィールド（`ocr_title` / `ocr_artist`、`#[serde(skip)]`）に保持し、GUI の直近レコード詳細ビューに表示する（CSV 列ではない）。
2. **難易度 → `difficulty`**:
   - ジャケット左上にあるレベル数字枠の枠線・背景色をHSV色空間で判定する。
   - 青 = `1` (MIN), 青緑 = `2` (EVO), 紫 = `4` (ULT), 赤 = `8` (FBD)
   - **レベル数値**: 同タブ内の白数字（基準座標 `ROI_LEVEL`）を `read_numbers_level` で読み取る（有色背景と分離するよう閾値 200 下限※220 だと DIVE FAILED 画面の '3' が細部で分断され誤読するため 200。数字は縦 ~48px・横 ~20px、グループ間隔 12px）。1..=20 の整数が読めない場合は None（フィルタ無効）。CSV 列ではなくチャート照合フィルタ（§3.1）にのみ使う。
3. **スコア → `score`**:
   - `SCORE` 欄の数字（例: `100'003'268`, `098'272'806`）から `'` と先頭ゼロを除去した整数値。
   - 読み取りは §6 のグリフ・テンプレート照合を優先する（`read_numbers_score`: 数字は縦14px以上・横34px以下、アポストロフィは高さ(13px)で除外、グループ間隔18pxでアポストロフィ分をまたぐ。基準密度で数字は約28x39px）。OCR はグローにより1桁落ちることがあるためフォールバックに留める（グリフ読み取りが空のときのみ `prepare`+OCR へ戻る）。
4. **最大コンボ → `maxCombo`**:
   - `MAX LINK` 欄の整数値。
5. **クリア状況 → `clear` / `clearType`**:
   - 判定表の下のバナー文字列から判定（大文字化・空白正規化してキーワード部分一致）:
     - `FAILED` -> `clear = 1`, `clearType = 1`
     - `CLEARED` -> `clear = 2`, `clearType = 2`
     - `LINK` -> `clear = 2`, `clearType = 3`
     - `PERFECT` -> `clear = 2`, `clearType = 4`
   - バナー OCR が失敗した場合のフォールバック（判定数の後で判定）: `j_break` が 0 かつ `j_exact`・`j_near` が 0（全 EXACT+）-> PERFECT DIVE、`j_break` が 0 -> FULL LINK、それ以外は MISS GAUGE の符号で FAILED（負）/ CLEARED（0 以上）。判定合計が 0 の場合は空欄のまま。
6. **残HP (`clearHp`)**:
  - `clearType` が `1` (DIVE FAILED) または `2` (DIVE CLEARED) の場合のみ `MISS GAUGE` 右側の数値を読み取る。`3` (FULL LINK) または `4` (PERFECT DIVE) の場合は空欄とする（`maxCombo` は `3`, `4` の場合も `MAX LINK` の値を出力する）。
7. **簡易表示 / 詳細表示の自動判別**:
  - 言語設定に依存しないよう、1行目（上段 `EXACT`）の数値領域全体をOCRし、抽出された整数トークン数が **1個なら簡易表示**、**4個なら詳細表示** と判定する。
   - **簡易表示時**:
     - 上段 `EXACT` -> `j_exactPlus`
     - 下段 `EXACT` -> `j_exact`
     - `NEAR` -> `j_near`
     - `BREAK` -> `j_break`
     - `tap_*`, `hold_*`, `field_*`, `flick_*` はすべて空欄。
   - **詳細表示時**:
     - 左から順に `tap`, `hold`, `field`, `flick` の4列として読み取る。
     - 各列の上段 `EXACT` -> `*_exactPlus`
     - 各列の下段 `EXACT` -> `*_earlyExact`
     - 各列の `NEAR` -> `*_earlyNear`
     - 各列の `BREAK` -> `*_break`
     - `j_exactPlus`〜`j_break` には判定種別ごとの4列（tap/hold/field/flick）の和を記載する（いずれかの列が読めない場合は空欄）。
     - `j_unPlay` および未指定の `*_unPlay`, `*_lateNear`, `*_lateExact` は空欄。
   - **外部マスタ照合 (`songId`)**:
     - マスタ読み込み層を独立させ、入力マスタのキー名変更に追従しやすい構造にする。
     - NFKC正規化・小文字化・記号除去（`KEEP_SYMBOLS` の曲名記号は保持）を行った上で、「曲名＋アーティスト名」で照合し、アーティスト名が読めない場合は「アーティスト名のみ（一意）」→「曲名のみの編集距離照合」へフォールバックする。特定できない場合は `songId` を空欄として出力する。
   - **チャート照合フィルタ (`charts.json`)**:
      - `charts.json`（`songId` → `{MIN/EVO/ULT/FBD: {level, notes}}`）から、読み取り済みの (難易度ラベル, レベル) が一致する `songId` 群を絞り、さらに判定数の合計（j_exactPlus〜j_break の和＝ノーツ数）が読み取れている場合は `notes` 一致も要求して `songs.json` マスタをその群でフィルタしてから照合する。`charts` が空のエントリ（未登録曲）は常に除外。判定 4 種のいずれかが読めない場合、または chart 側 `notes` が欠損場合はノーツ数条件を無効化する。
      - プールは優先順に (level+notes) → (level) → 全マスタ の順で照合する。空プール（フィルタ不一致）は警告せず次へ進む。1 段でも後退した場合、または絞り込み群内で照合が失敗した場合のみ次プールへフォールバックし、ターミナルへ警告を出す。`charts.json` 読み込み失敗時は警告後、フィルタ無効で継続する（`--charts` でパス指定可能、デフォルト `charts.json`）。
      - ノーツ数と判定数の一致は実例（result1=1757 / result_failed=2123（DIVE FAILED）/ result_▓=2452）で検証済み。BREAK が miss を含むため判定合計は常にノーツ数合計と等しい。
      - `recordAt` 列は読み取り値ではなく、解析（`analyze`）時点の現在 UNIX 時間（ミリ秒）を写入する（§4）。

## 4. CSV出力仕様
- 出力先: 設定ファイルまたはデフォルト `infalsus_rating.csv`（既存ファイルがあればヘッダを書かず末尾に追記）
- 文字コード: UTF-8 (BOM付き), 改行コード: CRLF
- ヘッダー（45列固定・`example.csv` に完全準拠）:
  `source,id,gameSongIdStr,gameSongId,songId,difficulty,clear,clearType,maxCombo,clearHp,score,recordAt,tap_unPlay,tap_break,tap_earlyNear,tap_lateNear,tap_earlyExact,tap_lateExact,tap_exactPlus,hold_unPlay,hold_break,hold_earlyNear,hold_lateNear,hold_earlyExact,hold_lateExact,hold_exactPlus,field_unPlay,field_break,field_earlyNear,field_lateNear,field_earlyExact,field_lateExact,field_exactPlus,flick_unPlay,flick_break,flick_earlyNear,flick_lateNear,flick_earlyExact,flick_lateExact,flick_exactPlus,j_exactPlus,j_exact,j_near,j_break,j_unPlay`
- `id`, `gameSongIdStr`, `gameSongId` は空欄とする。`recordAt` は解析時点の現在 UNIX 時間（ミリ秒）。
- `source`は`manual`を記載する

## 5. クリップボード監視仕様
- Windows API `AddClipboardFormatListener` と `HWND_MESSAGE`（メッセージ専用ウィンドウ）を専用スレッドで動作させ、`WM_CLIPBOARDUPDATE` をフックする。
- `IsClipboardFormatAvailable(CF_DIB)` が偽の場合は即スキップする。
- 連続発火とロック競合を防ぐため、イベント受信後 80ms のデバウンス処理を入れ、画像データ取得時に最大3回リトライする。
- 直前に処理した画像のハッシュ値と一致する場合は重複処理しない。
- OCRおよびCSV書き込みは `mpsc` チャネル経由で別スレッドにて実行する。
- ワーカースレッドは解析前に `is_result_screen` でリザルト画面か判定し、以外の場合はスキップする（§2 と同じ規則）。
- `--image` を指定しない場合、ターミナルモード（`--nogui`）では常駐監視モードがデフォルト動作とする。引数なしのデフォルト起動は GUI（§7）。
- CF_DIB (BITMAPINFOHEADER) は RGBA へ変換して扱う。対応: 24bit/32bit、BI_RGB と 32bit の BI_BITFIELDS(3)（32bit は BGRA として扱う）、トップダウン/ボトムアップ両対応。ヘッダ読取前に確保サイズ (`GlobalSize`) とピクセル領域の境界を検査する。
- 重複排除は変換後 RGBA ピクセルの FNV-1a 64bit ハッシュを直前に処理した画像と比較して行う。
- songId・score の重複排除: 直前に追記したレコードの `songId`・`score`・表示モード（簡易/詳細）をワーカースレッドが記憶し、新たな解析結果の `songId`・`score` がともに一致する場合は追記をスキップする。ハッシュ排除はピクセルの完全一致のみを見るため、わずかに異なる再キャプチャでは効かず、これを補完する。
  - 例外: 直前が簡易表示で今回が詳細表示の場合は、直前に追記した行（簡易行）を詳細行へインプレース置換する（tap/hold/field/flick と j_* 合計を補完し、両行を残さない）。詳細表示→簡易表示の遷移はスキップする。
  - 記憶はプロセス内のみ（再起動後はリセットされる）。`--image` モードは対象外で、常に追記する。
- メッセージ専用ウィンドウの生成: この環境ではプロセス内の最初の `CreateWindowExW` が E_INVALIDARG を返すことがあるため、`HWND_MESSAGE` で2回試行し、それでも失敗した場合のみ exstyle 0 の非表示ウィンドウへフォールバックする（機能上同等）。
- ワーカースレッドは OCR (WinRT) の使用前に `RoInitialize(RO_INIT_SINGLETHREADED)` を実行する。
- クリップボードのロック競合 (E_ACCESSDENIED)、CF_DIB 不在、DIB 解析失敗はいずれも安全にスキップし、パニックしない。
- `source` は §4 のとおり常駐モードでも `manual` とする。

## 6. 数値グリフのテンプレートマッチング（判定数値・SCORE・MISS GAUGE）
Windows OCR は細い数字で不安定なため、`src/glyph.rs` で独自パイプラインにより読み取る。
- **二値化**: Otsu 閾値。前景(閾値以上)が過半なら背景が明るい画像とみなし反転して抜く(`detect_invert`)。
- **連結成分 → グリフ**: 数字は `h>=8 && 3<=w<=16`、負号バーは `h<=6 && w>=下限 && w<=14`。判定行はバー `w>=2h`、MISS GAUGE は `w>=h`(1px 棒も許容)。細い横棒 (`h<=2 && w>=4 && aspect>=2.5`) はテンプレート照合より先に '-' と判定する（`minus.png` が実質空白でも検出するため）。
- **幅超過成分の分割 (`split_wide`)**: グローで隣接数字が結合して幅16pxを超える成分は、前景密度の低い列(<=3px, 幅3px以下, 両側に内容あり)で分割する。分割後の部分の幅が4px未満なら分割せず元の成分を残す。QHD/4K の判定行で数字が結合して丸ごと落ちる問題への対策。
- **グループ化**: 横間隔 `max_gap` px 以内のグリフを同一数値とする（判定行・MISS GAUGE は 5px、SCORE は 18px）。グループ内で 1 字でも照合に失敗したらグループごとスキップ。
- **照合ビット**: NCC 照合には bbox 内最大輝度の 0.55 を閾値とするストローク核心ビットではなく、アンチエイリアス保持の正規化グレースケール（背景中央値〜前景95パーセンタイルへ [0,1] 正規化）を用いる。MISS GAUGE (`use_bits=true`) のみ Otsu ビットを使う。
- **スコア**: ゼロ平均正規化相互相関（NCC）。バイリニア補間で 14x18 へリサイズし 1px ゼロ余白＋3x3 平滑化したキャンバスで ±1px シフト探索の最大値を取る（`ncc_best`）。アスペクト比ゲート（テンプレート差 ±0.30）を事前にかける。
- **トポロジ・ゲート**: NCC 降順の候補に対し、孔数（ストローク核心ビットの閉じ込み背景成分数）が一致する候補のみを採用し、さらにグリフとテンプレートの両方が孔重心 y を持つ場合は ±0.15（`HCY_TOL`）で絞る。`0`/`9`/`6`/`8`/`4` の混同（4K 縮小やグローで NCC が逆転するケース）の防止が目的。一致する候補が1つもない場合は全候補へフォールバックする（グローで孔が潰れた正常グリフの誤除外防止）。孔の数え方のビットソースは照合ビットと同一（`use_bits` なら Otsu ビット、さもなければ核心ビット）。
- **採用条件**: 最良 NCC >= 0.55（`MIN_NCC`）の場合のみ採用する。
- **MISS GAUGE 専用**: 白文字(赤背景)は Otsu だと背景グラデーションに埋もれるため閾値を 220 以上へ引き上げ、グリフには Otsu ビットをそのまま使う(勾配背景が核心ビットを汚染するため)。黒文字(青緑背景)は反転パスのまま。
- **テンプレート**: `templates/d0.png..d9.png` / `minus.png` の最大連結成分から孔数・孔重心・孔面積比・アスペクト比・核心ビットを抽出して保持する。

## 7. GUI フロントエンド（デフォルト起動）
- 起動: `infalsus_rating.exe`（引数なしで GUI デフォルト起動。`--csv` / `--songs` / `--charts` はコンソールモードと同じ引数で指定可能）。`--nogui` でターミナルモード（クリップボード常駐監視）、`--nogui --watch-screen` で画面キャプチャ常駐監視。デバッグ: `--gui-shot <path>` で起動 1 秒後にウィンドウをオフスクリーン描画して PNG 保存し終了する。`--screen-shot <path>`（GUI 外）でプライマリ画面を 1 回キャプチャして PNG 保存し終了する。
- シングルインスタンス: セッションローカルな名前付きミューテックス（`Local\infalsus_rating_instance`）で同時実行を防ぐ（GUI とターミナルの同時起動不可）。競合時は GUI がダイアログ表示で終了、ターミナルは stderr にメッセージを出して終了する。単発モード（`--image` / `--screen-shot`）は対象外。
- 実行ファイルは Windows GUI サブシステム（`#![windows_subsystem = "windows"]`）でビルドするため、Explorer からのダブルクリック起動時にコンソール窓（conhost.exe）は生成されない。ターミナルモードは起動元コンソールを継承するため、ターミナル出力は従来どおり表示される。
- ウィジェット: 画像パス入力 + Browse...（ファイル選択ダイアログ）、Analyze（単発解析）、Clip watch（チェックボタン: クリップボード常駐監視の on/off）、Screen watch（チェックボタン: 画面キャプチャ常駐監視の on/off）、最近のレコード一覧（MultilineOutput テキスト一覧, 直近50件, 直前行に ▶ マーク）、直近レコード詳細ビュー（MultilineOutput、旧ログペイン位置）。
- スレッドモデル: FLTK ウィジェットはメインスレッド専用。解析・監視ワーカーは別スレッドで動き、イベントは `mpsc` チャネル経由でメインスレッドへ送り、`fltk::app::add_timeout3` + `repeat_timeout3`（150ms ポーリング、コールバック内で自己再登録）でログへ反映する。旧 `repeat_timeout` は 1 回限りで再登録しないためポーリングが停止する点に注意。
- 常駐監視: `watch::start_watch(csv, master, ev_tx) -> WatchHandle` がリスナーを独立スレッドで起動する（メッセージループは 50ms ポーリング + 停止チャネル）。`WatchHandle::stop()` で停止。コンソールモードの `run_watch` はこれを内蔵する薄いラッパー。
画面キャプチャ監視: `screen::start_screen_watch(csv, master, ev_tx) -> ScreenWatchHandle` が別スレッドで **1 秒間隔**に GDI BitBlt（`Win32_Graphics_Gdi`、32bit top-down BGRA → RGBA）でプライマリ画面をキャプチャし、`is_result_screen`（左上 DIVE RESULT の小さいROIのみをOCR）で判定する。リザルト画面なら **1 秒待って**（停止要求には 100ms 刻みで応答）画面を収束させ、再キャプチャした画像の ROI 判定を通した上で全体を `analyze` して CSV に追記する（フルスクリーン表示のゲームを前提）。コンソールモードは `--watch-screen`。
- 監視パイプライン共用: 両監視の「analyze → 重複排除 → CSV 追記/置換 → イベント送信」は `pipeline::process_result(img, master, csv, ev_tx, &mut PipelineState)` に共通化（`dedup_action` は watch.rs）。画面がリザルト画面である間 every 1s 判定が true になるため、**連続する同一 Skip は抑止**してログspamを防ぐ（`PipelineState::last_skip`）一度書き込んだら `PipelineState::written` ラッチが立ち、リザルト画面以外が検知されるまで CSV への書き込みを抑止する（簡易→詳細のインプレース置換のみ例外）。`is_result_screen` が偽のときに `reset_written()` で解除する。
- 排他: 画面監視とクリップボード監視は同時起動できない。片方が実行中なら相手のチェックボタンを `deactivate()` し、逆方向の開始を試したらログへ拒否理由を出してチェックを戻す（チェックオフ時に `activate()` へ戻す）。
- ワーカーイベント: `WatchEvent::Log / Append / ReplaceLast / Skip`。コンソールでは従来どおり `println!` / `eprintln!` も出し、GUI では `Append` / `ReplaceLast` をレコード一覧と詳細ビューへ反映する（`Log` / `Skip` はペイン表示しない）。
- 直近レコード詳細ビュー: 旧ログペインを置き換える。songs.json のマスタ曲名・アーティストと OCR した曲名・アーティスト、難易度ラベル（1→MIN, 2→EVO, 4→ULT, 8→FBD、§3.2）、スコア、判定数をリザルト画面と同じレイアウト（簡易: EXACT+/EXACT/NEAR/BREAK の 4 行 / 詳細: TAP/HOLD/FIELD/FLICK の 4 列 x 4 行）で表示する。`WatchEvent::Append` / `ReplaceLast` と単発解析の成功（`GuiEvent::Record`）で更新する。ログメッセージはペインに表示しない: エラーはモーダルダイアログ、追記はレコード一覧、Skip 行は表示されない。
- フォント: 判定グリッドの列整列のためアプリ全体を等幅フォント（`fltk::app::set_font(Font::Courier)`）にする（fltk-rs 1.5.24 にはウィジェット単位フォント API が無いため）。日本語のレンダリングはオフスクリーン PNG で検証済み（フォントフォールバックが機能する）。
- エラー表示: 単発解析の open / analyze / CSV 書き込みエラーは `GuiEvent::Error` 経由でログへ記録しつつ、モーダルダイアログ（`fltk::dialog::message_default`）でも通知する。
- レコード表: fltk-rs の `Table` は本ビルドで Window 直下に置くと後続ウィンドウ（ログ pane）の描画が壊れ、`Scroll` で包んでも列ヘッダー行が描画されないため不使用。`records`（`Rc<RefCell<Vec<Record>>>`）を `MultilineOutput` の key=value テキスト一覧（`render_table`）で表示し、直前行（昇格直後）は ▶ でマークする。
- ビルド要件: MSVC Build Tools（`cl.exe`）と cmake が必要（fltk-sys が FLTK C++ を cmake でビルド）。PATH が古いシェルではレジストリから再構築する。