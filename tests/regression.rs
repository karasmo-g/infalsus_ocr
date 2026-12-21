//! 回帰テスト: `result_examples` の全サンプルで理想CSVと完全一致することを検証する。
//! 実行: `cargo test`（CWD はパッケージルート。templates/ と songs.json は相対パスで読まれる）。
use std::fs;
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_infalsus_rating");

/// ツールを単発実行し (終了成功, stdout) を返す。出力CSVは事前に削除済みであること。
fn run(image: &str, out_csv: &Path) -> (bool, String) {
    let out = Command::new(BIN)
        .args([
            "--image",
            image,
            "--csv",
            out_csv.to_str().expect("csv path utf8"),
        ])
        .output()
        .expect("failed to spawn binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

/// BOM と改行を除去して行分割する
fn read_rows(path: &Path) -> Vec<String> {
    let s = fs::read_to_string(path).expect("read csv");
    s.trim_start_matches('\u{feff}')
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect()
}

/// 理想CSVと出力CSVの全行を比較し、相違行の説明を返す（一致なら空）
fn diff_rows(ideal: &[String], out: &[String]) -> Vec<String> {
    let mut msgs = Vec::new();
    let max = ideal.len().max(out.len());
    for i in 0..max {
        let a = ideal.get(i).map(|s| s.as_str()).unwrap_or("<none>");
        let b = out.get(i).map(|s| s.as_str()).unwrap_or("<none>");
        if a != b {
            msgs.push(format!("row {i}:\n  ideal={a}\n  out  ={b}"));
        }
    }
    msgs
}

#[test]
fn regression_result_examples() {
    let out_dir = Path::new("target").join("test_out");
    fs::create_dir_all(&out_dir).expect("create out dir");
    let names = [
        "result1",
        "result1_detail",
        "result2_detail",
        "result3",
        "result3_detail",
        "result_EVO",
        "result_MIN",
        "result_ULT",
        "result_FBD",
        "result_failed",
    ];
    let mut failures = Vec::new();
    for name in names {
        let png = format!("result_examples/{name}.png");
        let ideal_csv = format!("result_examples/{name}.csv");
        let ideal_path = Path::new(&ideal_csv);
        let out_csv = out_dir.join(format!("{name}.csv"));
        if out_csv.exists() {
            fs::remove_file(&out_csv).expect("remove old csv");
        }
        let (ok, stdout) = run(&png, &out_csv);
        if !ok {
            failures.push(format!("{name}: exit non-zero\n{stdout}"));
            continue;
        }
        if !out_csv.exists() {
            failures.push(format!("{name}: no csv output"));
            continue;
        }
        let ideal = read_rows(ideal_path);
        let out = read_rows(&out_csv);
        let d = diff_rows(&ideal, &out);
        if !d.is_empty() {
            failures.push(format!("{name}: mismatch\n{}", d.join("\n")));
        }
    }
    assert!(
        failures.is_empty(),
        "regression failures:\n{}",
        failures.join("\n\n")
    );
}

#[test]
fn not_result_screen_is_skipped() {
    let out_dir = Path::new("target").join("test_out");
    fs::create_dir_all(&out_dir).expect("create out dir");
    let out_csv = out_dir.join("not_result.csv");
    if out_csv.exists() {
        fs::remove_file(&out_csv).expect("remove old csv");
    }
    let (ok, stdout) = run("result_examples/not_result_screenshot.png", &out_csv);
    assert!(ok, "exit should be success for non-result screen");
    assert!(
        stdout.contains("skip"),
        "stdout should report skip, got: {stdout}"
    );
    assert!(
        !out_csv.exists(),
        "csv must not be written for non-result screen"
    );
}