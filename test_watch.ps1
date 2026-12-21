$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot
Remove-Item test_watch.csv -ErrorAction SilentlyContinue
Remove-Item watch_out.log, watch_err.log -ErrorAction SilentlyContinue
$p = Start-Process -FilePath '.\target\debug\infalsus_rating.exe' -ArgumentList '--csv', 'test_watch.csv' -RedirectStandardOutput watch_out.log -RedirectStandardError watch_err.log -PassThru -WindowStyle Hidden
Start-Sleep 2
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$bmpMin = New-Object System.Drawing.Bitmap "$PSScriptRoot\result_examples\results_MIN.png"
$bmpEvo = New-Object System.Drawing.Bitmap "$PSScriptRoot\result_examples\results_EVO.png"
# 環境が数秒でクリップボードをクリアするため、連続書き込みで更新イベントを確保する
for ($i = 0; $i -lt 6; $i++) {
    [System.Windows.Forms.Clipboard]::SetImage($bmpMin)
    Start-Sleep 1
}
Start-Sleep 2
for ($i = 0; $i -lt 6; $i++) {
    [System.Windows.Forms.Clipboard]::SetImage($bmpEvo)
    Start-Sleep 1
}
$bmpMin.Dispose()
$bmpEvo.Dispose()
Start-Sleep 4
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
$out = "lines: " + (Get-Content test_watch.csv -ErrorAction SilentlyContinue).Count
$out += "`n--- csv ---`n" + (Get-Content test_watch.csv -ErrorAction SilentlyContinue | Out-String)
$out += "--- out ---`n" + (Get-Content watch_out.log -ErrorAction SilentlyContinue | Out-String)
$out += "--- err ---`n" + (Get-Content watch_err.log -ErrorAction SilentlyContinue | Out-String)
$out | Out-File -Encoding utf8 "$PSScriptRoot\tmp_view\watch_test.txt"