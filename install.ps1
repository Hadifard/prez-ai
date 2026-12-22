# PREZ installer for Windows.
# Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
#
#   irm https://raw.githubusercontent.com/Hadifard/prez-ai/main/install.ps1 | iex
#
# Downloads the latest release, installs prez.exe and the PREZ dashboard to
# %USERPROFILE%\.prez\bin, adds that folder to your PATH, sets up the Claude
# Code hooks, Start menu and desktop shortcuts, and starts the dashboard.
# Set $env:PREZ_NO_APP = '1' first to install only the command-line tool.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = 'Hadifard/prez-ai'
$arch = switch ($env:PROCESSOR_ARCHITECTURE) { 'ARM64' { 'arm64' } 'x86' { if ($env:PROCESSOR_ARCHITEW6432 -eq 'AMD64') { 'x64' } else { 'x86' } } default { 'x64' } }
$url = "https://github.com/$repo/releases/latest/download/prez-windows-$arch.zip"
$tmp = Join-Path $env:TEMP ("prez-install-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Write-Host "Downloading $url"
    Invoke-WebRequest -Uri $url -OutFile (Join-Path $tmp 'prez.zip') -UseBasicParsing
    Expand-Archive -Path (Join-Path $tmp 'prez.zip') -DestinationPath $tmp -Force
    $bin = Join-Path $env:USERPROFILE '.prez\bin'
    if ($env:PREZ_NO_APP -eq '1') {
        New-Item -ItemType Directory -Force -Path $bin | Out-Null
        Copy-Item (Join-Path $tmp 'prez.exe') (Join-Path $bin 'prez.exe') -Force
        $up = [Environment]::GetEnvironmentVariable('Path', 'User'); if ($null -eq $up) { $up = '' }
        if (($up -split ';') -notcontains $bin) {
            [Environment]::SetEnvironmentVariable('Path', ($up.TrimEnd(';') + ';' + $bin).TrimStart(';'), 'User')
        }
        & (Join-Path $bin 'prez.exe') init
    } else {
        $p = Start-Process -FilePath (Join-Path $tmp 'prez-app.exe') -ArgumentList '--install' -PassThru -Wait
        Get-Content (Join-Path $env:USERPROFILE '.prez\install.log') -ErrorAction SilentlyContinue
    }
    Write-Host ''
    Write-Host 'PREZ is installed. Restart Claude Code (and open a new terminal so PATH is updated).' -ForegroundColor Green
    Write-Host 'Check: prez --version   ·   Savings: prez gain   ·   Docs: https://github.com/Hadifard/prez-ai'
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
