Set-Location 'c:\Users\user\Documents\infalsus_rating'
$exe = 'c:\Users\user\Documents\infalsus_rating\target\debug\infalsus_rating.exe'
$wd = 'c:\Users\user\Documents\infalsus_rating'
$exclude = @('result1','result1_detail','result2_detail','result3','result3_detail','not_result_screenshot')
$pngs = Get-ChildItem "$wd\result_examples\*.png" | Where-Object { $exclude -notcontains $_.BaseName }
$log = @()
foreach ($png in $pngs) {
  $n = $png.BaseName
  $idealCsv = "$wd\result_examples\$n.csv"
  $outCsv = "$wd\tmp_reg_out.csv"
  if (-not (Test-Path $idealCsv)) { $log += "$n : no ideal csv"; continue }
  Remove-Item $outCsv -ErrorAction SilentlyContinue
  $p = Start-Process $exe -ArgumentList @('--image',$png.FullName,'--csv',$outCsv) -PassThru -WindowStyle Hidden -WorkingDirectory $wd
  $p.WaitForExit(300000) | Out-Null
  if (-not (Test-Path $outCsv)) { $log += "$n : NO CSV"; continue }
  $idealRow = (Get-Content $idealCsv -Encoding UTF8)[1]
  $outRows = @(Get-Content $outCsv -Encoding UTF8)
  $outRow = if ($outRows.Count -ge 2) { $outRows[1] } else { '<none>' }
  $same = ($idealRow -ceq $outRow)
  $log += "==== $n : same=$same ===="
  if (-not $same) {
    $log += "ideal: $idealRow"
    $log += "out  : $outRow"
    $if = $idealRow -split ','
    $of = $outRow -split ','
    $max = [Math]::Max($if.Count, $of.Count)
    for ($i=0; $i -lt $max; $i++) {
      $a = if ($i -lt $if.Count) { $if[$i] } else { '<none>' }
      $b = if ($i -lt $of.Count) { $of[$i] } else { '<none>' }
      if ($a -cne $b) { $log += "   [$i] ideal=[$a] out=[$b]" }
    }
  }
}
$log | Out-File -Encoding utf8 "$wd\tmp_reg_report.txt"
'DONE' | Out-File -Encoding utf8 "$wd\tmp_reg_done.txt"