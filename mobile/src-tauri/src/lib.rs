//! PhoneHive mobile shell: Tauri commands that launch the PhoneHive engine.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobConfig {
    pub host: String,
    pub port: u16,
    pub https: bool,
    pub insecure: bool,
    pub cnf: String,
    pub tftp: String,
    pub tftp_port: u16,
    pub mac: String,
    pub save_cnf: String,
    pub seeds: String,
    pub list_all: bool,
    pub paginate: bool,
    pub page_size: u32,
    pub max_depth: u32,
    pub user: String,
    pub pass: String,
    pub csv: String,
    pub json: String,
    pub timeout: u32,
    pub verbose: bool,
}

#[derive(Clone, Serialize)]
pub struct LineEvent {
    pub line: String,
    pub kind: String,
}

#[derive(Default)]
pub struct JobState {
    child: Arc<Mutex<Option<Child>>>,
    running: Arc<AtomicBool>,
}

fn engine_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("PHONEHIVE_BIN") {
        return Some(std::path::PathBuf::from(p));
    }
    let exe_name = if cfg!(windows) { "phonehive.exe" } else { "phonehive" };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [dir.join(exe_name), dir.join("resources").join(exe_name)] {
                if cand.exists() {
                    return Some(cand);
                }
            }
        }
    }
    if let Ok(res) = app.path().resource_dir() {
        let cand = res.join(exe_name);
        if cand.exists() {
            return Some(cand);
        }
    }
    None
}

fn build_args(cfg: &JobConfig) -> Vec<String> {
    let mut a = Vec::new();
    if !cfg.tftp.is_empty() {
        a.push("--tftp".into());
        a.push(cfg.tftp.clone());
        a.push("--tftp-port".into());
        a.push(cfg.tftp_port.max(1).to_string());
        a.push("--mac".into());
        a.push(cfg.mac.clone());
        if !cfg.save_cnf.is_empty() {
            a.push("--save-cnf".into());
            a.push(cfg.save_cnf.clone());
        }
    } else if !cfg.cnf.is_empty() {
        a.push("--cnf".into());
        a.push(cfg.cnf.clone());
    } else {
        a.push("-h".into());
        a.push(cfg.host.clone());
        a.push("-p".into());
        a.push(cfg.port.max(1).to_string());
    }
    if cfg.https {
        a.push("--https".into());
    }
    if cfg.insecure {
        a.push("--insecure".into());
    }
    if cfg.list_all {
        a.push("--list-all".into());
    } else if !cfg.seeds.is_empty() {
        a.push("-s".into());
        a.push(cfg.seeds.clone());
    }
    if cfg.paginate {
        a.push("--paginate".into());
        a.push("--page-size".into());
        a.push(cfg.page_size.max(1).to_string());
        a.push("--max-depth".into());
        a.push(cfg.max_depth.max(1).to_string());
    }
    if !cfg.user.is_empty() {
        a.push("--user".into());
        a.push(cfg.user.clone());
    }
    if !cfg.pass.is_empty() {
        a.push("--pass".into());
        a.push(cfg.pass.clone());
    }
    if !cfg.csv.is_empty() {
        a.push("-o".into());
        a.push(cfg.csv.clone());
    }
    if !cfg.json.is_empty() {
        a.push("-j".into());
        a.push(cfg.json.clone());
    }
    a.push("-t".into());
    a.push(cfg.timeout.max(1).to_string());
    if cfg.verbose {
        a.push("-v".into());
    }
    a
}

fn spawn_engine(app: &AppHandle, cfg: &JobConfig) -> Result<Child, String> {
    let bin = engine_path(app)
        .ok_or_else(|| "PhoneHive engine binary not found (set PHONEHIVE_BIN or bundle it)".to_string())?;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Command::new(&bin)
        .args(build_args(cfg))
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", bin.display()))
}

fn spawn_reader<R: std::io::Read + Send + 'static>(app: AppHandle, stream: R, kind: &'static str) {
    std::thread::spawn(move || {
        let reader = BufReader::new(stream);
        for line in reader.lines().map_while(Result::ok) {
            let _ = app.emit("job-line", LineEvent { line, kind: kind.to_string() });
        }
    });
}

#[tauri::command]
async fn start_job(app: AppHandle, state: State<'_, JobState>, cfg: JobConfig) -> Result<(), String> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("a job is already running".to_string());
    }
    let mut child = match spawn_engine(&app, &cfg) {
        Ok(c) => c,
        Err(e) => {
            state.running.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let child_slot = state.child.clone();
    if let Ok(mut slot) = child_slot.lock() {
        *slot = Some(child);
    }
    if let Some(out) = stdout {
        spawn_reader(app.clone(), out, "out");
    }
    if let Some(err) = stderr {
        spawn_reader(app.clone(), err, "err");
    }

    let running = state.running.clone();
    let waiter_slot = state.child.clone();
    let app2 = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let mut guard = match waiter_slot.lock() {
            Ok(g) => g,
            Err(_) => break,
        };
        match guard.as_mut() {
            Some(c) => match c.try_wait() {
                Ok(Some(status)) => {
                    *guard = None;
                    running.store(false, Ordering::SeqCst);
                    let msg = if status.success() {
                        String::new()
                    } else {
                        format!("exit code {:?}", status.code())
                    };
                    let _ = app2.emit("job-finished", msg);
                    break;
                }
                Ok(None) => {}
                Err(_) => {
                    *guard = None;
                    running.store(false, Ordering::SeqCst);
                    break;
                }
            },
            None => break,
        }
    });
    Ok(())
}

#[tauri::command]
fn stop_job(state: State<'_, JobState>) -> Result<(), String> {
    if let Ok(mut guard) = state.child.lock() {
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
    }
    Ok(())
}

#[tauri::command]
fn export_log(app: AppHandle, text: String) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("phonehive-log-{}.txt", ts));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .manage(JobState::default())
        .invoke_handler(tauri::generate_handler![start_job, stop_job, export_log])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("phonehive-mobile: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_reflect_options() {
        let cfg = JobConfig {
            host: String::new(),
            port: 80,
            https: false,
            insecure: false,
            cnf: String::new(),
            tftp: "10.0.0.10".into(),
            tftp_port: 69,
            mac: "00:1e:f7:28:9c:8e".into(),
            save_cnf: "sep.xml".into(),
            seeds: "Jo,Al".into(),
            list_all: true,
            paginate: true,
            page_size: 100,
            max_depth: 6,
            user: "u".into(),
            pass: "p".into(),
            csv: "o.csv".into(),
            json: "o.json".into(),
            timeout: 10,
            verbose: true,
        };
        assert_eq!(
            build_args(&cfg).join(" "),
            "--tftp 10.0.0.10 --tftp-port 69 --mac 00:1e:f7:28:9c:8e --save-cnf sep.xml --list-all --paginate --page-size 100 --max-depth 6 --user u --pass p -o o.csv -j o.json -t 10 -v"
        );
    }
}
