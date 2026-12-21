Add-Type -AssemblyName System.Drawing
$bmp = New-Object System.Drawing.Bitmap('c:\Users\user\Documents\infalsus_rating\tmp_ult_dbgdir\score_raw.png')
$w=$bmp.Width; $h=$bmp.Height
$cols = New-Object int[] $w
for($x=0;$x -lt $w;$x++){
  $c=0
  for($y=0;$y -lt $h;$y++){
    $p=$bmp.GetPixel($x,$y)
    $luma=[int](($p.R*299+$p.G*587+$p.B*114)/1000)
    if($luma -ge 122){$c++}
  }
  $cols[$x]=$c
}
$sb=New-Object System.Text.StringBuilder
for($x=0;$x -lt $w;$x++){ [void]$sb.Append($cols[$x]); if($cols[$x] -lt 10){[void]$sb.Append('.')}else{[void]$sb.Append('#')} }
$sb.ToString() | Out-File -Encoding utf8 'c:\Users\user\Documents\infalsus_rating\tmp_ult_cols.txt'
# also print numeric runs of foreground columns
$runStart=-1; $runs=@()
for($x=0;$x -lt $w;$x++){
  if($cols[$x] -gt 0){ if($runStart -lt 0){$runStart=$x} }
  else { if($runStart -ge 0){ $runs += ,@($runStart,$x-1); $runStart=-1 } }
}
if($runStart -ge 0){ $runs += ,@($runStart,$w-1) }
($runs | ForEach-Object { "$($_[0])..$($_[1]) (w=$($_[1]-$_[0]+1))" }) -join ' ' | Out-File -Append -Encoding utf8 'c:\Users\user\Documents\infalsus_rating\tmp_ult_cols.txt'
$bmp.Dispose()
