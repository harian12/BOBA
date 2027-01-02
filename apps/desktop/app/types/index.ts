export interface Folder {
  id: string;
  name: string;
  parent_id: string | null;
  type?: 'session' | 'db';
}

export interface SnippetItem {
  id: string;
  title: string;
  command: string;
  description?: string;
}

export interface SshSessionConfig {
  id: string;
  folder_id: string | null;
  name: string;
  host: string;
  port: number;
  username: string;
  auth_type: 'password' | 'key';
  password?: string;
  key_id?: string;
  sftp_auto_open: boolean;
  terminal_theme?: string;
  snippets?: SnippetItem[];
  sftp_sudo?: boolean;
  sftp_sudo_command?: string;
  jump_host_id?: string;
}

export interface JumpHop {
  host: string;
  port: number;
  username: string;
  password?: string | null;
  private_key?: string | null;
  passphrase?: string | null;
}

export interface EphemeralExecResult {
  stdout: string;
  stderr: string;
  exit_code: number;
  timed_out: boolean;
  duration_ms: number;
}

export interface ServerMetricsFullLike {
  cpu_usage: number;
  cpu_iowait?: number;
  cpu_cores: number;
  ram_used_mb: number;
  ram_available_mb?: number;
  ram_total_mb: number;
  ram_percent: number;
  swap_used_mb?: number;
  swap_total_mb?: number;
  swap_percent?: number;
  disk_used: string;
  disk_total: string;
  disk_avail?: string;
  disk_percent: number;
  uptime: string;
  load_avg: string;
}

export interface FleetProbeResult {
  metrics: ServerMetricsFullLike;
  latency_ms: number;
  reused_active: boolean;
}

export type DeployStackPreset =
  | 'laravel'
  | 'nextjs'
  | 'nuxt'
  | 'node'
  | 'django'
  | 'docker_compose'
  | 'custom';

export interface DeployStep {
  id: string;
  label: string;
  command: string;
  enabled: boolean;
  continue_on_error?: boolean;
  use_sudo?: boolean;
}

export interface DeployProfile {
  id: string;
  session_id: string;
  name: string;
  preset: DeployStackPreset;
  app_path: string;
  branch: string;
  lock_timeout_sec?: number;
  use_flock?: boolean;
  health_check_url?: string;
  health_check_expect_status?: number;
  steps: DeployStep[];
  created_at: string;
  updated_at: string;
}

export type EnvStage = 'development' | 'staging' | 'production' | 'other';

export interface EnvSnapshotItem {
  id: string;
  session_id: string;
  label: string;
  remote_path: string;
  environment: EnvStage;
  content: string;
  key_count: number;
  sha256: string;
  created_at: string;
  restart_hint?: string;
}

export interface SshKeyItem {
  id: string;
  name: string;
  private_key: string;
  passphrase?: string;
}

export interface DbSavedQuery {
  id: string;
  title: string;
  query: string;
  engine?: string;
  db_connection_id?: string;
  db_name?: string;
  description?: string;
  createdAt: number;
}

export interface DbServerMetrics {
  engine: string;
  uptime_seconds: number;
  version: string;
  active_connections: number;
  max_connections: number;
  queries_count: number;
  memory_used_bytes?: number | null;
  memory_peak_bytes?: number | null;
  cache_hit_rate_pct?: number | null;
  extra_info: Record<string, string>;
}

export interface DbExplainResult {
  format: string;
  raw_output: string;
  warnings: string[];
  suggestions: string[];
  has_full_table_scan: boolean;
}

export interface DbProcessItem {
  id: number;
  user: string;
  host: string;
  db?: string | null;
  command: string;
  time_seconds: number;
  state?: string | null;
  info?: string | null;
}

export interface DbForeignKeyRelation {
  from_table: string;
  from_column: string;
  to_table: string;
  to_column: string;
  constraint_name?: string | null;
}

export interface DbUserItem {
  username: string;
  host: string;
  privileges: string[];
  is_superuser: boolean;
}

export interface VaultData {
  vault_version: number;
  updated_at: string;
  folders: Folder[];
  sessions: SshSessionConfig[];
  keys: SshKeyItem[];
  snippets: SnippetItem[];
  databases?: DbConnectionConfig[];
  db_snippets?: DbSavedQuery[];
  deploy_profiles?: DeployProfile[];
  env_snapshots?: EnvSnapshotItem[];
}

export interface DbConnectionConfig {
  id: string;
  name: string;
  engine: 'mysql' | 'postgres' | 'sqlite' | 'redis' | 'mongodb';
  host?: string;
  port?: number;
  username?: string;
  password?: string;
  database?: string;
  ssl?: boolean;
  sqlite_path?: string;
  is_remote_sqlite?: boolean;
  ssh_tunnel_enabled?: boolean;
  ssh_session_id?: string;
  folder_id?: string | null;
  color?: string;
}

export interface DbColumnMeta {
  name: string;
  data_type: string;
  is_nullable: boolean;
  is_primary_key: boolean;
  default_value?: string | null;
}

export interface DbTableMeta {
  name: string;
  schema?: string | null;
  table_type: string; // 'TABLE' | 'VIEW' | 'COLLECTION' | 'STRING' | 'HASH' | etc
  row_count?: number | null;
  columns: DbColumnMeta[];
}

export interface DbSchemaOverview {
  databases: string[];
  current_database?: string | null;
  tables: DbTableMeta[];
}

export interface DbQueryResult {
  statement?: string;
  columns: string[];
  rows: any[][];
  affected_rows: number;
  execution_time_ms: number;
  error?: string | null;
}

export interface DbTableDumpHint {
  name: string;
  estimatedRows?: number | null;
}

export type DbDumpJobStatus =
  | 'running'
  | 'reconnecting'
  | 'paused'
  | 'interrupted'
  | 'completed'
  | 'cancelled'
  | 'error';

export interface DbDumpRequest {
  dumpId: string;
  selectedDb?: string | null;
  tables: DbTableDumpHint[];
  splitMode: 'per_table' | 'single';
  outputPath: string;
  includeStructure: boolean;
  includeData: boolean;
  dropTableIfExists: boolean;
  disableFkChecks: boolean;
  compressGzip: boolean;
  concurrency?: number;
  batchRows?: number;
  maxStatementBytes?: number;
  resume?: boolean;
  autoRetryCount?: number;
}

export interface LogFileContent {
  path: string;
  content: string;
  totalBytes: number;
  truncated: boolean;
  exists: boolean;
}

export type DbImportStatus =
  | 'queued'
  | 'running'
  | 'reconnecting'
  | 'paused'
  | 'cancelled'
  | 'completed'
  | 'error';

export interface DbImportWindowContext {
  windowKey: string;
  config: DbConnectionConfig;
  activeDb?: string | null;
  tables: DbTableMeta[];
  maxConcurrentFiles: number;
}

export interface ScannedImportFile {
  path: string;
  name: string;
  size: number;
  kind: 'sql' | 'csv';
  isGzip: boolean;
  inferredTable: string;
}

export interface DbImportJobInfo {
  id: string;
  windowKey: string;
  connectionName: string;
  engine: string;
  databaseName: string;
  filePath: string;
  fileName: string;
  mode: 'sql' | 'csv' | string;
  targetTable?: string | null;
  status: DbImportStatus;
  bytesRead: number;
  totalBytes: number;
  statementsDone: number;
  statementsFailed: number;
  rowsAffected: number;
  elapsedMs: number;
  rowsPerSec: number;
  percent: number;
  resumeOffset: number;
  canResume: boolean;
  retryAttempt: number;
  maxRetries: number;
  currentStatementSecs: number;
  message: string;
  errorLogPath: string;
  startedAtMs: number;
  parallelWorkers: number;
  runStartBytes?: number;
  runStartElapsedMs?: number;
}

export interface DbImportRequest {
  importId: string;
  selectedDb?: string;
  filePath: string;
  startOffset?: number;
  disableFkChecks: boolean;
  onError: 'stop' | 'skip';
  mode?: 'sql' | 'csv';
  targetTable?: string;
  csvDelimiter?: string;
  csvHasHeader?: boolean;
  csvBatchRows?: number;
  csvEmptyAsNull?: boolean;
  bulkLoad?: boolean;
  parallelWorkers?: number;
}

export interface CsvImportPreview {
  fileSize: number;
  delimiter: string;
  headers: string[];
  sampleRows: string[][];
  isGzip: boolean;
}

export interface DbImportProgressEvent {
  importId: string;
  status: DbImportStatus;
  bytesRead: number;
  totalBytes: number;
  statementsDone: number;
  statementsFailed: number;
  rowsAffected: number;
  elapsedMs: number;
  rowsPerSec: number;
  percent: number;
  resumeOffset: number;
  canResume: boolean;
  retryAttempt: number;
  maxRetries: number;
  currentStatementSecs: number;
  message: string;
  errorLogPath: string;
}

export interface DbDumpProgressEvent {
  dumpId: string;
  currentTable: string;
  completedTables: number;
  totalTables: number;
  dumpedRows: number;
  estimatedTotalRows: number;
  bytesWritten: number;
  elapsedMs: number;
  rowsPerSec: number;
  percent: number;
  status: DbDumpJobStatus;
  retryAttempt: number;
  maxRetries: number;
  canResume: boolean;
  outputPath: string;
  message: string;
}

export interface DbDumpSummary {
  dumpId: string;
  tablesDumped: number;
  totalRows: number;
  bytesWritten: number;
  elapsedMs: number;
  rowsPerSec: number;
  outputPath: string;
  filesCreated: string[];
  resumedFromCheckpoint: boolean;
}

export interface DbDumpWindowContext {
  windowKey: string;
  config: DbConnectionConfig;
  activeDb?: string | null;
  tables: DbTableMeta[];
  initialSelectedTable?: string | null;
}

export interface DbDumpJobInfo {
  id: string;
  connectionName: string;
  engine: string;
  databaseName: string;
  splitMode: 'per_table' | 'single' | string;
  compressGzip: boolean;
  currentTable: string;
  completedTables: number;
  totalTables: number;
  dumpedRows: number;
  estimatedTotalRows: number;
  bytesWritten: number;
  elapsedMs: number;
  rowsPerSec: number;
  percent: number;
  status: DbDumpJobStatus;
  retryAttempt: number;
  maxRetries: number;
  canResume: boolean;
  outputPath: string;
  message: string;
  revealWhenDone: boolean;
  startedAtMs: number;
}

export interface DbCheckpointInfo {
  exists: boolean;
  databaseName: string;
  splitMode: string;
  compressGzip: boolean;
  totalTables: number;
  completedTables: number;
  savedRows: number;
  savedBytes: number;
  updatedAt: string;
  tableNames: string[];
}

export interface RemoteFileItem {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
  modified_time: number;
  permissions: number;
}

export interface LocalFileItem {
  name: string;
  path: string;
  is_dir: boolean;
  is_hidden?: boolean;
  is_system?: boolean;
  size: number;
  modified_time: number;
}

export interface LocalDriveItem {
  name: string;
  path: string;
}

export interface ServerMetrics {
  cpu_usage: number;
  ram_used_mb: number;
  ram_total_mb: number;
  ram_percent: number;
  disk_used: string;
  disk_total: string;
  disk_percent: number;
  uptime: string;
  load_avg: string;
}

export interface ActiveTab {
  id: string; // session ID or editor/sftp/dbms/fleet tab ID
  type?: 'terminal' | 'editor' | 'sftp' | 'dbms' | 'fleet';
  title: string;
  sessionConfig: SshSessionConfig;
  connected: boolean;
  error?: string;
  sftpOpen: boolean;
  currentRemotePath: string;
  parentSessionId?: string;
  metrics?: ServerMetrics;
  // Editor tab specific fields
  editorFile?: {
    path: string;
    name: string;
    content: string;
    originalContent: string;
    isDirty: boolean;
    saving: boolean;
    parentSessionId: string;
  };
  // DBMS tab specific fields
  dbConnection?: DbConnectionConfig;
  dbActiveDatabase?: string;
}

export interface VaultSnapshot {
  vault_version: number;
  updated_at: string;
  folders: Folder[];
  sessions: SshSessionConfig[];
  keys: SshKeyItem[];
  snippets: SnippetItem[];
  databases?: DbConnectionConfig[];
  db_snippets?: DbSavedQuery[];
  deploy_profiles?: DeployProfile[];
  env_snapshots?: EnvSnapshotItem[];
}

// AI Copilot & Server Agent Types
export type AiProviderType = 'openai' | 'anthropic' | 'gemini' | 'ollama' | 'custom' | 'opencode' | 'antigravity';

export interface AiProviderConfig {
  id: string;
  name: string;
  type: AiProviderType;
  baseUrl: string;
  apiKey: string;
  model: string;
  availableModels?: string[];
  source?: string;
}

export interface AiToolCall {
  id: string;
  name: string;
  args: Record<string, any>;
  status: 'pending_approval' | 'running' | 'completed' | 'rejected' | 'failed';
  result?: any;
  error?: string;
  executedAt?: number;
}

export type AiCopilotMode = 'plan' | 'build';

export interface AiChatMessage {
  id: string;
  role: 'user' | 'assistant' | 'system' | 'tool';
  content: string;
  toolCalls?: AiToolCall[];
  toolCallId?: string;
  createdAt: number;
}

export interface AiThreadCompaction {
  summary: string;
  compactedUpToMessageId: string;
  compactedMessageCount: number;
  tokensBefore: number;
  tokensAfter: number;
  compactedAt: number;
}

export interface AiChatThread {
  id: string;
  sessionId: string;
  title: string;
  messages: AiChatMessage[];
  compaction?: AiThreadCompaction;
  createdAt: number;
  updatedAt: number;
}

export interface ReleaseAssetInfo {
  name: string;
  size: number;
  download_url: string;
  browser_download_url: string;
}

export interface AppUpdateInfo {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  release_name: string;
  release_notes: string;
  published_at: string;
  html_url: string;
  assets: ReleaseAssetInfo[];
}

export interface ActiveTunnelInfo {
  tunnel_id: string;
  session_id: string;
  name: string;
  local_host: string;
  local_port: number;
  remote_host: string;
  remote_port: number;
  is_active: boolean;
}

export interface TunnelConfig {
  id: string;
  sessionId: string;
  name: string;
  localHost: string;
  localPort: number;
  remoteHost: string;
  remotePort: number;
  autoStart?: boolean;
}

export type ServerMemoryFactCategory =
  | 'os'
  | 'service'
  | 'path'
  | 'network'
  | 'database'
  | 'habit'
  | 'note';

export interface ServerMemoryFact {
  id: string;
  category: ServerMemoryFactCategory;
  key: string;
  value: string;
  updatedAt: number;
}

export interface CachedStepItem {
  toolName: string;
  commandOrQuery: string;
  summary?: string;
}

export interface CachedStepPlaybook {
  id: string;
  intent: string;
  keywords: string[];
  steps: CachedStepItem[];
  successCount: number;
  lastUsedAt: number;
  sourceMessageId?: string;
}

export interface SecurityIncidentRecord {
  id: string;
  title: string;
  vector: string;
  indicators: string[];
  checkCommands: string[];
  status: 'resolved' | 'monitoring';
  recordedAt: number;
  lastCheckedAt?: number;
}

export interface HostCopilotMemory {
  hostKey: string;
  facts: ServerMemoryFact[];
  playbooks: CachedStepPlaybook[];
  incidents: SecurityIncidentRecord[];
  updatedAt: number;
}

// Direct Database Migration (Server A -> Server B)
export type DbMigrateDataMode = 'structure_and_data' | 'structure_only' | 'data_only';
export type DbMigrateConflictMode =
  | 'drop_recreate'
  | 'truncate'
  | 'append'
  | 'append_ignore'
  | 'skip_existing';
export type DbMigrateStatus =
  | 'running'
  | 'reconnecting'
  | 'paused'
  | 'completed'
  | 'cancelled'
  | 'error';

export interface DbMigrateObjectItem {
  name: string;
  objectType: string;
  extra?: string | null;
  estimatedRows?: number | null;
}

export interface DbMigrateObjectsSummary {
  engine: string;
  database: string;
  tables: DbMigrateObjectItem[];
  views: DbMigrateObjectItem[];
  triggers: DbMigrateObjectItem[];
  routines: DbMigrateObjectItem[];
  events: DbMigrateObjectItem[];
  supportsRoutines: boolean;
  supportsEvents: boolean;
  warnings?: string[];
}

export interface DbMigrateRoutineRef {
  name: string;
  kind: 'FUNCTION' | 'PROCEDURE';
}

export interface DbMigrateRequest {
  migrateId: string;
  windowKey: string;
  sourceDb?: string | null;
  targetDb?: string | null;
  tables: string[];
  tableRowHints: Record<string, number>;
  views: string[];
  triggers: string[];
  routines: DbMigrateRoutineRef[];
  events: string[];
  dataMode: DbMigrateDataMode;
  conflictMode: DbMigrateConflictMode;
  disableFkChecks: boolean;
  stripDefiner: boolean;
  resetPgSequences: boolean;
  createTargetDb: boolean;
  continueOnError: boolean;
  concurrency?: number;
  batchRows?: number;
  maxStatementBytes?: number;
  resume?: boolean;
}

export interface DbMigrateObjectLog {
  phase: string;
  objectType: string;
  name: string;
  status: 'ok' | 'skipped' | 'warning' | 'error';
  rows: number;
  message: string;
  /** Client-only monotonic key for stable Vue v-for rendering */
  logKey?: number;
}

export interface DbMigrateProgressEvent {
  migrateId: string;
  windowKey: string;
  runEpoch?: number;
  eventSeq?: number;
  phase: string;
  currentObject: string;
  completedObjects: number;
  totalObjects: number;
  migratedRows: number;
  estimatedTotalRows: number;
  bytesStreamed: number;
  elapsedMs: number;
  rowsPerSec: number;
  percent: number;
  status: DbMigrateStatus;
  retryAttempt: number;
  maxRetries: number;
  canResume: boolean;
  message: string;
  objectLog?: DbMigrateObjectLog | null;
}

export interface DbMigrateWindowContext {
  windowKey: string;
  sourceConfig: DbConnectionConfig;
  sourceActiveDb?: string | null;
  sourceTables: DbTableMeta[];
  availableConnections: DbConnectionConfig[];
}

export interface DbMigrateJobInfo {
  id: string;
  windowKey: string;
  runEpoch?: number;
  eventSeq?: number;
  sourceName: string;
  targetName: string;
  engine: string;
  sourceDb: string;
  targetDb: string;
  phase: string;
  currentObject: string;
  completedObjects: number;
  totalObjects: number;
  migratedRows: number;
  estimatedTotalRows: number;
  bytesStreamed: number;
  elapsedMs: number;
  rowsPerSec: number;
  percent: number;
  status: DbMigrateStatus;
  retryAttempt: number;
  maxRetries: number;
  canResume: boolean;
  message: string;
  startedAtMs: number;
  objectLogs: DbMigrateObjectLog[];
}
