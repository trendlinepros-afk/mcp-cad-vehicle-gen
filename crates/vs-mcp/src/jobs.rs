//! Long calls. AI clients give up on a tool that is silent for too long, so
//! the tools run on a thread of their own: a call that isn't done after a
//! short wait answers with a job number, and `get_job` gives its result.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{handle, tools::Server};

type Answer = Result<Value, (i64, String)>;

/// Longest a call keeps the client waiting.
pub const WAIT: Duration = Duration::from_secs(20);

struct Job {
    number: u64,
    tool: String,
    started: Instant,
}

pub struct Desk {
    root: PathBuf,
    /// Answers everything that isn't a tool call.
    front: Server,
    ask: Sender<Value>,
    answers: Receiver<Answer>,
    running: Option<Job>,
    /// The last long job's result, kept so it can be read again.
    done: Option<(u64, Answer)>,
    count: u64,
    wait: Duration,
}

fn worker(root: PathBuf) -> (Sender<Value>, Receiver<Answer>) {
    let (ask, asked) = channel::<Value>();
    let (answer, answers) = channel();
    std::thread::spawn(move || {
        let mut server = Server::new(root);
        for msg in asked {
            let Some(r) = handle(&mut server, &msg) else {
                continue;
            };
            if answer.send(r).is_err() {
                break;
            }
        }
    });
    (ask, answers)
}

fn said(text: String, error: bool) -> Answer {
    Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": error }))
}

impl Desk {
    pub fn new(root: PathBuf) -> Self {
        Self::with_wait(root, WAIT)
    }

    fn with_wait(root: PathBuf, wait: Duration) -> Self {
        let (ask, answers) = worker(root.clone());
        Self {
            front: Server::new(root.clone()),
            root,
            ask,
            answers,
            running: None,
            done: None,
            count: 0,
            wait,
        }
    }

    /// Wait for the running call; `None` when it needs longer.
    fn collect(&mut self, wait: Duration) -> Option<Answer> {
        match self.answers.recv_timeout(wait) {
            Ok(r) => Some(r),
            Err(RecvTimeoutError::Timeout) => None,
            // The tool crashed: start afresh, the project is on disk.
            Err(RecvTimeoutError::Disconnected) => {
                (self.ask, self.answers) = worker(self.root.clone());
                Some(said(
                    "The app hit an internal error in this call. The project is as it was last saved; check it with get_project, then try again or do it another way.".into(),
                    true,
                ))
            }
        }
    }

    fn still(job: &Job) -> String {
        format!(
            "Job {} ({}) is still working, {} s so far. Nothing is wrong: call get_job with {{\"job\": {}}} for its result, again until it is done. Don't call {} a second time.",
            job.number,
            job.tool,
            job.started.elapsed().as_secs(),
            job.number,
            job.tool
        )
    }

    /// Finish the running job if it is done within `wait`.
    fn settle(&mut self, wait: Duration) {
        if self.running.is_some() {
            if let Some(r) = self.collect(wait) {
                let job = self.running.take().map(|j| j.number).unwrap_or(0);
                self.done = Some((job, r));
            }
        }
    }

    /// Wait for whatever still runs (before the process ends).
    pub fn finish(&mut self) {
        while self.running.is_some() {
            self.settle(Duration::from_secs(1));
        }
    }

    pub fn handle(&mut self, msg: &Value) -> Option<Answer> {
        if msg["method"] != "tools/call" || msg.get("id").is_none() {
            return handle(&mut self.front, msg);
        }
        let tool = msg["params"]["name"].as_str().unwrap_or("").to_string();
        self.settle(self.wait);
        if tool == "get_job" {
            let n = msg["params"]["arguments"]["job"].as_u64();
            if let Some(job) = &self.running {
                return Some(said(Self::still(job), false));
            }
            return Some(match &self.done {
                Some((k, r)) if n.is_none() || n == Some(*k) => r.clone(),
                _ => said(
                    "no such job: nothing is running, and only the last job's result is kept"
                        .into(),
                    true,
                ),
            });
        }
        if let Some(job) = &self.running {
            return Some(said(
                format!("Not done: one thing at a time. {}", Self::still(job)),
                true,
            ));
        }
        let started = Instant::now();
        // (A dead worker shows up in `collect`.)
        let _ = self.ask.send(msg.clone());
        if let Some(r) = self.collect(self.wait) {
            return Some(r);
        }
        self.count += 1;
        let job = Job {
            number: self.count,
            tool,
            started,
        };
        let text = Self::still(&job);
        self.running = Some(job);
        Some(said(text, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(d: &mut Desk, name: &str, args: Value) -> (bool, String) {
        let r = d
            .handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": name, "arguments": args } }))
            .unwrap()
            .unwrap();
        (
            r["isError"] != json!(true),
            r["content"][0]["text"].as_str().unwrap_or("").to_string(),
        )
    }

    #[test]
    fn a_slow_call_becomes_a_job_whose_result_can_be_fetched() {
        let root = std::env::temp_dir().join(format!("vs-mcp-jobs-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        // Quick calls answer as always.
        let mut d = Desk::with_wait(root.clone(), Duration::from_secs(20));
        assert!(call(&mut d, "list_projects", json!({}))
            .1
            .starts_with("Projects in"));
        assert!(!call(&mut d, "get_job", json!({ "job": 1 })).0);
        // No patience at all: everything is a job.
        d.wait = Duration::ZERO;
        let (ok, t) = call(&mut d, "list_projects", json!({}));
        assert!(ok, "{t}");
        if d.running.is_some() {
            assert!(t.contains("Job 1") && t.contains("get_job"), "{t}");
            d.finish();
            let (_, t) = call(&mut d, "get_job", json!({ "job": 1 }));
            assert!(t.starts_with("Projects in"), "{t}");
            assert!(!call(&mut d, "get_job", json!({ "job": 7 })).0);
        }
        // The next call works as usual.
        d.wait = Duration::from_secs(20);
        assert!(call(&mut d, "list_projects", json!({})).0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
