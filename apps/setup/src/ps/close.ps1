# Close a running SoundCraft from the install folder before its files are replaced.
$ErrorActionPreference = 'Stop'
$dest = $env:SC_DEST
Get-Process -Name 'soundcraft' -ErrorAction SilentlyContinue |
  Where-Object { try { $_.Path -and $_.Path.StartsWith($dest, [System.StringComparison]::OrdinalIgnoreCase) } catch { $false } } |
  ForEach-Object {
    $_.CloseMainWindow() | Out-Null
    if (-not $_.WaitForExit(3000)) { $_.Kill(); $_.WaitForExit(3000) | Out-Null }
  }
