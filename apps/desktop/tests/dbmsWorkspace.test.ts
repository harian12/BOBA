import test from 'node:test';
import assert from 'node:assert/strict';
import {
  buildPersistedDbmsWorkspace,
  cancelPendingDbmsWorkspaceSave,
  flushDbmsWorkspaceSave,
  getDbmsWorkspaceRelativePath,
  loadDbmsWorkspace,
  parseDbmsWorkspace,
  sanitizeConnectionKey,
  sanitizeDatabaseKey,
  saveDbmsWorkspaceNow,
  scheduleDbmsWorkspaceSave,
} from '../app/utils/dbmsWorkspace.ts';
import type { LocalStateBridge } from '../app/utils/chatArchive.ts';

function createMemoryBridge() {
  const files = new Map<string, string>();
  const saves: Array<{ relative: string; content: string }> = [];
  const bridge: LocalStateBridge = {
    async localStateLoad(relative) {
      return files.get(relative) ?? '';
    },
    async localStateSave(relative, content) {
      files.set(relative, content);
      saves.push({ relative, content });
    },
  };
  return { files, saves, bridge };
}

test('sanitizeConnectionKey and relative path reject traversal chars without collisions', () => {
  assert.equal(sanitizeConnectionKey(''), 'default');
  assert.equal(sanitizeConnectionKey('conn-123'), 'conn-123');
  assert.equal(sanitizeDatabaseKey('ai_news_db'), 'ai_news_db');
  assert.match(sanitizeConnectionKey('../evil:id?'), /^___evil_id__[0-9a-f]{8}$/);
  assert.equal(getDbmsWorkspaceRelativePath('conn-123'), 'dbms/workspace-conn-123.json');
  assert.equal(
    getDbmsWorkspaceRelativePath('conn-123', 'ai_news_db'),
    'dbms/workspace-conn-123/ai_news_db.json'
  );
  // Colliding raw database names must map to distinct files
  assert.notEqual(
    getDbmsWorkspaceRelativePath('conn-123', 'app.db'),
    getDbmsWorkspaceRelativePath('conn-123', 'app_db')
  );
  assert.notEqual(
    getDbmsWorkspaceRelativePath('../a/b'),
    getDbmsWorkspaceRelativePath('___a_b')
  );
  assert.ok(!getDbmsWorkspaceRelativePath('conn-123', '../bad:db').includes('..'));
});

test('buildPersistedDbmsWorkspace strips runtime fields and keeps tab metadata', () => {
  const rawTab = {
    id: 'qtab_users',
    title: 'users',
    tableName: 'users',
    text: 'SELECT * FROM `users` LIMIT 50 OFFSET 100;',
    showQueryEditor: false,
    currentPage: 3,
    pageSize: 50,
    activeViewTab: 'data' as const,
    filterState: {
      active: true,
      rules: [{ id: 'r1', conjunction: 'AND' as const, column: 'status', operator: '=', value: 'active' }],
    },
    sortState: { colIdx: 0, colName: 'id', direction: 'desc' as const },
    // Runtime fields that must not be persisted
    queryResults: [{ columns: ['id'], rows: [[1]], execution_time_ms: 5 }],
    pendingEdits: { '0_0': { newVal: 'x' } },
    activeTable: { name: 'users' },
    errorMessage: 'boom',
  };

  const built = buildPersistedDbmsWorkspace({
    activeDatabase: 'app_db',
    activeQueryTabId: 'qtab_users',
    tabs: [rawTab],
    updatedAt: 1700000000000,
  });

  const serialized = JSON.parse(JSON.stringify(built));
  assert.equal(serialized.version, 1);
  assert.equal(serialized.activeDatabase, 'app_db');
  assert.equal(serialized.activeQueryTabId, 'qtab_users');
  assert.equal(serialized.tabs.length, 1);
  assert.equal('queryResults' in serialized.tabs[0], false);
  assert.equal('pendingEdits' in serialized.tabs[0], false);
  assert.equal('activeTable' in serialized.tabs[0], false);
  assert.equal('errorMessage' in serialized.tabs[0], false);
  assert.equal(serialized.tabs[0].currentPage, 3);
  assert.equal(serialized.tabs[0].pageSize, 50);
  assert.equal(serialized.tabs[0].filterState.active, true);
  assert.deepEqual(serialized.tabs[0].sortState, { colIdx: 0, colName: 'id', direction: 'desc' });
});

test('parseDbmsWorkspace returns null for empty, corrupt, or tabless payloads', () => {
  assert.equal(parseDbmsWorkspace(''), null);
  assert.equal(parseDbmsWorkspace('   '), null);
  assert.equal(parseDbmsWorkspace('{broken'), null);
  assert.equal(parseDbmsWorkspace(JSON.stringify({ tabs: [] })), null);
  assert.equal(parseDbmsWorkspace(JSON.stringify({ foo: 'bar' })), null);
});

test('parseDbmsWorkspace normalizes invalid enums, bounds, duplicate IDs, and missing activeQueryTabId', () => {
  const parsed = parseDbmsWorkspace(JSON.stringify({
    activeDatabase: 'main_db',
    activeQueryTabId: 'does_not_exist',
    tabs: [
      {
        id: 'dup',
        title: 'orders',
        tableName: 'orders',
        text: 'SELECT * FROM orders',
        currentPage: -2,
        pageSize: 999999,
        activeViewTab: 'invalid_view',
        filterState: { active: true, rules: [] },
        sortState: { colIdx: -1, colName: '', direction: 'sideways' },
      },
      {
        id: 'dup',
        title: 'SQL 2',
        text: 'SELECT 1;',
        showQueryEditor: true,
        currentPage: 2,
        pageSize: 25,
        activeViewTab: 'ddl',
        filterState: { active: false, rules: [{ id: 'r1', conjunction: 'OR', column: 'a', operator: '=', value: 42 }] },
        sortState: { colIdx: 1, colName: 'created_at', direction: 'desc' },
      },
    ],
  }));

  assert.ok(parsed);
  assert.equal(parsed.tabs.length, 2);
  assert.equal(parsed.activeQueryTabId, 'dup');
  assert.equal(parsed.tabs[0]!.id, 'dup');
  assert.equal(parsed.tabs[0]!.showQueryEditor, false);
  assert.equal(parsed.tabs[0]!.currentPage, 1);
  assert.equal(parsed.tabs[0]!.pageSize, 100);
  assert.equal(parsed.tabs[0]!.activeViewTab, 'data');
  assert.equal(parsed.tabs[0]!.filterState.active, false);
  assert.equal(parsed.tabs[0]!.filterState.rules.length, 1);
  assert.deepEqual(parsed.tabs[0]!.sortState, { colIdx: null, colName: null, direction: 'asc' });

  assert.equal(parsed.tabs[1]!.id, 'dup_2');
  assert.equal(parsed.tabs[1]!.showQueryEditor, true);
  assert.equal(parsed.tabs[1]!.currentPage, 2);
  assert.equal(parsed.tabs[1]!.pageSize, 25);
  assert.equal(parsed.tabs[1]!.activeViewTab, 'ddl');
  assert.equal(parsed.tabs[1]!.filterState.rules[0]!.conjunction, 'OR');
  assert.equal(parsed.tabs[1]!.filterState.rules[0]!.value, '42');
  assert.deepEqual(parsed.tabs[1]!.sortState, { colIdx: 1, colName: 'created_at', direction: 'desc' });
});

test('save/load/schedule/flush isolate multiple connections independently', async () => {
  const { files, saves, bridge } = createMemoryBridge();
  const wsA = buildPersistedDbmsWorkspace({
    activeDatabase: 'db_a',
    activeQueryTabId: 't_a',
    tabs: [{
      id: 't_a',
      title: 'users',
      tableName: 'users',
      text: 'SELECT * FROM users;',
      showQueryEditor: false,
      currentPage: 1,
      pageSize: 100,
      activeViewTab: 'data',
      filterState: { active: false, rules: [] },
      sortState: { colIdx: null, colName: null, direction: 'asc' },
    }],
  });
  const wsB = buildPersistedDbmsWorkspace({
    activeDatabase: 'db_b',
    activeQueryTabId: 't_b',
    tabs: [{
      id: 't_b',
      title: 'SQL 1',
      text: 'SELECT NOW();',
      showQueryEditor: true,
      currentPage: 1,
      pageSize: 100,
      activeViewTab: 'data',
      filterState: { active: false, rules: [] },
      sortState: { colIdx: null, colName: null, direction: 'asc' },
    }],
  });

  scheduleDbmsWorkspaceSave('conn_a', wsA, bridge, { debounceMs: 5000 });
  scheduleDbmsWorkspaceSave('conn_b', wsB, bridge, { debounceMs: 5000 });
  assert.equal(saves.length, 0);

  const flushedA = await flushDbmsWorkspaceSave('conn_a', bridge);
  assert.equal(flushedA, true);
  assert.equal(saves.length, 1);
  assert.equal(files.has(getDbmsWorkspaceRelativePath('conn_a')), true);
  assert.equal(files.has(getDbmsWorkspaceRelativePath('conn_b')), false);

  const loadedA = await loadDbmsWorkspace('conn_a', bridge);
  assert.ok(loadedA);
  assert.equal(loadedA.activeDatabase, 'db_a');
  assert.equal(loadedA.tabs[0]!.tableName, 'users');

  const savedB = await saveDbmsWorkspaceNow('conn_b', wsB, bridge);
  assert.equal(savedB, true);
  const loadedB = await loadDbmsWorkspace('conn_b', bridge);
  assert.ok(loadedB);
  assert.equal(loadedB.activeDatabase, 'db_b');
  assert.equal(loadedB.tabs[0]!.text, 'SELECT NOW();');

  // Flushing again when nothing is pending is a no-op
  assert.equal(await flushDbmsWorkspaceSave('conn_a', bridge), false);
  assert.equal(await flushDbmsWorkspaceSave('conn_b', bridge), false);
});

test('database-scoped workspaces isolate saves, support cancel, and migrate matching legacy files', async () => {
  const { files, bridge } = createMemoryBridge();
  const makeWs = (db: string, tabId: string, text: string) =>
    buildPersistedDbmsWorkspace({
      activeDatabase: db,
      activeQueryTabId: tabId,
      tabs: [{
        id: tabId,
        title: 'SQL 1',
        text,
        showQueryEditor: true,
        currentPage: 1,
        pageSize: 100,
        activeViewTab: 'data',
        filterState: { active: false, rules: [] },
        sortState: { colIdx: null, colName: null, direction: 'asc' },
      }],
    });

  const wsDb1 = makeWs('db_one', 't1', 'SELECT 1;');
  const wsDb2 = makeWs('db_two', 't2', 'SELECT 2;');
  scheduleDbmsWorkspaceSave('conn_x', wsDb1, bridge, { debounceMs: 5000, databaseName: 'db_one' });
  scheduleDbmsWorkspaceSave('conn_x', wsDb2, bridge, { debounceMs: 5000, databaseName: 'db_two' });

  // Cancel only db_one; db_two remains queued and flushes independently
  assert.equal(cancelPendingDbmsWorkspaceSave('conn_x', 'db_one'), true);
  assert.equal(await flushDbmsWorkspaceSave('conn_x', bridge, 'db_one'), false);
  assert.equal(await flushDbmsWorkspaceSave('conn_x', bridge, 'db_two'), true);
  assert.equal(files.has(getDbmsWorkspaceRelativePath('conn_x', 'db_one')), false);
  assert.equal(files.has(getDbmsWorkspaceRelativePath('conn_x', 'db_two')), true);

  // Legacy fallback only restores when activeDatabase matches
  await saveDbmsWorkspaceNow('conn_legacy', makeWs('alpha_db', 'tl', 'SELECT * FROM alpha;'), bridge);
  const matching = await loadDbmsWorkspace('conn_legacy', bridge, 'alpha_db');
  const nonMatching = await loadDbmsWorkspace('conn_legacy', bridge, 'beta_db');
  assert.ok(matching);
  assert.equal(matching.tabs[0]!.text, 'SELECT * FROM alpha;');
  assert.equal(nonMatching, null);
});
