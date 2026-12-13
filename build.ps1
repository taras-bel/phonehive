$ErrorActionPreference = 'Continue'
Set-Location 'D:\kali_blackarch_tools\implemented\rust\ace'
$env:CARGO_TARGET_DIR = 'C:\Users\user\AppData\Local\Temp\opencode\ace_target'
& cargo build --release 2>&1 | Select-Object -Last 25
Write-Host ("exit: " + $LASTEXITCODE)
foreach ($n in @('phonehive.exe', 'mock_cucm.exe')) {
  $src = "$env:CARGO_TARGET_DIR\release\$n"
  if (Test-Path $src) {
    Copy-Item $src ".\$n" -Force
    Get-Item ".\$n" | Select-Object Name, Length
  }
}
