# Remove SoundCraft for the current account: stop it, delete the shortcuts, registry entries and
# the install folder this script sits in. Run from Settings > Apps (Uninstall) or by hand.
$ErrorActionPreference = 'SilentlyContinue'
$dest = $PSScriptRoot

Get-Process -Name 'soundcraft' -ErrorAction SilentlyContinue |
  Where-Object { try { $_.Path -and $_.Path.StartsWith($dest, [System.StringComparison]::OrdinalIgnoreCase) } catch { $false } } |
  ForEach-Object {
    $_.CloseMainWindow() | Out-Null
    if (-not $_.WaitForExit(3000)) { $_.Kill(); $_.WaitForExit(3000) | Out-Null }
  }

foreach ($folder in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
  if ($folder) { Remove-Item -LiteralPath (Join-Path $folder 'SoundCraft.lnk') -Force }
}

Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SoundCraft' -Recurse -Force
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\soundcraft.exe' -Recurse -Force

$classes = 'HKCU:\Software\Classes'
foreach ($id in 'SoundCraft.Session', 'SoundCraft.Audio', 'SoundCraft.Midi', 'Applications\soundcraft.exe') {
  Remove-Item -Path (Join-Path $classes $id) -Recurse -Force
}
# Clear the .scraft default only when it still points at SoundCraft.
$scraft = (Get-ItemProperty -Path "$classes\.scraft" -Name '(Default)' -ErrorAction SilentlyContinue).'(Default)'
if ($scraft -eq 'SoundCraft.Session') { Remove-ItemProperty -Path "$classes\.scraft" -Name '(Default)' -Force }
foreach ($ext in '.wav', '.aif', '.aiff', '.flac', '.mp3') {
  Remove-ItemProperty -Path "$classes\$ext\OpenWithProgids" -Name 'SoundCraft.Audio' -Force
}
foreach ($ext in '.mid', '.midi') {
  Remove-ItemProperty -Path "$classes\$ext\OpenWithProgids" -Name 'SoundCraft.Midi' -Force
}

# The folder holds this script, so a detached command removes it after the script returns.
Start-Process -FilePath 'cmd.exe' -WindowStyle Hidden -ArgumentList '/c', "ping -n 2 127.0.0.1 >nul & rmdir /s /q `"$dest`""
