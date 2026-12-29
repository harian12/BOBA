/**
 * Durable per-connection DBMS workspace state (open sub-tabs, SQL text,
 * active database, active tab, pagination, filter, and sort).
 *
 * Stored in its own JSON file per connection under the app data directory via
 * Rust's atomic `local_state_load` / `local_state_save` commands so it never
 * shares the 5 MB `localStorage` quota with the encrypted vault.
 *
 * Runtime-only fields (query result rows, pending edits, errors, execution
 * flags) are intentionally excluded so files stay small and reopen stays fast
 * and safe.
 */

import type { LocalStateBridge } from './chatArchive.ts';

export interface PersistedDbmsFilterRule {
  id: string;
  conjunction: 'AND' | 'OR';
  column: string;
  operator: string;
  value: string;
}

export interface PersistedDbmsFilterState {
  rules: PersistedDbmsFilterRule[];
  active: boolean;
}

export interface PersistedDbmsSortState {
  colIdx: number | null;
  colName: string | null;
  direction: 'asc' | 'desc';
}

export type PersistedDbmsViewTab = 'data' | 'structure' | 'ddl' | 'erd';

export interface PersistedDbmsTab {
  id: string;
  title: string;
  tableName?: string;
  isErd?: boolean;
  savedSnippetId?: string;
  text: string;
  showQueryEditor: boolean;
  currentPage: number;
  pageSize: number;
  activeViewTab: PersistedDbmsViewTab;
  filterState: PersistedDbmsFilterState;
  sortState: PersistedDbmsSortState;
}

export interface PersistedDbmsWorkspace {
  version: 1;
  activeDatabase: string;
  activeQueryTabId: string;
  tabs: PersistedDbmsTab[];
  pinnedTables?: string[];
  queryHistory?: string[];
  updatedAt: number;
}

const VALID_VIEW_TABS = new Set<PersistedDbmsViewTab>(['data', 'structure', 'ddl', 'erd']);
const DEFAULT_SAVE_DEBOUNCE_MS = 400;
const MAX_PAGE_SIZE = 5000;
const MAX_QUERY_HISTORY = 100;

function normalizeStringList(raw: unknown, maxItems?: number): string[] {
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  const result: string[] = [];
  for (const item of raw) {
    if (typeof item !== 'string') continue;
    const trimmed = item.trim();
    if (!trimmed || seen.has(trimmed)) continue;
    seen.add(trimmed);
    result.push(trimmed);
    if (maxItems && result.length >= maxItems) break;
  }
  return result;
}

interface PendingWrite {
  timer: ReturnType<typeof setTimeout> | null;
  workspace: PersistedDbmsWorkspace;
  bridge?: LocalStateBridge;
}

const pendingWrites = new Map<string, PendingWrite>();

async function resolveBridge(bridge?: LocalStateBridge): Promise<LocalStateBridge> {
  if (bridge) return bridge;
  const mod = await import('../services/tauriBridge');
  return mod.tauriBridge;
}

function shortHash(value: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < value.length; i++) {
    hash ^= value.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0).toString(16).padStart(8, '0');
}

function sanitizeKey(raw: string, fallback = 'default'): string {
  const trimmed = String(raw || '').trim();
  if (!trimmed) return fallback;
  const safe = trimmed.replace(/[^a-zA-Z0-9_-]/g, '_');
  if (safe === trimmed) return safe;
  return `${safe}_${shortHash(trimmed)}`;
}

export function sanitizeConnectionKey(connectionId: string): string {
  return sanitizeKey(connectionId, 'default');
}

export function sanitizeDatabaseKey(databaseName: string): string {
  return sanitizeKey(databaseName, 'default');
}

export function getDbmsWorkspaceRelativePath(connectionId: string, databaseName?: string): string {
  const connKey = sanitizeConnectionKey(connectionId);
  const dbTrimmed = typeof databaseName === 'string' ? databaseName.trim() : '';
  if (dbTrimmed) {
    return `dbms/workspace-${connKey}/${sanitizeDatabaseKey(dbTrimmed)}.json`;
  }
  return `dbms/workspace-${connKey}.json`;
}

function getPendingWriteKey(connectionId: string, databaseName?: string): string {
  // Key directly by the resolved file path so colliding raw names share one debounce slot.
  return getDbmsWorkspaceRelativePath(connectionId, databaseName);
}

function createFallbackFilterRule(tabId: string): PersistedDbmsFilterRule {
  return {
    id: `rule_${tabId}_1`,
    conjunction: 'AND',
    column: '',
    operator: '=',
    value: '',
  };
}

function normalizeFilterState(raw: unknown, tabId: string): PersistedDbmsFilterState {
  if (!raw || typeof raw !== 'object') {
    return { rules: [createFallbackFilterRule(tabId)], active: false };
  }
  const obj = raw as { rules?: unknown; active?: unknown };
  const rawRules = Array.isArray(obj.rules) ? obj.rules : [];
  const rules: PersistedDbmsFilterRule[] = [];

  for (let i = 0; i < rawRules.length; i++) {
    const r = rawRules[i];
    if (!r || typeof r !== 'object') continue;
    const item = r as Record<string, unknown>;
    const id = typeof item.id === 'string' && item.id.trim() ? item.id : `rule_${tabId}_${i + 1}`;
    const conjunction = item.conjunction === 'OR' ? 'OR' : 'AND';
    const column = typeof item.column === 'string' ? item.column : '';
    const operator = typeof item.operator === 'string' && item.operator.trim() ? item.operator : '=';
    const value = typeof item.value === 'string' ? item.value : item.value === null || item.value === undefined ? '' : String(item.value);
    rules.push({ id, conjunction, column, operator, value });
  }

  return {
    rules: rules.length > 0 ? rules : [createFallbackFilterRule(tabId)],
    active: Boolean(obj.active) && rules.length > 0,
  };
}

function normalizeSortState(raw: unknown): PersistedDbmsSortState {
  if (!raw || typeof raw !== 'object') {
    return { colIdx: null, colName: null, direction: 'asc' };
  }
  const obj = raw as Record<string, unknown>;
  const colIdx =
    typeof obj.colIdx === 'number' && Number.isInteger(obj.colIdx) && obj.colIdx >= 0
      ? obj.colIdx
      : null;
  const colName = typeof obj.colName === 'string' && obj.colName.length > 0 ? obj.colName : null;
  const direction = obj.direction === 'desc' ? 'desc' : 'asc';
  return { colIdx, colName, direction };
}

function normalizeTab(raw: unknown, usedIds: Set<string>, index: number): PersistedDbmsTab | null {
  if (!raw || typeof raw !== 'object') return null;
  const obj = raw as Record<string, unknown>;
  const baseId = typeof obj.id === 'string' && obj.id.trim() ? obj.id.trim() : `qtab_restored_${index + 1}`;
  let id = baseId;
  let suffix = 2;
  while (usedIds.has(id)) {
    id = `${baseId}_${suffix++}`;
  }
  usedIds.add(id);

  const tableName = typeof obj.tableName === 'string' && obj.tableName.trim() ? obj.tableName : undefined;
  const isErd = obj.isErd === true && !tableName;
  const savedSnippetId = typeof obj.savedSnippetId === 'string' && obj.savedSnippetId.trim() ? obj.savedSnippetId.trim() : undefined;
  const title = typeof obj.title === 'string' && obj.title.trim() ? obj.title : isErd ? 'ERD Diagram' : tableName || `SQL ${index + 1}`;
  const text = typeof obj.text === 'string' ? obj.text : '';
  const showQueryEditor = isErd ? false : typeof obj.showQueryEditor === 'boolean' ? obj.showQueryEditor : !tableName;
  const rawPage = Number(obj.currentPage);
  const currentPage = Number.isInteger(rawPage) && rawPage >= 1 ? rawPage : 1;
  const rawPageSize = Number(obj.pageSize);
  const pageSize =
    Number.isInteger(rawPageSize) && rawPageSize >= 1 && rawPageSize <= MAX_PAGE_SIZE
      ? rawPageSize
      : 100;
  // Only table tabs may persist activeViewTab: 'erd' (scoped per-table relations).
  const rawView = obj.activeViewTab as PersistedDbmsViewTab;
  const activeViewTab: PersistedDbmsViewTab =
    VALID_VIEW_TABS.has(rawView) && (rawView !== 'erd' || Boolean(tableName)) ? rawView : 'data';

  return {
    id,
    title,
    tableName,
    ...(isErd ? { isErd: true } : {}),
    ...(savedSnippetId ? { savedSnippetId } : {}),
    text,
    showQueryEditor,
    currentPage,
    pageSize,
    activeViewTab,
    filterState: normalizeFilterState(obj.filterState, id),
    sortState: normalizeSortState(obj.sortState),
  };
}

export function buildPersistedDbmsWorkspace(input: {
  activeDatabase: string;
  activeQueryTabId: string;
  tabs: Array<{
    id: string;
    title: string;
    tableName?: string;
    isErd?: boolean;
    savedSnippetId?: string;
    text: string;
    showQueryEditor: boolean;
    currentPage: number;
    pageSize: number;
    activeViewTab: PersistedDbmsViewTab;
    filterState: PersistedDbmsFilterState;
    sortState: PersistedDbmsSortState;
  }>;
  pinnedTables?: string[];
  queryHistory?: string[];
  updatedAt?: number;
}): PersistedDbmsWorkspace {
  const usedIds = new Set<string>();
  const tabs: PersistedDbmsTab[] = [];
  for (let i = 0; i < input.tabs.length; i++) {
    const normalized = normalizeTab(input.tabs[i], usedIds, i);
    if (normalized) tabs.push(normalized);
  }
  const activeQueryTabId = tabs.some(t => t.id === input.activeQueryTabId)
    ? input.activeQueryTabId
    : tabs[0]?.id || 'qtab_1';

  const pinnedTables = normalizeStringList(input.pinnedTables);
  const queryHistory = normalizeStringList(input.queryHistory, MAX_QUERY_HISTORY);

  return {
    version: 1,
    activeDatabase: typeof input.activeDatabase === 'string' ? input.activeDatabase : '',
    activeQueryTabId,
    tabs,
    ...(pinnedTables.length > 0 ? { pinnedTables } : {}),
    ...(queryHistory.length > 0 ? { queryHistory } : {}),
    updatedAt: typeof input.updatedAt === 'number' ? input.updatedAt : Date.now(),
  };
}

export function parseDbmsWorkspace(raw: string): PersistedDbmsWorkspace | null {
  if (!raw || !raw.trim()) return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!parsed || typeof parsed !== 'object') return null;
  const obj = parsed as Record<string, unknown>;
  if (!Array.isArray(obj.tabs) || obj.tabs.length === 0) return null;

  const usedIds = new Set<string>();
  const tabs: PersistedDbmsTab[] = [];
  for (let i = 0; i < obj.tabs.length; i++) {
    const normalized = normalizeTab(obj.tabs[i], usedIds, i);
    if (normalized) tabs.push(normalized);
  }
  if (tabs.length === 0) return null;

  const rawActiveId = typeof obj.activeQueryTabId === 'string' ? obj.activeQueryTabId : '';
  const activeQueryTabId = tabs.some(t => t.id === rawActiveId) ? rawActiveId : tabs[0]!.id;

  const pinnedTables = normalizeStringList(obj.pinnedTables);
  const queryHistory = normalizeStringList(obj.queryHistory, MAX_QUERY_HISTORY);

  return {
    version: 1,
    activeDatabase: typeof obj.activeDatabase === 'string' ? obj.activeDatabase : '',
    activeQueryTabId,
    tabs,
    ...(pinnedTables.length > 0 ? { pinnedTables } : {}),
    ...(queryHistory.length > 0 ? { queryHistory } : {}),
    updatedAt: typeof obj.updatedAt === 'number' ? obj.updatedAt : Date.now(),
  };
}

export interface ScheduleDbmsWorkspaceSaveOptions {
  debounceMs?: number;
  databaseName?: string;
}

export function cancelPendingDbmsWorkspaceSave(
  connectionId: string,
  databaseName?: string
): boolean {
  if (!connectionId) return false;
  const key = getPendingWriteKey(connectionId, databaseName);
  const existing = pendingWrites.get(key);
  if (!existing) return false;
  if (existing.timer) {
    clearTimeout(existing.timer);
  }
  pendingWrites.delete(key);
  return true;
}

export async function loadDbmsWorkspace(
  connectionId: string,
  bridge?: LocalStateBridge,
  databaseName?: string
): Promise<PersistedDbmsWorkspace | null> {
  if (!connectionId) return null;
  try {
    const resolved = await resolveBridge(bridge);
    const dbTrimmed = typeof databaseName === 'string' ? databaseName.trim() : '';
    const primaryPath = getDbmsWorkspaceRelativePath(connectionId, dbTrimmed);
    const raw = await resolved.localStateLoad(primaryPath);
    const parsed = parseDbmsWorkspace(raw);
    if (parsed) return parsed;

    // Fallback to legacy v0.2.53 single-file workspace when it matches this database.
    if (dbTrimmed) {
      const legacyRaw = await resolved.localStateLoad(
        getDbmsWorkspaceRelativePath(connectionId)
      );
      const legacy = parseDbmsWorkspace(legacyRaw);
      if (legacy && (!legacy.activeDatabase.trim() || legacy.activeDatabase.trim() === dbTrimmed)) {
        return legacy;
      }
    }
    return null;
  } catch {
    return null;
  }
}

export async function saveDbmsWorkspaceNow(
  connectionId: string,
  workspace: PersistedDbmsWorkspace,
  bridge?: LocalStateBridge,
  databaseName?: string
): Promise<boolean> {
  if (!connectionId) return false;
  const key = getPendingWriteKey(connectionId, databaseName);
  const existing = pendingWrites.get(key);
  if (existing?.timer) {
    clearTimeout(existing.timer);
  }
  pendingWrites.delete(key);
  try {
    const resolved = await resolveBridge(bridge);
    await resolved.localStateSave(
      key,
      JSON.stringify(workspace)
    );
    return true;
  } catch {
    return false;
  }
}

export function scheduleDbmsWorkspaceSave(
  connectionId: string,
  workspace: PersistedDbmsWorkspace,
  bridge?: LocalStateBridge,
  options?: ScheduleDbmsWorkspaceSaveOptions
): void {
  if (!connectionId) return;
  const debounceMs = options?.debounceMs ?? DEFAULT_SAVE_DEBOUNCE_MS;
  const databaseName = options?.databaseName;
  const key = getPendingWriteKey(connectionId, databaseName);
  const existing = pendingWrites.get(key);
  if (existing?.timer) {
    clearTimeout(existing.timer);
  }
  const timer = setTimeout(() => {
    void flushDbmsWorkspaceSave(connectionId, bridge, databaseName);
  }, debounceMs);
  pendingWrites.set(key, { timer, workspace, bridge });
}

export async function flushDbmsWorkspaceSave(
  connectionId: string,
  bridge?: LocalStateBridge,
  databaseName?: string
): Promise<boolean> {
  const key = getPendingWriteKey(connectionId, databaseName);
  const entry = pendingWrites.get(key);
  if (!entry) return false;
  if (entry.timer) {
    clearTimeout(entry.timer);
  }
  pendingWrites.delete(key);
  try {
    const resolved = await resolveBridge(bridge ?? entry.bridge);
    await resolved.localStateSave(
      key,
      JSON.stringify(entry.workspace)
    );
    return true;
  } catch {
    return false;
  }
}
