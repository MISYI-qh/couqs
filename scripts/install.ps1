# Installs couqs (chyls.exe and chyls-lsp.exe) from the latest GitHub release (Windows).
$ErrorActionPreference = "Stop"
$repo = "MISYI-qh/couqs"
$target = "x86_64-pc-windows-msvc"
$url = "https://github.com/$repo/releases/latest/download/couqs-$target.zip"
$dir = Join-Path $env:LOCALAPPDATA "couqs\bin"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$zip = Join-Path $env:TEMP "couqs.zip"
Write-Host "Downloading $url"
Invoke-WebRequest -Uri $url -OutFile $zip
Expand-Archive -Path $zip -DestinationPath $dir -Force
Remove-Item $zip
$path = [Environment]::GetEnvironmentVariable("Path", "User")
if ($path -notlike "*$dir*") {
  [Environment]::SetEnvironmentVariable("Path", "$path;$dir", "User")
}
Write-Host "Installed to $dir. Open a new terminal and run: chyls --version"
