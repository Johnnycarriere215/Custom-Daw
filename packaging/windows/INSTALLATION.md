# Windows installation policy checks

New installations default to the current account under `Programs\ArtCraft\<App>`.
The first setup page offers installation for everyone. Scope is selected before duplicate
checks and directory costing. An update uses the existing context's remembered exact folder;
`INSTALLFOLDER` supplied explicitly is never replaced. It is a secure MSI property so the
chosen folder reaches the elevated installer. Silent machine updates pass `ALLUSERS=1`.
A cross-context copy is refused; changing context means uninstalling the old copy first.

App registration follows the selected context. Existing optional shortcuts and file-handler
choices stay app-owned. No new cleanup operation or model/settings migration is introduced.
Packaged resources remain package-owned; separately downloaded shared models are not caches
and are outside this installer's ownership.

## Repeatable metadata tests

On Windows with WiX 5.0.2 and its matching UI/Util extensions:

```powershell
./packaging/windows/test-install-policy.ps1 -OutputDirectory ./target/install-policy-tests
```

The script builds x64, x86 and arm64 packages with deliberately non-executable payloads. It
uses the actual package source and compiled database. A safe Windows Installer session checks
24 scope/registration/maintenance cases, remembered and explicit custom folders, sequencing,
upgrade identity and the original registration inventory recorded in `install-policy.json`.
The release packaging script runs the compiled checker before signing. Packaging CI runs the
small fixture builds without compiling the Rust application.

Never install or distribute the `NOT-INSTALLABLE.msi` fixtures as an app. Passing these checks
does not prove real installation, elevation, legacy-version upgrades, registry writes, optional
shortcut/menu behaviour, cancellation, rollback or uninstall. Those still require the real
payload in an authorised clean Windows test environment. Cross-architecture metadata is not
execution evidence on those architectures. Existing open installer/association PRs must be
reconciled before publication. Nothing here changes macOS/Linux native packaging conventions.

## Installing from a release

Releases carry `soundcraft-<version>-windows-x64-setup.exe`, one file that installs SoundCraft for
the current account under `%LOCALAPPDATA%\Programs\ArtCraft\SoundCraft` with Start menu and desktop
shortcuts, `.scraft` and "Open with" registration, an Uninstall entry in Windows Settings and an
optional launch at the end. It needs no administrator rights and is built from `apps/setup`
(`packaging/windows/setup.sh` cross-builds it on Linux; `package.ps1` builds it on Windows).

Releases also carry the portable zip that `package.ps1` builds from source. From any PowerShell window
(with the GitHub CLI signed in, since the repository is private):

```powershell
$f = Join-Path $env:TEMP 'sc-install.ps1'; gh api repos/Johnnycarriere215/Custom-Daw/contents/packaging/windows/install.ps1 -H 'Accept: application/vnd.github.raw' | Set-Content -Path $f -Encoding UTF8; & powershell -ExecutionPolicy Bypass -File $f
```

It installs `soundcraft.exe` and `soundcraft-cli.exe` under
`%LOCALAPPDATA%\Programs\ArtCraft\SoundCraft` and adds Start menu and desktop shortcuts. From a
checkout, `pwsh packaging/windows/install.ps1 -FromSource` builds the current source and installs
that instead.
