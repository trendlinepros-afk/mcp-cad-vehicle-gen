//! Client for the `vs-worker` geometry process, shared by the app and the
//! MCP server.
//!
//! Builds go to the worker (OpenCascade) when it is installed beside the app.
//! If it is missing, crashes, or takes longer than [`TIMEOUT`], the app kills
//! it, builds with the in-process preview kernel instead, and starts a fresh
//! worker on the next request.

pub mod project;

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use serde::Deserialize;
use serde_json::value::RawValue;
use vs_kernel::preview::PreviewKernel;
use vs_parts::Machine;

pub const TIMEOUT: Duration = Duration::from_secs(60);

struct Running {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    kernel: String,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Worker {
    exe: Option<PathBuf>,
    /// Folder holding the OpenCascade DLLs (installed as app resources);
    /// put on the worker's PATH so Windows finds them.
    dll_dir: Option<PathBuf>,
    running: Option<Running>,
    next_id: u64,
    /// Why the last worker attempt failed, shown in the UI.
    pub last_problem: Option<String>,
}

/// A built scene, as JSON ready for the viewport.
#[derive(Debug)]
pub struct Built {
    pub scene_json: String,
    pub kernel: String,
}

#[derive(Deserialize)]
struct Reply<'a> {
    id: Option<u64>,
    #[serde(borrow)]
    scene: Option<&'a RawValue>,
    kernel: Option<String>,
    error: Option<String>,
}

fn worker_exe() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "vs-worker.exe"
    } else {
        "vs-worker"
    };
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join(name);
    candidate.is_file().then_some(candidate)
}

/// Where the OpenCascade DLLs are installed when nobody says otherwise:
/// the `occt` folder beside the executable (the app's resource folder).
pub fn default_dll_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("occt"))
}

impl Default for Worker {
    fn default() -> Self {
        Self::new(default_dll_dir())
    }
}

impl Worker {
    pub fn new(dll_dir: Option<PathBuf>) -> Self {
        Self {
            exe: worker_exe(),
            dll_dir: dll_dir.filter(|d| d.is_dir()),
            running: None,
            next_id: 0,
            last_problem: None,
        }
    }

    fn spawn(&mut self) -> Result<&mut Running, String> {
        if self.running.is_none() {
            let exe = self
                .exe
                .as_ref()
                .ok_or("geometry worker is not installed")?;
            let mut cmd = Command::new(exe);
            if let Some(dir) = &self.dll_dir {
                let mut paths = vec![dir.clone()];
                paths.extend(std::env::split_paths(
                    &std::env::var_os("PATH").unwrap_or_default(),
                ));
                if let Ok(joined) = std::env::join_paths(paths) {
                    cmd.env("PATH", joined);
                }
            }
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut child = cmd
                .spawn()
                .map_err(|e| format!("couldn't start worker: {e}"))?;
            let stdin = child.stdin.take().ok_or("worker has no stdin")?;
            let stdout = child.stdout.take().ok_or("worker has no stdout")?;
            let (tx, lines) = mpsc::channel();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
            let mut running = Running {
                child,
                stdin,
                lines,
                kernel: String::new(),
            };
            // Handshake: also proves the OCCT DLLs load.
            let line =
                Self::roundtrip(&mut running, 0, r#""op":"hello""#, Duration::from_secs(20))?;
            let reply: Reply = serde_json::from_str(&line).map_err(|e| e.to_string())?;
            running.kernel = reply.kernel.unwrap_or_else(|| "opencascade".into());
            self.running = Some(running);
        }
        Ok(self.running.as_mut().unwrap())
    }

    fn roundtrip(
        r: &mut Running,
        id: u64,
        body: &str,
        timeout: Duration,
    ) -> Result<String, String> {
        writeln!(r.stdin, r#"{{"id":{id},{body}}}"#)
            .and_then(|_| r.stdin.flush())
            .map_err(|e| format!("worker stopped: {e}"))?;
        loop {
            let line = r.lines.recv_timeout(timeout).map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => {
                    format!("worker timed out after {}s", timeout.as_secs())
                }
                mpsc::RecvTimeoutError::Disconnected => "worker crashed".to_string(),
            })?;
            // Skip stale replies from an earlier, abandoned request.
            if serde_json::from_str::<Reply>(&line).is_ok_and(|r| r.id == Some(id)) {
                return Ok(line);
            }
        }
    }

    fn build_in_worker(&mut self, machine: &Machine) -> Result<Built, String> {
        self.next_id += 1;
        let id = self.next_id;
        let body = format!(
            r#""op":"build","machine":{}"#,
            serde_json::to_string(machine).map_err(|e| e.to_string())?
        );
        let running = self.spawn()?;
        let line = Self::roundtrip(running, id, &body, TIMEOUT)?;
        let reply: Reply = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if let Some(e) = reply.error {
            // A modelling error (bad parameters): not a worker failure.
            return Err(format!("model: {e}"));
        }
        let scene = reply.scene.ok_or("worker reply had no scene")?;
        Ok(Built {
            scene_json: scene.get().to_owned(),
            kernel: running.kernel.clone(),
        })
    }

    /// Build on OpenCascade if possible, otherwise on the preview kernel.
    pub fn build(&mut self, machine: &Machine) -> Result<Built, String> {
        if self.exe.is_some() {
            match self.build_in_worker(machine) {
                Ok(b) => {
                    self.last_problem = None;
                    return Ok(b);
                }
                Err(e) if e.starts_with("model: ") => return Err(e["model: ".len()..].to_owned()),
                Err(e) => {
                    // Kill it; a fresh worker starts on the next request.
                    self.running = None;
                    self.last_problem = Some(e);
                }
            }
        }
        let scene = machine
            .build(&mut PreviewKernel::new())
            .map_err(|e| e.to_string())?;
        Ok(Built {
            scene_json: serde_json::to_string(&scene).map_err(|e| e.to_string())?,
            kernel: "preview".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_preview_without_a_worker() {
        let mut w = Worker {
            exe: None,
            dll_dir: None,
            running: None,
            next_id: 0,
            last_problem: None,
        };
        let built = w
            .build(&Machine::Excavator {
                params: Default::default(),
            })
            .unwrap();
        assert_eq!(built.kernel, "preview");
        assert!(built.scene_json.starts_with('{'));
    }

    #[test]
    fn a_broken_worker_falls_back_and_reports_why() {
        // Any program that isn't the worker fails the handshake.
        let not_a_worker = if cfg!(windows) {
            "cmd.exe"
        } else {
            "/bin/false"
        };
        let mut w = Worker {
            exe: Some(PathBuf::from(not_a_worker)),
            dll_dir: None,
            running: None,
            next_id: 0,
            last_problem: None,
        };
        let built = w
            .build(&Machine::Excavator {
                params: Default::default(),
            })
            .unwrap();
        assert_eq!(built.kernel, "preview");
        assert!(w.last_problem.is_some());
    }

    #[test]
    fn modelling_errors_are_reported_not_hidden() {
        let mut w = Worker::new(None);
        w.exe = None;
        let bad = excavator_params_with_boom(99.0);
        assert!(w.build(&bad).unwrap_err().contains("boom_length"));
    }

    fn excavator_params_with_boom(len: f64) -> Machine {
        Machine::Excavator {
            params: vs_parts::excavator::Params {
                boom_length: len,
                ..Default::default()
            },
        }
    }
}
