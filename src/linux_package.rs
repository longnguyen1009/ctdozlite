//! Updates for Linux builds that were installed from a `.deb` or `.rpm`.
//!
//! `/usr/bin/ctdozlite` then belongs to root and to the package database. It cannot be swapped in
//! place like an AppImage: the new package has to go through the system package manager.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Package name used by `ci-release.yml` for both formats.
const PACKAGE_NAME: &str = "ctdozlite";
/// glibc of the runner that builds the regular packages; older systems need the legacy build.
const REGULAR_BUILD_GLIBC: (u32, u32) = (2, 35);
/// `pkexec` exit codes, see pkexec(1).
const PKEXEC_DISMISSED: i32 = 126;
const PKEXEC_NOT_AUTHORIZED: i32 = 127;
/// Runs as root: `sh -c SCRIPT sh <sha256> <extension> <install command...>`, package on stdin.
///
/// The package only ever exists in a folder owned by root. A download stored where the user can
/// write could be replaced while the password dialog is open. The dialog shows the first line.
const INSTALL_SCRIPT: &str = r#"# Install the ctdozlite update
set -eu
umask 022
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
chmod 755 "$dir"
package=$dir/ctdozlite$2
cat > "$package"
echo "$1  $package" | sha256sum --check --quiet >&2
shift 2
"$@" "$package"
"#;

/// Package format that owns the running executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageFormat {
    /// Debian, Ubuntu and derivatives.
    Deb,
    /// Fedora, RHEL, openSUSE and derivatives.
    Rpm,
}

impl PackageFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Deb => ".deb",
            Self::Rpm => ".rpm",
        }
    }

    /// Whether a release asset is a package of this format.
    pub fn matches(self, asset_name: &str) -> bool {
        asset_name.to_ascii_lowercase().ends_with(self.extension())
    }

    /// Package manager call that installs the package file appended to it.
    ///
    /// Programs are absolute paths: this runs as root and must not depend on the user's `PATH`.
    fn install_command(self) -> Option<&'static [&'static str]> {
        let candidates: &[&[&str]] = match self {
            Self::Deb => &[&[
                "/usr/bin/apt-get",
                "-y",
                "-o",
                "DPkg::Lock::Timeout=120",
                "install",
            ]],
            Self::Rpm => &[
                &["/usr/bin/dnf", "-y", "install"],
                &[
                    "/usr/bin/zypper",
                    "--non-interactive",
                    "install",
                    "--allow-unsigned-rpm",
                ],
            ],
        };
        candidates
            .iter()
            .copied()
            .find(|command| Path::new(command[0]).exists())
    }
}

/// Path of the running executable, also after a package upgrade replaced the file underneath it.
pub fn running_exe() -> Option<PathBuf> {
    std::env::current_exe().ok().map(without_deleted_mark)
}

/// Drop the ` (deleted)` that the kernel appends to `/proc/self/exe` of a replaced file.
pub fn without_deleted_mark(exe: PathBuf) -> PathBuf {
    match exe
        .to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
    {
        Some(path) => PathBuf::from(path),
        None => exe,
    }
}

/// Whether `dpkg-query --search` output says that our package owns `exe`.
pub fn dpkg_says_ours(output: &str, exe: &Path) -> bool {
    output.lines().any(|line| {
        line.rsplit_once(": ").is_some_and(|(owners, path)| {
            Path::new(path) == exe
                && owners
                    .split(", ")
                    .any(|owner| owner.split(':').next() == Some(PACKAGE_NAME))
        })
    })
}

/// Format of the installed package that owns `exe`, or `None` for an AppImage or a plain binary.
pub async fn installed_format(exe: &Path) -> Option<PackageFormat> {
    if let Some(output) = query("dpkg-query", &["--search"], exe).await {
        if dpkg_says_ours(&output, exe) {
            return Some(PackageFormat::Deb);
        }
    }
    let output = query(
        "rpm",
        &["--query", "--queryformat", "%{NAME}\n", "--file"],
        exe,
    )
    .await?;
    output
        .lines()
        .any(|name| name == PACKAGE_NAME)
        .then_some(PackageFormat::Rpm)
}

async fn query(program: &str, args: &[&str], exe: &Path) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .arg(exe)
        .env("LC_ALL", "C")
        .output()
        .await
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Leave only the assets that can update a package of `format`, so that release parsing picks one.
/// `legacy` selects the build for old glibc versions where the format has one.
pub fn keep_package_assets(release: &mut Value, format: PackageFormat, legacy: bool) {
    let Some(assets) = release.get_mut("assets").and_then(Value::as_array_mut) else {
        return;
    };
    let name = |asset: &Value| {
        asset
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    let is_legacy = |name: &str| name.contains("legacy");
    let has_legacy = assets
        .iter()
        .map(name)
        .any(|name| format.matches(&name) && is_legacy(&name));
    assets.retain(|asset| {
        let name = name(asset);
        name == "sha256sums.txt"
            || (format.matches(&name) && is_legacy(&name) == (legacy && has_legacy))
    });
}

/// Whether a glibc version string (`2.31`) is too old for the regular build.
pub fn needs_legacy_build(glibc: &str) -> bool {
    let mut parts = glibc.split('.').map(|part| part.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(major), Some(minor)) => (major, minor) < REGULAR_BUILD_GLIBC,
        _ => false,
    }
}

#[cfg(target_env = "gnu")]
fn glibc_version() -> String {
    // SAFETY: returns a pointer to a static, nul-terminated string owned by glibc.
    unsafe { std::ffi::CStr::from_ptr(libc::gnu_get_libc_version()) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(not(target_env = "gnu"))]
fn glibc_version() -> String {
    String::new()
}

/// Narrow `release` to what can update this installation. AppImages and plain binaries keep
/// every asset.
pub async fn release_for_this_install(mut release: Value) -> Value {
    if let Some(exe) = running_exe() {
        if let Some(format) = installed_format(&exe).await {
            keep_package_assets(&mut release, format, needs_legacy_build(&glibc_version()));
        }
    }
    release
}

/// Install a verified package as root. The desktop asks for the password through `pkexec`.
///
/// # Errors
/// Returns a Vietnamese message when the user cancels, is not authorized, or the package manager
/// fails. The installed version stays in place in all of these cases.
pub async fn install(format: PackageFormat, package: &[u8]) -> Result<(), String> {
    let command = format
        .install_command()
        .ok_or("Không tìm thấy trình quản lý gói của hệ thống")?;
    install_with("pkexec", format, package, command).await
}

/// [`install`] with the program that grants root (`run_as_root`) and the install command given.
///
/// # Errors
/// Same as [`install`].
pub async fn install_with(
    run_as_root: &str,
    format: PackageFormat,
    package: &[u8],
    command: &[&str],
) -> Result<(), String> {
    let mut child = Command::new(run_as_root)
        .args(["/bin/sh", "-c", INSTALL_SCRIPT, "sh"])
        .arg(format!("{:x}", Sha256::digest(package)))
        .arg(format.extension())
        .args(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Không gọi được {run_as_root} để xin quyền cài đặt: {e}"))?;
    let stdin = child.stdin.take();
    let send = async move {
        if let Some(mut stdin) = stdin {
            // Fails when the user cancels; the exit code below tells why.
            let _ = stdin.write_all(package).await;
        }
    };
    let ((), output) = tokio::join!(send, child.wait_with_output());
    let output = output.map_err(|e| format!("Mất liên lạc với tiến trình cài đặt: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(install_failure(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

/// Message for a failed [`install`].
pub fn install_failure(code: Option<i32>, stderr: &str) -> String {
    let detail = stderr
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or("không rõ lý do");
    match code {
        Some(PKEXEC_DISMISSED) => "Bạn đã đóng hộp thoại mật khẩu, chưa cài bản mới".into(),
        Some(PKEXEC_NOT_AUTHORIZED) => format!("Không được cấp quyền cài đặt ({detail})"),
        _ => format!("Trình quản lý gói báo lỗi: {detail}"),
    }
}
