//! Software updates: check the GitHub release feed, download the new build, install it in place
//! and restart the app.
//!
//! On Linux the running copy is replaced in place (an AppImage file, or the program from the
//! release tarball for a standalone install). On Windows the portable zip is unpacked after the
//! app exits, or a new MSI is installed for a copy in a folder the app can't write
//! to. A small helper waits for this process to exit and then starts the new version.

use crate::SoundApp;

#[cfg(not(target_arch = "wasm32"))]
use craft_update::{Http, PackageKind, Platform, Release, Stop};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) type CheckSource = Arc<dyn Fn() -> Result<Option<Release>, String> + Send + Sync>;

/// What the update window is doing.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading { release: Release, done: u64, total: u64 },
    Installing(Release),
    Failed(String),
    Restarting,
}

/// A message from the install worker thread.
#[cfg(not(target_arch = "wasm32"))]
enum Work {
    Progress { done: u64, total: u64 },
    Installing,
    Restarting,
    Failed(String),
}

pub(crate) struct Runtime {
    /// Whether the update window is open.
    pub(crate) open: bool,
    /// `open` asked for a check; the next tick starts it.
    #[cfg(not(target_arch = "wasm32"))]
    check_requested: bool,
    #[cfg(not(target_arch = "wasm32"))]
    phase: Phase,
    #[cfg(not(target_arch = "wasm32"))]
    check: Option<Receiver<Result<Option<Release>, String>>>,
    #[cfg(not(target_arch = "wasm32"))]
    work: Option<Receiver<Work>>,
    #[cfg(not(target_arch = "wasm32"))]
    source: Option<CheckSource>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            open: false,
            #[cfg(not(target_arch = "wasm32"))]
            check_requested: false,
            #[cfg(not(target_arch = "wasm32"))]
            phase: Phase::Idle,
            #[cfg(not(target_arch = "wasm32"))]
            check: None,
            #[cfg(not(target_arch = "wasm32"))]
            work: None,
            #[cfg(not(target_arch = "wasm32"))]
            source: None,
        }
    }
}

/// Open the update window and look for a newer release, unless one is already offered or being
/// installed.
pub(crate) fn open(app: &mut SoundApp) {
    app.updates_rt.open = true;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let rt = &mut app.updates_rt;
        if matches!(rt.phase, Phase::Idle | Phase::UpToDate | Phase::Failed(_)) || rt.check_requested {
            rt.check_requested = true;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn start_check(app: &mut SoundApp, ctx: &egui::Context) {
    let rt = &mut app.updates_rt;
    if rt.check.is_some() || rt.work.is_some() {
        return;
    }
    rt.phase = Phase::Checking;
    let (tx, rx) = channel();
    rt.check = Some(rx);
    let source = rt.source.clone();
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || {
        let result = match source {
            Some(source) => source(),
            None => {
                Http::new("SoundCraft-Updater").and_then(|http| craft_update::check_for_update(&crate::UPDATE_APP, &http, env!("CARGO_PKG_VERSION")))
            }
        };
        let _ = tx.send(result);
        ctx.request_repaint();
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn start_install(app: &mut SoundApp, ctx: &egui::Context) {
    let Phase::Available(release) = app.updates_rt.phase.clone() else { return };
    if app.has_unsaved_changes() || app.engine.transport.recording || app.updates_rt.work.is_some() {
        return;
    }
    app.updates_rt.phase = Phase::Downloading { release: release.clone(), done: 0, total: 0 };
    let (tx, rx) = channel();
    app.updates_rt.work = Some(rx);
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new().name("update-install".into()).spawn(move || run_install(&release, &tx, &ctx));
}

/// The install worker: download, verify, install, then report that the app should restart.
#[cfg(not(target_arch = "wasm32"))]
fn run_install(release: &Release, tx: &Sender<Work>, ctx: &egui::Context) {
    let send = |msg: Work| {
        let _ = tx.send(msg);
        ctx.request_repaint();
    };
    let result = install_release(release, &mut |done, total| send(Work::Progress { done, total }), &mut || send(Work::Installing));
    send(match result {
        Ok(()) => Work::Restarting,
        Err(e) => Work::Failed(e),
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn tick(app: &mut SoundApp, ctx: &egui::Context) {
    if std::mem::take(&mut app.updates_rt.check_requested) {
        start_check(app, ctx);
    }
    // Check result.
    let checked = app.updates_rt.check.as_ref().and_then(|rx| match rx.try_recv() {
        Ok(result) => Some(Some(result)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(None),
    });
    if let Some(result) = checked {
        app.updates_rt.check = None;
        app.updates_rt.phase = match result {
            Some(Ok(Some(release))) => Phase::Available(release),
            Some(Ok(None)) => Phase::UpToDate,
            Some(Err(e)) => Phase::Failed(e),
            None => Phase::Failed("The update check stopped unexpectedly.".into()),
        };
    }
    // Install worker messages. A finished install asks the app to close; the helper restarts it.
    let mut messages = Vec::new();
    if let Some(rx) = &app.updates_rt.work {
        loop {
            match rx.try_recv() {
                Ok(msg) => messages.push(msg),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    messages.push(Work::Failed("The update stopped unexpectedly.".into()));
                    break;
                }
            }
        }
    }
    for msg in messages {
        let rt = &mut app.updates_rt;
        match msg {
            Work::Installing => {
                if let Phase::Downloading { release, .. } = &rt.phase {
                    rt.phase = Phase::Installing(release.clone());
                }
            }
            Work::Progress { done, total } => {
                if let Phase::Downloading { release, .. } = &rt.phase {
                    let total = total.max(done);
                    rt.phase = Phase::Downloading { release: release.clone(), done, total };
                }
            }
            Work::Restarting => {
                rt.work = None;
                rt.phase = Phase::Restarting;
                rt.open = false;
                app.quit_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Work::Failed(e) => {
                rt.work = None;
                rt.phase = Phase::Failed(e);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn tick(_app: &mut SoundApp, _ctx: &egui::Context) {}

pub(crate) fn show(app: &mut SoundApp, ctx: &egui::Context) {
    if !app.updates_rt.open {
        return;
    }
    let mut open = true;
    egui::Window::new(crate::localization::text("Update SoundCraft"))
        .id(egui::Id::unique("Update SoundCraft"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(430.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            #[cfg(target_arch = "wasm32")]
            {
                ui.label(crate::localization::text("Update check is not supported in the web browser."));
                let _ = app;
            }
            #[cfg(not(target_arch = "wasm32"))]
            body(app, ui, ctx);
        });
    app.updates_rt.open = open && app.updates_rt.open;
}

/// The update window's body for each phase.
#[cfg(not(target_arch = "wasm32"))]
fn body(app: &mut SoundApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let current = env!("CARGO_PKG_VERSION");
    let phase = app.updates_rt.phase.clone();
    let clean = !app.has_unsaved_changes() && !app.engine.transport.recording;
    let mut install = false;
    let mut check = false;
    let mut close = false;
    match &phase {
        Phase::Idle | Phase::Checking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(crate::localization::text("Checking for updates…"));
            });
        }
        Phase::UpToDate => {
            ui.label(crate::localized_format!("SoundCraft {} is up to date.", current));
            ui.add_space(8.0);
            if ui.button(crate::localization::text("Check Again")).clicked() {
                check = true;
            }
        }
        Phase::Available(release) => {
            ui.label(crate::localized_format!("SoundCraft {} is available. You have {}.", release.version_label(), current));
            ui.add_space(4.0);
            if clean {
                if ui.button(crate::localization::text("Update and Restart")).clicked() {
                    install = true;
                }
            } else {
                ui.label(crate::localization::text("Save or close your open work first; the update restarts the app."));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(crate::localization::text("Later")).clicked() {
                    close = true;
                }
                if craft_update::release::safe_web_link(&release.html_url) && ui.button(crate::localization::text("Release Notes")).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(release.html_url.clone()));
                }
            });
        }
        Phase::Downloading { done, total, .. } => {
            let fraction = if *total > 0 { (*done as f32 / *total as f32).clamp(0.0, 1.0) } else { 0.0 };
            ui.label(crate::localization::text("Downloading update…"));
            ui.add(egui::ProgressBar::new(fraction).show_percentage());
        }
        Phase::Installing(_) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(crate::localization::text("Installing update…"));
            });
        }
        Phase::Failed(e) => {
            ui.label(crate::localized_format!("Update failed: {}", e));
            ui.add_space(8.0);
            if ui.button(crate::localization::text("Check Again")).clicked() {
                check = true;
            }
        }
        Phase::Restarting => {
            ui.label(crate::localization::text("Restarting to the new version…"));
        }
    }
    if install {
        start_install(app, ctx);
    }
    if check {
        app.updates_rt.check_requested = true;
    }
    if close {
        app.updates_rt.open = false;
    }
}

// ---- Download and install ---------------------------------------------------------------------

/// What this copy of the app updates from: a portable zip or the MSI on Windows, an AppImage or
/// the release tarball on Linux.
#[cfg(not(target_arch = "wasm32"))]
fn install_kind(exe: &Path) -> PackageKind {
    #[cfg(windows)]
    {
        let dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let portable = dir.join("portable.txt").is_file();
        if portable || dir_writable(dir) { PackageKind::PortableZip } else { PackageKind::Msi }
    }
    #[cfg(target_os = "linux")]
    {
        if appimage_path(exe).is_some() { PackageKind::AppImage } else { PackageKind::TarGz }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = exe;
        PackageKind::TarGz
    }
}

/// The AppImage file this program runs from, if it runs from one. `APPIMAGE` alone is not enough:
/// a parent AppImage (such as a launcher) sets it for every child process it starts, so the
/// program's own path must also sit inside `APPDIR`, and the file must carry our app's name.
#[cfg(target_os = "linux")]
fn appimage_path(exe: &Path) -> Option<PathBuf> {
    appimage_for(exe, std::env::var_os("APPDIR").as_deref(), std::env::var_os("APPIMAGE").as_deref())
}

#[cfg(target_os = "linux")]
fn appimage_for(exe: &Path, appdir: Option<&std::ffi::OsStr>, appimage: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let appdir = Path::new(appdir?);
    let image = PathBuf::from(appimage?);
    let own_name = image.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_ascii_lowercase().starts_with(crate::UPDATE_APP.id));
    (own_name && appdir.is_dir() && exe.starts_with(appdir) && image.is_file()).then_some(image)
}

#[cfg(windows)]
fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".soundcraft-write-test-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"x").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Downloads the release asset for this platform, checks its published checksum, and installs it
/// in place. `progress` is called with the bytes downloaded and the total size; `installing` is
/// called once the download is complete and the files are being put in place.
#[cfg(not(target_arch = "wasm32"))]
fn install_release(release: &Release, progress: &mut dyn FnMut(u64, u64), installing: &mut dyn FnMut()) -> Result<(), String> {
    let platform = Platform::current().ok_or("Updates are not supported on this platform.")?;
    let exe = std::env::current_exe().map_err(|e| format!("Couldn't find this program ({e})."))?;
    let kind = install_kind(&exe);
    let app = &crate::UPDATE_APP;
    let (asset, _) = craft_update::pick_asset(release, &[app.id], platform, &[kind])
        .ok_or_else(|| format!("This release has no {} build to install.", kind.label()))?;
    let asset = asset.clone();
    craft_update::install::check_download_link(app, release, &asset)?;
    let http = Http::new("SoundCraft-Updater")?;
    let sha = match &asset.sha256 {
        Some(sha) => sha.clone(),
        None => {
            let sums = release.sums_asset().ok_or("This release publishes no checksum for its files, so it wasn't downloaded.")?;
            let text = http.get_text(&sums.url)?.ok_or("The release's checksum file is missing, so it wasn't downloaded.")?;
            craft_update::release::parse_sha256sums(&text)
                .into_iter()
                .find(|(_, name)| *name == asset.name)
                .map(|(sha, _)| sha)
                .ok_or("This release publishes no valid checksum for this file, so it wasn't downloaded.")?
        }
    };
    let downloads = craft_update::Paths::for_app(app)?.downloads();
    std::fs::create_dir_all(&downloads).map_err(|e| format!("Couldn't create {} ({e}).", downloads.display()))?;
    let name = asset.name.rsplit(['/', '\\']).next().unwrap_or("soundcraft-update.bin");
    let dest = downloads.join(name);
    http.download(&asset.url, &dest, asset.size, &sha, &Stop::default(), &mut |t| match t {
        craft_update::http::Transfer::Bytes { done, total } | craft_update::http::Transfer::Reconnecting { done, total } => progress(done, total),
    })?;
    installing();
    install_download(&dest, &exe, kind)
}

#[cfg(target_os = "linux")]
fn install_download(download: &Path, exe: &Path, kind: PackageKind) -> Result<(), String> {
    let target = match kind {
        PackageKind::AppImage => {
            let image = appimage_path(exe).ok_or("The AppImage path is unknown.")?;
            let staged = stage_file(download, &image, 0o755)?;
            std::fs::rename(&staged, &image).map_err(|e| {
                let _ = std::fs::remove_file(&staged);
                format!("Couldn't replace {} ({e}).", image.display())
            })?;
            image
        }
        _ => {
            let tmp = download.with_extension(format!("unpacked-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).map_err(|e| format!("Couldn't create {} ({e}).", tmp.display()))?;
            let result = unpack_tar(download, &tmp).and_then(|()| replace_standalone(&tmp, exe));
            let _ = std::fs::remove_dir_all(&tmp);
            result?;
            exe.to_path_buf()
        }
    };
    relaunch_linux(&target)
}

/// Unpacks a release `.tar.gz` into `dir` with the system `tar`.
#[cfg(target_os = "linux")]
fn unpack_tar(archive: &Path, dir: &Path) -> Result<(), String> {
    let status =
        std::process::Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(dir).status().map_err(|e| format!("Couldn't run tar ({e})."))?;
    if status.success() { Ok(()) } else { Err("The update archive could not be unpacked.".into()) }
}

/// Replaces the running program (and the CLI beside it, when present) with the copies from the
/// unpacked release tree, copying each new file next to its destination before renaming it over.
#[cfg(target_os = "linux")]
fn replace_standalone(tree: &Path, exe: &Path) -> Result<(), String> {
    let new_exe = find_bin(tree, crate::UPDATE_APP.id).ok_or("The update archive does not contain the program.")?;
    let dir = exe.parent().ok_or("The program is not in a folder.")?;
    let mut moves = vec![(new_exe, exe.to_path_buf())];
    if let Some(new_cli) = find_bin(tree, "soundcraft-cli") {
        let old_cli = dir.join("soundcraft-cli");
        if old_cli.is_file() {
            moves.push((new_cli, old_cli));
        }
    }
    let mut staged = Vec::new();
    for (from, to) in &moves {
        match stage_file(from, to, 0o755) {
            Ok(path) => staged.push((path, to.clone())),
            Err(e) => {
                for (path, _) in &staged {
                    let _ = std::fs::remove_file(path);
                }
                return Err(e);
            }
        }
    }
    let mut result = Ok(());
    for (path, to) in &staged {
        if result.is_ok() {
            result = std::fs::rename(path, to).map_err(|e| format!("Couldn't replace {} ({e}).", to.display()));
        }
        if result.is_err() {
            let _ = std::fs::remove_file(path);
        }
    }
    result
}

/// The `bin/<name>` file in an unpacked release tree, looked for up to three folders deep.
#[cfg(any(windows, target_os = "linux"))]
fn find_bin(root: &Path, name: &str) -> Option<PathBuf> {
    find_named(root, name, 0)
}

#[cfg(any(windows, target_os = "linux"))]
fn find_named(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth > 3 {
        return None;
    }
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            folders.push(path);
        } else if path.file_name().is_some_and(|n| n == name) {
            return Some(path);
        }
    }
    // Prefer a `bin` folder over other folders, then walk the rest.
    folders.sort_by_key(|p| p.file_name().is_some_and(|n| n != "bin"));
    for folder in folders {
        if let Some(found) = find_named(&folder, name, depth + 1) {
            return Some(found);
        }
    }
    None
}

/// Copies `from` to a hidden file beside `to` with `mode` and returns its path.
#[cfg(target_os = "linux")]
fn stage_file(from: &Path, to: &Path, mode: u32) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;

    let dir = to.parent().ok_or_else(|| format!("{} is not in a folder.", to.display()))?;
    let staged = dir.join(format!(".soundcraft-update-{}-{}", std::process::id(), to.file_name().and_then(|n| n.to_str()).unwrap_or("new")));
    let result = std::fs::copy(from, &staged)
        .and_then(|_| std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(mode)))
        .map_err(|e| format!("Couldn't write next to {} ({e}).", to.display()));
    match result {
        Ok(()) => Ok(staged),
        Err(e) => {
            let _ = std::fs::remove_file(&staged);
            Err(e)
        }
    }
}

/// Starts a shell that waits for this process to exit and then runs `target` again with the same
/// arguments, so the new version starts after the old one has gone.
#[cfg(target_os = "linux")]
fn relaunch_linux(target: &Path) -> Result<(), String> {
    let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done; shift; exec "$@""#;
    let pid = std::process::id().to_string();
    let spawn = |program: &str, session: bool| -> std::io::Result<std::process::Child> {
        let mut cmd = std::process::Command::new(program);
        if session {
            cmd.arg("/bin/sh");
        }
        cmd.arg("-c").arg(script).arg("sh").arg(&pid).arg(target);
        cmd.args(std::env::args_os().skip(1));
        cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        cmd.spawn()
    };
    // A new session lets the helper outlive the terminal or launcher that started this copy.
    spawn("setsid", true).or_else(|_| spawn("/bin/sh", false)).map_err(|e| format!("Couldn't restart the app ({e})."))?;
    Ok(())
}

/// Windows: unpack the portable zip after exit and copy it over this folder, or run the new MSI.
#[cfg(windows)]
fn install_download(download: &Path, exe: &Path, kind: PackageKind) -> Result<(), String> {
    let dir = exe.parent().ok_or("The program is not in a folder.")?;
    let pid = std::process::id();
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| quote_arg(&a)).collect();
    let args = args.join(" ");
    let exe_text = exe.display().to_string();
    let script = match kind {
        PackageKind::Msi => format!(
            "@echo off\r\n:wait\r\ntasklist /FI \"PID eq {pid}\" /NH 2>nul | find \"{pid}\" >nul\r\nif not errorlevel 1 (\r\n  ping -n 1 -w 200 127.0.0.1 >nul\r\n  goto wait\r\n)\r\nmsiexec /i \"{}\" /qb /norestart\r\nif errorlevel 1 exit /b 1\r\nstart \"\" \"{exe_text}\" {args}\r\n",
            download.display()
        ),
        _ => {
            let stage = download.with_extension(format!("unpacked-{}", pid));
            let _ = std::fs::remove_dir_all(&stage);
            std::fs::create_dir_all(&stage).map_err(|e| format!("Couldn't create {} ({e}).", stage.display()))?;
            unpack_zip(download, &stage)?;
            let packed_exe = find_bin(&stage, &format!("{}.exe", crate::UPDATE_APP.id)).ok_or("The update archive does not contain the program.")?;
            let source = packed_exe.parent().ok_or("The update archive is empty.")?.to_path_buf();
            keep_install_mode(&source, dir);
            format!(
                "@echo off\r\n:wait\r\ntasklist /FI \"PID eq {pid}\" /NH 2>nul | find \"{pid}\" >nul\r\nif not errorlevel 1 (\r\n  ping -n 1 -w 200 127.0.0.1 >nul\r\n  goto wait\r\n)\r\nxcopy /Y /E /I /Q \"{}\" \"{}\" >nul\r\nif errorlevel 1 exit /b 1\r\nrmdir /S /Q \"{}\" >nul 2>&1\r\nstart \"\" \"{exe_text}\" {args}\r\n",
                source.display(),
                dir.display(),
                stage.display()
            )
        }
    };
    let helper = download.with_extension(format!("helper-{pid}.cmd"));
    std::fs::write(&helper, script).map_err(|e| format!("Couldn't write the update helper ({e})."))?;
    spawn_hidden("cmd.exe", &["/D", "/C"], &[helper.as_os_str()])?;
    Ok(())
}

/// The portable zip carries `portable.txt`; a copy installed by the setup `.exe` must keep its
/// `%APPDATA%` settings location, so never copy the marker into a non-portable install folder.
#[cfg(any(windows, test))]
fn keep_install_mode(source: &Path, target_dir: &Path) {
    if !target_dir.join("portable.txt").is_file() {
        let _ = std::fs::remove_file(source.join("portable.txt"));
    }
}

/// Runs a program with no console window, as the update helper must not flash a terminal.
#[cfg(windows)]
fn spawn_hidden(program: &str, flags: &[&str], args: &[&std::ffi::OsStr]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut cmd = std::process::Command::new(program);
    cmd.args(flags);
    cmd.args(args);
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().map_err(|e| format!("Couldn't start the update helper ({e})."))?;
    Ok(())
}

/// Extracts a release zip with PowerShell, which every Windows 10 and 11 system has.
#[cfg(windows)]
fn unpack_zip(zip: &Path, stage: &Path) -> Result<(), String> {
    let ps = |p: &Path| p.display().to_string().replace('\'', "''");
    let command = format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", ps(zip), ps(stage));
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &command]);
    let output = cmd.output().map_err(|e| format!("Couldn't start PowerShell to unpack the update ({e})."))?;
    if output.status.success() { Ok(()) } else { Err("The update archive could not be unpacked.".into()) }
}

/// Quotes one argument for a Windows command line.
#[cfg(windows)]
fn quote_arg(arg: &std::ffi::OsStr) -> String {
    let text = arg.to_string_lossy();
    if !text.is_empty() && !text.contains([' ', '\t', '"']) {
        return text.into_owned();
    }
    let mut out = String::from("\"");
    let mut slashes = 0usize;
    for ch in text.chars() {
        match ch {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(slashes));
                out.push(ch);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::Services;

    fn release(tag: &str) -> Release {
        craft_update::parse_github_release(
            &format!(r#"{{"tag_name":"{tag}","html_url":"https://github.com/Johnnycarriere215/Custom-Daw/releases/tag/{tag}","assets":[]}}"#),
            crate::UPDATE_APP.repo,
        )
        .unwrap_or_default()
    }

    fn app_with(source: CheckSource) -> SoundApp {
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        app.updates_rt.source = Some(source);
        app
    }

    fn step(app: &mut SoundApp, ctx: &egui::Context) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            tick(app, ui.ctx());
            show(app, ui.ctx());
        });
        out.textures_delta.clear();
    }

    #[test]
    fn the_check_offers_a_newer_release_and_reports_when_there_is_none() {
        let ctx = egui::Context::default();
        let newer = release("v99.0.0");
        let mut app = app_with(Arc::new(move || Ok(Some(newer.clone()))));
        open(&mut app);
        for _ in 0..100 {
            step(&mut app, &ctx);
            if matches!(app.updates_rt.phase, Phase::Available(_)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(app.updates_rt.phase, Phase::Available(_)), "{:?}", app.updates_rt.phase);
        assert!(app.updates_rt.open, "the update window stays open with the offer");

        let mut app = app_with(Arc::new(|| Ok(None)));
        open(&mut app);
        for _ in 0..100 {
            step(&mut app, &ctx);
            if matches!(app.updates_rt.phase, Phase::UpToDate) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.updates_rt.phase, Phase::UpToDate);
    }

    #[test]
    fn a_failed_check_shows_its_reason_instead_of_an_offer() {
        let ctx = egui::Context::default();
        let mut app = app_with(Arc::new(|| Err("offline".into())));
        open(&mut app);
        for _ in 0..100 {
            step(&mut app, &ctx);
            if matches!(app.updates_rt.phase, Phase::Failed(_)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.updates_rt.phase, Phase::Failed("offline".into()));
    }

    #[test]
    fn a_parent_appimages_variables_do_not_make_this_copy_an_appimage() {
        let dir = std::env::temp_dir().join(format!("soundcraft-appimage-test-{}", std::process::id()));
        let appdir = dir.join("mount");
        std::fs::create_dir_all(&appdir).unwrap();
        let inside = appdir.join("usr/bin/soundcraft");
        let outside = dir.join("bin/soundcraft");
        let other = dir.join("Freebuff.AppImage");
        let own = dir.join("soundcraft-0.22.0-linux-x86_64.AppImage");
        std::fs::write(&other, b"x").unwrap();
        std::fs::write(&own, b"x").unwrap();
        assert_eq!(appimage_for(&inside, Some(appdir.as_os_str()), Some(own.as_os_str())), Some(own.clone()));
        assert_eq!(appimage_for(&outside, Some(appdir.as_os_str()), Some(own.as_os_str())), None, "our program is not inside that mount");
        assert_eq!(appimage_for(&outside, Some(appdir.as_os_str()), Some(other.as_os_str())), None, "a parent AppImage is not ours");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_setup_install_does_not_become_portable() {
        let dir = std::env::temp_dir().join(format!("soundcraft-install-mode-test-{}", std::process::id()));
        let source = dir.join("unpacked");
        let setup = dir.join("setup");
        let portable = dir.join("portable");
        for path in [&source, &setup, &portable] {
            std::fs::create_dir_all(path).unwrap();
        }
        std::fs::write(source.join("portable.txt"), b"x").unwrap();
        std::fs::write(portable.join("portable.txt"), b"x").unwrap();
        keep_install_mode(&source, &setup);
        assert!(!source.join("portable.txt").exists(), "a setup install stays non-portable");
        std::fs::write(source.join("portable.txt"), b"x").unwrap();
        keep_install_mode(&source, &portable);
        assert!(source.join("portable.txt").exists(), "a portable install keeps its marker");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_install_is_refused_while_work_is_unsaved() {
        let ctx = egui::Context::default();
        let mut app = app_with(Arc::new(|| Ok(None)));
        let _ = app.engine.execute("track.new", &serde_json::json!({"kind": "audio", "name": "Take"}));
        app.updates_rt.phase = Phase::Available(release("v99.0.0"));
        start_install(&mut app, &ctx);
        assert!(matches!(app.updates_rt.phase, Phase::Available(_)), "no download starts over unsaved work");
        assert!(app.updates_rt.work.is_none());
    }
}
