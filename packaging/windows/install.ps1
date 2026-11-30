<#
.SYNOPSIS
  Install SoundCraft for Windows from a GitHub release, or build this checkout and install it.

.DESCRIPTION
  Installs soundcraft.exe and soundcraft-cli.exe under
  %LOCALAPPDATA%\Programs\ArtCraft\SoundCraft (the folder the MSI uses for a per-account
  install) and adds Start menu and desktop shortcuts.

  By default it downloads the latest release's portable zip, which is built from this source
  tree by packaging/windows/package.ps1. The repository is private, so the GitHub CLI must be
  signed in (`gh auth login`). -FromSource builds the checkout this script sits in instead:
  it needs Rust (MSVC toolchain) and takes a few minutes, but needs no GitHub account.

  A running SoundCraft from the destination folder is closed before its files are replaced.

.EXAMPLE
  # One line, from any PowerShell window (private repository: needs gh auth login):
  $f = Join-Path $env:TEMP 'sc-install.ps1'; gh api repos/Johnnycarriere215/Custom-Daw/contents/packaging/windows/install.ps1 -H 'Accept: application/vnd.github.raw' | Set-Content -Path $f -Encoding UTF8; & powershell -ExecutionPolicy Bypass -File $f

.EXAMPLE
  # From a checkout, building the current source:
  pwsh packaging/windows/install.ps1 -FromSource

.EXAMPLE
  # A specific release tag:
  pwsh packaging/windows/install.ps1 -Version v0.20.6
#>
param(
  [string] $Version = 'latest',
  [string] $Repository = 'Johnnycarriere215/Custom-Daw',
  [string] $Destination = (Join-Path $env:LOCALAPPDATA 'Programs\ArtCraft\SoundCraft'),
  [switch] $FromSource,
  [switch] $NoShortcut
)
$ErrorActionPreference = 'Stop'

function Write-Step([string] $Text) { Write-Output "==> $Text" }

# Everything stays in the system temp folder and is removed on the way out.
$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("soundcraft-install-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $Work | Out-Null

try {
  $Binaries = Join-Path $Work 'bin'
  New-Item -ItemType Directory -Force -Path $Binaries | Out-Null

  if ($FromSource) {
    $Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
    if (-not (Test-Path (Join-Path $Root 'Cargo.toml'))) { throw "no Cargo.toml above $PSScriptRoot" }
    Write-Step "Building SoundCraft from $Root"
    Push-Location $Root
    try {
      cargo build --release --locked -p soundcraft -p soundcraft-cli
      if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    } finally {
      Pop-Location
    }
    Copy-Item (Join-Path $Root 'target\release\soundcraft.exe') $Binaries
    Copy-Item (Join-Path $Root 'target\release\soundcraft-cli.exe') $Binaries
    foreach ($extra in @('NOTICE', 'LICENSE-MIT', 'LICENSE-APACHE')) {
      $path = Join-Path $Root $extra
      if (Test-Path $path) { Copy-Item $path $Binaries }
    }
  } else {
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
      throw 'needs the GitHub CLI (gh) for the release download, or pass -FromSource to build instead'
    }
    # "latest" on GitHub is not always the newest asset-bearing release, so resolve it ourselves.
    if ($Version -eq 'latest') {
      $releases = gh api "repos/$Repository/releases" | ConvertFrom-Json
      if ($LASTEXITCODE -ne 0) { throw "could not list the releases of $Repository" }
      $chosenTag = $null
      foreach ($r in $releases) {
        if ($r.assets | Where-Object { $_.name -like '*windows-x64-portable.zip' }) { $chosenTag = $r.tag_name; break }
      }
      if (-not $chosenTag) { throw "no release of $Repository carries a windows-x64-portable.zip asset" }
      $Version = $chosenTag
    }
    $asset = gh release view $Version --repo $Repository --json tagName,assets |
      ConvertFrom-Json |
      ForEach-Object { $_.assets | Where-Object { $_.name -like '*windows-x64-portable.zip' } | Select-Object -First 1 }
    if (-not $asset) { throw "release $Version of $Repository has no windows-x64-portable.zip asset" }
    Write-Step "Downloading $($asset.name)"
    gh release download $Version --repo $Repository --pattern $asset.name --dir $Work --clobber
    if ($LASTEXITCODE -ne 0) { throw "gh release download failed with exit code $LASTEXITCODE" }
    $zip = Join-Path $Work $asset.name
    $unpacked = Join-Path $Work 'unpacked'
    Expand-Archive -Path $zip -DestinationPath $unpacked -Force
    # The zip holds the two executables at its root; accept a single top-level folder too.
    $exe = Get-ChildItem -Path $unpacked -Filter 'soundcraft.exe' -Recurse | Select-Object -First 1
    if (-not $exe) { throw "$($asset.name) does not contain soundcraft.exe" }
    Copy-Item $exe.FullName $Binaries
    Copy-Item (Join-Path $exe.DirectoryName 'soundcraft-cli.exe') $Binaries
    foreach ($extra in @('NOTICE', 'LICENSE-MIT', 'LICENSE-APACHE')) {
      $path = Join-Path $exe.DirectoryName $extra
      if (Test-Path $path) { Copy-Item $path $Binaries }
    }
  }

  # Replace only this installation's running copy, never another SoundCraft on the machine.
  $targets = @((Join-Path $Destination 'soundcraft.exe'), (Join-Path $Destination 'soundcraft-cli.exe'))
  Get-Process -Name 'soundcraft', 'soundcraft-cli' -ErrorAction SilentlyContinue |
    Where-Object { try { $targets -contains $_.Path } catch { $false } } |
    ForEach-Object { Write-Step "Closing $($_.Path)"; $_.CloseMainWindow() | Out-Null; Start-Sleep -Milliseconds 400 }

  Write-Step "Installing to $Destination"
  New-Item -ItemType Directory -Force -Path $Destination | Out-Null
  Get-ChildItem -Path $Binaries | Copy-Item -Destination $Destination -Force

  $app = Join-Path $Destination 'soundcraft.exe'
  $cli = Join-Path $Destination 'soundcraft-cli.exe'
  if (-not $NoShortcut) {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($folder in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
      $linkPath = Join-Path $folder 'SoundCraft.lnk'
      $link = $shell.CreateShortcut($linkPath)
      $link.TargetPath = $app
      $link.WorkingDirectory = $Destination
      $link.Description = 'SoundCraft'
      $link.Save()
    }
  }

  $shown = (& $cli --version 2>&1 | Select-Object -First 1)
  Write-Output "Installed $shown to $Destination"
  Write-Output "Run it with: `"$app`""
} finally {
  Remove-Item -Recurse -Force -Path $Work -ErrorAction SilentlyContinue
}
