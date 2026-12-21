Set-Location 'c:\Users\user\Documents\infalsus_rating'
$exe = 'c:\Users\user\Documents\infalsus_rating\target\debug\infalsus_rating.exe'
foreach($n in @('result3_detail','result2_detail')){
  & $exe --image "c:\Users\user\Documents\infalsus_rating\result_examples\$n.png" --csv "c:\Users\user\Documents\infalsus_rating\tmp_d_$n.csv" --debug-crop "c:\Users\user\Documents\infalsus_rating\tmp_d_$n" *> "c:\Users\user\Documents\infalsus_rating\tmp_d_$n.txt"
}
'DONE' | Out-File -Encoding utf8 'c:\Users\user\Documents\infalsus_rating\tmp_d_done.txt'
