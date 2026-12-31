// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Pool di worker con due corsie separate (`check` e `build`), worker di riserva pre-riscaldato
//! per la corsia `build`, annullamento immediato, timeout e riavvio automatico dopo crash.

use serde_json::{Value, json};
use sloth_protocol::{WorkerRequest, WorkerResponse};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Singolo processo worker JSON-RPC su stdio.
pub struct WorkerProcess {
    child: Arc<Mutex<Child>>,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl WorkerProcess {
    pub fn spawn(exe: &PathBuf, args: &[&str]) -> Result<Self, String> {
        let mut child = Command::new(exe)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot spawn worker `{}`: {e}", exe.display()))?;
        let stdin = child.stdin.take().ok_or("worker stdin unavailable")?;
        let stdout = BufReader::new(child.stdout.take().ok_or("worker stdout unavailable")?);
        Ok(Self {
            child: Arc::new(Mutex::new(child)),
            stdin,
            stdout,
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.lock().map(|c| c.id()).unwrap_or(0)
    }

    pub fn kill(&mut self) {
        kill_child(&self.child);
    }

    pub fn call(&mut self, req: &WorkerRequest) -> Result<Value, String> {
        let line = serde_json::to_string(req).map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}").map_err(|e| format!("worker write failed: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("worker flush failed: {e}"))?;

        let mut resp_line = String::new();
        let n = self
            .stdout
            .read_line(&mut resp_line)
            .map_err(|e| format!("worker read failed: {e}"))?;
        if n == 0 {
            return Err("engine worker exited unexpectedly".into());
        }
        let resp: WorkerResponse =
            serde_json::from_str(&resp_line).map_err(|e| format!("invalid worker JSON: {e}"))?;
        if let Some(err) = resp.error {
            return Err(err.message);
        }
        Ok(resp.result.unwrap_or(Value::Null))
    }
}

fn kill_child(child: &Mutex<Child>) {
    if let Ok(mut c) = child.lock() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Pool con corsia `check` leggera e corsia `build` con worker attivo + riserva calda.
pub struct WorkerPool {
    exe: PathBuf,
    args: Vec<String>,
    next_id: AtomicU64,
    check_worker: Mutex<Option<WorkerProcess>>,
    build_active: Mutex<Option<WorkerProcess>>,
    build_standby: Mutex<Option<WorkerProcess>>,
    /// Handle of the worker running a build, so it can be killed while `build_active` is locked.
    running: Mutex<Option<Arc<Mutex<Child>>>>,
}

impl WorkerPool {
    pub fn new(exe: PathBuf, args: Vec<String>) -> Arc<Self> {
        Arc::new(Self {
            exe,
            args,
            next_id: AtomicU64::new(1),
            check_worker: Mutex::new(None),
            build_active: Mutex::new(None),
            build_standby: Mutex::new(None),
            running: Mutex::new(None),
        })
    }

    fn spawn_one(&self) -> Result<WorkerProcess, String> {
        let refs: Vec<&str> = self.args.iter().map(String::as_str).collect();
        WorkerProcess::spawn(&self.exe, &refs)
    }

    fn next_req(&self, method: &str, params: Value) -> WorkerRequest {
        WorkerRequest {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            method: method.to_string(),
            params,
        }
    }

    /// Avvia e riscalda il worker di riserva in background (non blocca il chiamante).
    pub fn warm_standby_async(self: &Arc<Self>) {
        let pool = Arc::clone(self);
        std::thread::spawn(move || {
            let mut slot = match pool.build_standby.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if slot.is_some() {
                return;
            }
            if let Ok(mut w) = pool.spawn_one() {
                let req = pool.next_req("warmup", json!({}));
                let _ = w.call(&req);
                *slot = Some(w);
            }
        });
    }

    /// Esegue una richiesta leggera sulla corsia `check` (non blocca mai la corsia `build`).
    pub fn call_check(&self, method: &str, params: Value) -> Result<Value, String> {
        let req = self.next_req(method, params);
        let mut guard = self
            .check_worker
            .lock()
            .map_err(|_| "check worker mutex poisoned")?;
        if guard.is_none() {
            *guard = Some(self.spawn_one()?);
        }
        let res = guard.as_mut().ok_or("check worker missing")?.call(&req);
        if res.is_err() {
            *guard = None;
        }
        res
    }

    /// Esegue una richiesta pesante sulla corsia `build` con timeout e recupero automatico.
    pub fn call_build(
        self: &Arc<Self>,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, String> {
        let req = self.next_req(method, params);
        let mut guard = self
            .build_active
            .lock()
            .map_err(|_| "build worker mutex poisoned")?;
        if guard.is_none() {
            // Promuovi la riserva calda se disponibile.
            let promoted = self.build_standby.lock().ok().and_then(|mut s| s.take());
            *guard = Some(match promoted {
                Some(w) => w,
                None => self.spawn_one()?,
            });
            self.warm_standby_async();
        }
        let mut worker = guard.take().ok_or("build worker missing")?;
        let child = Arc::clone(&worker.child);
        if let Ok(mut running) = self.running.lock() {
            *running = Some(Arc::clone(&child));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = worker.call(&req);
            let _ = tx.send((worker, res));
        });

        let outcome = rx.recv_timeout(timeout);
        if let Ok(mut running) = self.running.lock() {
            *running = None;
        }

        match outcome {
            Ok((worker, Ok(val))) => {
                *guard = Some(worker);
                Ok(val)
            }
            Ok((_dead, Err(e))) => Err(e),
            Err(_) => {
                kill_child(&child);
                // Timeout: non rimettiamo il worker scaduto; ne verrà promosso/avviato uno nuovo.
                Err(format!("build timed out after {} ms", timeout.as_millis()))
            }
        }
    }

    /// Annulla la build corrente terminando il worker attivo e promuovendo la riserva calda.
    pub fn cancel_build(self: &Arc<Self>) {
        if let Some(child) = self.running.lock().ok().and_then(|mut r| r.take()) {
            kill_child(&child);
        }
        if let Ok(mut active) = self.build_active.try_lock()
            && let Some(mut w) = active.take()
        {
            w.kill();
        }
        self.warm_standby_async();
    }

    /// PID del worker build attivo (solo diagnostica e test di crash recovery).
    pub fn active_build_pid(&self) -> Option<u32> {
        self.build_active
            .try_lock()
            .ok()
            .and_then(|g| g.as_ref().map(WorkerProcess::pid))
    }
}
