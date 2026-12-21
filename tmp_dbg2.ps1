Set-Location 'c:\Users\user\Documents\infalsus_rating'
$exe = 'c:\Users\user\Documents\infalsus_rating\target\debug\infalsus_rating.exe'
$wd = 'c:\Users\user\Documents\infalsus_rating'
$names = @('result1','result3','result2_detail','result3_detail')
$log = @()
foreach ($n in $names) {
  $png = "$wd\result_examples\$n.png"
  $outCsv = "$wd\tmp_d2_$n.csv"
  $outLog = "$wd\tmp_d2_$n.log"
  $dbgDir = "$wd\tmp_d2_dbg_$n"
  Remove-Item $outCsv,$outLog -ErrorAction SilentlyContinue
  Remove-Item $dbgDir -Recurse -Force -ErrorAction SilentlyContinue
  $p = Start-Process $exe -ArgumentList @('--image',$png,'--csv',$outCsv,'--debug-crop',$dbgDir) -PassThru -WindowStyle Hidden -WorkingDirectory $wd -RedirectStandardOutput $outLog
  $p.WaitForExit(300000) | Out-Null
  $log += "==== $n ===="
  $c = @(Get-Content $outLog)
  $log += ($c | Where-Object { $_ -match '^judge row|^glyph \d|^cells:' })
}
$log | Out-File -Encoding utf8 "$wd\tmp_d2_report.txt"
'DONE' | Out-File -Encoding utf8 "$wd\tmp_d2_done.txt"