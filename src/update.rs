//! Fuseau's releases on GitHub, and whether a newer release is out.
//!
//! The check is the only thing Fuseau asks of the network. It sends one
//! request for the address of the latest release, which GitHub answers with
//! a redirect to that release's tag, and reads the version out of the tag.
//! The system's own `curl` carries it, so no network code is built in; where
//! there is none, or no network, nothing is reported.
//!
//! Nothing that comes back is shown or opened except three numbers: the
//! links always lead to the addresses below.

use std::process::{Command, Stdio};

/// Every release, with its notes and packages.
pub const RELEASES: &str = "https://github.com/dxcharles/fuseau/releases";
/// GitHub sends this on to the newest release that isn't a prerelease.
pub const LATEST: &str = "https://github.com/dxcharles/fuseau/releases/latest";
const TAG: &str = "https://github.com/dxcharles/fuseau/releases/tag/v";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// The version this program was built as.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self(0, 0, 0))
    }

    /// The patch release after this one.
    #[cfg(test)]
    pub fn next(self) -> Self {
        Self(self.0, self.1, self.2 + 1)
    }

    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| {
            // `u32::from_str` alone would let a sign through.
            (part.len() <= 9 && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse().ok())
                .flatten()
        });
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What asking GitHub for the latest release came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// A release newer than this program is out.
    Newer(Version),
    /// This program is the latest release, or ahead of it.
    Current,
    /// No curl, no network, or an answer that names no release.
    Silent,
}

/// Ask whether a newer release is out. Waits for the network, up to a
/// quarter of a minute: call it off the main thread.
pub fn ask() -> Answer {
    answer(latest())
}

fn answer(latest: Option<Version>) -> Answer {
    match latest {
        Some(latest) if latest > Version::current() => Answer::Newer(latest),
        Some(_) => Answer::Current,
        None => Answer::Silent,
    }
}

fn latest() -> Option<Version> {
    let mut curl = Command::new(curl());
    curl.args([
        "--silent",
        "--head",
        "--max-time",
        "15",
        "--proto",
        "=https",
    ])
    .arg(LATEST)
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up beside the watches.
        curl.creation_flags(0x0800_0000);
    }
    let headers = curl.output().ok()?.stdout;
    released(&String::from_utf8_lossy(&headers))
}

/// Windows ships curl in its system folder. Name it in full: a bare name
/// would be looked for beside Fuseau and along the search path first.
#[cfg(windows)]
fn curl() -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::path::Path::new(&root)
        .join("System32")
        .join("curl.exe")
}

#[cfg(target_os = "macos")]
fn curl() -> &'static str {
    "/usr/bin/curl"
}

#[cfg(not(any(windows, target_os = "macos")))]
fn curl() -> &'static str {
    "curl"
}

/// The version in the redirect among a response's headers.
fn released(headers: &str) -> Option<Version> {
    headers.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("location")
            .then(|| Version::parse(value.trim().strip_prefix(TAG)?))
            .flatten()
    })
}

/// Show one of the pages above in the user's browser.
pub fn open(url: &'static str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (verb, url) = (wide("open"), wide(url));
        // SAFETY: both strings end in a zero and outlive the call.
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        // Reap it on a thread of its own: xdg-open can stay until the
        // browser has gone.
        if let Ok(mut child) = Command::new(opener)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            std::thread::spawn(move || child.wait());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(Version::parse("0.1.52"), Some(Version(0, 1, 52)));
        assert!(Version(0, 1, 100) > Version(0, 1, 52));
        assert!(Version(0, 2, 0) > Version(0, 1, 99));
        assert!(Version(1, 0, 0) > Version(0, 9, 9));
        assert_eq!(Version(0, 1, 52).to_string(), "0.1.52");
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "1.2.+3", "1.2.3-rc1", "1..3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert_ne!(Version::current(), Version(0, 0, 0));
    }

    /// Needs the network and the system's curl.
    #[test]
    #[ignore]
    fn github_names_the_latest_release() {
        let latest = latest().expect("no answer from GitHub");
        assert!(latest >= Version(0, 1, 52), "{latest}");
        assert_eq!(
            matches!(ask(), Answer::Newer(_)),
            latest > Version::current()
        );
    }

    #[test]
    fn only_a_later_release_is_newer() {
        let ours = Version::current();
        assert_eq!(answer(Some(ours.next())), Answer::Newer(ours.next()));
        assert_eq!(answer(Some(ours)), Answer::Current);
        assert_eq!(answer(Some(Version(0, 0, 1))), Answer::Current);
        assert_eq!(answer(None), Answer::Silent);
    }

    #[test]
    fn the_release_is_read_from_the_redirect() {
        let headers = "HTTP/1.1 302 Found\r\nServer: github.com\r\n\
            Location: https://github.com/dxcharles/fuseau/releases/tag/v0.1.60\r\n\r\n";
        assert_eq!(released(headers), Some(Version(0, 1, 60)));
        // HTTP/2 writes header names in lower case.
        assert_eq!(
            released(
                "HTTP/2 302\r\nlocation: https://github.com/dxcharles/fuseau/releases/tag/v2.0.0\r\n"
            ),
            Some(Version(2, 0, 0))
        );
        // No release yet, another site's answer, or none at all.
        for other in [
            "HTTP/2 302\r\nlocation: https://github.com/dxcharles/fuseau/releases\r\n",
            "HTTP/2 302\r\nlocation: https://example.com/releases/tag/v9.9.9\r\n",
            "HTTP/2 302\r\nlocation: https://github.com/dxcharles/fuseau/releases/tag/v9.9.9/x\r\n",
            "HTTP/2 200\r\ncontent-type: text/html\r\n",
            "",
        ] {
            assert_eq!(released(other), None, "{other}");
        }
    }
}
