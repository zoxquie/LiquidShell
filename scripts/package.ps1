# Builds everything on Windows. Needs: Rust (MSVC or GNU), Visual Studio Build Tools (for rc.exe with MSVC), and NSIS for the installer.
$ErrorActionPreference = 'Stop'; Set-Location "$PSScriptRoot\.."; $root = (Get-Location).Path
$b = @{}; Get-Content brand.toml | ForEach-Object { if ($_ -match '^(\w+)\s*=\s*"(.*)"') { $b[$Matches[1]] = $Matches[2] } }
cargo build --release -p ls-tap; if ($LASTEXITCODE) { exit 1 }
cargo build --release -p liquidshell; if ($LASTEXITCODE) { exit 1 }
New-Item -ItemType Directory -Force dist | Out-Null; Copy-Item target\release\liquidshell.exe "dist\$($b.id).exe" -Force
$nsis = @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($nsis) { & $nsis /V2 "/DNAME=$($b.name)" "/DID=$($b.id)" "/DPUBLISHER=$($b.publisher)" "/DVERSION=$($b.version)" "/DEXE=$($b.id).exe" "/DROOT=$root" "/DBUILT=$root\target\release\liquidshell.exe" "/DOUT=$root\dist\$($b.id)-Setup-$($b.version).exe" installer\setup.nsi } else { Write-Host 'NSIS not found: skipped the installer. The app in dist\ runs on its own.' }
