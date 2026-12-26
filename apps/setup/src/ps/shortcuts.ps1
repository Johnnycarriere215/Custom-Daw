# Add Start menu and desktop shortcuts that point at the installed app.
$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
foreach ($folder in @([Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop'))) {
  if (-not $folder) { continue }
  $link = $shell.CreateShortcut((Join-Path $folder 'SoundCraft.lnk'))
  $link.TargetPath = $env:SC_EXE
  $link.WorkingDirectory = $env:SC_DEST
  $link.IconLocation = "$($env:SC_EXE),0"
  $link.Description = 'SoundCraft digital audio workstation'
  $link.Save()
}
