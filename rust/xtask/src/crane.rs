//! crane, the tool that makes the images, and the throwaway registry it works through.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::Result;

/// How long the registry has to say which port it listens on.
const START_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs `crane` with `args` and returns what it printed to stdout.
/// Its log, which names every blob it pushes, is shown only when it fails.
pub(crate) fn run(args: &[&str]) -> Result<String> {
    let output = Command::new("crane")
        .args(args)
        .output()
        .map_err(|error| format!("cannot run crane (run through mise): {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "`crane {}` failed with {}:\n{}",
            args.join(" "),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim_end()
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// A registry in a `crane registry serve` process on a free local port, in
/// memory. It is stopped when this value is dropped.
pub(crate) struct Registry {
    process: Child,
    address: String,
}

impl Registry {
    /// Starts the registry and waits until it says which port it got.
    /// What it logs goes to `log`.
    pub(crate) fn start(log: &Path) -> Result<Self> {
        let process = Command::new("crane")
            .args(["registry", "serve", "--address", "127.0.0.1:0"])
            .stdout(Stdio::null())
            .stderr(File::create(log)?)
            .spawn()
            .map_err(|error| format!("cannot run crane (run through mise): {error}"))?;
        // From here on the process is stopped by `Drop`, also on an early return.
        let mut registry = Self {
            process,
            address: String::new(),
        };

        let deadline = Instant::now() + START_TIMEOUT;
        loop {
            if let Some(port) = port_in(&fs::read_to_string(log)?) {
                registry.address = format!("127.0.0.1:{port}");
                return Ok(registry);
            }
            if let Some(status) = registry.process.try_wait()? {
                return Err(
                    format!("the registry exited with {status}, see {}", log.display()).into(),
                );
            }
            if Instant::now() > deadline {
                return Err(format!("the registry did not start, see {}", log.display()).into());
            }
            sleep(Duration::from_millis(50));
        }
    }

    /// `host:port` of the registry.
    pub(crate) fn address(&self) -> &str {
        &self.address
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        // Nothing to do about an error here: the process is gone either way.
        if self.process.kill().is_ok() {
            drop(self.process.wait());
        }
    }
}

/// The port in the line `serving on port 39917` of the registry's log. A line
/// not yet finished does not count: its number may be cut short.
fn port_in(log: &str) -> Option<u16> {
    let (_, after) = log.split_once("serving on port ")?;
    let end = after.find(|c: char| !c.is_ascii_digit())?;
    after.get(..end)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::port_in;

    #[test]
    fn finds_the_port_of_a_finished_line() {
        assert_eq!(
            port_in("2026/12/06 15:43:38 serving on port 39917\n"),
            Some(39917)
        );
    }

    #[test]
    fn ignores_a_line_not_finished_yet() {
        assert_eq!(port_in("2026/12/06 15:43:38 serving on port 399"), None);
    }

    #[test]
    fn finds_nothing_in_an_empty_log() {
        assert_eq!(port_in(""), None);
    }
}
