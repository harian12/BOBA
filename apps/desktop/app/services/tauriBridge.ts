import { invoke } from '@tauri-apps/api/core';
import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { VaultSnapshot, SshSessionConfig, SshKeyItem, JumpHop, FleetProbeResult, EphemeralExecResult, RemoteFileItem, LocalFileItem, LocalDriveItem, AppUpdateInfo, DbConnectionConfig, DbTableMeta, DbSchemaOverview, DbQueryResult, DbServerMetrics, DbExplainResult, DbProcessItem, DbForeignKeyRelation, DbUserItem, DbDumpRequest, DbDumpProgressEvent, DbImportRequest, DbImportProgressEvent, DbImportWindowContext, DbImportJobInfo, ScannedImportFile, CsvImportPreview, DbDumpSummary, DbDumpWindowContext, DbDumpJobInfo, DbCheckpointInfo, DbMigrateObjectsSummary, DbMigrateRequest, DbMigrateWindowContext, DbMigrateProgressEvent, DbMigrateJobInfo, ActiveTunnelInfo, AiProviderConfig } from '../types/index.js';

export const tauriBridge = {
  async getAppDataDir(): Promise<string> {
    return await invoke('fs_get_app_data_dir');
  },

  async getDownloadDir(): Promise<string> {
    return await invoke('fs_get_download_dir');
  },

  async fsPickFolder(defaultPath?: string, title?: string): Promise<string | null> {
    return await invoke('fs_pick_folder', {
      defaultPath: defaultPath || null,
      title: title || null,
    });
  },

  async fsPickFiles(
    defaultPath?: string,
    title?: string,
    filters?: { name: string; extensions: string[] }[],
    multiple?: boolean
  ): Promise<string[]> {
    return await invoke('fs_pick_files', {
      defaultPath: defaultPath || null,
      title: title || null,
      filters: filters && filters.length > 0 ? filters : null,
      multiple: multiple ?? true,
    });
  },

  async fsIsDir(path: string): Promise<boolean> {
    return await invoke('fs_is_dir', { path });
  },

  async fsPickSaveFile(
    defaultName: string,
    defaultDir?: string,
    title?: string,
    compressGzip?: boolean,
    anyFile?: boolean
  ): Promise<string | null> {
    return await invoke('fs_pick_save_file', {
      defaultDir: defaultDir || null,
      defaultName,
      title: title || null,
      compressGzip: compressGzip ?? false,
      anyFile: anyFile ?? false,
    });
  },

  async fsRevealInExplorer(path: string): Promise<void> {
    return await invoke('fs_reveal_in_explorer', { path });
  },

  // DBMS commands
  async dbmsTestConnection(config: DbConnectionConfig): Promise<string> {
    return await invoke('dbms_test_connection', { config });
  },

  async dbmsGetSchemaOverview(config: DbConnectionConfig, selectedDb?: string): Promise<DbSchemaOverview> {
    return await invoke('dbms_get_schema_overview', { config, selectedDb: selectedDb || null });
  },

  async dbmsExecuteQuery(
    config: DbConnectionConfig,
    selectedDb: string | undefined,
    query: string,
    queryId?: string
  ): Promise<DbQueryResult[]> {
    return await invoke('dbms_execute_query', {
      config,
      selectedDb: selectedDb || null,
      query,
      queryId: queryId || null,
    });
  },

  async dbmsCancelQuery(queryId: string): Promise<boolean> {
    return await invoke('dbms_cancel_query', { queryId });
  },

  async dbmsGetServerMetrics(config: DbConnectionConfig): Promise<DbServerMetrics> {
    return await invoke('dbms_get_server_metrics', { config });
  },

  async dbmsExplainQuery(config: DbConnectionConfig, selectedDb: string | undefined, query: string): Promise<DbExplainResult> {
    return await invoke('dbms_explain_query', { config, selectedDb: selectedDb || null, query });
  },

  async dbmsGetProcesslist(config: DbConnectionConfig): Promise<DbProcessItem[]> {
    return await invoke('dbms_get_processlist', { config });
  },

  async dbmsKillProcess(config: DbConnectionConfig, processId: number): Promise<void> {
    return await invoke('dbms_kill_process', { config, processId });
  },

  async dbmsGetForeignKeys(config: DbConnectionConfig, selectedDb?: string): Promise<DbForeignKeyRelation[]> {
    return await invoke('dbms_get_foreign_keys', { config, selectedDb: selectedDb || null });
  },

  async dbmsGetDatabaseUsers(config: DbConnectionConfig): Promise<DbUserItem[]> {
    return await invoke('dbms_get_database_users', { config });
  },

  async openDbDumpWindow(
    config: DbConnectionConfig,
    activeDb: string | undefined,
    tables: DbTableMeta[],
    initialSelectedTable?: string
  ): Promise<void> {
    return await invoke('open_db_dump_window', {
      config,
      activeDb: activeDb || null,
      tables,
      initialSelectedTable: initialSelectedTable || null,
    });
  },

  async dbmsGetDumpWindowContext(windowKey: string): Promise<DbDumpWindowContext | null> {
    return await invoke('dbms_get_dump_window_context', { windowKey });
  },

  onDbmsDumpWindowContext(callback: (payload: DbDumpWindowContext) => void): Promise<UnlistenFn> {
    return listen('dbms-dump-window-context', (event) => {
      callback(event.payload as DbDumpWindowContext);
    });
  },

  async dbmsDispatchDump(
    config: DbConnectionConfig,
    request: DbDumpRequest,
    databaseName: string,
    revealWhenDone: boolean
  ): Promise<DbDumpJobInfo> {
    return await invoke('dbms_dispatch_dump', {
      config,
      request,
      databaseName,
      revealWhenDone,
    });
  },

  async dbmsResumeDump(dumpId: string): Promise<DbDumpJobInfo> {
    return await invoke('dbms_resume_dump', { dumpId });
  },

  async dbmsStartDump(config: DbConnectionConfig, request: DbDumpRequest): Promise<DbDumpSummary> {
    return await invoke('dbms_start_dump', { config, request });
  },

  async dbmsPauseDump(dumpId: string): Promise<boolean> {
    return await invoke('dbms_pause_dump', { dumpId });
  },

  async dbmsCancelDump(dumpId: string): Promise<boolean> {
    return await invoke('dbms_cancel_dump', { dumpId });
  },

  async openDbImportWindow(
    config: DbConnectionConfig,
    activeDb: string | undefined,
    tables: DbTableMeta[]
  ): Promise<string> {
    return await invoke('open_db_import_window', {
      config,
      activeDb: activeDb || null,
      tables,
    });
  },

  async dbmsGetImportWindowContext(windowKey: string): Promise<DbImportWindowContext | null> {
    return await invoke('dbms_get_import_window_context', { windowKey });
  },

  onDbmsImportWindowContext(callback: (payload: DbImportWindowContext) => void): Promise<UnlistenFn> {
    return listen('dbms-import-window-context', (event) => {
      callback(event.payload as DbImportWindowContext);
    });
  },

  async dbmsImportStart(config: DbConnectionConfig, request: DbImportRequest): Promise<void> {
    return await invoke('dbms_import_start', { config, request });
  },

  async dbmsImportEnqueueBatch(
    windowKey: string,
    config: DbConnectionConfig,
    requests: DbImportRequest[],
    maxConcurrentFiles: number
  ): Promise<DbImportJobInfo[]> {
    return await invoke('dbms_import_enqueue_batch', {
      windowKey,
      config,
      requests,
      maxConcurrentFiles,
    });
  },

  async dbmsImportSetConcurrency(windowKey: string, maxConcurrentFiles: number): Promise<void> {
    return await invoke('dbms_import_set_concurrency', {
      windowKey,
      maxConcurrentFiles,
    });
  },

  async dbmsImportResume(importId: string): Promise<DbImportJobInfo> {
    return await invoke('dbms_import_resume', { importId });
  },

  async dbmsImportStopWindow(windowKey: string, cancel: boolean): Promise<number> {
    return await invoke('dbms_import_stop_window', { windowKey, cancel });
  },

  async dbmsImportScanFolder(folderPath: string): Promise<ScannedImportFile[]> {
    return await invoke('dbms_import_scan_folder', { folderPath });
  },

  async dbmsImportInspectFiles(paths: string[]): Promise<ScannedImportFile[]> {
    return await invoke('dbms_import_inspect_files', { paths });
  },

  async dbmsListImportJobs(): Promise<DbImportJobInfo[]> {
    return await invoke('dbms_list_import_jobs');
  },

  async dbmsRemoveImportJob(importId: string): Promise<boolean> {
    return await invoke('dbms_remove_import_job', { importId });
  },

  async dbmsClearFinishedImportJobs(): Promise<void> {
    return await invoke('dbms_clear_finished_import_jobs');
  },

  async dbmsImportPreviewCsv(filePath: string, delimiter?: string): Promise<CsvImportPreview> {
    return await invoke('dbms_import_preview_csv', { filePath, delimiter: delimiter || null });
  },

  async dbmsImportStop(importId: string, cancel: boolean): Promise<boolean> {
    return await invoke('dbms_import_stop', { importId, cancel });
  },

  onDbmsImportProgress(callback: (payload: DbImportProgressEvent) => void): Promise<UnlistenFn> {
    return listen('dbms-import-progress', (event) => {
      callback(event.payload as DbImportProgressEvent);
    });
  },

  async dbmsListDumpJobs(): Promise<DbDumpJobInfo[]> {
    return await invoke('dbms_list_dump_jobs');
  },

  async dbmsRemoveDumpJob(dumpId: string, deleteCheckpoint: boolean = false): Promise<boolean> {
    return await invoke('dbms_remove_dump_job', { dumpId, deleteCheckpoint });
  },

  async dbmsClearFinishedDumpJobs(): Promise<void> {
    return await invoke('dbms_clear_finished_dump_jobs');
  },

  async dbmsInspectDumpCheckpoint(outputPath: string): Promise<DbCheckpointInfo> {
    return await invoke('dbms_inspect_dump_checkpoint', { outputPath });
  },

  onDbmsDumpProgress(callback: (payload: DbDumpProgressEvent) => void): Promise<UnlistenFn> {
    return listen('dbms-dump-progress', (event) => {
      callback(event.payload as DbDumpProgressEvent);
    });
  },

  async openDbMigrateWindow(
    sourceConfig: DbConnectionConfig,
    sourceActiveDb: string | undefined,
    sourceTables: DbTableMeta[],
    availableConnections: DbConnectionConfig[]
  ): Promise<string> {
    return await invoke('open_db_migrate_window', {
      sourceConfig,
      sourceActiveDb: sourceActiveDb || null,
      sourceTables,
      availableConnections,
    });
  },

  async dbmsGetMigrateWindowContext(windowKey: string): Promise<DbMigrateWindowContext | null> {
    return await invoke('dbms_get_migrate_window_context', { windowKey });
  },

  onDbmsMigrateWindowContext(
    callback: (payload: DbMigrateWindowContext) => void
  ): Promise<UnlistenFn> {
    return listen('dbms-migrate-window-context', (event) => {
      callback(event.payload as DbMigrateWindowContext);
    });
  },

  async dbmsInspectMigrateObjects(
    config: DbConnectionConfig,
    dbName?: string | null
  ): Promise<DbMigrateObjectsSummary> {
    return await invoke('dbms_inspect_migrate_objects', {
      config,
      dbName: dbName || null,
    });
  },

  async dbmsStartMigrate(
    sourceConfig: DbConnectionConfig,
    targetConfig: DbConnectionConfig,
    request: DbMigrateRequest
  ): Promise<DbMigrateJobInfo> {
    return await invoke('dbms_start_migrate', {
      sourceConfig,
      targetConfig,
      request,
    });
  },

  async dbmsPauseMigrate(migrateId: string): Promise<boolean> {
    return await invoke('dbms_pause_migrate', { migrateId });
  },

  async dbmsResumeMigrate(migrateId: string): Promise<DbMigrateJobInfo> {
    return await invoke('dbms_resume_migrate', { migrateId });
  },

  async dbmsCancelMigrate(migrateId: string): Promise<boolean> {
    return await invoke('dbms_cancel_migrate', { migrateId });
  },

  async dbmsListMigrateJobs(): Promise<DbMigrateJobInfo[]> {
    return await invoke('dbms_list_migrate_jobs');
  },

  async dbmsRemoveMigrateJob(migrateId: string): Promise<boolean> {
    return await invoke('dbms_remove_migrate_job', { migrateId });
  },

  async dbmsClearFinishedMigrateJobs(): Promise<void> {
    return await invoke('dbms_clear_finished_migrate_jobs');
  },

  onDbmsMigrateProgress(callback: (payload: DbMigrateProgressEvent) => void): Promise<UnlistenFn> {
    return listen('dbms-migrate-progress', (event) => {
      callback(event.payload as DbMigrateProgressEvent);
    });
  },

  async aiSetProviderSecret(providerId: string, secret: string): Promise<void> {
    return await invoke('ai_set_provider_secret', { providerId, secret });
  },

  async aiGetProviderSecret(providerId: string): Promise<string | null> {
    return await invoke('ai_get_provider_secret', { providerId });
  },

  async aiDeleteProviderSecret(providerId: string): Promise<void> {
    return await invoke('ai_delete_provider_secret', { providerId });
  },

  async detectLocalAiProviders(): Promise<AiProviderConfig[]> {
    return await invoke('detect_local_ai_providers');
  },

  // Update commands
  async checkAppUpdate(customRepo?: string, currentVersion?: string): Promise<AppUpdateInfo> {
    return await invoke('check_app_update', { customRepo: customRepo || null, currentVersion: currentVersion || null });
  },

  async openExternalUrl(url: string): Promise<void> {
    return await invoke('open_external_url', { url });
  },

  // Vault commands
  async initOrUnlockVault(masterPassword: string, userSalt: string): Promise<boolean> {
    return await invoke('init_or_unlock_vault', { masterPassword, userSalt });
  },

  async changeMasterPassword(oldPassword: string, newPassword: string): Promise<boolean> {
    return await invoke('change_master_password', { oldPassword, newPassword });
  },

  async lockVault(): Promise<boolean> {
    return await invoke('lock_vault');
  },

  async isVaultUnlocked(): Promise<boolean> {
    return await invoke('is_vault_unlocked');
  },

  async saveLocalVault(snapshot: VaultSnapshot): Promise<string> {
    return await invoke('save_local_vault', { snapshot });
  },

  async loadLocalVault(): Promise<string | null> {
    return await invoke('load_local_vault');
  },

  async resetLocalVault(): Promise<boolean> {
    return await invoke('reset_local_vault');
  },

  async decryptRemoteVaultBlob(encryptedBlob: string): Promise<VaultSnapshot> {
    return await invoke('decrypt_remote_vault_blob', { encryptedBlob });
  },

  // Sync commands
  async syncRegister(serverUrl: string, username: string, passwordHash: string, salt: string): Promise<{ token: string; refreshToken?: string | null; salt: string; email: string; userId: string }> {
    return await invoke('sync_register', { serverUrl, username, passwordHash, salt });
  },

  async syncLogin(serverUrl: string, username: string, passwordHash: string): Promise<{ token: string; refreshToken?: string | null; salt: string; email: string; userId: string }> {
    return await invoke('sync_login', { serverUrl, username, passwordHash });
  },

  async syncRefresh(serverUrl: string, refreshToken: string): Promise<{ token: string; refreshToken?: string | null; salt: string; email: string; userId: string }> {
    return await invoke('sync_refresh', { serverUrl, refreshToken });
  },

  async syncLogout(serverUrl: string, refreshToken: string): Promise<void> {
    return await invoke('sync_logout', { serverUrl, refreshToken });
  },

  async syncPullVault(serverUrl: string, token: string): Promise<{ vault_version: number; encrypted_blob: string | null }> {
    return await invoke('sync_pull_vault', { serverUrl, token });
  },

  async syncPushVault(serverUrl: string, token: string, snapshot: VaultSnapshot, expectedVersion: number): Promise<number> {
    return await invoke('sync_push_vault', { serverUrl, token, snapshot, expectedVersion });
  },

  // SSH & SFTP commands
  async sshConnect(
    sessionId: string,
    config: SshSessionConfig,
    key?: SshKeyItem,
    cols: number = 80,
    rows: number = 24,
    jumpHops?: JumpHop[]
  ): Promise<void> {
    return await invoke('ssh_connect', {
      sessionId,
      host: config.host,
      port: config.port,
      username: config.username,
      password: config.auth_type === 'password' ? config.password || null : null,
      privateKey: config.auth_type === 'key' && key ? key.private_key : null,
      passphrase: config.auth_type === 'key' && key ? key.passphrase || null : null,
      cols,
      rows,
      sftpSudo: config.sftp_sudo ?? false,
      sftpSudoCommand: config.sftp_sudo_command || null,
      jumpHops: jumpHops && jumpHops.length > 0 ? jumpHops : null,
    });
  },

  async sshFleetProbe(params: {
    activeSessionId?: string | null;
    host: string;
    port: number;
    username: string;
    password?: string | null;
    privateKey?: string | null;
    passphrase?: string | null;
    jumpHops?: JumpHop[];
  }): Promise<FleetProbeResult> {
    return await invoke('ssh_fleet_probe', {
      activeSessionId: params.activeSessionId || null,
      host: params.host,
      port: params.port,
      username: params.username,
      password: params.password ?? null,
      privateKey: params.privateKey ?? null,
      passphrase: params.passphrase ?? null,
      jumpHops: params.jumpHops && params.jumpHops.length > 0 ? params.jumpHops : null,
    });
  },

  async sshExecEphemeral(params: {
    activeSessionId?: string | null;
    host: string;
    port: number;
    username: string;
    password?: string | null;
    privateKey?: string | null;
    passphrase?: string | null;
    jumpHops?: JumpHop[];
    command: string;
    stdinData?: string | null;
    timeoutSecs?: number;
  }): Promise<EphemeralExecResult> {
    return await invoke('ssh_exec_ephemeral', {
      activeSessionId: params.activeSessionId || null,
      host: params.host,
      port: params.port,
      username: params.username,
      password: params.password ?? null,
      privateKey: params.privateKey ?? null,
      passphrase: params.passphrase ?? null,
      jumpHops: params.jumpHops && params.jumpHops.length > 0 ? params.jumpHops : null,
      command: params.command,
      stdinData: params.stdinData ?? null,
      timeoutSecs: params.timeoutSecs ?? 30,
    });
  },

  async webhookSetSecret(channelId: string, secret: string): Promise<void> {
    return await invoke('webhook_set_secret', { channelId, secret });
  },

  async webhookGetSecret(channelId: string): Promise<string | null> {
    return await invoke('webhook_get_secret', { channelId });
  },

  async webhookHasSecret(channelId: string): Promise<boolean> {
    return await invoke('webhook_has_secret', { channelId });
  },

  async webhookDeleteSecret(channelId: string): Promise<void> {
    return await invoke('webhook_delete_secret', { channelId });
  },

  async webhookSendAlert(params: {
    channelId: string;
    kind: 'telegram' | 'discord' | 'slack' | 'generic';
    telegramChatId?: string | null;
    payloadJson: string;
  }): Promise<string> {
    return await invoke('webhook_send_alert', {
      channelId: params.channelId,
      kind: params.kind,
      telegramChatId: params.telegramChatId || null,
      payloadJson: params.payloadJson,
    });
  },

  async sshWrite(sessionId: string, data: string): Promise<void> {
    return await invoke('ssh_write', { sessionId, data });
  },

  async sshResize(sessionId: string, cols: number, rows: number): Promise<void> {
    return await invoke('ssh_resize', { sessionId, cols, rows });
  },

  async sshClose(sessionId: string): Promise<void> {
    return await invoke('ssh_close', { sessionId });
  },

  async sftpList(sessionId: string, remotePath: string): Promise<RemoteFileItem[]> {
    return await invoke('sftp_list', { sessionId, remotePath });
  },

  async sftpReadFile(sessionId: string, remotePath: string): Promise<string> {
    return await invoke('sftp_read_file', { sessionId, remotePath });
  },

  async sftpWriteFile(sessionId: string, remotePath: string, content: string): Promise<void> {
    return await invoke('sftp_write_file', { sessionId, remotePath, content });
  },

  async sftpDownloadBinary(sessionId: string, remotePath: string): Promise<string> {
    return await invoke('sftp_download_binary', { sessionId, remotePath });
  },

  async sftpUploadBinary(sessionId: string, remotePath: string, base64Data: string): Promise<void> {
    return await invoke('sftp_upload_binary', { sessionId, remotePath, base64Data });
  },

  async sftpDeletePath(sessionId: string, remotePath: string, isDir: boolean): Promise<void> {
    return await invoke('sftp_delete_path', { sessionId, remotePath, isDir });
  },

  async sftpDelete(sessionId: string, remotePath: string, isDir: boolean): Promise<void> {
    return await invoke('sftp_delete_path', { sessionId, remotePath, isDir });
  },

  async sftpCreateDirectory(sessionId: string, remotePath: string): Promise<void> {
    return await invoke('sftp_create_directory', { sessionId, remotePath });
  },

  async sftpCreateDir(sessionId: string, remotePath: string): Promise<void> {
    return await invoke('sftp_create_directory', { sessionId, remotePath });
  },

  async sftpRenamePath(sessionId: string, oldPath: string, newPath: string): Promise<void> {
    return await invoke('sftp_rename_path', { sessionId, oldPath, newPath });
  },

  async sftpRename(sessionId: string, oldPath: string, newPath: string): Promise<void> {
    return await invoke('sftp_rename_path', { sessionId, oldPath, newPath });
  },

  async sftpDuplicatePath(sessionId: string, path: string, newPath: string): Promise<void> {
    return await invoke('sftp_duplicate_path', { sessionId, path, newPath });
  },

  async sftpWriteText(sessionId: string, remotePath: string, content: string): Promise<void> {
    return await invoke('sftp_write_file', { sessionId, remotePath, content });
  },

  async sftpReadText(sessionId: string, remotePath: string): Promise<string> {
    return await invoke('sftp_read_file', { sessionId, remotePath });
  },

  async sftpDownloadStream(sessionId: string, transferId: string, remotePath: string, localPath: string, resumeFrom?: number): Promise<void> {
    return await invoke('sftp_download_stream', { sessionId, transferId, remotePath, localPath, resumeFrom: resumeFrom ?? null });
  },

  async sftpUploadStream(sessionId: string, transferId: string, localPath: string, remotePath: string, resumeFrom?: number): Promise<void> {
    return await invoke('sftp_upload_stream', { sessionId, transferId, localPath, remotePath, resumeFrom: resumeFrom ?? null });
  },

  async sftpUploadStreamOpen(sessionId: string, transferId: string, remotePath: string, totalBytes: number): Promise<void> {
    return await invoke('sftp_upload_stream_open', { sessionId, transferId, remotePath, totalBytes });
  },

  async sftpUploadStreamChunk(transferId: string, offset: number, chunk: Uint8Array): Promise<number> {
    return await invoke('sftp_upload_stream_chunk', chunk, {
      headers: {
        'x-transfer-id': transferId,
        'x-offset': String(offset),
      },
    });
  },

  async sftpUploadStreamFinish(transferId: string): Promise<void> {
    return await invoke('sftp_upload_stream_finish', { transferId });
  },

  async sftpUploadStreamAbort(transferId: string): Promise<void> {
    return await invoke('sftp_upload_stream_abort', { transferId });
  },

  async sftpDownloadFolder(sessionId: string, remoteFolder: string, localFolder: string, concurrency?: number, transferId?: string): Promise<void> {
    return await invoke('sftp_download_folder', { sessionId, transferId: transferId || null, remoteFolder, localFolder, concurrency: concurrency || null });
  },

  async sftpUploadFolder(sessionId: string, localFolder: string, remoteFolder: string, concurrency?: number, transferId?: string): Promise<void> {
    return await invoke('sftp_upload_folder', { sessionId, transferId: transferId || null, localFolder, remoteFolder, concurrency: concurrency || null });
  },

  async sftpTransferRemoteToRemote(srcSessionId: string, dstSessionId: string, transferId: string, srcPath: string, dstPath: string, concurrency?: number): Promise<void> {
    return await invoke('sftp_transfer_remote_to_remote', { srcSessionId, dstSessionId, transferId, srcPath, dstPath, concurrency: concurrency || null });
  },

  async sftpCancelTransfer(transferId: string): Promise<void> {
    return await invoke('sftp_cancel_transfer', { transferId });
  },

  async sftpCancelAll(): Promise<void> {
    return await invoke('sftp_cancel_all');
  },

  async sftpSetConcurrency(concurrency: number): Promise<void> {
    return await invoke('sftp_set_concurrency', { concurrency });
  },

  async sftpSetSudo(sessionId: string, enable: boolean, customCommand?: string): Promise<boolean> {
    return await invoke('sftp_set_sudo', { sessionId, enable, customCommand: customCommand || null });
  },

  async sftpGetSudoStatus(sessionId: string): Promise<boolean> {
    return await invoke('sftp_get_sudo_status', { sessionId });
  },

  async sftpFixPermissions(sessionId: string, remotePath: string): Promise<string> {
    return await invoke('sftp_fix_permissions', { sessionId, remotePath });
  },

  async fsListLocalDir(dirPath: string): Promise<LocalFileItem[]> {
    return await invoke('fs_list_local_dir', { dirPath });
  },

  async fsGetLocalDrives(): Promise<LocalDriveItem[]> {
    return await invoke('fs_get_local_drives');
  },

  async fsCreateDir(dirPath: string): Promise<void> {
    return await invoke('fs_create_dir', { dirPath });
  },

  async fsCreateFile(filePath: string): Promise<void> {
    return await invoke('fs_create_file', { filePath });
  },

  async fsDeletePath(path: string, isDir: boolean): Promise<void> {
    return await invoke('fs_delete_path', { path, isDir });
  },

  async fsRenamePath(oldPath: string, newPath: string): Promise<void> {
    return await invoke('fs_rename_path', { oldPath, newPath });
  },

  async fsDuplicatePath(path: string, newPath: string, isDir: boolean): Promise<void> {
    return await invoke('fs_duplicate_path', { path, newPath, isDir });
  },

  async fsGetFolderSize(dirPath: string): Promise<number> {
    return await invoke('fs_get_folder_size', { dirPath });
  },

  async fsReadTextFile(filePath: string): Promise<string> {
    return await invoke('fs_read_text_file', { filePath });
  },

  async fsWriteTextFile(filePath: string, content: string): Promise<void> {
    return await invoke('fs_write_text_file', { filePath, content });
  },

  /** Read a local state file from the app data dir. Empty string if absent. */
  async localStateLoad(relative: string): Promise<string> {
    return await invoke('local_state_load', { relative });
  },

  /** Write a local state file atomically inside the app data dir. */
  async localStateSave(relative: string, content: string): Promise<void> {
    return await invoke('local_state_save', { relative, content });
  },

  async readLocalPrivateKeyFile(filePath: string): Promise<string> {
    return await invoke('read_local_private_key_file', { filePath });
  },

  async sshIsSessionActive(sessionId: string): Promise<boolean> {
    return await invoke('ssh_is_session_active', { sessionId });
  },

  async sshGetServerMetrics(sessionId: string): Promise<any> {
    return await invoke('ssh_get_server_metrics', { sessionId });
  },

  async sshGetServerMetricsFull(sessionId: string): Promise<import('../utils/monitoringParser').ServerMetricsFull> {
    return await invoke('ssh_get_server_metrics_full', { sessionId });
  },

  async openMonitoringWindow(sessionId: string, title?: string, configId?: string): Promise<void> {
    return await invoke('open_monitoring_window', {
      sessionId,
      title: title || 'Server',
      configId: configId || null,
    });
  },

  async openInstallerWindow(sessionId: string, title?: string): Promise<void> {
    return await invoke('open_installer_window', { sessionId, title: title || 'Server' });
  },

  // App discovery & log streaming
  async sshListRunningApps(sessionId: string): Promise<string> {
    return await invoke('ssh_list_running_apps', { sessionId });
  },

  async sshStartLogStream(sessionId: string, command: string, label: string): Promise<string> {
    return await invoke('ssh_start_log_stream', { sessionId, command, label });
  },

  async sshWriteLogStream(streamId: string, data: string): Promise<void> {
    return await invoke('ssh_write_log_stream', { streamId, data });
  },

  async sshResizeLogStream(streamId: string, cols: number, rows: number): Promise<void> {
    return await invoke('ssh_resize_log_stream', { streamId, cols, rows });
  },

  async sshStopLogStream(streamId: string): Promise<void> {
    return await invoke('ssh_stop_log_stream', { streamId });
  },

  async sshListActiveLogStreams(sessionId: string): Promise<string[]> {
    return await invoke('ssh_list_active_log_streams', { sessionId });
  },

  onLogStreamChunk(streamId: string, callback: (chunk: string) => void): Promise<UnlistenFn> {
    return listen(`log-stream-chunk:${streamId}`, (event) => {
      callback(event.payload as string);
    });
  },

  onLogStreamEnded(streamId: string, callback: () => void): Promise<UnlistenFn> {
    return listen(`log-stream-ended:${streamId}`, () => {
      callback();
    });
  },

  async sshExecCommand(sessionId: string, command: string, stdinData?: string): Promise<string> {
    return await invoke('ssh_exec_command', stdinData !== undefined
      ? { sessionId, command, stdinData }
      : { sessionId, command });
  },

  /**
   * Executes a remote command with optional sudo password piped over SSH channel stdin
   * (never embedded in argv / `/proc/<pid>/cmdline`).
   * Callers should pass a command built WITHOUT inline sudo password when `useSudo && sudoPass` is set.
   */
  async sshExecSudoCommand(
    sessionId: string,
    command: string,
    useSudo: boolean,
    sudoPass?: string,
  ): Promise<string> {
    if (useSudo && sudoPass && sudoPass.length > 0) {
      const q = `'${command.replace(/'/g, "'\\''")}'`;
      const wrapped =
        `_boba_ssh_c="\${SSH_CLIENT%% *}" ; ` +
        `case "$_boba_ssh_c" in ''|*[!0-9a-fA-F.:]*) _boba_ssh_c="" ;; esac ; ` +
        `exec sudo -S -p '' env "SSH_CLIENT=$_boba_ssh_c" sh -c ${q}`;
      return await this.sshExecCommand(sessionId, wrapped, `${sudoPass}\n`);
    }
    return await this.sshExecCommand(sessionId, command);
  },

  async openLogFile(): Promise<void> {
    return await invoke('open_log_file');
  },

  async readRecentLogs(): Promise<string> {
    return await invoke('read_recent_logs');
  },

  async readLogFileTail(path?: string | null, maxBytes?: number): Promise<{
    path: string;
    content: string;
    totalBytes: number;
    truncated: boolean;
    exists: boolean;
  }> {
    return await invoke('read_log_file_tail', {
      path: path || null,
      maxBytes: maxBytes ?? null,
    });
  },

  async clearLogFile(path?: string | null): Promise<void> {
    return await invoke('clear_log_file', {
      path: path || null,
    });
  },

  async fetchAiModels(endpoint: string, apiKey?: string): Promise<string[]> {
    return await invoke('fetch_ai_models', { endpoint, apiKey: apiKey || null });
  },

  async aiHttpStream(
    streamId: string,
    url: string,
    headers: Record<string, string>,
    body: string
  ): Promise<void> {
    return await invoke('ai_http_stream', { streamId, url, headers, body });
  },

  async aiOpencodeStream(
    streamId: string,
    baseUrl: string,
    password: string,
    model: string,
    prompt: string
  ): Promise<void> {
    return await invoke('ai_opencode_stream', { streamId, baseUrl, password, model, prompt });
  },

  async aiAntigravityModels(): Promise<string[]> {
    return await invoke('ai_antigravity_models');
  },

  async aiAntigravityStream(
    streamId: string,
    model: string,
    prompt: string,
    systemContext?: string | null,
    threadId?: string | null,
    sessionId?: string | null,
    tools?: Array<{ name: string; description: string; inputSchema: Record<string, any> }> | null
  ): Promise<void> {
    return await invoke('ai_antigravity_stream', {
      streamId,
      model,
      prompt,
      systemContext: systemContext || null,
      threadId: threadId || null,
      sessionId: sessionId || null,
      tools: tools || null,
    });
  },

  async aiAntigravityMcpResult(
    requestId: string,
    ok: boolean,
    content: string
  ): Promise<void> {
    return await invoke('ai_antigravity_mcp_result', { requestId, ok, content });
  },

  onAiAntigravityMcpTool(
    callback: (payload: {
      request_id: string;
      stream_id: string;
      thread_id?: string | null;
      session_id: string;
      tool_name: string;
      arguments: Record<string, any>;
    }) => void
  ): Promise<UnlistenFn> {
    return listen('ai-antigravity-mcp-tool', (event) => {
      callback(event.payload as any);
    });
  },

  async aiAntigravityCancel(streamId: string): Promise<void> {
    return await invoke('ai_antigravity_cancel', { streamId });
  },

  async aiAntigravityCloseThread(threadId: string): Promise<void> {
    return await invoke('ai_antigravity_close_thread', { threadId });
  },

  onAiStreamEvent(callback: (payload: { stream_id: string; chunk?: string; done: boolean; error?: string }) => void): Promise<UnlistenFn> {
    return listen('ai-stream-event', (event) => {
      callback(event.payload as any);
    });
  },

  async sshStartTunnel(
    sessionId: string,
    tunnelId: string,
    name: string,
    localHost: string,
    localPort: number,
    remoteHost: string,
    remotePort: number
  ): Promise<ActiveTunnelInfo> {
    return await invoke('ssh_start_tunnel', {
      sessionId,
      tunnelId,
      name,
      localHost,
      localPort,
      remoteHost,
      remotePort,
    });
  },

  async sshStopTunnel(tunnelId: string): Promise<void> {
    return await invoke('ssh_stop_tunnel', { tunnelId });
  },

  async sshListActiveTunnels(sessionId?: string): Promise<ActiveTunnelInfo[]> {
    return await invoke('ssh_list_active_tunnels', { sessionId: sessionId || null });
  },

  // Event listeners
  onSftpProgress(callback: (payload: any) => void): Promise<UnlistenFn> {
    return listen('sftp-progress', (event) => {
      callback(event.payload);
    });
  },

  onSshData(sessionId: string, callback: (data: string) => void): Promise<UnlistenFn> {
    return listen(`ssh-data:${sessionId}`, (event) => {
      callback(event.payload as string);
    });
  },

  onSshError(sessionId: string, callback: (error: string) => void): Promise<UnlistenFn> {
    return listen(`ssh-error:${sessionId}`, (event) => {
      callback(event.payload as string);
    });
  },

  onSshClosed(sessionId: string, callback: () => void): Promise<UnlistenFn> {
    return listen(`ssh-closed:${sessionId}`, () => {
      callback();
    });
  },

  onSshConnected(sessionId: string, callback: (connId: number) => void): Promise<UnlistenFn> {
    return listen(`ssh-connected:${sessionId}`, (event) => {
      callback(event.payload as number);
    });
  },

  emitMonitoringReconnectRequest(payload: {
    sessionId: string;
    configId?: string;
    hostTitle: string;
    windowLabel: string;
    force?: boolean;
  }): Promise<void> {
    return emitTo('main', 'monitoring-request-reconnect', payload);
  },

  onMonitoringReconnectRequest(
    callback: (payload: {
      sessionId: string;
      configId?: string;
      hostTitle: string;
      windowLabel: string;
      force?: boolean;
    }) => void
  ): Promise<UnlistenFn> {
    return listen('monitoring-request-reconnect', (event) => {
      callback(event.payload as any);
    });
  },

  emitMonitoringReconnectResult(
    windowLabel: string,
    payload: {
      status: 'already_connected' | 'reconnecting' | 'rebound' | 'tab_not_found';
      sessionId?: string;
      title?: string;
    }
  ): Promise<void> {
    return emitTo(windowLabel, `monitoring-reconnect-result:${windowLabel}`, payload);
  },

  onMonitoringReconnectResult(
    windowLabel: string,
    callback: (payload: {
      status: 'already_connected' | 'reconnecting' | 'rebound' | 'tab_not_found';
      sessionId?: string;
      title?: string;
    }) => void
  ): Promise<UnlistenFn> {
    return listen(`monitoring-reconnect-result:${windowLabel}`, (event) => {
      callback(event.payload as any);
    });
  },
};
