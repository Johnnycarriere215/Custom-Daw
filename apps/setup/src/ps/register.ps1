# Register SoundCraft for the current account: Apps list entry, Run dialog, session file
# association and "Open with" entries for audio and MIDI files.
$ErrorActionPreference = 'Stop'
$dest = $env:SC_DEST
$exe = $env:SC_EXE
$version = $env:SC_VERSION
$publisher = $env:SC_PUBLISHER

# Settings > Apps
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SoundCraft'
New-Item -Path $uninstall -Force | Out-Null
Set-ItemProperty -Path $uninstall -Name DisplayName -Value 'SoundCraft'
Set-ItemProperty -Path $uninstall -Name DisplayVersion -Value $version
Set-ItemProperty -Path $uninstall -Name Publisher -Value $publisher
Set-ItemProperty -Path $uninstall -Name DisplayIcon -Value "$exe,0"
Set-ItemProperty -Path $uninstall -Name InstallLocation -Value $dest
Set-ItemProperty -Path $uninstall -Name UninstallString -Value "powershell -NoProfile -ExecutionPolicy Bypass -File `"$dest\uninstall.ps1`""
New-ItemProperty -Path $uninstall -Name NoModify -Value 1 -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $uninstall -Name NoRepair -Value 1 -PropertyType DWord -Force | Out-Null

# Run dialog and the "Open with" app list
$appPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\soundcraft.exe'
New-Item -Path $appPath -Force | Out-Null
Set-ItemProperty -Path $appPath -Name '(Default)' -Value $exe
Set-ItemProperty -Path $appPath -Name Path -Value $dest

$classes = 'HKCU:\Software\Classes'
function New-SoundCraftProgId([string]$Id, [string]$Description) {
  $key = Join-Path $classes $Id
  New-Item -Path "$key\DefaultIcon" -Force | Out-Null
  Set-ItemProperty -Path "$key\DefaultIcon" -Name '(Default)' -Value "$exe,0"
  New-Item -Path "$key\shell\open\command" -Force | Out-Null
  Set-ItemProperty -Path "$key\shell\open\command" -Name '(Default)' -Value "`"$exe`" `"%1`""
  Set-ItemProperty -Path $key -Name '(Default)' -Value $Description
}
New-SoundCraftProgId 'SoundCraft.Session' 'SoundCraft Session'
New-SoundCraftProgId 'SoundCraft.Audio' 'Audio File'
New-SoundCraftProgId 'SoundCraft.Midi' 'MIDI File'

# .scraft sessions open in SoundCraft.
New-Item -Path "$classes\.scraft" -Force | Out-Null
Set-ItemProperty -Path "$classes\.scraft" -Name '(Default)' -Value 'SoundCraft.Session'
Set-ItemProperty -Path "$classes\.scraft" -Name 'Content Type' -Value 'application/x-soundcraft-session'

# Audio and MIDI files are offered in "Open with", never forced as the default.
foreach ($ext in '.wav', '.aif', '.aiff', '.flac', '.mp3') {
  $key = "$classes\$ext\OpenWithProgids"
  New-Item -Path $key -Force | Out-Null
  New-ItemProperty -Path $key -Name 'SoundCraft.Audio' -Value '' -PropertyType String -Force | Out-Null
}
foreach ($ext in '.mid', '.midi') {
  $key = "$classes\$ext\OpenWithProgids"
  New-Item -Path $key -Force | Out-Null
  New-ItemProperty -Path $key -Name 'SoundCraft.Midi' -Value '' -PropertyType String -Force | Out-Null
}

$list = "$classes\Applications\soundcraft.exe"
New-Item -Path "$list\shell\open\command" -Force | Out-Null
New-Item -Path "$list\SupportedTypes" -Force | Out-Null
Set-ItemProperty -Path $list -Name FriendlyAppName -Value 'SoundCraft'
Set-ItemProperty -Path "$list\shell\open\command" -Name '(Default)' -Value "`"$exe`" `"%1`""
foreach ($ext in '.scraft', '.wav', '.aif', '.aiff', '.flac', '.mp3', '.mid', '.midi') {
  New-ItemProperty -Path "$list\SupportedTypes" -Name $ext -Value '' -PropertyType String -Force | Out-Null
}
