# In Falsus リザルトOCR・CSV記録ツール仕様書

## 1. 技術要件
- 言語: Rust (2021 edition以降)
- 動作形態: バックグラウンド常駐（クリップボードの画像変化を検知して自動処理）
- 補助機能: `--image <path>` オプション指定時は単発で画像解析し結果を標準出力・CSV追記する（デバッグ用）
- GUI: `--gui` オプションで FLTK ウィンドウフロントエンドを起動する（単発解析・常駐監視の開始/停止・ログ表示。§7）

## 2. 入力画像仕様・座標変換ルール
- 基準解像度を `1920x1080` とし、任意解像度 `(W, H)` に対しては `scale = min(W / 1920.0, H / 1080.0)` を用いて画面中央 `(W / 2, H / 2)` からの相対オフセットでROIを切り出すこと（単純な `x / W`, `y / H` 比率は16:10やウルトラワイドで縦ズレするため禁止）。
- 解析前に画像全体を `1/scale` 倍へリサイズし、基準解像度のピクセル密度へ正規化する（`normalize_to_base`）。4K 等 high-DPI 画像でも前処理・グリフ照合が基準密度で動作するようにするため。中央相対変換と等価な変換である。
- 左上の `DIVE RESULT` 領域をOCRし、一致しない画像はリザルト画面以外とみなしスキップする（CSVを書かず終了コード0で終了する）。
  - 判定ROI: `ROI_DIVERESULT` = 基準座標 `(185, 18, 120, 28)`（左上タイトル）。OCRテキスト是大文字化・英数字のみへ正規化し `DIVERESUL` を含む場合のみリザルト画面と判定する（末尾の T を I と誤読みしても許容する）。OCR自体が失敗した場合もリザルト画面以外とみなす。
  - 負例: `result_examples/not_result_screenshot.png`（リザルト画面以外のスクリーンショット）。デバッグ時この画像はスキップされ、CSVが書かれないこと。

## 3. 抽出項目と変換ルール
1. **曲名・アーティスト名 → `songId`**:
   - 中央上部の曲名（1行目）およびアーティスト名（2行目）をOCRし、外部マスタ `songs.json` と照合（完全一致優先、なければ正規化・類似度一致）して `songId` を取得する。
   - 曲名・アーティスト名は日本語優先の OCR エンジン（`ja-JP`、無ければプロファイル言語）を使用する。前処理は二値化せずグレースケール（平均輝度が暗い場合は反転）で渡す（`prepare` の `fixed = -2`）。薄い漢字タイトルに対応するため。
   - 正規化は NFKC・小文字化に加え、`▓` `∞` などの曲名記号（`KEEP_SYMBOLS`）を保持する。
   - 照合順序: (1) 曲名＋アーティスト名の完全一致（アーティスト名が空のときは曲名のみの完全一致）、(2) アーティスト名のみ完全一致（一意な場合）、(3) 曲名のみの編集距離照合。
   - 曲名・アーティスト名がともに OCR で読めない場合のみ、タイトル ROI の元画像解像度で市松模様判定（明色ピクセル比率 ≥ 0.7 かつ孤立明色ブロック ≥ 120）を行い、一致時は曲名を `▓` として扱う。
   - **既知の制限**: 4K キャプチャ `result_空殻.png` では SCORE 欄の配置が 1080p 基準と異なるため `score` が理想値と一致しないことがある（空殻: 96564758 vs 97354714。大段の SCORE 行と小段の行のどちらがスコアかがキャプチャごとに食い違う）。`songId`・`difficulty`・`maxCombo`・`clearHp`・判定数は理想値と一致する。
2. **難易度 → `difficulty`**:
   - ジャケット左上にあるレベル数字枠の枠線・背景色をHSV色空間で判定する。
   - 青 = `1` (MIN), 青緑 = `2` (EVO), 紫 = `4` (ULT), 赤 = `8` (FBD)
3. **スコア → `score`**:
   - `SCORE` 欄の数字（例: `100'003'268`, `098'272'806`）から `'` と先頭ゼロを除去した整数値。
   - 読み取りは §6 のグリフ・テンプレート照合を優先する（`read_numbers_score`: 数字は縦14px以上・横34px以下、アポストロフィは高さ(13px)で除外、グループ間隔18pxでアポストロフィ分をまたぐ。基準密度で数字は約28x39px）。OCR はグローにより1桁落ちることがあるためフォールバックに留める（グリフ読み取りが空のときのみ `prepare`+OCR へ戻る）。
4. **最大コンボ → `maxCombo`**:
   - `MAX LINK` 欄の整数値。
5. **クリア状況 → `clear` / `clearType`**:
   - 判定表の下のバナー文字列から判定（大文字化・空白正規化して部分一致判定）:
     - `DIVE FAILED` -> `clear = 1`, `clearType = 1`
     - `DIVE CLEARED` -> `clear = 2`, `clearType = 2`
     - `FULL LINK` -> `clear = 2`, `clearType = 3`
     - `PERFECT DIVE` -> `clear = 2`, `clearType = 4`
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

## 4. CSV出力仕様
- 出力先: 設定ファイルまたはデフォルト `infalsus_rating.csv`（既存ファイルがあればヘッダを書かず末尾に追記）
- 文字コード: UTF-8 (BOM付き), 改行コード: CRLF
- ヘッダー（45列固定・`example.csv` に完全準拠）:
  `source,id,gameSongIdStr,gameSongId,songId,difficulty,clear,clearType,maxCombo,clearHp,score,recordAt,tap_unPlay,tap_break,tap_earlyNear,tap_lateNear,tap_earlyExact,tap_lateExact,tap_exactPlus,hold_unPlay,hold_break,hold_earlyNear,hold_lateNear,hold_earlyExact,hold_lateExact,hold_exactPlus,field_unPlay,field_break,field_earlyNear,field_lateNear,field_earlyExact,field_lateExact,field_exactPlus,flick_unPlay,flick_break,flick_earlyNear,flick_lateNear,flick_earlyExact,flick_lateExact,flick_exactPlus,j_exactPlus,j_exact,j_near,j_break,j_unPlay`
- `id`, `gameSongIdStr`, `gameSongId`, `recordAt` は空欄とする。
- `source`は`manual`を記載する

## 5. クリップボード監視仕様
- Windows API `AddClipboardFormatListener` と `HWND_MESSAGE`（メッセージ専用ウィンドウ）を専用スレッドで動作させ、`WM_CLIPBOARDUPDATE` をフックする。
- `IsClipboardFormatAvailable(CF_DIB)` が偽の場合は即スキップする。
- 連続発火とロック競合を防ぐため、イベント受信後 80ms のデバウンス処理を入れ、画像データ取得時に最大3回リトライする。
- 直前に処理した画像のハッシュ値と一致する場合は重複処理しない。
- OCRおよびCSV書き込みは `mpsc` チャネル経由で別スレッドにて実行する。
- ワーカースレッドは解析前に `is_result_screen` でリザルト画面か判定し、以外の場合はスキップする（§2 と同じ規則）。
- `--image` を指定しない場合、常駐監視モードがデフォルト動作とする。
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

## 7. GUI フロントエンド（`--gui`）
- 起動: `infalsus_rating.exe --gui`（`--csv` / `--songs` はコンソールモードと同じ引数で指定可能）。
- ウィジェット: 画像パス入力 + Browse...（ファイル選択ダイアログ）、Analyze（単発解析）、Start/Stop watch（常駐監視）、最近のレコード表（FLTK Table, 直近50件, 直前行をハイライト）、ログ表示（MultilineOutput）。
- スレッドモデル: FLTK ウィジェットはメインスレッド専用。解析・監視ワーカーは別スレッドで動き、イベントは `mpsc` チャネル経由でメインスレッドへ送り、`fltk::app::repeat_timeout`（150ms ポーリング）でログへ反映する。
- 常駐監視: `watch::start_watch(csv, master, ev_tx) -> WatchHandle` がリスナーを独立スレッドで起動する（メッセージループは 50ms ポーリング + 停止チャネル）。`WatchHandle::stop()` で停止。コンソールモードの `run_watch` はこれを内蔵する薄いラッパー。
- ワーカーイベント: `WatchEvent::Log / Append / ReplaceLast / Skip`。コンソールでは従来どおり `println!` / `eprintln!` も出し、GUI ではログpaneへ表示する。`Append` / `ReplaceLast` はレコード表にも反映される。
- エラー表示: 単発解析の open / analyze / CSV 書き込みエラーは `GuiEvent::Error` 経由でログへ記録しつつ、モーダルダイアログ（`fltk::dialog::message_default`）でも通知する。
- レコード表: fltk-rs の `Table` にはセルテキスト API がないため、`draw_cell` コールバックで `records`（`Rc<RefCell<Vec<Record>>>`）からセルと列ヘッダーを直接描画する。直前行（昇格直後）は背景色でハイライト。
- ビルド要件: MSVC Build Tools（`cl.exe`）と cmake が必要（fltk-sys が FLTK C++ を cmake でビルド）。PATH が古いシェルではレジストリから再構築する。