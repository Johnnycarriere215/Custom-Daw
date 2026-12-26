# Unpack the embedded build into the install folder, replacing an older copy's files.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $env:SC_DEST | Out-Null
Expand-Archive -LiteralPath $env:SC_ZIP -DestinationPath $env:SC_DEST -Force
