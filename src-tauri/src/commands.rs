use crate::export::export_sessions_to_csv;
use crate::session::{Session, SessionManager, SessionStatus};
use anyhow::Result;
use log::{error, info};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, State};

#[derive(Debug, Serialize, Deserialize)]
pub struct SessionDto {
    pub id: Option<i64>,
    pub app_name: String,
    pub start_time: String,
    pub end_time: Option<String>,
    pub duration_secs: Option<i64>,
    pub status: String,
}

impl From<Session> for SessionDto {
    fn from(session: Session) -> Self {
        Self {
            id: session.id,
            app_name: session.app_name,
            start_time: session.start_time.to_rfc3339(),
            end_time: session.end_time.map(|t| t.to_rfc3339()),
            duration_secs: session.duration_secs,
            status: match session.status {
                SessionStatus::Running => "running".to_string(),
                SessionStatus::Completed => "completed".to_string(),
            },
        }
    }
}

#[tauri::command]
pub fn get_sessions(
    session_manager: State<'_, Mutex<SessionManager>>,
) -> Result<Vec<SessionDto>, String> {
    let manager = session_manager
        .lock()
        .map_err(|e| {
            error!("get_sessions: failed to lock session manager: {}", e);
            e.to_string()
        })?;
    let sessions = manager.get_all_sessions().map_err(|e| {
        error!("get_sessions: failed to get sessions: {}", e);
        e.to_string()
    })?;
    Ok(sessions.into_iter().map(SessionDto::from).collect())
}

#[tauri::command]
pub fn get_tracking_status(
    session_manager: State<'_, Mutex<SessionManager>>,
) -> Result<bool, String> {
    let manager = session_manager.lock().map_err(|e| {
        error!("get_tracking_status: failed to lock session manager: {}", e);
        e.to_string()
    })?;
    Ok(manager.is_tracking())
}

#[tauri::command]
pub fn pause_tracking(session_manager: State<'_, Mutex<SessionManager>>) -> Result<(), String> {
    info!("pause_tracking: command invoked");
    let manager = session_manager.lock().map_err(|e| {
        error!("pause_tracking: failed to lock session manager: {}", e);
        e.to_string()
    })?;
    manager.pause_tracking().map_err(|e| {
        error!("pause_tracking: failed to pause: {}", e);
        e.to_string()
    })?;
    Ok(())
}

#[tauri::command]
pub fn resume_tracking(session_manager: State<'_, Mutex<SessionManager>>) -> Result<(), String> {
    info!("resume_tracking: command invoked");
    let manager = session_manager.lock().map_err(|e| {
        error!("resume_tracking: failed to lock session manager: {}", e);
        e.to_string()
    })?;
    manager.resume_tracking().map_err(|e| {
        error!("resume_tracking: failed to resume: {}", e);
        e.to_string()
    })?;
    Ok(())
}

#[tauri::command]
pub async fn export_csv(
    app: AppHandle,
    session_manager: State<'_, Mutex<SessionManager>>,
) -> Result<(), String> {
    use std::sync::{Arc, Mutex};
    use tauri_plugin_dialog::{DialogExt, FilePath};

    info!("export_csv: command invoked");
    let manager = session_manager.lock().map_err(|e| {
        error!("export_csv: failed to lock session manager: {}", e);
        e.to_string()
    })?;
    let sessions = manager.get_all_sessions().map_err(|e| {
        error!("export_csv: failed to get sessions: {}", e);
        e.to_string()
    })?;
    drop(manager);

    // Use a shared state to capture the path from the callback
    let path_result: Arc<Mutex<Option<FilePath>>> = Arc::new(Mutex::new(None));
    let path_result_clone = path_result.clone();

    app.dialog()
        .file()
        .set_file_name("webcam-sessions.csv")
        .add_filter("CSV", &["csv"])
        .save_file(move |path_buf| {
            *path_result_clone.lock().unwrap() = path_buf;
        });

    // Wait a bit for the dialog to complete (this is a workaround for the async nature)
    std::thread::sleep(std::time::Duration::from_millis(100));

    let file_path = path_result.lock().unwrap().take().ok_or_else(|| {
        info!("export_csv: user cancelled save dialog or no path selected");
        "User cancelled save dialog or no file path selected".to_string()
    })?;

    let path_str = file_path.as_path().and_then(|p| p.to_str()).ok_or_else(|| {
        error!("export_csv: invalid file path");
        "Invalid file path".to_string()
    })?;
    export_sessions_to_csv(&sessions, path_str).map_err(|e| {
        error!("export_csv: failed to write CSV: {}", e);
        e.to_string()
    })?;
    info!("export_csv: exported {} sessions to {}", sessions.len(), path_str);

    Ok(())
}

#[tauri::command]
pub fn check_consent() -> Result<bool, String> {
    // Check if user has previously consented
    // For now, we'll use a simple file-based approach
    let consent_file = dirs::home_dir()
        .ok_or_else(|| "Could not find home directory".to_string())?
        .join(".webcam-tracker-consent");

    Ok(consent_file.exists())
}

#[tauri::command]
pub fn grant_consent(session_manager: State<'_, Mutex<SessionManager>>) -> Result<(), String> {
    info!("grant_consent: command invoked");
    let consent_file = dirs::home_dir()
        .ok_or_else(|| {
            error!("grant_consent: could not find home directory");
            "Could not find home directory".to_string()
        })?
        .join(".webcam-tracker-consent");

    std::fs::write(&consent_file, "1").map_err(|e| {
        error!("grant_consent: failed to write consent file: {}", e);
        e.to_string()
    })?;

    // Start tracking when consent is granted
    let manager = session_manager.lock().map_err(|e| {
        error!("grant_consent: failed to lock session manager: {}", e);
        e.to_string()
    })?;
    manager.resume_tracking().map_err(|e| {
        error!("grant_consent: failed to resume tracking: {}", e);
        e.to_string()
    })?;
    info!("grant_consent: consent saved, tracking resumed");

    Ok(())
}

#[tauri::command]
pub fn check_log_access() -> Result<bool, String> {
    // Verify we can read from the cameracapture subsystem (requires Full Disk Access)
    use std::process::Command;

    let output = Command::new("log")
        .args([
            "show",
            "--last",
            "10s",
            "--predicate",
            r#"subsystem == "com.apple.cameracapture""#,
            "--info",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();

    match output {
        Ok(result) => {
            let ok = result.status.success();
            if !ok {
                info!("check_log_access: log command failed (Full Disk Access may be missing)");
            }
            Ok(ok)
        }
        Err(e) => {
            error!("check_log_access: failed to run log command: {}", e);
            Ok(false)
        }
    }
}

#[tauri::command]
pub fn get_app_icon(app_name: String) -> Result<Option<String>, String> {
    match crate::icons::get_icon_data_url(&app_name) {
        Ok(data_url) => Ok(Some(data_url)),
        Err(e) => {
            info!("get_app_icon: no icon for app '{}': {}", app_name, e);
            Ok(None)
        }
    }
}

#[tauri::command]
pub fn open_camera_settings() -> Result<(), String> {
    use std::process::Command;

    info!("open_camera_settings: command invoked");
    // Opens macOS System Settings → Privacy & Security → Camera
    Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Camera")
        .spawn()
        .map_err(|e| {
            error!("open_camera_settings: failed to spawn open: {}", e);
            format!("Failed to open camera settings: {}", e)
        })?;

    Ok(())
}
