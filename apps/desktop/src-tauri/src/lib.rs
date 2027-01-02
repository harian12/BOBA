pub mod antigravity_acp;
pub mod commands;
pub mod crypto;
pub mod dbms;
pub mod dbms_dump;
pub mod dbms_import;
pub mod dbms_migrate;
pub mod ppk;
pub mod sftp_transfer;
pub mod ssh_session;
pub mod sync;
pub mod vault;

use antigravity_acp::AntigravityAcpManager;
use commands::AppState;
use dbms::DbmsManager;
use parking_lot::Mutex;
use ssh_session::SshManager;
use std::sync::Arc;
use sync::SyncService;
use vault::VaultData;

pub fn run() {
    let app_state = AppState {
        current_key: Arc::new(Mutex::new(None)),
        current_password: Arc::new(Mutex::new(None)),
        current_salt: Arc::new(Mutex::new(None)),
        current_vault: Arc::new(Mutex::new(VaultData::default())),
        sync_service: SyncService::new(),
        ssh_manager: Arc::new(SshManager::new()),
        dbms_manager: Arc::new(DbmsManager::new()),
        antigravity_acp: Arc::new(AntigravityAcpManager::new()),
    };

    // Log streaming emits Tauri events app-wide; the monitoring window filters
    // by stream_id, so the handle must exist before any stream is started.
    let ssh_manager_for_setup = app_state.ssh_manager.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            ssh_manager_for_setup.set_app_handle(app.handle().clone());
            Ok(())
        })
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::init_or_unlock_vault,
            commands::change_master_password,
            commands::lock_vault,
            commands::is_vault_unlocked,
            commands::ai_set_provider_secret,
            commands::ai_get_provider_secret,
            commands::ai_delete_provider_secret,
            commands::save_local_vault,
            commands::load_local_vault,
            commands::reset_local_vault,
            commands::decrypt_remote_vault_blob,
            commands::sync_register,
            commands::sync_login,
            commands::sync_refresh,
            commands::sync_logout,
            commands::sync_pull_vault,
            commands::sync_push_vault,
            commands::ssh_connect,
            commands::ssh_write,
            commands::ssh_resize,
            commands::ssh_close,
            commands::sftp_list,
            commands::sftp_read_file,
            commands::sftp_write_file,
            commands::sftp_download_binary,
            commands::sftp_upload_binary,
            commands::sftp_delete_path,
            commands::sftp_create_directory,
            commands::sftp_rename_path,
            commands::sftp_duplicate_path,
            commands::sftp_download_stream,
            commands::sftp_upload_stream,
            commands::sftp_upload_stream_open,
            commands::sftp_upload_stream_chunk,
            commands::sftp_upload_stream_finish,
            commands::sftp_upload_stream_abort,
            commands::sftp_download_folder,
            commands::sftp_upload_folder,
            commands::sftp_transfer_remote_to_remote,
            commands::sftp_cancel_transfer,
            commands::sftp_cancel_all,
            commands::sftp_set_concurrency,
            commands::sftp_set_sudo,
            commands::sftp_get_sudo_status,
            commands::sftp_fix_permissions,
            commands::fs_list_local_dir,
            commands::fs_get_local_drives,
            commands::fs_get_app_data_dir,
            commands::fs_get_download_dir,
            commands::fs_pick_folder,
            commands::fs_pick_files,
            commands::fs_is_dir,
            commands::fs_pick_save_file,
            commands::fs_reveal_in_explorer,
            commands::fs_read_text_file,
            commands::fs_write_text_file,
            commands::fs_create_dir,
            commands::fs_create_file,
            commands::fs_delete_path,
            commands::fs_rename_path,
            commands::local_state_load,
            commands::local_state_save,
            commands::fs_duplicate_path,
            commands::fs_get_folder_size,
            commands::read_local_private_key_file,
            commands::ssh_is_session_active,
            commands::ssh_get_server_metrics,
            commands::ssh_get_server_metrics_full,
            commands::ssh_fleet_probe,
            commands::ssh_exec_ephemeral,
            commands::ssh_list_running_apps,
            commands::webhook_set_secret,
            commands::webhook_get_secret,
            commands::webhook_has_secret,
            commands::webhook_delete_secret,
            commands::webhook_send_alert,
            commands::ssh_start_log_stream,
            commands::ssh_write_log_stream,
            commands::ssh_resize_log_stream,
            commands::ssh_stop_log_stream,
            commands::ssh_list_active_log_streams,
            commands::ssh_start_tunnel,
            commands::ssh_stop_tunnel,
            commands::ssh_list_active_tunnels,
            commands::open_monitoring_window,
            commands::open_installer_window,
            commands::ssh_exec_command,
            commands::get_app_log_path,
            commands::open_log_file,
            commands::read_recent_logs,
            commands::read_log_file_tail,
            commands::clear_log_file,
            commands::fetch_ai_models,
            commands::detect_local_ai_providers,
            commands::ai_http_stream,
            commands::ai_opencode_stream,
            commands::ai_antigravity_models,
            commands::ai_antigravity_stream,
            commands::ai_antigravity_mcp_result,
            commands::ai_antigravity_cancel,
            commands::ai_antigravity_close_thread,
            commands::check_app_update,
            commands::open_external_url,
            commands::dbms_test_connection,
            commands::dbms_get_schema_overview,
            commands::dbms_execute_query,
            commands::dbms_cancel_query,
            commands::dbms_get_server_metrics,
            commands::dbms_explain_query,
            commands::dbms_get_processlist,
            commands::dbms_kill_process,
            commands::dbms_get_foreign_keys,
            commands::dbms_get_database_users,
            commands::open_db_dump_window,
            commands::dbms_get_dump_window_context,
            commands::open_db_import_window,
            commands::dbms_get_import_window_context,
            commands::dbms_dispatch_dump,
            commands::dbms_resume_dump,
            commands::dbms_start_dump,
            commands::dbms_import_start,
            commands::dbms_import_enqueue_batch,
            commands::dbms_import_set_concurrency,
            commands::dbms_import_resume,
            commands::dbms_import_stop_window,
            commands::dbms_import_scan_folder,
            commands::dbms_import_inspect_files,
            commands::dbms_list_import_jobs,
            commands::dbms_remove_import_job,
            commands::dbms_clear_finished_import_jobs,
            commands::dbms_import_stop,
            commands::dbms_import_preview_csv,
            commands::dbms_pause_dump,
            commands::dbms_cancel_dump,
            commands::dbms_list_dump_jobs,
            commands::dbms_remove_dump_job,
            commands::dbms_clear_finished_dump_jobs,
            commands::dbms_inspect_dump_checkpoint,
            commands::open_db_migrate_window,
            commands::dbms_get_migrate_window_context,
            commands::dbms_inspect_migrate_objects,
            commands::dbms_start_migrate,
            commands::dbms_pause_migrate,
            commands::dbms_resume_migrate,
            commands::dbms_cancel_migrate,
            commands::dbms_list_migrate_jobs,
            commands::dbms_remove_migrate_job,
            commands::dbms_clear_finished_migrate_jobs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BOBA desktop application");
}
