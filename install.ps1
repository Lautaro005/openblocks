# OpenBlocks installer for Windows.
#
#   irm https://raw.githubusercontent.com/Lautaro005/openblocks/main/install.ps1 | iex
#
# The in-app update runs it with OPENBLOCKS_WAIT_PID and OPENBLOCKS_RESTART: it downloads first,
# then closes the app, waits until it is gone, installs and opens it again (the old one if the
# update failed), and writes ~\.openblocks\update-result.json for the app to show.
#
# Remove it (your vaults and ~\.openblocks stay):
#   $env:OPENBLOCKS_UNINSTALL = "1"; irm https://raw.githubusercontent.com/Lautaro005/openblocks/main/install.ps1 | iex
param([switch]$Uninstall)
$ErrorActionPreference = "Stop"
$Repo = if ($env:OPENBLOCKS_REPO) { $env:OPENBLOCKS_REPO } else { "Lautaro005/openblocks" }
$BinDir = Join-Path $HOME ".local\bin"
$Dirs = @("$env:LOCALAPPDATA\OpenBlocks", "$env:LOCALAPPDATA\Programs\OpenBlocks")
$ObHome = if ($env:OPENBLOCKS_HOME) { $env:OPENBLOCKS_HOME } else { Join-Path $HOME ".openblocks" }
$WaitPid = $env:OPENBLOCKS_WAIT_PID
$Restart = ($env:OPENBLOCKS_RESTART -eq "1") -or [bool]$WaitPid

function Say($m) { Write-Host "▸ $m" -ForegroundColor DarkYellow }
function Ok($m) { Write-Host "✓ $m" -ForegroundColor DarkGreen }

if ($Uninstall -or $env:OPENBLOCKS_UNINSTALL -eq "1") {
  Get-Process openblocks -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  $un = Get-ChildItem $Dirs -Filter "uninstall.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($un) { Start-Process $un.FullName -ArgumentList "/S" -Wait }
  Remove-Item (Join-Path $BinDir "openblocks.cmd") -ErrorAction SilentlyContinue
  Ok "Removed OpenBlocks. Your vaults were not touched; settings stay in $HOME\.openblocks"
  return
}

Write-Host ""
Write-Host "  OpenBlocks — block notes, in your own folder" -ForegroundColor White
Write-Host ""
Say "Looking up the latest release"
$rel = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "Accept" = "application/vnd.github+json"; "User-Agent" = "openblocks-installer" }
$asset = $rel.assets | Where-Object { $_.name -match "x64-setup\.exe$" } | Select-Object -First 1
if (-not $asset) { throw "Release $($rel.tag_name) has no Windows installer yet." }

function Find-Exe { Get-ChildItem $Dirs -Filter "openblocks.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1 }

function Write-Result($ok, $msg) {
  if (-not $Restart) { return }
  New-Item -ItemType Directory -Force -Path $ObHome | Out-Null
  @{ ok = $ok; version = "$($rel.tag_name)".TrimStart("v"); message = "$msg"; at = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() } |
    ConvertTo-Json -Compress | Set-Content -Path (Join-Path $ObHome "update-result.json") -Encoding UTF8
}

# Closes the running app and waits until it is really gone (a process that is still exiting keeps
# the single-instance lock, and the new one would just focus it and quit).
function Stop-App {
  if ($WaitPid) {
    $p = Get-Process -Id ([int]$WaitPid) -ErrorAction SilentlyContinue
    if ($p) { $p.CloseMainWindow() | Out-Null; $p.WaitForExit(5000) | Out-Null }
  }
  Get-Process openblocks -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Wait-Process -Name openblocks -Timeout 15 -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 500
}

$tmp = Join-Path $env:TEMP "openblocks-setup.exe"
Say "Downloading OpenBlocks $($rel.tag_name)"
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $tmp -UseBasicParsing
# Check it against the release's SHA256SUMS.txt (published since 0.1.6) before running it. A
# mismatch stops here, with the app still open; an older release without the file gets a notice.
$sums = $rel.assets | Where-Object { $_.name -eq "SHA256SUMS.txt" } | Select-Object -First 1
if ($sums) {
  $list = (Invoke-WebRequest -Uri $sums.browser_download_url -UseBasicParsing).Content
  if ($list -is [byte[]]) { $list = [Text.Encoding]::UTF8.GetString($list) }
  $want = $null
  foreach ($line in ($list -split "`n")) {
    $parts = $line.Trim() -split "\s+", 2
    if ($parts.Count -eq 2 -and $parts[1].TrimStart("*") -eq $asset.name) { $want = $parts[0].ToLower(); break }
  }
  if (-not $want) { Remove-Item $tmp -ErrorAction SilentlyContinue; throw "SHA256SUMS.txt has no entry for $($asset.name)." }
  $got = (Get-FileHash -Algorithm SHA256 -Path $tmp).Hash.ToLower()
  if ($got -ne $want) {
    Remove-Item $tmp -ErrorAction SilentlyContinue
    Write-Result $false "the download did not match its SHA256"
    throw "The download does not match its SHA256 ($($asset.name)): not installing it."
  }
  Ok "Checksum verified"
} else {
  Say "This release has no SHA256SUMS.txt (older than 0.1.6): skipping the checksum"
}
Stop-App
try {
  $p = Start-Process $tmp -ArgumentList "/S" -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "the installer exited with code $($p.ExitCode)" }
} catch {
  Write-Result $false "$_"
  # The app was closed for the update: open the old one again so it never just disappears.
  $old = Find-Exe
  if ($Restart -and $old) { Start-Process $old.FullName }
  throw
} finally {
  Remove-Item $tmp -ErrorAction SilentlyContinue
}

$exe = Find-Exe
New-Item -ItemType Directory -Force -Path $BinDir | Out-Null
$shim = Join-Path $BinDir "openblocks.cmd"
if ($exe) {
  Set-Content -Path $shim -Encoding ASCII -Value @"
@echo off
if "%~1"=="" (start "" "$($exe.FullName)" & exit /b)
"$($exe.FullName)" %*
"@
}
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$BinDir*") {
  [Environment]::SetEnvironmentVariable("Path", "$BinDir;$userPath", "User")
  Say "Added $BinDir to your PATH (open a new terminal to use 'openblocks')"
}
Ok "Installed OpenBlocks $($rel.tag_name). Find it in the Start menu or run: openblocks"
Write-Result $true "installed $($rel.tag_name)"
if ($exe -and -not $env:OPENBLOCKS_NO_OPEN) { Start-Process $exe.FullName }
