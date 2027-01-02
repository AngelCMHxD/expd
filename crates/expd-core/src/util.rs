//! Shared low-level utilities consolidated across `expd-core`.

use sha2::{Digest, Sha256};
use std::ffi::{CStr, CString};
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Expand a leading `~` or `~/` to the user's home directory.
pub fn expand_tilde(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(rest);
    }
    PathBuf::from(trimmed)
}

/// Returns `true` if an executable file named `name` exists on `$PATH`.
pub fn find_in_path(name: &str) -> bool {
    if name.is_empty() || name.contains('/') {
        return false;
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(name);
        if !candidate.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            candidate
                .metadata()
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        }
        #[cfg(not(unix))]
        {
            true
        }
    })
}

/// Atomically writes `bytes` to `path` using a unique sibling temporary file in the same directory
/// (avoiding fixed `.tmp` filename races).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("expd");
    let pid = std::process::id();
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{fname}.{pid}.{seq}.tmp"));

    let res = (|| -> io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.flush()?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();

    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Safe RAII non-blocking wakeup pipe (`pipe2(O_CLOEXEC | O_NONBLOCK)`).
pub struct WakePipe {
    read: OwnedFd,
    write: OwnedFd,
}

impl WakePipe {
    pub fn new() -> io::Result<Self> {
        let mut fds = [0i32; 2];
        let rc = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            read: unsafe { OwnedFd::from_raw_fd(fds[0]) },
            write: unsafe { OwnedFd::from_raw_fd(fds[1]) },
        })
    }

    pub fn split(self) -> (WakeReader, WakeSender) {
        (WakeReader { fd: self.read }, WakeSender { fd: self.write })
    }
}

pub struct WakeReader {
    fd: OwnedFd,
}

impl WakeReader {
    pub fn as_raw_fd(&self) -> i32 {
        self.fd.as_raw_fd()
    }

    pub fn drain(&self) {
        let mut buf = [0u8; 64];
        loop {
            let n = unsafe { libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
        }
    }
}

pub struct WakeSender {
    fd: OwnedFd,
}

impl WakeSender {
    pub fn wake(&self) {
        let b = [1u8];
        let _ = unsafe { libc::write(self.fd.as_raw_fd(), b.as_ptr().cast(), 1) };
    }
}

/// Safe RAII Linux `memfd_create(MFD_CLOEXEC)` wrapper for Wayland SHM/gamma buffers.
pub struct ShmMemfd {
    file: File,
}

impl ShmMemfd {
    pub fn from_bytes(name: &str, bytes: &[u8]) -> io::Result<Self> {
        let cname = CString::new(name).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let raw_fd = unsafe { libc::memfd_create(cname.as_ptr(), libc::MFD_CLOEXEC) };
        if raw_fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut file = unsafe { File::from_raw_fd(raw_fd) };
        file.write_all(bytes)?;
        let rc = unsafe { libc::lseek(file.as_raw_fd(), 0, libc::SEEK_SET) };
        if rc < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { file })
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }

    pub fn into_owned_fd(self) -> OwnedFd {
        self.file.into()
    }
}

/// Thread-safe `getpwuid_r` username lookup (never touches global static `getpwuid` buffer).
pub fn username_for_uid(uid: u32) -> Option<String> {
    let mut buf_size = unsafe { libc::sysconf(libc::_SC_GETPW_R_SIZE_MAX) };
    if buf_size <= 0 {
        buf_size = 4096;
    }
    let mut buf = vec![0u8; buf_size as usize];
    let mut pwd = std::mem::MaybeUninit::<libc::passwd>::zeroed();
    let mut result: *mut libc::passwd = std::ptr::null_mut();

    loop {
        let rc = unsafe {
            libc::getpwuid_r(
                uid,
                pwd.as_mut_ptr(),
                buf.as_mut_ptr().cast::<libc::c_char>(),
                buf.len(),
                &mut result,
            )
        };
        if rc == libc::ERANGE && buf.len() < 1024 * 1024 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        if rc != 0 || result.is_null() {
            return None;
        }
        let name_ptr = unsafe { (*result).pw_name };
        if name_ptr.is_null() {
            return None;
        }
        return unsafe { CStr::from_ptr(name_ptr) }
            .to_str()
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
    }
}

/// Returns the validated username of the current effective user.
pub fn current_username() -> String {
    let uid = unsafe { libc::geteuid() };
    if let Some(name) = username_for_uid(uid) {
        return name;
    }
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.contains(['/', '\0', '\n']))
        .unwrap_or_else(|| "user".to_string())
}

/// Lowercase 64-character hex SHA-256 digest using `sha2`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Parse `#RRGGBB` or `RRGGBB` into `(r, g, b)`.
pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Percent-encode a string for URL query components (RFC 3986 unreserved set).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

/// Recursively copies `src` into `dst`, skipping symlinks (never follows links outside `src`).
pub fn copy_dir_recursive_safe(src: &Path, dst: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if ft.is_dir() {
            copy_dir_recursive_safe(&entry.path(), &target)?;
        } else if ft.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("sub/test.toml");
        write_atomic(&file, b"hello = true\n").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "hello = true\n");
    }

    #[test]
    fn wake_pipe_wakes_and_drains() {
        let (rd, wr) = WakePipe::new().unwrap().split();
        wr.wake();
        rd.drain();
        assert!(rd.as_raw_fd() >= 0);
    }

    #[test]
    fn shm_memfd_stores_and_rewinds() {
        let shm = ShmMemfd::from_bytes("expd-test", b"abcdef").unwrap();
        let mut buf = [0u8; 6];
        let n = unsafe { libc::read(shm.as_fd().as_raw_fd(), buf.as_mut_ptr().cast(), 6) };
        assert_eq!(n, 6);
        assert_eq!(&buf, b"abcdef");
    }

    #[test]
    fn username_lookup_matches_current_euid() {
        let uid = unsafe { libc::geteuid() };
        assert!(username_for_uid(uid).is_some());
        assert!(!current_username().is_empty());
    }

    #[test]
    fn sha256_and_hex_and_url_encode() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(parse_hex_rgb("#80d5c4"), Some((0x80, 0xd5, 0xc4)));
        assert_eq!(parse_hex_rgb("bad"), None);
        assert_eq!(url_encode("hello world/a+b"), "hello%20world%2Fa%2Bb");
    }
}
