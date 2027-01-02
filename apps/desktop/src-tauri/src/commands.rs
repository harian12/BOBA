use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use crate::antigravity_acp::{self, AntigravityAcpManager};
use crate::crypto::CryptoEngine;
use crate::dbms::DbmsManager;
use crate::ssh_session::{RemoteFileItem, SshManager};
use crate::sync::{AuthResponse, SyncService, VaultGetResponse, VaultPutRequest};
use crate::vault::VaultData;

pub struct AppState {
    pub current_key: Arc<Mutex<Option<[u8; 32]>>>,
    pub current_password: Arc<Mutex<Option<String>>>,
    pub current_salt: Arc<Mutex<Option<String>>>,
    pub current_vault: Arc<Mutex<VaultData>>,
    pub sync_service: SyncService,
    pub ssh_manager: Arc<SshManager>,
    pub dbms_manager: Arc<DbmsManager>,
    pub antigravity_acp: Arc<AntigravityAcpManager>,
}

#[tauri::command]
pub fn ai_set_provider_secret(provider_id: String, secret: String) -> Result<(), String> {
    if provider_id.trim().is_empty() {
        return Err("Provider id kosong.".to_string());
    }
    keyring::Entry::new("BOBA AI Provider", &provider_id)
        .map_err(|e| e.to_string())?
        .set_password(&secret)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ai_get_provider_secret(provider_id: String) -> Result<Option<String>, String> {
    if provider_id.trim().is_empty() {
        return Err("Provider id kosong.".to_string());
    }
    let entry = keyring::Entry::new("BOBA AI Provider", &provider_id).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn ai_delete_provider_secret(provider_id: String) -> Result<(), String> {
    if provider_id.trim().is_empty() {
        return Err("Provider id kosong.".to_string());
    }
    let entry = keyring::Entry::new("BOBA AI Provider", &provider_id).map_err(|e| e.to_string())?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

// --- Webhook Alerting Commands (OS Keyring + reqwest relay, Plan 08) ---

const WEBHOOK_KEYRING_SERVICE: &str = "BOBA Webhook";

fn validate_webhook_channel_id(channel_id: &str) -> Result<String, String> {
    let trimmed = channel_id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 80
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("Channel ID webhook tidak valid.".to_string());
    }
    Ok(trimmed.to_string())
}

fn validate_telegram_chat_id(chat_id: &str) -> Result<String, String> {
    let trimmed = chat_id.trim();
    let digits = trimmed.strip_prefix('-').unwrap_or(trimmed);
    if digits.len() < 5 || digits.len() > 20 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err("Telegram Chat ID harus berupa angka (5-20 digit, opsional diawali '-').".to_string());
    }
    Ok(trimmed.to_string())
}

fn sanitize_webhook_error(msg: &str, secret: &str) -> String {
    if secret.is_empty() {
        return msg.to_string();
    }
    msg.replace(secret, "***")
}

#[tauri::command]
pub fn webhook_set_secret(channel_id: String, secret: String) -> Result<(), String> {
    let id = validate_webhook_channel_id(&channel_id)?;
    let val = secret.trim();
    if val.is_empty() {
        return Err("Secret / URL webhook kosong.".to_string());
    }
    if val.contains('\r') || val.contains('\n') || val.contains('\0') {
        return Err("Secret / URL webhook mengandung karakter kontrol tidak valid.".to_string());
    }
    keyring::Entry::new(WEBHOOK_KEYRING_SERVICE, &id)
        .map_err(|e| e.to_string())?
        .set_password(val)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn webhook_get_secret(channel_id: String) -> Result<Option<String>, String> {
    let id = validate_webhook_channel_id(&channel_id)?;
    let entry = keyring::Entry::new(WEBHOOK_KEYRING_SERVICE, &id).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn webhook_has_secret(channel_id: String) -> Result<bool, String> {
    Ok(webhook_get_secret(channel_id)?.is_some())
}

#[tauri::command]
pub fn webhook_delete_secret(channel_id: String) -> Result<(), String> {
    let id = validate_webhook_channel_id(&channel_id)?;
    let entry = keyring::Entry::new(WEBHOOK_KEYRING_SERVICE, &id).map_err(|e| e.to_string())?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub async fn webhook_send_alert(
    channel_id: String,
    kind: String,
    telegram_chat_id: Option<String>,
    payload_json: String,
) -> Result<String, String> {
    let id = validate_webhook_channel_id(&channel_id)?;
    let kind_norm = kind.trim().to_lowercase();
    if !matches!(kind_norm.as_str(), "telegram" | "discord" | "slack" | "generic") {
        return Err("Tipe webhook tidak didukung.".to_string());
    }

    let secret = webhook_get_secret(id)?
        .ok_or_else(|| "Secret webhook belum tersimpan di OS Keyring.".to_string())?;
    let secret = secret.trim().to_string();

    let target_url = if kind_norm == "telegram" {
        if secret.chars().any(|c| c.is_whitespace() || c == '/' || c == '?' || c == '#') {
            return Err("Format bot token Telegram tidak valid.".to_string());
        }
        let chat_id = validate_telegram_chat_id(telegram_chat_id.as_deref().unwrap_or(""))?;
        let mut parsed: serde_json::Value = serde_json::from_str(&payload_json)
            .map_err(|e| format!("Payload Telegram tidak valid: {}", e))?;
        if let Some(obj) = parsed.as_object_mut() {
            obj.insert("chat_id".to_string(), serde_json::Value::String(chat_id));
        }
        let body = serde_json::to_string(&parsed).map_err(|e| e.to_string())?;
        let url = format!("https://api.telegram.org/bot{}/sendMessage", secret);
        return send_webhook_http(&url, &body, &secret).await;
    } else {
        let parsed_url = reqwest::Url::parse(&secret)
            .map_err(|_| "URL webhook tidak valid.".to_string())?;
        let scheme = parsed_url.scheme();
        if kind_norm == "generic" {
            if scheme != "https" && scheme != "http" {
                return Err("URL webhook harus menggunakan http:// atau https://.".to_string());
            }
        } else if scheme != "https" {
            return Err(format!("Webhook {} wajib menggunakan https://.", kind_norm));
        }
        secret.clone()
    };

    send_webhook_http(&target_url, &payload_json, &secret).await
}

async fn send_webhook_http(url: &str, body_json: &str, secret_to_redact: &str) -> Result<String, String> {
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.stop();
        }
        let next_scheme = attempt.url().scheme();
        if next_scheme != "https" && next_scheme != "http" {
            return attempt.stop();
        }
        if let Some(prev) = attempt.previous().last() {
            if prev.scheme() == "https" && next_scheme == "http" {
                return attempt.stop();
            }
        }
        attempt.follow()
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(redirect_policy)
        .build()
        .map_err(|e| sanitize_webhook_error(&e.to_string(), secret_to_redact))?;

    let mut resp = client
        .post(url)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("User-Agent", "BOBA-Desktop-Alert/1.0")
        .body(body_json.to_string())
        .send()
        .await
        .map_err(|e| format!("Gagal mengirim webhook: {}", sanitize_webhook_error(&e.to_string(), secret_to_redact)))?;

    let status = resp.status();
    if status.is_success() {
        return Ok(format!("HTTP {}", status.as_u16()));
    }

    let mut err_bytes = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        if err_bytes.len() >= 4096 {
            break;
        }
        let rem = 4096 - err_bytes.len();
        err_bytes.extend_from_slice(&chunk[..chunk.len().min(rem)]);
    }
    let err_body = sanitize_webhook_error(&String::from_utf8_lossy(&err_bytes), secret_to_redact);
    let trimmed = err_body.trim();
    if trimmed.is_empty() {
        Err(format!("Webhook menolak dengan HTTP {}", status.as_u16()))
    } else {
        Err(format!("Webhook HTTP {}: {}", status.as_u16(), trimmed))
    }
}

// --- E2EE Local Vault & Auth Commands ---

fn local_vault_file_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {}", e))?
        .join("vault");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create vault dir {}: {}", dir.display(), e))?;
    Ok(dir.join("local_vault.enc"))
}

fn write_atomic_file(path: &std::path::Path, content: &str) -> Result<(), String> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    {
        let mut file = std::fs::File::create(&tmp)
            .map_err(|e| format!("Failed to create {}: {}", tmp.display(), e))?;
        file.write_all(content.as_bytes())
            .map_err(|e| format!("Failed to write {}: {}", tmp.display(), e))?;
        file.sync_all()
            .map_err(|e| format!("Failed to flush {}: {}", tmp.display(), e))?;
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("Failed to replace {}: {}", path.display(), e))?;
    Ok(())
}

#[tauri::command]
pub async fn init_or_unlock_vault(
    state: State<'_, AppState>,
    master_password: String,
    user_salt: String,
) -> Result<bool, String> {
    let pwd_clone = master_password.clone();
    let salt_clone = user_salt.clone();
    let key = tokio::task::spawn_blocking(move || CryptoEngine::derive_master_key(&pwd_clone, &salt_clone))
        .await
        .map_err(|e| format!("Task error: {}", e))??;
    *state.current_key.lock() = Some(key);
    *state.current_password.lock() = Some(master_password);
    *state.current_salt.lock() = Some(user_salt);
    Ok(true)
}

#[tauri::command]
pub async fn change_master_password(
    state: State<'_, AppState>,
    old_password: String,
    new_password: String,
) -> Result<bool, String> {
    let current_pwd = state.current_password.lock().clone();
    let current_salt = state.current_salt.lock().clone();

    match current_pwd {
        Some(ref pwd) if pwd == &old_password => {
            let salt = current_salt.unwrap_or_else(|| crate::crypto::DEFAULT_OFFLINE_SALT.to_string());
            let new_pwd_clone = new_password.clone();
            let salt_clone = salt.clone();
            let new_key = tokio::task::spawn_blocking(move || CryptoEngine::derive_master_key(&new_pwd_clone, &salt_clone))
                .await
                .map_err(|e| format!("Task error: {}", e))??;
            *state.current_key.lock() = Some(new_key);
            *state.current_password.lock() = Some(new_password);
            *state.current_salt.lock() = Some(salt);
            Ok(true)
        }
        Some(_) => Err("Master password lama salah.".to_string()),
        None => Err("Vault belum terbuka (locked).".to_string()),
    }
}

#[tauri::command]
pub fn lock_vault(state: State<AppState>) -> Result<bool, String> {
    *state.current_key.lock() = None;
    *state.current_password.lock() = None;
    *state.current_salt.lock() = None;
    *state.current_vault.lock() = VaultData::default();
    Ok(true)
}

#[tauri::command]
pub fn is_vault_unlocked(state: State<AppState>) -> bool {
    state.current_key.lock().is_some()
}

#[tauri::command]
pub async fn load_local_vault(app: AppHandle) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        let path = local_vault_file_path(&app)?;
        if !path.exists() {
            return Ok(None);
        }
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read local vault file: {}", e))?;
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed))
        }
    })
    .await
    .map_err(|e| format!("Task error: {}", e))?
}

#[tauri::command]
pub async fn reset_local_vault(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    *state.current_key.lock() = None;
    *state.current_password.lock() = None;
    *state.current_salt.lock() = None;
    *state.current_vault.lock() = VaultData::default();
    tokio::task::spawn_blocking(move || {
        let path = local_vault_file_path(&app)?;
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Failed to remove local vault file: {}", e))?;
        }
        Ok(true)
    })
    .await
    .map_err(|e| format!("Task error: {}", e))?
}

#[tauri::command]
pub async fn save_local_vault(
    app: AppHandle,
    state: State<'_, AppState>,
    snapshot: VaultData,
) -> Result<String, String> {
    let (key, password, salt) = {
        (
            *state.current_key.lock(),
            state.current_password.lock().clone(),
            state.current_salt.lock().clone(),
        )
    };

    let snapshot_clone = snapshot.clone();
    let encrypted_blob = tokio::task::spawn_blocking(move || -> Result<String, String> {
        let serialized = serde_json::to_string(&snapshot_clone)
            .map_err(|e| format!("Failed to serialize vault: {}", e))?;

        let blob = if let (Some(k), Some(s)) = (key, salt.as_deref()) {
            CryptoEngine::encrypt_with_key_and_salt(&k, s, &serialized)?
        } else if let (Some(pwd), Some(s)) = (password, salt) {
            CryptoEngine::encrypt_with_salt(&pwd, &s, &serialized)?
        } else if let Some(k) = key {
            CryptoEngine::encrypt(&k, &serialized)?
        } else {
            return Err("Vault is locked. Unlock before saving.".to_string());
        };

        let path = local_vault_file_path(&app)?;
        write_atomic_file(&path, &blob)?;
        Ok(blob)
    })
    .await
    .map_err(|e| format!("Task error: {}", e))??;

    *state.current_vault.lock() = snapshot;
    Ok(encrypted_blob)
}

#[tauri::command]
pub async fn decrypt_remote_vault_blob(
    state: State<'_, AppState>,
    encrypted_blob: String,
) -> Result<VaultData, String> {
    let (current_key, password, salt) = {
        (
            *state.current_key.lock(),
            state.current_password.lock().clone(),
            state.current_salt.lock().clone(),
        )
    };

    if current_key.is_none() && password.is_none() {
        return Err("Vault is locked. Unlock before decrypting.".to_string());
    }

    let (decrypted, new_derived_key) = tokio::task::spawn_blocking(move || {
        CryptoEngine::decrypt_smart(
            current_key,
            password.as_deref(),
            salt.as_deref(),
            &encrypted_blob,
        )
    })
    .await
    .map_err(|e| format!("Task error: {}", e))??;

    // If a new key was derived (e.g. from salt inside blob), update active key
    if let Some(new_key) = new_derived_key {
        *state.current_key.lock() = Some(new_key);
    }

    let snapshot: VaultData = serde_json::from_str(&decrypted)
        .map_err(|e| format!("Failed to parse decrypted vault data: {}", e))?;

    *state.current_vault.lock() = snapshot.clone();
    Ok(snapshot)
}

// --- Multi-Device Sync Cloud Commands ---

#[tauri::command]
pub async fn sync_register(
    state: State<'_, AppState>,
    server_url: String,
    username: String,
    password_hash: String,
    _salt: String,
) -> Result<AuthResponse, String> {
    state
        .sync_service
        .register(&server_url, &username, &password_hash)
        .await
}

#[tauri::command]
pub async fn sync_login(
    state: State<'_, AppState>,
    server_url: String,
    username: String,
    password_hash: String,
) -> Result<AuthResponse, String> {
    state
        .sync_service
        .login(&server_url, &username, &password_hash)
        .await
}

#[tauri::command]
pub async fn sync_refresh(
    state: State<'_, AppState>,
    server_url: String,
    refresh_token: String,
) -> Result<AuthResponse, String> {
    state
        .sync_service
        .refresh(&server_url, &refresh_token)
        .await
}

#[tauri::command]
pub async fn sync_logout(
    state: State<'_, AppState>,
    server_url: String,
    refresh_token: String,
) -> Result<(), String> {
    state
        .sync_service
        .logout(&server_url, &refresh_token)
        .await
}

#[tauri::command]
pub async fn sync_pull_vault(
    state: State<'_, AppState>,
    server_url: String,
    token: String,
) -> Result<VaultGetResponse, String> {
    state.sync_service.get_vault(&server_url, &token).await
}

#[tauri::command]
pub async fn sync_push_vault(
    state: State<'_, AppState>,
    server_url: String,
    token: String,
    snapshot: VaultData,
    expected_version: i64,
) -> Result<i64, String> {
    let (key, password, salt) = {
        (
            *state.current_key.lock(),
            state.current_password.lock().clone(),
            state.current_salt.lock().clone(),
        )
    };
    let (encrypted_data, checksum) = tokio::task::spawn_blocking(move || -> Result<(String, String), String> {
        let serialized = serde_json::to_string(&snapshot)
            .map_err(|e| format!("Failed to serialize vault: {}", e))?;

        let encrypted = if let (Some(k), Some(s)) = (key, salt.as_deref()) {
            CryptoEngine::encrypt_with_key_and_salt(&k, s, &serialized)?
        } else if let (Some(pwd), Some(s)) = (password, salt) {
            CryptoEngine::encrypt_with_salt(&pwd, &s, &serialized)?
        } else if let Some(k) = key {
            CryptoEngine::encrypt(&k, &serialized)?
        } else {
            return Err("Vault is locked. Unlock before syncing.".to_string());
        };

        let mut hasher = Sha256::new();
        hasher.update(encrypted.as_bytes());
        let hash = hex::encode(hasher.finalize());
        Ok((encrypted, hash))
    })
    .await
    .map_err(|e| format!("Task error: {}", e))??;

    let req = VaultPutRequest {
        expected_version,
        encrypted_data,
        checksum,
    };

    let res = state
        .sync_service
        .push_vault(&server_url, &token, req)
        .await?;

    Ok(res.version)
}

// --- SSH & SFTP Commands ---

#[tauri::command]
pub async fn ssh_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    host: String,
    port: u16,
    username: String,
    password: Option<String>,
    private_key: Option<String>,
    passphrase: Option<String>,
    cols: u32,
    rows: u32,
    sftp_sudo: Option<bool>,
    sftp_sudo_command: Option<String>,
    jump_hops: Option<Vec<crate::ssh_session::JumpHop>>,
) -> Result<(), String> {
    state.ssh_manager.connect_async(
        app,
        session_id,
        host,
        port,
        username,
        password,
        private_key,
        passphrase,
        cols,
        rows,
        sftp_sudo,
        sftp_sudo_command,
        jump_hops,
    ).await
}

#[tauri::command]
pub fn ssh_write(
    state: State<AppState>,
    session_id: String,
    data: String,
) -> Result<(), String> {
    state.ssh_manager.write_data(&session_id, data.into_bytes())
}

#[tauri::command]
pub fn ssh_resize(
    state: State<AppState>,
    session_id: String,
    cols: u32,
    rows: u32,
) -> Result<(), String> {
    state.ssh_manager.resize(&session_id, cols, rows)
}

#[tauri::command]
pub fn ssh_close(
    state: State<AppState>,
    session_id: String,
) -> Result<(), String> {
    state.ssh_manager.close(&session_id);
    Ok(())
}

#[tauri::command]
pub async fn sftp_list(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
) -> Result<Vec<RemoteFileItem>, String> {
    state.ssh_manager.list_dir(&session_id, &remote_path).await
}

#[tauri::command]
pub async fn sftp_read_file(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
) -> Result<String, String> {
    state.ssh_manager.read_file(&session_id, &remote_path).await
}

#[tauri::command]
pub async fn sftp_write_file(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
    content: String,
) -> Result<(), String> {
    state.ssh_manager.write_file(&session_id, &remote_path, &content).await
}

#[tauri::command]
pub async fn sftp_download_binary(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
) -> Result<String, String> {
    state.ssh_manager.download_binary(&session_id, &remote_path).await
}

#[tauri::command]
pub async fn sftp_upload_binary(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
    base64_data: String,
) -> Result<(), String> {
    state.ssh_manager.upload_binary(&session_id, &remote_path, &base64_data).await
}

#[tauri::command]
pub async fn sftp_delete_path(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
    is_dir: bool,
) -> Result<(), String> {
    state.ssh_manager.delete_path(&session_id, &remote_path, is_dir).await
}

#[tauri::command]
pub async fn sftp_create_directory(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
) -> Result<(), String> {
    state.ssh_manager.create_directory(&session_id, &remote_path).await
}

#[tauri::command]
pub async fn sftp_rename_path(
    state: State<'_, AppState>,
    session_id: String,
    old_path: String,
    new_path: String,
) -> Result<(), String> {
    state.ssh_manager.rename_path(&session_id, &old_path, &new_path).await
}

#[tauri::command]
pub async fn sftp_duplicate_path(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
    new_path: String,
) -> Result<(), String> {
    state.ssh_manager.duplicate_path(&session_id, &path, &new_path).await
}

#[tauri::command]
pub async fn sftp_download_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: String,
    remote_path: String,
    local_path: String,
    resume_from: Option<u64>,
) -> Result<(), String> {
    state
        .ssh_manager
        .download_file_stream(app, session_id, transfer_id, remote_path, local_path, resume_from, None, None, false)
        .await
}

#[tauri::command]
pub async fn sftp_upload_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: String,
    local_path: String,
    remote_path: String,
    resume_from: Option<u64>,
) -> Result<(), String> {
    state
        .ssh_manager
        .upload_file_stream(app, session_id, transfer_id, local_path, remote_path, resume_from)
        .await
}

#[tauri::command]
pub async fn sftp_upload_stream_open(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: String,
    remote_path: String,
    total_bytes: u64,
) -> Result<(), String> {
    state
        .ssh_manager
        .upload_stream_open(app, session_id, transfer_id, remote_path, total_bytes)
        .await
}

#[tauri::command]
pub async fn sftp_upload_stream_chunk(
    app: AppHandle,
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<u64, String> {
    let transfer_id = request
        .headers()
        .get("x-transfer-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .ok_or_else(|| "Header x-transfer-id tidak ditemukan.".to_string())?;
    let offset = request
        .headers()
        .get("x-offset")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| "Header x-offset tidak ditemukan.".to_string())?
        .parse::<u64>()
        .map_err(|_| "Header x-offset tidak valid.".to_string())?;
    let data = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        tauri::ipc::InvokeBody::Json(_) => {
            return Err("Payload chunk harus berupa binary raw bytes.".to_string());
        }
    };
    state
        .ssh_manager
        .upload_stream_chunk(app, transfer_id, offset, data)
        .await
}

#[tauri::command]
pub async fn sftp_upload_stream_finish(
    app: AppHandle,
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<(), String> {
    state
        .ssh_manager
        .upload_stream_finish(app, transfer_id)
        .await
}

#[tauri::command]
pub async fn sftp_upload_stream_abort(
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<(), String> {
    state.ssh_manager.upload_stream_abort(&transfer_id).await;
    Ok(())
}

#[tauri::command]
pub fn sftp_cancel_transfer(
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<(), String> {
    state.ssh_manager.cancel_transfer(&transfer_id);
    Ok(())
}

#[tauri::command]
pub fn sftp_cancel_all(
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.ssh_manager.cancel_all_transfers();
    Ok(())
}

#[tauri::command]
pub async fn sftp_set_sudo(
    state: State<'_, AppState>,
    session_id: String,
    enable: bool,
    custom_command: Option<String>,
) -> Result<bool, String> {
    state.ssh_manager.sftp_set_sudo(&session_id, enable, custom_command).await
}

#[tauri::command]
pub fn sftp_get_sudo_status(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<bool, String> {
    Ok(state.ssh_manager.sftp_get_sudo_status(&session_id))
}

#[tauri::command]
pub async fn fs_read_text_file(file_path: String) -> Result<String, String> {
    const MAX_EDITOR_BYTES: u64 = 10 * 1024 * 1024;
    tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&file_path)
            .map_err(|e| format!("Failed to stat local file: {}", e))?;
        if meta.len() > MAX_EDITOR_BYTES {
            return Err(format!(
                "File terlalu besar untuk editor teks ({:.1} MB, batas 10 MB).",
                meta.len() as f64 / (1024.0 * 1024.0)
            ));
        }
        std::fs::read_to_string(&file_path).map_err(|e| format!("Failed to read local file: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_write_text_file(file_path: String, content: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        std::fs::write(&file_path, content).map_err(|e| format!("Failed to write local file: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_create_dir(dir_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dir_path).map_err(|e| format!("Failed to create local directory: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_create_file(file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        if let Some(parent) = std::path::Path::new(&file_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::File::create(&file_path).map(|_| ()).map_err(|e| format!("Failed to create local file: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_delete_path(path: String, is_dir: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        if is_dir {
            std::fs::remove_dir_all(&path).map_err(|e| format!("Failed to remove local directory: {}", e))
        } else {
            std::fs::remove_file(&path).map_err(|e| format!("Failed to remove local file: {}", e))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Local state files (deliberately NOT part of the vault)
//
// UI preferences and AI chat history used to live in `localStorage`, where they
// shared a 5 MB origin quota with the encrypted vault. Long tool output filled
// that quota and made every unrelated write throw. They now live in their own
// files under the app data directory, outside the vault and outside cloud sync.
// ---------------------------------------------------------------------------

// No size cap here by design. Chat history is bounded by the user deleting
// threads, not by the app silently trimming them, and it lives in its own file
// so it can no longer crowd out anything else.

/// Resolve a caller-supplied relative path inside the app data directory.
///
/// The path comes from the frontend, so it is untrusted: `..` segments, absolute
/// paths and Windows drive prefixes are rejected rather than normalised, since
/// normalising still leaves room for tricks.
fn local_state_path(app: &AppHandle, relative: &str) -> Result<std::path::PathBuf, String> {
    if relative.is_empty() {
        return Err("Empty local state path".to_string());
    }

    let path = std::path::Path::new(relative);
    let rejects = path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)));
    if rejects {
        return Err(format!("Rejected local state path: {}", relative));
    }
    // A bare file name with no directory would land directly in app_data_dir.
    if path.components().count() < 2 {
        return Err(format!("Local state path needs a directory: {}", relative));
    }

    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {}", e))?
        .join(path);
    let parent = dir
        .parent()
        .ok_or_else(|| "Local state path has no parent".to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create {}: {}", parent.display(), e))?;
    Ok(dir)
}

/// Read a local state file, or an empty string when there is nothing to read.
///
/// A corrupt file is moved aside rather than deleted so the user can still
/// recover it by hand, and the app starts clean instead of refusing to launch.
#[tauri::command]
pub fn local_state_load(app: AppHandle, relative: String) -> Result<String, String> {
    let path = local_state_path(&app, &relative)?;
    if !path.exists() {
        return Ok(String::new());
    }

    let raw = match std::fs::read_to_string(&path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("BOBA: failed to read local state {}: {}", relative, e);
            return Ok(String::new());
        }
    };

    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(_) => Ok(raw),
        Err(e) => {
            let backup = path.with_extension(format!("corrupt-{}.json", chrono::Utc::now().timestamp()));
            if std::fs::rename(&path, &backup).is_ok() {
                eprintln!(
                    "BOBA: local state {} was not valid JSON ({}); moved to {}",
                    relative,
                    e,
                    backup.display()
                );
            }
            Ok(String::new())
        }
    }
}

/// Write a local state file atomically: temp file, flush, then rename over it.
///
/// A plain `fs::write` would leave a half-written file if the app was killed
/// mid-write, destroying the user's data.
#[tauri::command]
pub fn local_state_save(app: AppHandle, relative: String, content: String) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    let path = local_state_path(&app, &relative)?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        "{}.{}.{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("state"),
        std::process::id(),
        seq
    );
    let tmp = path.with_file_name(tmp_name);
    let write_res = (|| -> Result<(), String> {
        let mut file = std::fs::File::create(&tmp)
            .map_err(|e| format!("Failed to create {}: {}", tmp.display(), e))?;
        file.write_all(content.as_bytes())
            .map_err(|e| format!("Failed to write local state: {}", e))?;
        file.sync_all()
            .map_err(|e| format!("Failed to flush local state: {}", e))?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }

    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Failed to replace local state: {}", e));
    }
    Ok(())
}

#[tauri::command]
pub async fn fs_rename_path(old_path: String, new_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        std::fs::rename(&old_path, &new_path).map_err(|e| format!("Failed to rename local path: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_duplicate_path(path: String, new_path: String, is_dir: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        crate::ssh_session::duplicate_local_path(&path, &new_path, is_dir)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_get_folder_size(dir_path: String) -> Result<u64, String> {
    tokio::task::spawn_blocking(move || {
        fn dir_size(path: &std::path::Path, depth: usize) -> u64 {
            if depth > 64 {
                return 0;
            }
            let mut total = 0;
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    if let Ok(ft) = entry.file_type() {
                        if ft.is_symlink() {
                            continue;
                        }
                        if ft.is_dir() {
                            total += dir_size(&entry.path(), depth + 1);
                        } else if let Ok(meta) = entry.metadata() {
                            total += meta.len();
                        }
                    }
                }
            }
            total
        }
        Ok(dir_size(std::path::Path::new(&dir_path), 0))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_list_local_dir(dir_path: String) -> Result<Vec<crate::ssh_session::LocalFileItem>, String> {
    tokio::task::spawn_blocking(move || crate::ssh_session::list_local_dir(&dir_path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_get_local_drives() -> Result<Vec<crate::ssh_session::LocalDriveItem>, String> {
    tokio::task::spawn_blocking(crate::ssh_session::get_local_drives)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fs_get_app_data_dir(app_handle: tauri::AppHandle) -> Result<String, String> {
    use tauri::Manager;
    app_handle
        .path()
        .app_data_dir()
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| format!("Failed to get app data dir: {}", e))
}

#[tauri::command]
pub fn fs_get_download_dir(app_handle: tauri::AppHandle) -> Result<String, String> {
    use tauri::Manager;
    app_handle
        .path()
        .download_dir()
        .or_else(|_| app_handle.path().document_dir())
        .or_else(|_| app_handle.path().app_data_dir())
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| format!("Failed to get download dir: {}", e))
}

#[tauri::command]
pub async fn fs_pick_folder(
    default_path: Option<String>,
    title: Option<String>,
) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new();
        if let Some(ref t) = title {
            dlg = dlg.set_title(t);
        }
        if let Some(ref dir) = default_path {
            let p = std::path::Path::new(dir);
            if p.exists() {
                dlg = dlg.set_directory(p);
            } else if let Some(parent) = p.parent().filter(|pp| pp.exists()) {
                dlg = dlg.set_directory(parent);
            }
        }
        Ok(dlg.pick_folder().map(|p| p.to_string_lossy().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct FileDialogFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

#[tauri::command]
pub async fn fs_pick_files(
    default_path: Option<String>,
    title: Option<String>,
    filters: Option<Vec<FileDialogFilter>>,
    multiple: Option<bool>,
) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new();
        if let Some(ref t) = title {
            dlg = dlg.set_title(t);
        }
        if let Some(ref dir) = default_path {
            let p = std::path::Path::new(dir);
            if p.exists() {
                dlg = dlg.set_directory(p);
            } else if let Some(parent) = p.parent().filter(|pp| pp.exists()) {
                dlg = dlg.set_directory(parent);
            }
        }
        if let Some(ref filter_list) = filters {
            for f in filter_list {
                let exts: Vec<&str> = f.extensions.iter().map(|s| s.as_str()).collect();
                if !exts.is_empty() {
                    dlg = dlg.add_filter(&f.name, &exts);
                }
            }
        }
        if multiple == Some(false) {
            return Ok(dlg
                .pick_file()
                .map(|p| vec![p.to_string_lossy().to_string()])
                .unwrap_or_default());
        }
        Ok(dlg
            .pick_files()
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_is_dir(path: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        Ok(std::fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_pick_save_file(
    default_dir: Option<String>,
    default_name: String,
    title: Option<String>,
    compress_gzip: Option<bool>,
    any_file: Option<bool>,
) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        let mut dlg = rfd::FileDialog::new().set_file_name(&default_name);
        if let Some(ref t) = title {
            dlg = dlg.set_title(t);
        }
        if let Some(ref dir) = default_dir {
            let p = std::path::Path::new(dir);
            if p.exists() {
                dlg = dlg.set_directory(p);
            }
        }
        if any_file != Some(true) {
            if compress_gzip == Some(true) {
                dlg = dlg.add_filter("Gzipped SQL Dump", &["gz", "sql"]);
            } else {
                dlg = dlg.add_filter("SQL Script", &["sql"]);
            }
        }
        Ok(dlg.save_file().map(|p| p.to_string_lossy().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fs_reveal_in_explorer(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let target = std::path::Path::new(&path);
        let dir_to_open = if target.is_file() {
            target.parent().unwrap_or(target)
        } else {
            target
        };

        #[cfg(target_os = "windows")]
        {
            if target.is_file() {
                std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{}", target.display()))
                    .spawn()
                    .map_err(|e| format!("Gagal membuka Explorer: {}", e))?;
            } else {
                std::process::Command::new("explorer.exe")
                    .arg(dir_to_open)
                    .spawn()
                    .map_err(|e| format!("Gagal membuka Explorer: {}", e))?;
            }
        }
        #[cfg(target_os = "macos")]
        {
            if target.is_file() {
                std::process::Command::new("open")
                    .arg("-R")
                    .arg(target)
                    .spawn()
                    .map_err(|e| format!("Gagal membuka Finder: {}", e))?;
            } else {
                std::process::Command::new("open")
                    .arg(dir_to_open)
                    .spawn()
                    .map_err(|e| format!("Gagal membuka Finder: {}", e))?;
            }
        }
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(dir_to_open)
                .spawn()
                .map_err(|e| format!("Gagal membuka File Manager: {}", e))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sftp_download_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: Option<String>,
    remote_folder: String,
    local_folder: String,
    concurrency: Option<usize>,
) -> Result<(), String> {
    let tid = transfer_id.unwrap_or_else(|| format!("tx_down_folder_{}", chrono::Utc::now().timestamp_millis()));
    state
        .ssh_manager
        .download_folder_recursive(app, session_id, tid, remote_folder, local_folder, concurrency)
        .await
}

#[tauri::command]
pub async fn sftp_upload_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    transfer_id: Option<String>,
    local_folder: String,
    remote_folder: String,
    concurrency: Option<usize>,
) -> Result<(), String> {
    let tid = transfer_id.unwrap_or_else(|| format!("tx_up_folder_{}", chrono::Utc::now().timestamp_millis()));
    state
        .ssh_manager
        .upload_folder_recursive(app, session_id, tid, local_folder, remote_folder, concurrency)
        .await
}

#[tauri::command]
pub async fn sftp_transfer_remote_to_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    src_session_id: String,
    dst_session_id: String,
    transfer_id: String,
    src_path: String,
    dst_path: String,
    concurrency: Option<usize>,
) -> Result<(), String> {
    state
        .ssh_manager
        .transfer_remote_to_remote(app, src_session_id, dst_session_id, transfer_id, src_path, dst_path, concurrency)
        .await
}

#[tauri::command]
pub fn sftp_set_concurrency(
    state: State<'_, AppState>,
    concurrency: usize,
) -> Result<(), String> {
    state.ssh_manager.set_concurrency(concurrency);
    Ok(())
}

#[tauri::command]
pub async fn read_local_private_key_file(file_path: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        std::fs::read_to_string(&file_path)
            .map_err(|e| format!("Failed to read local private key file: {}", e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ssh_get_server_metrics(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<crate::ssh_session::ServerMetrics, String> {
    state.ssh_manager.get_metrics(&session_id).await
}

#[tauri::command]
pub fn ssh_is_session_active(
    state: State<'_, AppState>,
    session_id: String,
) -> bool {
    state.ssh_manager.has_active_session(&session_id)
}

#[tauri::command]
pub async fn ssh_get_server_metrics_full(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<crate::ssh_session::ServerMetricsFull, String> {
    state.ssh_manager.get_metrics_full(&session_id).await
}

#[tauri::command]
pub async fn ssh_fleet_probe(
    app: AppHandle,
    state: State<'_, AppState>,
    active_session_id: Option<String>,
    host: String,
    port: u16,
    username: String,
    password: Option<String>,
    private_key: Option<String>,
    passphrase: Option<String>,
    jump_hops: Option<Vec<crate::ssh_session::JumpHop>>,
) -> Result<crate::ssh_session::FleetProbeResult, String> {
    state
        .ssh_manager
        .fleet_probe(
            &app,
            active_session_id.as_deref(),
            &host,
            port,
            &username,
            password.as_deref(),
            private_key.as_deref(),
            passphrase.as_deref(),
            jump_hops.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn ssh_exec_ephemeral(
    app: AppHandle,
    state: State<'_, AppState>,
    active_session_id: Option<String>,
    host: String,
    port: u16,
    username: String,
    password: Option<String>,
    private_key: Option<String>,
    passphrase: Option<String>,
    jump_hops: Option<Vec<crate::ssh_session::JumpHop>>,
    command: String,
    stdin_data: Option<String>,
    timeout_secs: Option<u64>,
) -> Result<crate::ssh_session::EphemeralExecResult, String> {
    state
        .ssh_manager
        .exec_ephemeral(
            &app,
            active_session_id.as_deref(),
            &host,
            port,
            &username,
            password.as_deref(),
            private_key.as_deref(),
            passphrase.as_deref(),
            jump_hops.as_deref(),
            &command,
            stdin_data.as_deref(),
            timeout_secs.unwrap_or(30),
        )
        .await
}

#[tauri::command]
pub async fn ssh_list_running_apps(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<String, String> {
    state.ssh_manager.list_running_apps(&session_id).await
}

#[tauri::command]
pub async fn ssh_start_log_stream(
    state: State<'_, AppState>,
    session_id: String,
    command: String,
    label: String,
) -> Result<String, String> {
    state
        .ssh_manager
        .start_log_stream(&session_id, &command, &label)
        .await
}

#[tauri::command]
pub async fn ssh_stop_log_stream(
    state: State<'_, AppState>,
    stream_id: String,
) -> Result<(), String> {
    state.ssh_manager.stop_log_stream(&stream_id).await
}

#[tauri::command]
pub fn ssh_write_log_stream(
    state: State<'_, AppState>,
    stream_id: String,
    data: String,
) -> Result<(), String> {
    state.ssh_manager.write_log_stream(&stream_id, data.into_bytes())
}

#[tauri::command]
pub fn ssh_resize_log_stream(
    state: State<'_, AppState>,
    stream_id: String,
    cols: u32,
    rows: u32,
) -> Result<(), String> {
    state.ssh_manager.resize_log_stream(&stream_id, cols, rows)
}

#[tauri::command]
pub async fn ssh_list_active_log_streams(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<String>, String> {
    Ok(state.ssh_manager.list_active_streams(&session_id))
}

#[tauri::command]
pub async fn ssh_start_tunnel(
    state: State<'_, AppState>,
    session_id: String,
    tunnel_id: String,
    name: String,
    local_host: String,
    local_port: u16,
    remote_host: String,
    remote_port: u16,
) -> Result<crate::ssh_session::ActiveTunnelInfo, String> {
    state
        .ssh_manager
        .start_tunnel(
            &session_id,
            &tunnel_id,
            &name,
            &local_host,
            local_port,
            &remote_host,
            remote_port,
        )
        .await
}

#[tauri::command]
pub async fn ssh_stop_tunnel(
    state: State<'_, AppState>,
    tunnel_id: String,
) -> Result<(), String> {
    state.ssh_manager.stop_tunnel(&tunnel_id).await
}

#[tauri::command]
pub fn ssh_list_active_tunnels(
    state: State<'_, AppState>,
    session_id: Option<String>,
) -> Result<Vec<crate::ssh_session::ActiveTunnelInfo>, String> {
    Ok(state.ssh_manager.list_active_tunnels(session_id.as_deref()))
}

#[tauri::command]
pub async fn sftp_fix_permissions(
    state: State<'_, AppState>,
    session_id: String,
    remote_path: String,
) -> Result<String, String> {
    state.ssh_manager.fix_web_permissions(&session_id, &remote_path).await
}

#[tauri::command]
pub async fn ssh_exec_command(
    state: State<'_, AppState>,
    session_id: String,
    command: String,
    stdin_data: Option<String>,
) -> Result<String, String> {
    if stdin_data.is_some() {
        state
            .ssh_manager
            .exec_command_timeout_with_stdin(
                &session_id,
                &command,
                std::time::Duration::from_secs(120),
                stdin_data,
            )
            .await
    } else {
        state.ssh_manager.exec_command(&session_id, &command).await
    }
}

#[tauri::command]
pub async fn open_monitoring_window(
    app_handle: tauri::AppHandle,
    session_id: String,
    title: String,
    config_id: Option<String>,
) -> Result<(), String> {
    use tauri::Manager;
    let win_label = format!("monitoring-{}", session_id.replace(|c: char| !c.is_alphanumeric() && c != '_' && c != '-', "_"));
    
    if let Some(existing_win) = app_handle.get_webview_window(&win_label) {
        let _ = existing_win.set_focus();
        return Ok(());
    }

    let encode_uri_component = |s: &str| -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
                    (b as char).to_string()
                } else {
                    format!("%{:02X}", b)
                }
            })
            .collect()
    };
    let encoded_sid = encode_uri_component(&session_id);
    let encoded_title = encode_uri_component(&title);
    let encoded_cfg = config_id
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(encode_uri_component)
        .unwrap_or_default();
    let encoded_label = encode_uri_component(&win_label);
    let url_str = if encoded_cfg.is_empty() {
        format!(
            "index.html?window=monitoring&sessionId={}&title={}&winLabel={}",
            encoded_sid, encoded_title, encoded_label
        )
    } else {
        format!(
            "index.html?window=monitoring&sessionId={}&title={}&configId={}&winLabel={}",
            encoded_sid, encoded_title, encoded_cfg, encoded_label
        )
    };
    let win_title = format!("Monitoring - {}", title);

    tauri::WebviewWindowBuilder::new(
        &app_handle,
        &win_label,
        tauri::WebviewUrl::App(url_str.into()),
    )
    .title(win_title)
    .inner_size(1000.0, 720.0)
    .min_inner_size(800.0, 550.0)
    .maximized(true)
    .resizable(true)
    .decorations(false)
    .shadow(true)
    .build()
    .map_err(|e| format!("Failed to create monitoring window: {}", e))?;

    Ok(())
}

#[tauri::command]
pub async fn open_installer_window(
    app_handle: tauri::AppHandle,
    session_id: String,
    title: String,
) -> Result<(), String> {
    use tauri::Manager;
    let win_label = format!("installer-{}", session_id.replace(|c: char| !c.is_alphanumeric() && c != '_' && c != '-', "_"));
    
    if let Some(existing_win) = app_handle.get_webview_window(&win_label) {
        let _ = existing_win.set_focus();
        return Ok(());
    }

    let encode_uri_component = |s: &str| -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
                    (b as char).to_string()
                } else {
                    format!("%{:02X}", b)
                }
            })
            .collect()
    };
    let encoded_sid = encode_uri_component(&session_id);
    let encoded_title = encode_uri_component(&title);
    let url_str = format!("index.html?window=installer&sessionId={}&title={}", encoded_sid, encoded_title);
    let win_title = format!("App Installer - {}", title);

    tauri::WebviewWindowBuilder::new(
        &app_handle,
        &win_label,
        tauri::WebviewUrl::App(url_str.into()),
    )
    .title(win_title)
    .inner_size(1100.0, 780.0)
    .min_inner_size(850.0, 550.0)
    .maximized(true)
    .resizable(true)
    .decorations(false)
    .shadow(true)
    .build()
    .map_err(|e| format!("Failed to create installer window: {}", e))?;

    Ok(())
}

pub fn log_msg(msg: &str) {
    let log_path = match std::env::var("APPDATA") {
        Ok(appdata) => std::path::PathBuf::from(appdata).join("boba").join("boba.log"),
        Err(_) => std::env::temp_dir().join("boba.log"),
    };
    if let Some(p) = log_path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(meta) = std::fs::metadata(&log_path) {
        if meta.len() > 5 * 1024 * 1024 {
            let backup = log_path.with_extension("log.1");
            let _ = std::fs::remove_file(&backup);
            let _ = std::fs::rename(&log_path, &backup);
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
        use std::io::Write;
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "[{}] {}", now, msg);
    }
}

#[tauri::command]
pub fn get_app_log_path() -> Result<String, String> {
    let log_path = match std::env::var("APPDATA") {
        Ok(appdata) => std::path::PathBuf::from(appdata).join("boba").join("boba.log"),
        Err(_) => std::env::temp_dir().join("boba.log"),
    };
    Ok(log_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_log_file() -> Result<(), String> {
    let path = get_app_log_path()?;
    if let Some(parent) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if !std::path::Path::new(&path).exists() {
        let _ = std::fs::write(&path, format!("[{}] BOBA log file created.\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S")));
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("notepad.exe").arg(&path).spawn();
    }
    Ok(())
}

#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LogFileContent {
    pub path: String,
    pub content: String,
    pub total_bytes: u64,
    pub truncated: bool,
    pub exists: bool,
}

#[tauri::command]
pub async fn read_recent_logs() -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Seek, SeekFrom};
        const MAX_TAIL_BYTES: u64 = 200 * 1024;
        let path = get_app_log_path()?;
        let mut f = std::fs::File::open(&path).map_err(|e| format!("Log belum tersedia: {}", e))?;
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len > MAX_TAIL_BYTES {
            let _ = f.seek(SeekFrom::Start(len - MAX_TAIL_BYTES));
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).map_err(|e| format!("Gagal membaca log: {}", e))?;
        Ok(String::from_utf8_lossy(&buf).to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn read_log_file_tail(
    path: Option<String>,
    max_bytes: Option<u64>,
) -> Result<LogFileContent, String> {
    let default_path = get_app_log_path()?;
    let target_path = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(custom) => {
            let lower = custom.to_ascii_lowercase();
            if !lower.ends_with(".log") && !lower.ends_with(".log.1") {
                return Err("Hanya file log (.log / .log.1) yang dapat dibuka di viewer ini.".to_string());
            }
            custom.to_string()
        }
        None => default_path,
    };
    let tail_limit = max_bytes.unwrap_or(300 * 1024).clamp(4 * 1024, 2 * 1024 * 1024);

    tokio::task::spawn_blocking(move || {
        use std::io::{Read, Seek, SeekFrom};
        let p = std::path::Path::new(&target_path);
        if !p.exists() {
            return Ok(LogFileContent {
                path: target_path,
                content: String::new(),
                total_bytes: 0,
                truncated: false,
                exists: false,
            });
        }
        let mut f = std::fs::File::open(p).map_err(|e| format!("Gagal membuka file log: {}", e))?;
        let total_bytes = f.metadata().map(|m| m.len()).unwrap_or(0);
        let truncated = total_bytes > tail_limit;
        if truncated {
            let _ = f.seek(SeekFrom::Start(total_bytes - tail_limit));
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)
            .map_err(|e| format!("Gagal membaca file log: {}", e))?;
        let slice = if truncated {
            match buf.iter().position(|&b| b == b'\n') {
                Some(idx) if idx + 1 < buf.len() => &buf[idx + 1..],
                _ => &buf[..],
            }
        } else {
            &buf[..]
        };
        Ok(LogFileContent {
            path: target_path,
            content: String::from_utf8_lossy(slice).to_string(),
            total_bytes,
            truncated,
            exists: true,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn clear_log_file(path: Option<String>) -> Result<(), String> {
    let default_path = get_app_log_path()?;
    let trimmed = path.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let is_default_log = match trimmed {
        None => true,
        Some(custom) => custom.eq_ignore_ascii_case(&default_path),
    };

    if is_default_log {
        let log_path = std::path::PathBuf::from(&default_path);
        let backup = log_path.with_extension("log.1");
        for target in [log_path, backup] {
            if let Err(e) = std::fs::remove_file(&target) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(format!("Gagal menghapus log '{}': {}", target.display(), e));
                }
            }
        }
        return Ok(());
    }

    let custom = trimmed.unwrap();
    if !custom.to_ascii_lowercase().ends_with(".import-errors.log") {
        return Err(
            "Hanya file log aplikasi (boba.log) atau log error import (.import-errors.log) yang dapat dihapus."
                .to_string(),
        );
    }

    if let Err(e) = std::fs::remove_file(custom) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Gagal menghapus log error import '{}': {}", custom, e));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn fetch_ai_models(endpoint: String, api_key: Option<String>) -> Result<Vec<String>, String> {
    use base64::Engine;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let mut req = client.get(&endpoint);
    if let Some(ref key) = api_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            if endpoint.contains("/api/model") {
                let auth_val = format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(format!("opencode:{}", trimmed))
                );
                req = req.header("Authorization", auth_val);
            } else {
                req = req.header("Authorization", format!("Bearer {}", trimmed));
            }
        }
    }

    let res = req.send().await.map_err(|e| format!("Network request failed: {}", e))?;
    let status = res.status();
    if !status.is_success() {
        let err_body = res.text().await.unwrap_or_default();
        return Err(format!("HTTP error {}: {}", status, err_body));
    }

    let json: serde_json::Value = res.json().await.map_err(|e| format!("Invalid JSON response: {}", e))?;

    if endpoint.contains("/api/model") {
        if let Some(data) = json.get("data").and_then(|d| d.as_array()) {
            let mut models: Vec<String> = data
                .iter()
                .filter_map(|m| {
                    let p_id = m.get("providerID").and_then(|p| p.as_str()).unwrap_or("");
                    let m_id = m.get("id").and_then(|id| id.as_str()).unwrap_or("");
                    if m_id.is_empty() {
                        return None;
                    }

                    if p_id == "opencode" {
                        Some(m_id.to_string())
                    } else if !p_id.is_empty() {
                        Some(format!("{}/{}", p_id, m_id))
                    } else {
                        Some(m_id.to_string())
                    }
                })
                .collect();
            models.sort();
            models.dedup();
            return Ok(models);
        }
    }

    if let Some(data) = json.get("data").and_then(|d| d.as_array()) {
        let mut models: Vec<String> = data
            .iter()
            .filter_map(|m| m.get("id").and_then(|id| id.as_str()).map(|s| s.to_string()))
            .collect();
        models.sort();
        return Ok(models);
    }
    if let Some(models) = json.get("models").and_then(|d| d.as_array()) {
        let mut list: Vec<String> = models
            .iter()
            .filter_map(|m| {
                m.get("name")
                    .or_else(|| m.get("model"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .collect();
        list.sort();
        return Ok(list);
    }

    Ok(vec![])
}

#[derive(serde::Serialize, Clone)]
pub struct AiStreamChunkEvent {
    pub stream_id: String,
    pub chunk: Option<String>,
    pub done: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn ai_http_stream(
    app: AppHandle,
    stream_id: String,
    url: String,
    headers: std::collections::HashMap<String, String>,
    body: String,
) -> Result<(), String> {
    use tauri::Emitter;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let mut req = client.post(&url);
    for (k, v) in headers {
        req = req.header(k, v);
    }

    let mut res = match req.body(body).send().await {
        Ok(r) => r,
        Err(e) => {
            let err_msg = format!("Network request failed: {}", e);
            let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                stream_id: stream_id.clone(),
                chunk: None,
                done: true,
                error: Some(err_msg.clone()),
            });
            return Err(err_msg);
        }
    };

    let status = res.status();
    if !status.is_success() {
        let err_text = res.text().await.unwrap_or_default();
        let err_msg = format!("API Error [{}]: {}", status, err_text);
        let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
            stream_id: stream_id.clone(),
            chunk: None,
            done: true,
            error: Some(err_msg.clone()),
        });
        return Err(err_msg);
    }

    let mut stream_completed = false;
    let mut utf8_pending: Vec<u8> = Vec::new();
    loop {
        match res.chunk().await {
            Ok(Some(chunk)) => {
                utf8_pending.extend_from_slice(&chunk);
                let valid_len = match std::str::from_utf8(&utf8_pending) {
                    Ok(s) => s.len(),
                    Err(e) => {
                        let valid_up_to = e.valid_up_to();
                        if e.error_len().is_some() {
                            // Invalid UTF-8 sequence in middle; flush lossy
                            utf8_pending.len()
                        } else {
                            // Incomplete multi-byte char at end; hold for next chunk
                            valid_up_to
                        }
                    }
                };
                if valid_len == 0 {
                    continue;
                }
                let text = String::from_utf8_lossy(&utf8_pending[..valid_len]).to_string();
                utf8_pending.drain(..valid_len);

                let is_done_signal = text.contains("data: [DONE]")
                    || text.contains("\"finishReason\":\"STOP\"")
                    || text.contains("\"finishReason\": \"STOP\"")
                    || text.contains("\"finish_reason\":\"stop\"")
                    || text.contains("\"finish_reason\": \"stop\"")
                    || text.contains("\"finish_reason\":\"tool_calls\"")
                    || text.contains("\"finish_reason\": \"tool_calls\"")
                    || text.contains("\"type\":\"message_stop\"")
                    || text.contains("\"type\": \"message_stop\"");

                let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                    stream_id: stream_id.clone(),
                    chunk: Some(text),
                    done: is_done_signal,
                    error: None,
                });

                if is_done_signal {
                    stream_completed = true;
                    break;
                }
            }
            Ok(None) => break,
            Err(e) => {
                let err_msg = format!("Stream interrupted: {}", e);
                let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                    stream_id: stream_id.clone(),
                    chunk: if utf8_pending.is_empty() {
                        None
                    } else {
                        Some(String::from_utf8_lossy(&utf8_pending).to_string())
                    },
                    done: true,
                    error: Some(err_msg.clone()),
                });
                return Err(err_msg);
            }
        }
    }

    if !stream_completed {
        let trailing = if utf8_pending.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&utf8_pending).to_string())
        };
        let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
            stream_id,
            chunk: trailing,
            done: true,
            error: None,
        });
    }

    Ok(())
}

fn extract_opencode_error(data_val: Option<&serde_json::Value>) -> String {
    let err_val = data_val.and_then(|d| d.get("error"));
    if let Some(e) = err_val {
        if let Some(s) = e.as_str() {
            return s.to_string();
        }
        if let Some(msg) = e.get("message").and_then(|m| m.as_str()) {
            let status_suffix = e.get("status")
                .and_then(|s| s.as_i64())
                .map(|st| format!(" (Status {})", st))
                .unwrap_or_default();
            return format!("{}{}", msg, status_suffix);
        }
        return e.to_string();
    }
    "OpenCode execution failed".to_string()
}

#[tauri::command]
pub async fn ai_opencode_stream(
    app: AppHandle,
    stream_id: String,
    base_url: String,
    password: String,
    model: String,
    prompt: String,
) -> Result<(), String> {
    use base64::Engine;
    use tauri::Emitter;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let clean_url = base_url.trim().trim_end_matches('/');
    let auth_val = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("opencode:{}", password.trim()))
    );

    // 1. Create session on local OpenCode service
    let (provider_id, model_id) = if let Some((p, m)) = model.split_once('/') {
        (p, m)
    } else {
        ("opencode", model.as_str())
    };

    let session_url = format!("{}/api/session", clean_url);
    let session_body = serde_json::json!({
        "model": {
            "providerID": provider_id,
            "id": model_id
        }
    });

    let sess_res = client
        .post(&session_url)
        .header("Authorization", &auth_val)
        .header("Content-Type", "application/json")
        .json(&session_body)
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi OpenCode service di {}: {}", clean_url, e))?;

    if !sess_res.status().is_success() {
        let status = sess_res.status();
        let err = sess_res.text().await.unwrap_or_default();
        let err_msg = format!("OpenCode session error [{}]: {}", status, err);
        let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
            stream_id: stream_id.clone(),
            chunk: None,
            done: true,
            error: Some(err_msg.clone()),
        });
        return Err(err_msg);
    }

    let sess_json: serde_json::Value = sess_res.json().await.map_err(|e| e.to_string())?;
    let session_id = sess_json
        .get("data")
        .and_then(|d| d.get("id"))
        .and_then(|id| id.as_str())
        .ok_or_else(|| "Gagal mendapatkan sessionID dari OpenCode".to_string())?
        .to_string();

    // 2. Connect to SSE event stream
    let event_url = format!("{}/api/event", clean_url);
    let mut event_res = client
        .get(&event_url)
        .header("Authorization", &auth_val)
        .send()
        .await
        .map_err(|e| format!("Gagal subscribe ke OpenCode events: {}", e))?;

    // 3. Send prompt
    let prompt_url = format!("{}/api/session/{}/prompt", clean_url, session_id);
    let prompt_body = serde_json::json!({
        "text": prompt
    });

    let prompt_res = client
        .post(&prompt_url)
        .header("Authorization", &auth_val)
        .header("Content-Type", "application/json")
        .json(&prompt_body)
        .send()
        .await
        .map_err(|e| format!("Gagal mengirim prompt ke OpenCode: {}", e))?;

    if !prompt_res.status().is_success() {
        let status = prompt_res.status();
        let err = prompt_res.text().await.unwrap_or_default();
        let err_msg = format!("OpenCode prompt error [{}]: {}", status, err);
        let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
            stream_id: stream_id.clone(),
            chunk: None,
            done: true,
            error: Some(err_msg.clone()),
        });
        return Err(err_msg);
    }

    // 4. Read SSE event stream chunk by chunk with an overall 180s safety timeout
    let stream_future = async {
        let mut buffer = String::new();

        while let Ok(Some(chunk)) = event_res.chunk().await {
            let text = String::from_utf8_lossy(&chunk);
            buffer.push_str(&text);

            while let Some(pos) = buffer.find('\n') {
                let line = buffer[..pos].trim().to_string();
                buffer = buffer[pos + 1..].to_string();

                if line.starts_with("data: ") {
                    let json_str = &line[6..];
                    if let Ok(evt) = serde_json::from_str::<serde_json::Value>(json_str) {
                        let evt_type = evt.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        let evt_sess = evt
                            .get("data")
                            .and_then(|d| d.get("sessionID"))
                            .and_then(|s| s.as_str())
                            .unwrap_or("");

                        if evt_sess == session_id {
                            if evt_type == "session.text.delta" {
                                if let Some(delta) = evt
                                    .get("data")
                                    .and_then(|d| d.get("delta"))
                                    .and_then(|s| s.as_str())
                                {
                                    let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                                        stream_id: stream_id.clone(),
                                        chunk: Some(delta.to_string()),
                                        done: false,
                                        error: None,
                                    });
                                }
                            } else if evt_type == "session.execution.succeeded" {
                                let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                                    stream_id: stream_id.clone(),
                                    chunk: None,
                                    done: true,
                                    error: None,
                                });
                                return Ok(());
                            } else if evt_type == "session.idle" {
                                let data_val = evt.get("data");
                                let is_failed = data_val
                                    .and_then(|d| d.get("outcome"))
                                    .and_then(|o| o.as_str())
                                    == Some("failed");
                                if is_failed {
                                    let err_msg = extract_opencode_error(data_val);
                                    let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                                        stream_id: stream_id.clone(),
                                        chunk: None,
                                        done: true,
                                        error: Some(err_msg.clone()),
                                    });
                                    return Err(err_msg);
                                }
                                let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                                    stream_id: stream_id.clone(),
                                    chunk: None,
                                    done: true,
                                    error: None,
                                });
                                return Ok(());
                            } else if evt_type == "session.execution.failed"
                                || evt_type == "session.step.failed"
                            {
                                let err_msg = extract_opencode_error(evt.get("data"));
                                let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                                    stream_id: stream_id.clone(),
                                    chunk: None,
                                    done: true,
                                    error: Some(err_msg.clone()),
                                });
                                return Err(err_msg);
                            }
                        }
                    }
                }
            }
        }

        let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
            stream_id: stream_id.clone(),
            chunk: None,
            done: true,
            error: None,
        });
        Ok(())
    };

    let stream_result = match tokio::time::timeout(std::time::Duration::from_secs(180), stream_future).await {
        Ok(res) => res,
        Err(_) => {
            let err_msg = "OpenCode stream timeout setelah 180 detik".to_string();
            let _ = app.emit("ai-stream-event", AiStreamChunkEvent {
                stream_id,
                chunk: None,
                done: true,
                error: Some(err_msg.clone()),
            });
            Err(err_msg)
        }
    };

    // Clean up ephemeral session from OpenCode service database in background
    let cleanup_url = format!("{}/api/session/{}", clean_url, session_id);
    let _ = client.delete(&cleanup_url).header("Authorization", &auth_val).send().await;

    stream_result
}

#[tauri::command]
pub async fn ai_antigravity_models() -> Result<Vec<String>, String> {
    antigravity_acp::fetch_models_with_timeout(antigravity_acp::MODELS_TIMEOUT_SECS).await
}

#[tauri::command]
pub async fn ai_antigravity_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    stream_id: String,
    model: String,
    prompt: String,
    system_context: Option<String>,
    thread_id: Option<String>,
    session_id: Option<String>,
    tools: Option<Vec<serde_json::Value>>,
) -> Result<(), String> {
    state
        .antigravity_acp
        .stream_prompt(
            app,
            stream_id,
            model,
            prompt,
            system_context,
            thread_id,
            session_id,
            tools,
        )
        .await
}

#[tauri::command]
pub async fn ai_antigravity_mcp_result(
    state: State<'_, AppState>,
    request_id: String,
    ok: bool,
    content: String,
) -> Result<(), String> {
    state
        .antigravity_acp
        .resolve_mcp_tool_result(&request_id, ok, content)
        .await
}

#[tauri::command]
pub async fn ai_antigravity_cancel(
    state: State<'_, AppState>,
    stream_id: String,
) -> Result<(), String> {
    state.antigravity_acp.cancel_stream(&stream_id).await
}

#[tauri::command]
pub async fn ai_antigravity_close_thread(
    state: State<'_, AppState>,
    thread_id: String,
) -> Result<(), String> {
    state.antigravity_acp.close_thread_session(&thread_id).await
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ReleaseAssetInfo {
    pub name: String,
    pub size: u64,
    pub download_url: String,
    pub browser_download_url: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_name: String,
    pub release_notes: String,
    pub published_at: String,
    pub html_url: String,
    pub assets: Vec<ReleaseAssetInfo>,
}

fn parse_semver(v: &str) -> Vec<u64> {
    v.trim_start_matches(|c: char| !c.is_ascii_digit())
        .split('.')
        .filter_map(|part| {
            let num_str = part.chars().take_while(|c| c.is_ascii_digit()).collect::<String>();
            num_str.parse::<u64>().ok()
        })
        .collect()
}

fn is_version_newer(latest: &str, current: &str) -> bool {
    let latest_parts = parse_semver(latest);
    let current_parts = parse_semver(current);

    let max_len = std::cmp::max(latest_parts.len(), current_parts.len());
    for i in 0..max_len {
        let l = latest_parts.get(i).copied().unwrap_or(0);
        let c = current_parts.get(i).copied().unwrap_or(0);
        if l > c {
            return true;
        } else if l < c {
            return false;
        }
    }
    false
}

#[tauri::command]
pub async fn check_app_update(custom_repo: Option<String>, current_version: Option<String>) -> Result<AppUpdateInfo, String> {
    let repo = custom_repo.unwrap_or_else(|| "harian12/BOBA".to_string());
    let curr_ver = current_version.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());

    let url = format!("https://api.github.com/repos/{}/releases/latest", repo);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("BOBA-Desktop-App")
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let res = client
        .get(&url)
        .header("Accept", "application/vnd.github.v3+json")
        .send()
        .await
        .map_err(|e| format!("Network request failed: {}", e))?;

    if !res.status().is_success() {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        return Err(format!("GitHub API returned {}: {}", status, body));
    }

    let json: serde_json::Value = res.json().await.map_err(|e| format!("Invalid JSON response: {}", e))?;

    let tag_name = json.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let release_name = json.get("name").and_then(|v| v.as_str()).unwrap_or(&tag_name).to_string();
    let release_notes = json.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let published_at = json.get("published_at").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let html_url = json.get("html_url").and_then(|v| v.as_str()).unwrap_or("").to_string();

    let latest_ver = if tag_name.starts_with('v') || tag_name.starts_with('V') {
        tag_name[1..].to_string()
    } else {
        tag_name.clone()
    };

    let has_update = is_version_newer(&latest_ver, &curr_ver);

    let mut assets = Vec::new();
    if let Some(arr) = json.get("assets").and_then(|a| a.as_array()) {
        for item in arr {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let download_url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let browser_download_url = item.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if !name.is_empty() {
                assets.push(ReleaseAssetInfo {
                    name,
                    size,
                    download_url,
                    browser_download_url,
                });
            }
        }
    }

    Ok(AppUpdateInfo {
        current_version: curr_ver,
        latest_version: latest_ver,
        has_update,
        release_name,
        release_notes,
        published_at,
        html_url,
        assets,
    })
}

fn validate_external_url(url: &str) -> Result<(), String> {
    if url.is_empty() || url.chars().any(char::is_control) {
        return Err("URL tidak valid.".to_string());
    }

    let scheme_end = url
        .find("://")
        .ok_or_else(|| "Hanya URL http:// atau https:// yang diizinkan.".to_string())?;
    let scheme = url[..scheme_end].to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err("Hanya URL http:// atau https:// yang diizinkan.".to_string());
    }

    let authority = url[scheme_end + 3..]
        .split(|character| matches!(character, '/' | '?' | '#'))
        .next()
        .unwrap_or_default();
    if authority.is_empty() {
        return Err("URL tidak valid.".to_string());
    }

    Ok(())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    validate_external_url(&url)?;

    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Gagal membuka URL: {}", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Gagal membuka URL: {}", e))?;
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Gagal membuka URL: {}", e))?;
    }
    Ok(())
}

// --- DBMS Commands ---

async fn resolve_db_config_with_tunnel_shared(
    app: &AppHandle,
    ssh_manager: &Arc<SshManager>,
    current_vault: &Arc<Mutex<VaultData>>,
    mut config: crate::dbms::DbConnectionConfig,
    force_reconnect_ssh: bool,
) -> Result<crate::dbms::DbConnectionConfig, String> {
    if config.ssh_tunnel_enabled != Some(true) {
        return Ok(config);
    }
    let engine = config.engine.to_lowercase();
    if engine == "sqlite" || engine == "mongodb" {
        return Ok(config);
    }

    let ssh_sid = config
        .ssh_session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SSH Tunneling aktif, tetapi sesi SSH belum dipilih.".to_string())?
        .to_string();

    let tunnel_sess_id = format!("db_ssh_{}", ssh_sid);
    // Do NOT tear down the shared SSH session or unrelated DB tunnels when a single
    // job asks for force_reconnect_ssh. Only tear down the specific target tunnel if
    // the caller requested a reconnect AND no other job owns it.
    let remote_host = config
        .host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("127.0.0.1")
        .to_string();
    let default_port = match engine.as_str() {
        "postgres" | "postgresql" => 5432,
        "redis" => 6379,
        _ => 3306,
    };
    let remote_port = config.port.unwrap_or(default_port);

    if force_reconnect_ssh && !ssh_manager.has_active_session(&tunnel_sess_id) {
        for t in ssh_manager.list_active_tunnels(Some(&tunnel_sess_id)) {
            let _ = ssh_manager.stop_tunnel(&t.tunnel_id).await;
        }
        ssh_manager.close(&tunnel_sess_id);
    }

    if !ssh_manager.has_active_session(&tunnel_sess_id) {
        let (sess_cfg, key_opt, jump_hops) = {
            let vault = current_vault.lock();
            let sess = vault
                .sessions
                .iter()
                .find(|s| s.id == ssh_sid)
                .cloned()
                .ok_or_else(|| "Sesi SSH untuk tunnel database tidak ditemukan di Vault.".to_string())?;
            let key = if sess.auth_type == "key" {
                sess.key_id
                    .as_ref()
                    .and_then(|kid| vault.keys.iter().find(|k| &k.id == kid).cloned())
            } else {
                None
            };
            let mut visited = std::collections::HashSet::new();
            visited.insert(sess.id.clone());
            let mut rev_hops = Vec::new();
            let mut cur_jump = sess.jump_host_id.clone();
            while let Some(jid) = cur_jump {
                if !visited.insert(jid.clone()) {
                    return Err("Terdeteksi loop pada konfigurasi ProxyJump SSH.".to_string());
                }
                if rev_hops.len() >= crate::ssh_session::MAX_JUMP_HOPS {
                    return Err("Rantai ProxyJump melebihi batas maksimal 3 hop.".to_string());
                }
                let j_sess = vault
                    .sessions
                    .iter()
                    .find(|s| s.id == jid)
                    .ok_or_else(|| "Jump host pada sesi SSH tunnel tidak ditemukan di Vault.".to_string())?;
                let j_key = if j_sess.auth_type == "key" {
                    let kid = j_sess.key_id.as_ref().ok_or_else(|| {
                        format!(
                            "Jump host \"{}\" memakai auth key tetapi belum memiliki SSH Key.",
                            j_sess.name
                        )
                    })?;
                    Some(vault.keys.iter().find(|k| &k.id == kid).ok_or_else(|| {
                        format!(
                            "SSH Key untuk jump host \"{}\" tidak ditemukan di Vault.",
                            j_sess.name
                        )
                    })?)
                } else {
                    None
                };
                rev_hops.push(crate::ssh_session::JumpHop {
                    host: j_sess.host.clone(),
                    port: j_sess.port,
                    username: j_sess.username.clone(),
                    password: if j_sess.auth_type == "password" { j_sess.password.clone() } else { None },
                    private_key: j_key.map(|k| k.private_key.clone()),
                    passphrase: j_key.and_then(|k| k.passphrase.clone()),
                });
                cur_jump = j_sess.jump_host_id.clone();
            }
            rev_hops.reverse();
            (sess, key, if rev_hops.is_empty() { None } else { Some(rev_hops) })
        };

        ssh_manager
            .connect_async(
                app.clone(),
                tunnel_sess_id.clone(),
                sess_cfg.host,
                sess_cfg.port,
                sess_cfg.username,
                sess_cfg.password,
                key_opt.as_ref().map(|k| k.private_key.clone()),
                key_opt.and_then(|k| k.passphrase),
                80,
                24,
                sess_cfg.sftp_sudo,
                sess_cfg.sftp_sudo_command,
                jump_hops,
            )
            .await
            .map_err(|e| format!("Gagal membuka koneksi SSH untuk tunnel database: {}", e))?;
    }

    let existing = ssh_manager
        .list_active_tunnels(Some(&tunnel_sess_id))
        .into_iter()
        .find(|t| t.remote_host == remote_host && t.remote_port == remote_port);

    let local_port = if let Some(t) = existing {
        t.local_port
    } else {
        let tunnel_id = format!("db_tun_{}_{}_{}", ssh_sid, remote_host, remote_port);
        match ssh_manager
            .start_tunnel(
                &tunnel_sess_id,
                &tunnel_id,
                &format!("DB: {}", config.name),
                "127.0.0.1",
                0,
                &remote_host,
                remote_port,
            )
            .await
        {
            Ok(info) => info.local_port,
            Err(_) => {
                // Handle concurrent creation race by re-checking active tunnels
                ssh_manager
                    .list_active_tunnels(Some(&tunnel_sess_id))
                    .into_iter()
                    .find(|t| t.tunnel_id == tunnel_id || (t.remote_host == remote_host && t.remote_port == remote_port))
                    .map(|t| t.local_port)
                    .ok_or_else(|| format!("Gagal membuka SSH tunnel untuk {}:{}", remote_host, remote_port))?
            }
        }
    };

    config.host = Some("127.0.0.1".to_string());
    config.port = Some(local_port);
    Ok(config)
}

async fn resolve_db_config_with_tunnel(
    app: &AppHandle,
    state: &AppState,
    config: crate::dbms::DbConnectionConfig,
) -> Result<crate::dbms::DbConnectionConfig, String> {
    resolve_db_config_with_tunnel_shared(
        app,
        &state.ssh_manager,
        &state.current_vault,
        config,
        false,
    )
    .await
}

#[tauri::command]
pub async fn dbms_test_connection(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
) -> Result<String, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.test_connection(&resolved).await
}

#[tauri::command]
pub async fn dbms_get_schema_overview(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    selected_db: Option<String>,
) -> Result<crate::dbms::DbSchemaOverview, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.get_schema_overview(&resolved, selected_db).await
}

#[tauri::command]
pub async fn dbms_execute_query(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    selected_db: Option<String>,
    query: String,
    query_id: Option<String>,
) -> Result<Vec<crate::dbms::DbQueryResult>, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state
        .dbms_manager
        .execute_query_with_id(&resolved, selected_db, &query, query_id.as_deref())
        .await
}

#[tauri::command]
pub async fn dbms_cancel_query(
    state: State<'_, AppState>,
    query_id: String,
) -> Result<bool, String> {
    state.dbms_manager.cancel_query(&query_id).await
}

#[tauri::command]
pub async fn dbms_get_server_metrics(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
) -> Result<crate::dbms::DbServerMetrics, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.get_server_metrics(&resolved).await
}

#[tauri::command]
pub async fn dbms_explain_query(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    selected_db: Option<String>,
    query: String,
) -> Result<crate::dbms::DbExplainResult, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.explain_query(&resolved, selected_db, &query).await
}

#[tauri::command]
pub async fn dbms_get_processlist(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
) -> Result<Vec<crate::dbms::DbProcessItem>, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.get_processlist(&resolved).await
}

#[tauri::command]
pub async fn dbms_kill_process(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    process_id: i64,
) -> Result<(), String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.kill_process(&resolved, process_id).await
}

#[tauri::command]
pub async fn dbms_get_foreign_keys(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    selected_db: Option<String>,
) -> Result<Vec<crate::dbms::DbForeignKeyRelation>, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.get_foreign_keys(&resolved, selected_db).await
}

#[tauri::command]
pub async fn dbms_get_database_users(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
) -> Result<Vec<crate::dbms::DbUserItem>, String> {
    let resolved = resolve_db_config_with_tunnel(&app, &state, config).await?;
    state.dbms_manager.get_database_users(&resolved).await
}

fn spawn_dump_worker_task(
    app: AppHandle,
    ssh_manager: Arc<SshManager>,
    current_vault: Arc<Mutex<VaultData>>,
    dbms_manager: Arc<DbmsManager>,
    raw_config: crate::dbms::DbConnectionConfig,
    request: crate::dbms_dump::DbDumpRequest,
    stop_signal: Arc<std::sync::atomic::AtomicU8>,
    reveal_when_done: bool,
) {
    use tauri::Emitter;

    let app_for_resolver = app.clone();
    let cfg_for_resolver = raw_config.clone();
    let resolver: crate::dbms_dump::ConfigResolver = Arc::new(move |force_reconnect| {
        let app_c = app_for_resolver.clone();
        let ssh_c = ssh_manager.clone();
        let vault_c = current_vault.clone();
        let cfg_c = cfg_for_resolver.clone();
        Box::pin(async move {
            resolve_db_config_with_tunnel_shared(&app_c, &ssh_c, &vault_c, cfg_c, force_reconnect)
                .await
        })
    });

    let app_for_events = app.clone();
    let mgr_for_events = dbms_manager.clone();
    let cb: crate::dbms_dump::ProgressCallback = Arc::new(move |evt| {
        mgr_for_events.update_dump_job_from_event(&evt);
        let _ = app_for_events.emit("dbms-dump-progress", evt);
    });

    tokio::spawn(async move {
        let res = dbms_manager
            .start_streaming_dump_with_signal(resolver, request, stop_signal, Some(cb))
            .await;

        if let Ok(summary) = res {
            if reveal_when_done && !summary.output_path.is_empty() {
                let _ = fs_reveal_in_explorer(summary.output_path).await;
            }
        }
    });
}

#[tauri::command]
pub async fn open_db_dump_window(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    active_db: Option<String>,
    tables: Vec<crate::dbms::DbTableMeta>,
    initial_selected_table: Option<String>,
) -> Result<(), String> {
    use tauri::Emitter;

    let db_part = active_db
        .as_deref()
        .or(config.database.as_deref())
        .unwrap_or("default");
    let raw_key = format!("{}_{}", config.id, db_part);
    let safe_key: String = raw_key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let win_label = format!("dbdump-{}", safe_key);

    let ctx = crate::dbms::DbDumpWindowContext {
        window_key: safe_key.clone(),
        config: config.clone(),
        active_db: active_db.clone(),
        tables,
        initial_selected_table,
    };
    state
        .dbms_manager
        .set_dump_window_context(safe_key.clone(), ctx.clone());

    if let Some(existing_win) = app_handle.get_webview_window(&win_label) {
        let _ = app_handle.emit("dbms-dump-window-context", &ctx);
        let _ = existing_win.unminimize();
        let _ = existing_win.set_focus();
        return Ok(());
    }

    let url_str = format!("index.html?window=dbdump&key={}", safe_key);
    let win_title = format!("BOBA Database Dump - {} ({})", config.name, db_part);

    tauri::WebviewWindowBuilder::new(
        &app_handle,
        &win_label,
        tauri::WebviewUrl::App(url_str.into()),
    )
    .title(win_title)
    .inner_size(980.0, 720.0)
    .min_inner_size(760.0, 560.0)
    .maximized(true)
    .resizable(true)
    .decorations(false)
    .shadow(true)
    .build()
    .map_err(|e| format!("Gagal membuka window Database Dump: {}", e))?;

    Ok(())
}

#[tauri::command]
pub fn dbms_get_dump_window_context(
    state: State<'_, AppState>,
    window_key: String,
) -> Result<Option<crate::dbms::DbDumpWindowContext>, String> {
    Ok(state.dbms_manager.get_dump_window_context(&window_key))
}

#[tauri::command]
pub async fn open_db_import_window(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    active_db: Option<String>,
    tables: Vec<crate::dbms::DbTableMeta>,
) -> Result<String, String> {
    use tauri::Emitter;

    let db_part = active_db
        .as_deref()
        .or(config.database.as_deref())
        .unwrap_or("default");
    let raw_key = format!("{}_{}", config.id, db_part);
    let safe_key: String = raw_key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let win_label = format!("dbimport-{}", safe_key);

    let is_sqlite = config.engine.eq_ignore_ascii_case("sqlite");
    let current_limit = if is_sqlite {
        state.dbms_manager.set_import_window_limit(&safe_key, 1);
        1
    } else {
        state.dbms_manager.get_import_window_limit(&safe_key)
    };
    let ctx = crate::dbms::DbImportWindowContext {
        window_key: safe_key.clone(),
        config: config.clone(),
        active_db: active_db.clone(),
        tables,
        max_concurrent_files: current_limit,
    };
    state
        .dbms_manager
        .set_import_window_context(safe_key.clone(), ctx.clone());

    if let Some(existing_win) = app_handle.get_webview_window(&win_label) {
        let _ = app_handle.emit("dbms-import-window-context", &ctx);
        let _ = existing_win.unminimize();
        let _ = existing_win.set_focus();
        return Ok(safe_key);
    }

    let url_str = format!("index.html?window=dbimport&key={}", safe_key);
    let win_title = format!("BOBA Database Import - {} ({})", config.name, db_part);

    tauri::WebviewWindowBuilder::new(
        &app_handle,
        &win_label,
        tauri::WebviewUrl::App(url_str.into()),
    )
    .title(win_title)
    .inner_size(1060.0, 740.0)
    .min_inner_size(820.0, 580.0)
    .maximized(true)
    .resizable(true)
    .decorations(false)
    .shadow(true)
    .build()
    .map_err(|e| format!("Gagal membuka window Database Import: {}", e))?;

    Ok(safe_key)
}

#[tauri::command]
pub fn dbms_get_import_window_context(
    state: State<'_, AppState>,
    window_key: String,
) -> Result<Option<crate::dbms::DbImportWindowContext>, String> {
    Ok(state.dbms_manager.get_import_window_context(&window_key))
}

#[tauri::command]
pub async fn dbms_dispatch_dump(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    request: crate::dbms_dump::DbDumpRequest,
    database_name: String,
    reveal_when_done: bool,
) -> Result<crate::dbms::DbDumpJobInfo, String> {
    let estimated_total_rows: u64 = request
        .tables
        .iter()
        .filter_map(|t| t.estimated_rows)
        .filter(|&c| c > 0)
        .map(|c| c as u64)
        .sum();

    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let info = crate::dbms::DbDumpJobInfo {
        id: request.dump_id.clone(),
        connection_name: config.name.clone(),
        engine: config.engine.to_uppercase(),
        database_name,
        split_mode: request.split_mode.clone(),
        compress_gzip: request.compress_gzip,
        current_table: request
            .tables
            .first()
            .map(|t| t.name.clone())
            .unwrap_or_default(),
        completed_tables: 0,
        total_tables: request.tables.len(),
        dumped_rows: 0,
        estimated_total_rows,
        bytes_written: 0,
        elapsed_ms: 0,
        rows_per_sec: 0,
        percent: 0,
        status: "running".to_string(),
        retry_attempt: 0,
        max_retries: request.auto_retry_count.unwrap_or(5),
        can_resume: true,
        output_path: request.output_path.clone(),
        message: "Menghubungkan stream Rust ke database...".to_string(),
        reveal_when_done,
        started_at_ms: now_ms,
    };

    let stop_signal = state
        .dbms_manager
        .try_register_dump_signal(&request.dump_id, &request.output_path)?;

    state
        .dbms_manager
        .upsert_dump_job(info.clone(), config.clone(), request.clone());

    spawn_dump_worker_task(
        app,
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        state.dbms_manager.clone(),
        config,
        request,
        stop_signal,
        reveal_when_done,
    );

    Ok(info)
}

#[tauri::command]
pub async fn dbms_resume_dump(
    app: AppHandle,
    state: State<'_, AppState>,
    dump_id: String,
) -> Result<crate::dbms::DbDumpJobInfo, String> {
    let (mut info, config, mut request) = state
        .dbms_manager
        .get_stored_dump_job(&dump_id)
        .ok_or_else(|| "Data job dump tidak ditemukan di memori.".to_string())?;

    if matches!(info.status.as_str(), "running" | "reconnecting") {
        return Ok(info);
    }

    request.resume = Some(true);
    info.status = "running".to_string();
    info.retry_attempt = 0;
    info.message = "Melanjutkan proses dump dari checkpoint terakhir...".to_string();

    let reveal = info.reveal_when_done;
    let stop_signal = state
        .dbms_manager
        .try_register_dump_signal(&request.dump_id, &request.output_path)?;

    state
        .dbms_manager
        .upsert_dump_job(info.clone(), config.clone(), request.clone());

    spawn_dump_worker_task(
        app,
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        state.dbms_manager.clone(),
        config,
        request,
        stop_signal,
        reveal,
    );

    Ok(info)
}

#[tauri::command]
pub async fn dbms_start_dump(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    request: crate::dbms_dump::DbDumpRequest,
) -> Result<crate::dbms_dump::DbDumpSummary, String> {
    use tauri::Emitter;
    let ssh_manager = state.ssh_manager.clone();
    let current_vault = state.current_vault.clone();
    let app_for_resolver = app.clone();
    let raw_cfg = config.clone();

    let resolver: crate::dbms_dump::ConfigResolver = Arc::new(move |force_reconnect| {
        let app_c = app_for_resolver.clone();
        let ssh_c = ssh_manager.clone();
        let vault_c = current_vault.clone();
        let cfg_c = raw_cfg.clone();
        Box::pin(async move {
            resolve_db_config_with_tunnel_shared(&app_c, &ssh_c, &vault_c, cfg_c, force_reconnect)
                .await
        })
    });

    let app_for_events = app.clone();
    let mgr_for_events = state.dbms_manager.clone();
    let cb: crate::dbms_dump::ProgressCallback = std::sync::Arc::new(move |evt| {
        mgr_for_events.update_dump_job_from_event(&evt);
        let _ = app_for_events.emit("dbms-dump-progress", evt);
    });
    state
        .dbms_manager
        .start_streaming_dump(resolver, request, Some(cb))
        .await
}

fn import_event_from_info(info: &crate::dbms::DbImportJobInfo) -> crate::dbms_import::DbImportProgressEvent {
    crate::dbms_import::DbImportProgressEvent {
        import_id: info.id.clone(),
        status: info.status.clone(),
        bytes_read: info.bytes_read,
        total_bytes: info.total_bytes,
        statements_done: info.statements_done,
        statements_failed: info.statements_failed,
        rows_affected: info.rows_affected,
        elapsed_ms: info.elapsed_ms,
        rows_per_sec: info.rows_per_sec,
        percent: info.percent,
        resume_offset: info.resume_offset,
        can_resume: info.can_resume,
        retry_attempt: info.retry_attempt,
        max_retries: info.max_retries,
        current_statement_secs: info.current_statement_secs,
        message: info.message.clone(),
        error_log_path: info.error_log_path.clone(),
    }
}

fn emit_import_job_event(app: &AppHandle, info: &crate::dbms::DbImportJobInfo) {
    use tauri::Emitter;
    let _ = app.emit("dbms-import-progress", import_event_from_info(info));
}

fn pump_import_queue(
    app: AppHandle,
    dbms_manager: Arc<DbmsManager>,
    ssh_manager: Arc<SshManager>,
    current_vault: Arc<Mutex<VaultData>>,
    window_key: String,
) {
    use tauri::Emitter;

    let claimed = dbms_manager.claim_next_queued_import_jobs(&window_key);
    for (info, config, request) in claimed {
        let import_id = request.import_id.clone();
        let (epoch, stop) = match crate::dbms_import::register_import(&import_id) {
            Ok(pair) => pair,
            Err(err) => {
                if let Some(updated) = dbms_manager.mark_import_job_error(&import_id, err) {
                    emit_import_job_event(&app, &updated);
                }
                continue;
            }
        };

        emit_import_job_event(&app, &info);

        let app_for_resolver = app.clone();
        let ssh_for_resolver = ssh_manager.clone();
        let vault_for_resolver = current_vault.clone();
        let cfg_for_resolver = config.clone();
        let resolver: crate::dbms_dump::ConfigResolver = Arc::new(move |force_reconnect| {
            let app_c = app_for_resolver.clone();
            let ssh_c = ssh_for_resolver.clone();
            let vault_c = vault_for_resolver.clone();
            let cfg_c = cfg_for_resolver.clone();
            Box::pin(async move {
                resolve_db_config_with_tunnel_shared(&app_c, &ssh_c, &vault_c, cfg_c, force_reconnect)
                    .await
            })
        });

        let app_for_events = app.clone();
        let dbms_for_events = dbms_manager.clone();
        let cb: crate::dbms_import::ImportCallback = Arc::new(move |evt| {
            let out = dbms_for_events
                .update_import_job_from_event(&evt)
                .unwrap_or(evt);
            let _ = app_for_events.emit("dbms-import-progress", out);
        });

        let app_after = app.clone();
        let dbms_after = dbms_manager.clone();
        let ssh_after = ssh_manager.clone();
        let vault_after = current_vault.clone();
        let wk_after = window_key.clone();
        tokio::spawn(async move {
            let path_check = request.file_path.clone();
            let exists = tokio::task::spawn_blocking(move || std::path::Path::new(&path_check).is_file())
                .await
                .unwrap_or(false);
            if !exists {
                crate::dbms_import::unregister_import_if_matches(&import_id, epoch);
                let msg = format!("File tidak ditemukan: {}", request.file_path);
                if let Some(updated) = dbms_after.mark_import_job_error(&import_id, msg) {
                    emit_import_job_event(&app_after, &updated);
                }
            } else {
                crate::dbms_import::run_import_registered(resolver, request, epoch, stop, cb).await;
                crate::dbms_import::unregister_import_if_matches(&import_id, epoch);
            }
            pump_import_queue(app_after, dbms_after, ssh_after, vault_after, wk_after);
        });
    }
}

fn make_import_window_key(config: &crate::dbms::DbConnectionConfig, active_db: Option<&str>) -> String {
    let db_part = active_db.or(config.database.as_deref()).unwrap_or("default");
    let raw_key = format!("{}_{}", config.id, db_part);
    raw_key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[tauri::command]
pub async fn dbms_import_start(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    request: crate::dbms_import::DbImportRequest,
) -> Result<(), String> {
    use tauri::Emitter;

    let path_check = request.file_path.clone();
    let total_bytes = tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&path_check)
            .map_err(|_| format!("File tidak ditemukan: {}", path_check))?;
        if !meta.is_file() {
            return Err(format!("Bukan file valid: {}", path_check));
        }
        Ok(meta.len())
    })
    .await
    .map_err(|e| format!("Gagal memeriksa file: {}", e))??;

    let window_key = make_import_window_key(&config, request.selected_db.as_deref());
    let file_name = std::path::Path::new(&request.file_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| request.file_path.clone());
    let db_name = request
        .selected_db
        .clone()
        .or_else(|| config.database.clone())
        .unwrap_or_else(|| "default".to_string());
    let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    let info = crate::dbms::DbImportJobInfo {
        id: request.import_id.clone(),
        window_key: window_key.clone(),
        connection_name: config.name.clone(),
        engine: config.engine.clone(),
        database_name: db_name,
        file_path: request.file_path.clone(),
        file_name,
        mode: request.mode.clone().unwrap_or_else(|| "sql".to_string()),
        target_table: request.target_table.clone(),
        status: "running".to_string(),
        bytes_read: request.start_offset.unwrap_or(0),
        total_bytes,
        statements_done: 0,
        statements_failed: 0,
        rows_affected: 0,
        elapsed_ms: 0,
        rows_per_sec: 0,
        percent: 0,
        resume_offset: request.start_offset.unwrap_or(0),
        can_resume: false,
        retry_attempt: 0,
        max_retries: 5,
        current_statement_secs: 0,
        message: "Memulai import...".to_string(),
        error_log_path: if request.on_error.as_deref() == Some("skip") {
            format!("{}.import-errors.log", request.file_path)
        } else {
            String::new()
        },
        started_at_ms: now_ms,
        parallel_workers: request.parallel_workers.unwrap_or(1).clamp(1, 4),
        run_start_bytes: request.start_offset.unwrap_or(0),
        run_start_elapsed_ms: 0,
    };

    let accepted = state
        .dbms_manager
        .enqueue_import_jobs(vec![(info.clone(), config.clone(), request.clone())]);
    if accepted.is_empty() {
        return Err("File ini sedang antri atau berjalan di database ini".to_string());
    }

    let (epoch, stop) = match crate::dbms_import::register_import(&request.import_id) {
        Ok(pair) => pair,
        Err(e) => {
            state.dbms_manager.remove_import_job(&request.import_id);
            return Err(e);
        }
    };
    emit_import_job_event(&app, &info);

    let ssh_manager = state.ssh_manager.clone();
    let current_vault = state.current_vault.clone();
    let app_for_resolver = app.clone();
    let cfg_for_resolver = config.clone();
    let resolver: crate::dbms_dump::ConfigResolver = Arc::new(move |force_reconnect| {
        let app_c = app_for_resolver.clone();
        let ssh_c = ssh_manager.clone();
        let vault_c = current_vault.clone();
        let cfg_c = cfg_for_resolver.clone();
        Box::pin(async move {
            resolve_db_config_with_tunnel_shared(&app_c, &ssh_c, &vault_c, cfg_c, force_reconnect)
                .await
        })
    });

    let app_for_events = app.clone();
    let dbms_for_events = state.dbms_manager.clone();
    let cb: crate::dbms_import::ImportCallback = Arc::new(move |evt| {
        let out = dbms_for_events
            .update_import_job_from_event(&evt)
            .unwrap_or(evt);
        let _ = app_for_events.emit("dbms-import-progress", out);
    });

    let import_id = request.import_id.clone();
    tokio::spawn(async move {
        crate::dbms_import::run_import_registered(resolver, request, epoch, stop, cb).await;
        crate::dbms_import::unregister_import_if_matches(&import_id, epoch);
    });
    Ok(())
}

#[tauri::command]
pub async fn dbms_import_enqueue_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    window_key: String,
    config: crate::dbms::DbConnectionConfig,
    requests: Vec<crate::dbms_import::DbImportRequest>,
    max_concurrent_files: Option<u8>,
) -> Result<Vec<crate::dbms::DbImportJobInfo>, String> {
    if requests.is_empty() {
        return Err("Tidak ada file yang dipilih untuk diimport".to_string());
    }
    let is_sqlite = config.engine.eq_ignore_ascii_case("sqlite");
    let limit = if is_sqlite {
        1
    } else {
        max_concurrent_files.unwrap_or(1).clamp(1, 4) as usize
    };
    state.dbms_manager.set_import_window_limit(&window_key, limit);

    let file_paths: Vec<String> = requests.iter().map(|r| r.file_path.clone()).collect();
    let file_sizes = tokio::task::spawn_blocking(move || -> Result<Vec<u64>, String> {
        let mut sizes = Vec::with_capacity(file_paths.len());
        for p in file_paths {
            let meta = std::fs::metadata(&p)
                .map_err(|e| format!("File tidak dapat diakses '{}': {}", p, e))?;
            if !meta.is_file() {
                return Err(format!("Bukan file valid: {}", p));
            }
            sizes.push(meta.len());
        }
        Ok(sizes)
    })
    .await
    .map_err(|e| format!("Gagal membaca metadata file: {}", e))??;

    let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    let mut items = Vec::with_capacity(requests.len());
    for (req, total_bytes) in requests.into_iter().zip(file_sizes.into_iter()) {
        let file_name = std::path::Path::new(&req.file_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| req.file_path.clone());
        let db_name = req
            .selected_db
            .clone()
            .or_else(|| config.database.clone())
            .unwrap_or_else(|| "default".to_string());
        let mode = req.mode.clone().unwrap_or_else(|| "sql".to_string());
        let info = crate::dbms::DbImportJobInfo {
            id: req.import_id.clone(),
            window_key: window_key.clone(),
            connection_name: config.name.clone(),
            engine: config.engine.clone(),
            database_name: db_name,
            file_path: req.file_path.clone(),
            file_name,
            mode,
            target_table: req.target_table.clone(),
            status: "queued".to_string(),
            bytes_read: req.start_offset.unwrap_or(0),
            total_bytes,
            statements_done: 0,
            statements_failed: 0,
            rows_affected: 0,
            elapsed_ms: 0,
            rows_per_sec: 0,
            percent: 0,
            resume_offset: req.start_offset.unwrap_or(0),
            can_resume: false,
            retry_attempt: 0,
            max_retries: 5,
            current_statement_secs: 0,
            message: "Menunggu giliran di antrian...".to_string(),
            error_log_path: if req.on_error.as_deref() == Some("skip") {
                format!("{}.import-errors.log", req.file_path)
            } else {
                String::new()
            },
            started_at_ms: now_ms,
            parallel_workers: if is_sqlite {
                1
            } else {
                req.parallel_workers.unwrap_or(1).clamp(1, 4)
            },
            run_start_bytes: req.start_offset.unwrap_or(0),
            run_start_elapsed_ms: 0,
        };
        items.push((info, config.clone(), req));
    }

    let enqueued_ids = state.dbms_manager.enqueue_import_jobs(items);
    if enqueued_ids.is_empty() {
        return Err("Semua file yang dipilih sedang antri atau berjalan di database ini.".to_string());
    }

    pump_import_queue(
        app,
        state.dbms_manager.clone(),
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        window_key,
    );

    let all_jobs = state.dbms_manager.list_import_jobs();
    let result = all_jobs
        .into_iter()
        .filter(|j| enqueued_ids.contains(&j.id))
        .collect();
    Ok(result)
}

#[tauri::command]
pub async fn dbms_import_set_concurrency(
    app: AppHandle,
    state: State<'_, AppState>,
    window_key: String,
    max_concurrent_files: u8,
) -> Result<(), String> {
    let is_sqlite = state
        .dbms_manager
        .get_import_window_context(&window_key)
        .map(|ctx| ctx.config.engine.eq_ignore_ascii_case("sqlite"))
        .unwrap_or(false);
    let clamped = if is_sqlite {
        1
    } else {
        max_concurrent_files.clamp(1, 4) as usize
    };
    state.dbms_manager.set_import_window_limit(&window_key, clamped);
    pump_import_queue(
        app,
        state.dbms_manager.clone(),
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        window_key,
    );
    Ok(())
}

#[tauri::command]
pub async fn dbms_import_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    import_id: String,
) -> Result<crate::dbms::DbImportJobInfo, String> {
    let info = state.dbms_manager.prepare_resume_import_job(&import_id)?;
    emit_import_job_event(&app, &info);
    pump_import_queue(
        app,
        state.dbms_manager.clone(),
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        info.window_key.clone(),
    );
    Ok(state
        .dbms_manager
        .get_import_job_info(&import_id)
        .unwrap_or(info))
}

#[tauri::command]
pub async fn dbms_import_stop_window(
    app: AppHandle,
    state: State<'_, AppState>,
    window_key: String,
    cancel: bool,
) -> Result<usize, String> {
    let (updated_queued, active_ids) = state
        .dbms_manager
        .stop_window_import_jobs(&window_key, cancel);
    for info in &updated_queued {
        emit_import_job_event(&app, info);
    }
    let mut count = updated_queued.len();
    for id in active_ids {
        if crate::dbms_import::stop_import(&id, cancel) {
            count += 1;
        } else if let Some(updated) = state.dbms_manager.force_stop_stale_import_job(&id, cancel) {
            emit_import_job_event(&app, &updated);
            count += 1;
        }
    }
    Ok(count)
}

#[tauri::command]
pub async fn dbms_import_scan_folder(
    folder_path: String,
) -> Result<Vec<crate::dbms_import::ScannedImportFile>, String> {
    if !std::path::Path::new(&folder_path).is_dir() {
        return Err(format!("Folder tidak ditemukan: {}", folder_path));
    }
    tokio::task::spawn_blocking(move || crate::dbms_import::scan_import_folder(&folder_path))
        .await
        .map_err(|e| format!("Gagal memindai folder import: {}", e))?
}

#[tauri::command]
pub async fn dbms_import_inspect_files(
    paths: Vec<String>,
) -> Result<Vec<crate::dbms_import::ScannedImportFile>, String> {
    tokio::task::spawn_blocking(move || crate::dbms_import::inspect_import_files(&paths))
        .await
        .map_err(|e| format!("Gagal membaca metadata file import: {}", e))
}

#[tauri::command]
pub fn dbms_list_import_jobs(
    state: State<'_, AppState>,
) -> Result<Vec<crate::dbms::DbImportJobInfo>, String> {
    Ok(state.dbms_manager.list_import_jobs())
}

#[tauri::command]
pub fn dbms_remove_import_job(
    state: State<'_, AppState>,
    import_id: String,
) -> Result<bool, String> {
    Ok(state.dbms_manager.remove_import_job(&import_id))
}

#[tauri::command]
pub fn dbms_clear_finished_import_jobs(state: State<'_, AppState>) -> Result<(), String> {
    state.dbms_manager.clear_finished_import_jobs();
    Ok(())
}

#[tauri::command]
pub async fn dbms_import_preview_csv(
    file_path: String,
    delimiter: Option<String>,
) -> Result<crate::dbms_import::CsvPreview, String> {
    if !std::path::Path::new(&file_path).is_file() {
        return Err(format!("File tidak ditemukan: {}", file_path));
    }
    tokio::task::spawn_blocking(move || {
        crate::dbms_import::preview_csv(&file_path, delimiter.as_deref())
    })
    .await
    .map_err(|e| format!("Gagal membaca preview CSV: {}", e))?
}

#[tauri::command]
pub async fn dbms_import_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    import_id: String,
    cancel: bool,
) -> Result<bool, String> {
    if let Some(updated) = state.dbms_manager.stop_pending_import_job(&import_id, cancel) {
        emit_import_job_event(&app, &updated);
        return Ok(true);
    }
    if crate::dbms_import::stop_import(&import_id, cancel) {
        return Ok(true);
    }
    if let Some(updated) = state.dbms_manager.force_stop_stale_import_job(&import_id, cancel) {
        emit_import_job_event(&app, &updated);
        return Ok(true);
    }
    Ok(false)
}

#[tauri::command]
pub async fn dbms_pause_dump(
    state: State<'_, AppState>,
    dump_id: String,
) -> Result<bool, String> {
    Ok(state.dbms_manager.pause_streaming_dump(&dump_id))
}

#[tauri::command]
pub async fn dbms_cancel_dump(
    app: AppHandle,
    state: State<'_, AppState>,
    dump_id: String,
) -> Result<bool, String> {
    use tauri::Emitter;
    let ok = state.dbms_manager.cancel_streaming_dump(&dump_id);
    if ok {
        if let Some((info, _, _)) = state.dbms_manager.get_stored_dump_job(&dump_id) {
            if info.status == "cancelled" {
                let _ = app.emit(
                    "dbms-dump-progress",
                    crate::dbms_dump::DbDumpProgressEvent {
                        dump_id,
                        current_table: String::new(),
                        completed_tables: info.completed_tables,
                        total_tables: info.total_tables,
                        dumped_rows: info.dumped_rows,
                        estimated_total_rows: info.estimated_total_rows,
                        bytes_written: info.bytes_written,
                        elapsed_ms: info.elapsed_ms,
                        rows_per_sec: 0,
                        percent: 0,
                        status: "cancelled".to_string(),
                        retry_attempt: 0,
                        max_retries: info.max_retries,
                        can_resume: false,
                        output_path: info.output_path,
                        message: info.message,
                    },
                );
            }
        }
    }
    Ok(ok)
}

#[tauri::command]
pub fn dbms_list_dump_jobs(
    state: State<'_, AppState>,
) -> Result<Vec<crate::dbms::DbDumpJobInfo>, String> {
    Ok(state.dbms_manager.list_dump_jobs())
}

#[tauri::command]
pub fn dbms_remove_dump_job(
    state: State<'_, AppState>,
    dump_id: String,
    delete_checkpoint: Option<bool>,
) -> Result<bool, String> {
    Ok(state
        .dbms_manager
        .remove_dump_job(&dump_id, delete_checkpoint.unwrap_or(false)))
}

#[tauri::command]
pub fn dbms_clear_finished_dump_jobs(state: State<'_, AppState>) -> Result<(), String> {
    state.dbms_manager.clear_finished_dump_jobs();
    Ok(())
}

#[tauri::command]
pub fn dbms_inspect_dump_checkpoint(
    output_path: String,
) -> Result<crate::dbms_dump::DbCheckpointInfo, String> {
    Ok(crate::dbms_dump::inspect_checkpoint_on_disk(&output_path))
}

// --- Direct Database Migration (Server A -> Server B) ---

fn spawn_migrate_job(
    app: AppHandle,
    dbms_manager: Arc<DbmsManager>,
    ssh_manager: Arc<SshManager>,
    current_vault: Arc<Mutex<VaultData>>,
    source_config: crate::dbms::DbConnectionConfig,
    target_config: crate::dbms::DbConnectionConfig,
    request: crate::dbms_migrate::DbMigrateRequest,
    epoch: u64,
    stop_signal: Arc<std::sync::atomic::AtomicU8>,
) {
    use tauri::Emitter;
    let src_app = app.clone();
    let src_ssh = ssh_manager.clone();
    let src_vault = current_vault.clone();
    let src_raw = source_config.clone();
    let source_resolver: crate::dbms_dump::ConfigResolver = Arc::new(move |force_reconnect| {
        let a = src_app.clone();
        let s = src_ssh.clone();
        let v = src_vault.clone();
        let c = src_raw.clone();
        Box::pin(async move {
            resolve_db_config_with_tunnel_shared(&a, &s, &v, c, force_reconnect).await
        })
    });

    let tgt_app = app.clone();
    let tgt_ssh = ssh_manager;
    let tgt_vault = current_vault;
    let tgt_raw = target_config.clone();
    let target_resolver: crate::dbms_dump::ConfigResolver = Arc::new(move |force_reconnect| {
        let a = tgt_app.clone();
        let s = tgt_ssh.clone();
        let v = tgt_vault.clone();
        let c = tgt_raw.clone();
        Box::pin(async move {
            resolve_db_config_with_tunnel_shared(&a, &s, &v, c, force_reconnect).await
        })
    });

    let app_evt = app.clone();
    let mgr_evt = dbms_manager.clone();
    let cb: crate::dbms_migrate::MigrateProgressCallback = Arc::new(move |evt| {
        mgr_evt.update_migrate_job_from_event(&evt);
        let _ = app_evt.emit("dbms-migrate-progress", evt);
    });

    tauri::async_runtime::spawn(async move {
        let _ = crate::dbms_migrate::run_migration_registered(
            epoch,
            stop_signal,
            source_resolver,
            target_resolver,
            request,
            Some(cb),
        )
        .await;
    });
}

#[tauri::command]
pub async fn open_db_migrate_window(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    source_config: crate::dbms::DbConnectionConfig,
    source_active_db: Option<String>,
    source_tables: Vec<crate::dbms::DbTableMeta>,
    available_connections: Vec<crate::dbms::DbConnectionConfig>,
) -> Result<String, String> {
    use tauri::Emitter;

    let db_part = source_active_db
        .as_deref()
        .or(source_config.database.as_deref())
        .or(source_config.sqlite_path.as_deref())
        .unwrap_or("default")
        .to_string();
    let raw_key = format!("{}_{}", source_config.id, db_part);
    let sanitized: String = raw_key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    use sha2::Digest;
    let hash_hex = hex::encode(sha2::Sha256::digest(raw_key.as_bytes()));
    let safe_key = format!("{}_{}", sanitized, &hash_hex[..10]);
    let win_label = format!("dbmigrate-{}", safe_key);

    let ctx = crate::dbms::DbMigrateWindowContext {
        window_key: safe_key.clone(),
        source_config: source_config.clone(),
        source_active_db,
        source_tables,
        available_connections,
    };
    state
        .dbms_manager
        .set_migrate_window_context(safe_key.clone(), ctx.clone());

    if let Some(existing_win) = app_handle.get_webview_window(&win_label) {
        let _ = app_handle.emit_to(&win_label, "dbms-migrate-window-context", &ctx);
        let _ = existing_win.unminimize();
        let _ = existing_win.set_focus();
        return Ok(safe_key);
    }

    let url_str = format!("index.html?window=dbmigrate&key={}", safe_key);
    let win_title = format!("BOBA Database Migration - {} ({})", source_config.name, db_part);

    tauri::WebviewWindowBuilder::new(
        &app_handle,
        &win_label,
        tauri::WebviewUrl::App(url_str.into()),
    )
    .title(win_title)
    .inner_size(1140.0, 760.0)
    .min_inner_size(860.0, 600.0)
    .maximized(true)
    .resizable(true)
    .decorations(false)
    .shadow(true)
    .build()
    .map_err(|e| format!("Gagal membuka window Database Migration: {}", e))?;

    Ok(safe_key)
}

#[tauri::command]
pub fn dbms_get_migrate_window_context(
    state: State<'_, AppState>,
    window_key: String,
) -> Result<Option<crate::dbms::DbMigrateWindowContext>, String> {
    Ok(state.dbms_manager.get_migrate_window_context(&window_key))
}

#[tauri::command]
pub async fn dbms_inspect_migrate_objects(
    app: AppHandle,
    state: State<'_, AppState>,
    config: crate::dbms::DbConnectionConfig,
    db_name: Option<String>,
) -> Result<crate::dbms_migrate::DbMigrateObjectsSummary, String> {
    let resolved = resolve_db_config_with_tunnel_shared(
        &app,
        &state.ssh_manager,
        &state.current_vault,
        config,
        false,
    )
    .await?;
    crate::dbms_migrate::inspect_migrate_objects(&resolved, db_name.as_deref()).await
}

#[tauri::command]
pub async fn dbms_start_migrate(
    app: AppHandle,
    state: State<'_, AppState>,
    source_config: crate::dbms::DbConnectionConfig,
    target_config: crate::dbms::DbConnectionConfig,
    mut request: crate::dbms_migrate::DbMigrateRequest,
) -> Result<crate::dbms::DbMigrateJobInfo, String> {
    use tauri::Emitter;
    crate::dbms_migrate::validate_same_engine_and_target(
        &source_config,
        request.source_db.as_deref(),
        &target_config,
        request.target_db.as_deref(),
    )?;
    if request.migrate_id.trim().is_empty() {
        request.migrate_id = format!(
            "mig_{}_{}",
            chrono::Utc::now().timestamp_millis(),
            &uuid::Uuid::new_v4().to_string()[..8]
        );
    }
    request.resume = Some(false);
    let (epoch, stop_signal) = crate::dbms_migrate::register_migration(&request.migrate_id)?;

    let want_structure = request.data_mode != "data_only";
    let total_objects = request.tables.len()
        + if want_structure {
            request.routines.len()
                + request.views.len()
                + request.triggers.len()
                + request.events.len()
        } else {
            0
        };
    let estimated_total_rows: u64 = if request.data_mode != "structure_only" {
        request
            .tables
            .iter()
            .filter_map(|t| request.table_row_hints.get(t).copied())
            .filter(|v| *v > 0)
            .map(|v| v as u64)
            .sum()
    } else {
        0
    };

    let source_db_label = request
        .source_db
        .clone()
        .or_else(|| source_config.database.clone())
        .or_else(|| source_config.sqlite_path.clone())
        .unwrap_or_default();
    let target_db_label = request
        .target_db
        .clone()
        .or_else(|| target_config.database.clone())
        .or_else(|| target_config.sqlite_path.clone())
        .unwrap_or_default();

    let info = crate::dbms::DbMigrateJobInfo {
        id: request.migrate_id.clone(),
        window_key: request.window_key.clone(),
        run_epoch: epoch,
        event_seq: 0,
        source_name: source_config.name.clone(),
        target_name: target_config.name.clone(),
        engine: source_config.engine.clone(),
        source_db: source_db_label,
        target_db: target_db_label,
        phase: "prepare".to_string(),
        current_object: String::new(),
        completed_objects: 0,
        total_objects,
        migrated_rows: 0,
        estimated_total_rows,
        bytes_streamed: 0,
        elapsed_ms: 0,
        rows_per_sec: 0,
        percent: 0,
        status: "running".to_string(),
        retry_attempt: 0,
        max_retries: 3,
        can_resume: false,
        message: "Memulai migrasi database...".to_string(),
        started_at_ms: chrono::Utc::now().timestamp_millis() as u64,
        object_logs: Vec::new(),
    };
    state.dbms_manager.upsert_migrate_job(
        info.clone(),
        source_config.clone(),
        target_config.clone(),
        request.clone(),
    );
    let _ = app.emit(
        "dbms-migrate-progress",
        crate::dbms_migrate::DbMigrateProgressEvent {
            migrate_id: info.id.clone(),
            window_key: info.window_key.clone(),
            run_epoch: epoch,
            event_seq: 0,
            phase: info.phase.clone(),
            current_object: String::new(),
            completed_objects: 0,
            total_objects,
            migrated_rows: 0,
            estimated_total_rows,
            bytes_streamed: 0,
            elapsed_ms: 0,
            rows_per_sec: 0,
            percent: 0,
            status: "running".to_string(),
            retry_attempt: 0,
            max_retries: 3,
            can_resume: false,
            message: info.message.clone(),
            object_log: None,
        },
    );

    spawn_migrate_job(
        app,
        state.dbms_manager.clone(),
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        source_config,
        target_config,
        request,
        epoch,
        stop_signal,
    );

    Ok(info)
}

#[tauri::command]
pub fn dbms_pause_migrate(
    state: State<'_, AppState>,
    migrate_id: String,
) -> Result<bool, String> {
    let _ = state;
    Ok(crate::dbms_migrate::stop_migration(&migrate_id, false))
}

#[tauri::command]
pub fn dbms_cancel_migrate(
    state: State<'_, AppState>,
    migrate_id: String,
) -> Result<bool, String> {
    let _ = state;
    Ok(crate::dbms_migrate::stop_migration(&migrate_id, true))
}

#[tauri::command]
pub async fn dbms_resume_migrate(
    app: AppHandle,
    state: State<'_, AppState>,
    migrate_id: String,
) -> Result<crate::dbms::DbMigrateJobInfo, String> {
    use tauri::Emitter;
    let Some((mut info, src_cfg, tgt_cfg, mut req)) =
        state.dbms_manager.get_stored_migrate_job(&migrate_id)
    else {
        return Err("Job migrasi tidak ditemukan.".to_string());
    };
    if !matches!(info.status.as_str(), "paused" | "error") || !info.can_resume {
        return Err("Job migrasi ini tidak dalam status yang dapat dilanjutkan.".to_string());
    }
    if !crate::dbms_migrate::has_migration_resume_state(&migrate_id) {
        return Err("State resume untuk job migrasi ini sudah tidak tersedia.".to_string());
    }
    crate::dbms_migrate::validate_same_engine_and_target(
        &src_cfg,
        req.source_db.as_deref(),
        &tgt_cfg,
        req.target_db.as_deref(),
    )?;
    let (epoch, stop_signal) = crate::dbms_migrate::register_migration(&migrate_id)?;
    req.resume = Some(true);
    info.run_epoch = epoch;
    info.event_seq = 0;
    info.status = "running".to_string();
    info.can_resume = false;
    info.message = "Melanjutkan migrasi...".to_string();
    state
        .dbms_manager
        .upsert_migrate_job(info.clone(), src_cfg.clone(), tgt_cfg.clone(), req.clone());
    let _ = app.emit(
        "dbms-migrate-progress",
        crate::dbms_migrate::DbMigrateProgressEvent {
            migrate_id: info.id.clone(),
            window_key: info.window_key.clone(),
            run_epoch: epoch,
            event_seq: 0,
            phase: "prepare".to_string(),
            current_object: String::new(),
            completed_objects: info.completed_objects,
            total_objects: info.total_objects,
            migrated_rows: info.migrated_rows,
            estimated_total_rows: info.estimated_total_rows,
            bytes_streamed: info.bytes_streamed,
            elapsed_ms: info.elapsed_ms,
            rows_per_sec: info.rows_per_sec,
            percent: info.percent,
            status: "running".to_string(),
            retry_attempt: 0,
            max_retries: info.max_retries,
            can_resume: false,
            message: info.message.clone(),
            object_log: None,
        },
    );
    spawn_migrate_job(
        app,
        state.dbms_manager.clone(),
        state.ssh_manager.clone(),
        state.current_vault.clone(),
        src_cfg,
        tgt_cfg,
        req,
        epoch,
        stop_signal,
    );
    Ok(info)
}

#[tauri::command]
pub fn dbms_list_migrate_jobs(
    state: State<'_, AppState>,
) -> Result<Vec<crate::dbms::DbMigrateJobInfo>, String> {
    Ok(state.dbms_manager.list_migrate_jobs())
}

#[tauri::command]
pub fn dbms_remove_migrate_job(
    state: State<'_, AppState>,
    migrate_id: String,
) -> Result<bool, String> {
    Ok(state.dbms_manager.remove_migrate_job(&migrate_id))
}

#[tauri::command]
pub fn dbms_clear_finished_migrate_jobs(state: State<'_, AppState>) -> Result<(), String> {
    state.dbms_manager.clear_finished_migrate_jobs();
    Ok(())
}

// --- Local AI Provider Auto-Discovery ---

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct DetectedAiProvider {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub provider_type: String,
    #[serde(rename = "baseUrl")]
    pub base_url: String,
    #[serde(rename = "apiKey")]
    pub api_key: String,
    pub model: String,
    #[serde(rename = "availableModels")]
    pub available_models: Vec<String>,
    pub source: String,
}

pub fn clean_jsonc(input: &str) -> String {
    let mut without_comments = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_string = false;
    let mut escape = false;

    while i < len {
        let c = chars[i];
        if in_string {
            without_comments.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if c == '"' {
            in_string = true;
            without_comments.push(c);
            i += 1;
            continue;
        }

        if c == '/' && i + 1 < len && chars[i + 1] == '/' {
            i += 2;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        if c == '/' && i + 1 < len && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }

        without_comments.push(c);
        i += 1;
    }

    let chars: Vec<char> = without_comments.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;
    in_string = false;
    escape = false;

    while i < len {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }

        if c == ',' {
            let mut j = i + 1;
            while j < len && chars[j].is_whitespace() {
                j += 1;
            }
            if j < len && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }

        out.push(c);
        i += 1;
    }

    out
}

#[tauri::command]
pub async fn detect_local_ai_providers() -> Result<Vec<DetectedAiProvider>, String> {
    // Spawn independent local probes concurrently so Auto-Scan waits for max() instead of sum().
    let agy_task = tokio::spawn(antigravity_acp::detect_local_provider());
    let ollama_task = tokio::spawn(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(1500))
            .build()
            .ok()?;
        let res = client.get("http://127.0.0.1:11434/api/tags").send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        let json = res.json::<serde_json::Value>().await.ok()?;
        let arr = json.get("models").and_then(|m| m.as_array())?;
        let models: Vec<String> = arr
            .iter()
            .filter_map(|m| {
                m.get("name")
                    .or_else(|| m.get("model"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .collect();
        let default_model = models
            .first()
            .cloned()
            .unwrap_or_else(|| "llama3.2".to_string());
        Some(DetectedAiProvider {
            id: "local_ollama".to_string(),
            name: "Ollama (Lokal)".to_string(),
            provider_type: "ollama".to_string(),
            base_url: "http://localhost:11434".to_string(),
            api_key: "".to_string(),
            model: default_model,
            available_models: models,
            source: "Ollama (Lokal)".to_string(),
        })
    });

    let mut results: Vec<DetectedAiProvider> = Vec::new();
    let mut auth_keys: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let home_opt = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok()
        .map(std::path::PathBuf::from);

    if let Some(ref home) = home_opt {
        // 0. OpenCode Local Service (Free Tier Models)
        let service_json_path = home.join(".config").join("opencode").join("service.json");
        let mut service_password = String::new();
        if service_json_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&service_json_path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    service_password = json
                        .get("password")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                }
            }
        }

        let mut opencode_url = String::new();
        let status_future = async {
            let direct = tokio::process::Command::new("opencode")
                .args(["service", "status"])
                .output()
                .await;

            match direct {
                Ok(o) => Ok(o),
                Err(_) => {
                    #[cfg(target_os = "windows")]
                    {
                        tokio::process::Command::new("cmd")
                            .args(["/c", "opencode service status"])
                            .output()
                            .await
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        tokio::process::Command::new("sh")
                            .args(["-c", "opencode service status"])
                            .output()
                            .await
                    }
                }
            }
        };

        if let Ok(Ok(out)) = tokio::time::timeout(std::time::Duration::from_millis(1500), status_future).await {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if stdout.starts_with("http://") || stdout.starts_with("https://") {
                    opencode_url = stdout;
                }
            }
        }

        if opencode_url.is_empty() && !service_password.is_empty() {
            opencode_url = "http://127.0.0.1:28894".to_string();
        }

        if !opencode_url.is_empty() && !service_password.is_empty() {
            use base64::Engine;
            let auth_header = format!(
                "Basic {}",
                base64::engine::general_purpose::STANDARD.encode(format!("opencode:{}", service_password))
            );
            let check_client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(1500))
                .build();

            if let Ok(http) = check_client {
                let model_api_url = format!("{}/api/model", opencode_url.trim_end_matches('/'));
                if let Ok(resp) = http.get(&model_api_url).header("Authorization", &auth_header).send().await {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<serde_json::Value>().await {
                            if let Some(arr) = json.get("data").and_then(|d| d.as_array()) {
                                let free_models: Vec<String> = arr
                                    .iter()
                                    .filter_map(|m| {
                                        let p_id = m.get("providerID").and_then(|p| p.as_str()).unwrap_or("");
                                        let m_id = m.get("id").and_then(|id| id.as_str()).unwrap_or("");
                                        let is_free = m_id.contains("free")
                                            || m.get("cost")
                                                .and_then(|c| c.as_array())
                                                .and_then(|a| a.first())
                                                .and_then(|t| t.get("input"))
                                                .and_then(|i| i.as_f64())
                                                .map(|v| v == 0.0)
                                                .unwrap_or(false);

                                        if p_id == "opencode" && is_free {
                                            Some(m_id.to_string())
                                        } else {
                                            None
                                        }
                                    })
                                    .collect();

                                if !free_models.is_empty() {
                                    let default_model = if free_models.contains(&"flint-40b-free".to_string()) {
                                        "flint-40b-free".to_string()
                                    } else {
                                        free_models.first().cloned().unwrap_or_default()
                                    };

                                    results.push(DetectedAiProvider {
                                        id: "opencode_free_local".to_string(),
                                        name: "OpenCode Free (Lokal PC)".to_string(),
                                        provider_type: "opencode".to_string(),
                                        base_url: opencode_url,
                                        api_key: service_password,
                                        model: default_model,
                                        available_models: free_models,
                                        source: "OpenCode Service (Free Tier)".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // 1. OpenCode auth.json (~/.local/share/opencode/auth.json)
        let opencode_auth_path = home.join(".local").join("share").join("opencode").join("auth.json");
        if opencode_auth_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&opencode_auth_path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(obj) = json.as_object() {
                        for (key, val) in obj {
                            let key_lower = key.to_lowercase();
                            let api_key = val
                                .get("key")
                                .or_else(|| val.get("token"))
                                .or_else(|| val.get("apiKey"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string();

                            if !api_key.is_empty() {
                                auth_keys.insert(key_lower.clone(), api_key.clone());

                                let (name, p_type, base_url, model) = match key_lower.as_str() {
                                    "deepseek" => (
                                        "DeepSeek (OpenCode)".to_string(),
                                        "openai".to_string(),
                                        "https://api.deepseek.com/v1".to_string(),
                                        "deepseek-chat".to_string(),
                                    ),
                                    "openai" => (
                                        "OpenAI (OpenCode)".to_string(),
                                        "openai".to_string(),
                                        "https://api.openai.com/v1".to_string(),
                                        "gpt-4o".to_string(),
                                    ),
                                    "anthropic" => (
                                        "Claude (OpenCode)".to_string(),
                                        "anthropic".to_string(),
                                        "https://api.anthropic.com".to_string(),
                                        "claude-3-7-sonnet-20250219".to_string(),
                                    ),
                                    "gemini" => (
                                        "Gemini (OpenCode)".to_string(),
                                        "gemini".to_string(),
                                        "https://generativelanguage.googleapis.com".to_string(),
                                        "gemini-2.0-flash".to_string(),
                                    ),
                                    "openrouter" => (
                                        "OpenRouter (OpenCode)".to_string(),
                                        "openai".to_string(),
                                        "https://openrouter.ai/api/v1".to_string(),
                                        "deepseek/deepseek-chat".to_string(),
                                    ),
                                    "groq" => (
                                        "Groq (OpenCode)".to_string(),
                                        "openai".to_string(),
                                        "https://api.groq.com/openai/v1".to_string(),
                                        "llama-3.3-70b-versatile".to_string(),
                                    ),
                                    _ => (
                                        format!("{} (OpenCode)", key),
                                        "openai".to_string(),
                                        "https://api.openai.com/v1".to_string(),
                                        "".to_string(),
                                    ),
                                };

                                results.push(DetectedAiProvider {
                                    id: format!("opencode_auth_{}", key_lower),
                                    name,
                                    provider_type: p_type,
                                    base_url,
                                    api_key,
                                    model,
                                    available_models: Vec::new(),
                                    source: "OpenCode (auth.json)".to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }

        // 2. OpenCode config (~/.config/opencode/opencode.jsonc or opencode.json)
        let config_candidates = [
            home.join(".config").join("opencode").join("opencode.jsonc"),
            home.join(".config").join("opencode").join("opencode.json"),
        ];

        for cfg_path in &config_candidates {
            if cfg_path.exists() {
                if let Ok(raw) = std::fs::read_to_string(cfg_path) {
                    let cleaned = clean_jsonc(&raw);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&cleaned) {
                        let top_model = json.get("model").and_then(|v| v.as_str()).unwrap_or("");
                        let prov_obj = json
                            .get("provider")
                            .or_else(|| json.get("providers"))
                            .and_then(|v| v.as_object());

                        if let Some(providers) = prov_obj {
                            for (prov_id, prov_val) in providers {
                                let base_url = prov_val
                                    .get("options")
                                    .and_then(|o| o.get("baseURL"))
                                    .or_else(|| prov_val.get("settings").and_then(|s| s.get("baseURL")))
                                    .or_else(|| prov_val.get("baseURL"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();

                                let mut api_key = prov_val
                                    .get("options")
                                    .and_then(|o| o.get("apiKey"))
                                    .or_else(|| prov_val.get("settings").and_then(|s| s.get("apiKey")))
                                    .or_else(|| prov_val.get("apiKey"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();

                                // Resolve {env:VARIABLE_NAME}
                                if api_key.starts_with("{env:") && api_key.ends_with('}') {
                                    let env_name = &api_key[5..api_key.len() - 1];
                                    api_key = std::env::var(env_name).unwrap_or_default();
                                }

                                // Fallback to auth.json credential if config has none
                                if api_key.is_empty() {
                                    if let Some(k) = auth_keys.get(&prov_id.to_lowercase()) {
                                        api_key = k.clone();
                                    }
                                }

                                let mut models = Vec::new();
                                if let Some(m_obj) = prov_val.get("models").and_then(|m| m.as_object()) {
                                    for m_key in m_obj.keys() {
                                        models.push(m_key.clone());
                                    }
                                }

                                let default_model = if !top_model.is_empty() && top_model.starts_with(&format!("{}/", prov_id)) {
                                    top_model[prov_id.len() + 1..].to_string()
                                } else if let Some(first_m) = models.first() {
                                    first_m.clone()
                                } else {
                                    "".to_string()
                                };

                                let p_type = if base_url.contains("anthropic") || prov_id.to_lowercase().contains("anthropic") {
                                    "anthropic"
                                } else if base_url.contains("gemini") || base_url.contains("generativelanguage") || prov_id.to_lowercase().contains("gemini") {
                                    "gemini"
                                } else if base_url.contains("11434") || prov_id.to_lowercase().contains("ollama") {
                                    "ollama"
                                } else {
                                    "openai"
                                };

                                let display_name = prov_val
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(prov_id)
                                    .to_string();

                                if !base_url.is_empty() || !api_key.is_empty() || !models.is_empty() {
                                    results.push(DetectedAiProvider {
                                        id: format!("opencode_cfg_{}", prov_id),
                                        name: format!("{} (OpenCode)", display_name),
                                        provider_type: p_type.to_string(),
                                        base_url,
                                        api_key,
                                        model: default_model,
                                        available_models: models,
                                        source: "OpenCode Config".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
                break;
            }
        }

        // 3. Codex CLI (~/.codex/auth.json)
        let codex_auth_path = home.join(".codex").join("auth.json");
        if codex_auth_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&codex_auth_path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    let key = json
                        .get("OPENAI_API_KEY")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();

                    // Only import if it's an actual OpenAI API Key (sk-...)
                    if key.starts_with("sk-") {
                        results.push(DetectedAiProvider {
                            id: "codex_cli_openai".to_string(),
                            name: "OpenAI (Codex CLI)".to_string(),
                            provider_type: "openai".to_string(),
                            base_url: "https://api.openai.com/v1".to_string(),
                            api_key: key,
                            model: "gpt-4o".to_string(),
                            available_models: vec![
                                "gpt-4o".to_string(),
                                "gpt-4o-mini".to_string(),
                                "o3-mini".to_string(),
                                "o1".to_string(),
                            ],
                            source: "Codex CLI".to_string(),
                        });
                    }
                }
            }
        }

        // 4. Claude CLI (~/.claude/.credentials.json)
        let claude_cred_path = home.join(".claude").join(".credentials.json");
        if claude_cred_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&claude_cred_path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    let token = json
                        .get("claudeAiOauth")
                        .and_then(|o| o.get("accessToken"))
                        .or_else(|| json.get("apiKey"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();

                    if !token.is_empty() && token.starts_with("sk-ant-") {
                        results.push(DetectedAiProvider {
                            id: "claude_cli_anthropic".to_string(),
                            name: "Claude (Claude CLI)".to_string(),
                            provider_type: "anthropic".to_string(),
                            base_url: "https://api.anthropic.com".to_string(),
                            api_key: token,
                            model: "claude-3-7-sonnet-20250219".to_string(),
                            available_models: vec![
                                "claude-3-7-sonnet-20250219".to_string(),
                                "claude-3-5-sonnet-20241022".to_string(),
                                "claude-3-5-haiku-20241022".to_string(),
                            ],
                            source: "Claude CLI".to_string(),
                        });
                    }
                }
            }
        }
    }

    // 5. Ollama Local (started concurrently above)
    if let Ok(Some(ollama_provider)) = ollama_task.await {
        results.push(ollama_provider);
    }

    // 6. Antigravity CLI (Official ACP Wrapper — started concurrently above, no OAuth/token extraction)
    if let Ok(Some(agy_provider)) = agy_task.await {
        results.push(agy_provider);
    }

    // 7. OS Environment Variables
    let env_defs = [
        ("OPENAI_API_KEY", "OpenAI (Env)", "openai", "https://api.openai.com/v1", "gpt-4o"),
        ("ANTHROPIC_API_KEY", "Claude (Env)", "anthropic", "https://api.anthropic.com", "claude-3-7-sonnet-20250219"),
        ("DEEPSEEK_API_KEY", "DeepSeek (Env)", "openai", "https://api.deepseek.com/v1", "deepseek-chat"),
        ("GEMINI_API_KEY", "Gemini (Env)", "gemini", "https://generativelanguage.googleapis.com", "gemini-2.0-flash"),
        ("OPENROUTER_API_KEY", "OpenRouter (Env)", "openai", "https://openrouter.ai/api/v1", "deepseek/deepseek-chat"),
    ];

    for (env_var, name, p_type, base_url, model) in &env_defs {
        if let Ok(val) = std::env::var(env_var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                results.push(DetectedAiProvider {
                    id: format!("env_{}", env_var.to_lowercase()),
                    name: name.to_string(),
                    provider_type: p_type.to_string(),
                    base_url: base_url.to_string(),
                    api_key: trimmed.to_string(),
                    model: model.to_string(),
                    available_models: Vec::new(),
                    source: "Environment Variable".to_string(),
                });
            }
        }
    }

    // 7. Deduplicate & Merge by (provider_type, normalized base_url) or matching ID
    let mut deduped: Vec<DetectedAiProvider> = Vec::new();
    for item in results {
        let normalized_url = item.base_url.trim_end_matches('/').to_lowercase();
        let existing = deduped.iter_mut().find(|d| {
            let same_endpoint = !normalized_url.is_empty()
                && d.base_url.trim_end_matches('/').to_lowercase() == normalized_url
                && d.provider_type == item.provider_type;
            let same_id = d.id == item.id;

            if same_endpoint || same_id {
                if !d.api_key.is_empty() && !item.api_key.is_empty() {
                    d.api_key == item.api_key
                } else {
                    true
                }
            } else {
                false
            }
        });

        if let Some(ext) = existing {
            if ext.api_key.is_empty() && !item.api_key.is_empty() {
                ext.api_key = item.api_key;
            }
            if ext.available_models.is_empty() && !item.available_models.is_empty() {
                ext.available_models = item.available_models;
            }
            if ext.model.is_empty() && !item.model.is_empty() {
                ext.model = item.model;
            }
            if ext.source.contains("auth.json") && item.source.contains("Config") {
                ext.source = item.source;
                ext.name = item.name;
            }
        } else {
            deduped.push(item);
        }
    }

    Ok(deduped)
}

#[cfg(test)]
mod tests {
    use super::{clean_jsonc, validate_external_url};

    #[test]
    fn cleans_jsonc_comments_and_trailing_commas() {
        let jsonc = r#"{
            // line comment
            "provider": {
                /* block comment */
                "name": "test",
                "baseURL": "https://example.com/api", // trailing comma below
            },
        }"#;
        let cleaned = clean_jsonc(jsonc);
        let parsed: serde_json::Value = serde_json::from_str(&cleaned).expect("must parse");
        assert_eq!(parsed["provider"]["name"], "test");
        assert_eq!(parsed["provider"]["baseURL"], "https://example.com/api");
    }

    #[tokio::test]
    async fn tests_opencode_dynamic_detection() {
        let providers = super::detect_local_ai_providers().await.unwrap();
        if let Some(opencode_p) = providers.iter().find(|p| p.provider_type == "opencode") {
            assert!(!opencode_p.available_models.is_empty());
            assert!(
                opencode_p.available_models.contains(&"flint-40b-free".to_string())
                    || opencode_p.available_models.contains(&"big-pickle".to_string())
            );
        }
    }

    #[test]
    fn accepts_http_and_https_urls() {
        assert!(validate_external_url("http://example.com").is_ok());
        assert!(validate_external_url("HTTPS://example.com/path?q=1#fragment").is_ok());
    }

    #[test]
    fn rejects_non_http_schemes_and_empty_authority() {
        assert!(validate_external_url("file:///tmp/example").is_err());
        assert!(validate_external_url("https://").is_err());
    }

    #[test]
    fn rejects_control_characters() {
        assert!(validate_external_url("https://example.com/\nfile").is_err());
        assert!(validate_external_url("https://example.com/\0").is_err());
    }
}
