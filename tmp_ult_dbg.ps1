Set-Location 'c:\Users\user\Documents\infalsus_rating'
$exe = 'c:\Users\user\Documents\infalsus_rating\target\debug\infalsus_rating.exe'
& $exe --image 'c:\Users\user\Documents\infalsus_rating\result_examples\result_ULT.png' --csv 'c:\Users\user\Documents\infalsus_rating\tmp_ult_dbg.csv' --debug-crop 'c:\Users\user\Documents\infalsus_rating\tmp_ult_dbgdir' *> 'c:\Users\user\Documents\infalsus_rating\tmp_ult_dbg.txt'
'DONE' | Out-File -Encoding utf8 'c:\Users\user\Documents\infalsus_rating\tmp_ult_dbg_done.txt'
