use super::Result;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const UNAVAILABLE: &str = "Clipboard unavailable. Use [u] for manual backup.";

fn helper(sensitive: bool) -> Result<Command> {
    #[cfg(not(target_os = "linux"))]
    let _ = sensitive;
    #[cfg(target_os = "macos")]
    return Ok(Command::new("/usr/bin/pbcopy"));

    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let mut cmd = Command::new("/usr/bin/wl-copy");
            if sensitive {
                cmd.args(["--sensitive", "--paste-once"]);
            }
            cmd.args(["--type", "text/plain;charset=utf-8"]);
            return Ok(cmd);
        }
        if std::env::var_os("DISPLAY").is_some() {
            let mut cmd = Command::new("/usr/bin/xclip");
            cmd.args(["-selection", "clipboard"]);
            if sensitive {
                cmd.args(["-loops", "1"]);
            }
            return Ok(cmd);
        }
    }
    #[cfg(not(target_os = "macos"))]
    Err(UNAVAILABLE)
}

// Never pass words through a shell, command arguments or the terminal escape stream.
pub(super) fn copy(phrase: &bip39::Mnemonic) -> Result<()> {
    send(helper(true)?, |out| write_words(out, phrase))
}

pub(super) fn copy_address(address: &str) -> Result<()> {
    helper(false)
        .and_then(|command| send(command, |mut out| out.write_all(address.as_bytes())))
        .map_err(|_| "Clipboard unavailable. Copy the address manually.")
}

fn send(
    mut command: Command,
    write: impl FnOnce(std::process::ChildStdin) -> std::io::Result<()>,
) -> Result<()> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UNAVAILABLE)?;
    let sent = write(child.stdin.take().ok_or(UNAVAILABLE)?);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() && sent.is_ok() => return Ok(()),
            Ok(Some(_)) => return Err(UNAVAILABLE),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(UNAVAILABLE);
            }
        }
    }
}

fn write_words(mut output: impl Write, phrase: &bip39::Mnemonic) -> std::io::Result<()> {
    write!(output, "{phrase}")?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_payload_has_only_ordered_words() {
        for length in [16, 20, 24, 28, 32] {
            let phrase = bip39::Mnemonic::from_entropy(&[0; 32][..length]).unwrap();
            let mut bytes = zeroize::Zeroizing::new(Vec::new());
            write_words(&mut *bytes, &phrase).unwrap();
            let text = std::str::from_utf8(&bytes).unwrap();
            assert!(text.split(' ').eq(phrase.words()));
            assert!(write_words(&mut [0u8; 1][..], &phrase).is_err());
        }
    }
}
