import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  quoteIdent,
  sqlLiteral,
  formatCellValue,
  normalizeSqlDataType,
  isStrictNumericLiteral,
  escapeHtml,
  supportsTruncate,
  isSqlEngine,
  normalizeEngine,
  highlightSql,
  buildSelectTableQuery,
  getSqlSuggestions,
  detectWriteDmlStatements,
  buildUpdateUserSqlStatements,
} from '../app/utils/dbmsSql.ts';

test('normalizeEngine lowercases and tolerates empty input', () => {
  assert.equal(normalizeEngine('PostgreSQL'), 'postgresql');
  assert.equal(normalizeEngine(undefined), '');
});

test('isSqlEngine accepts the SQL engines and rejects redis/mongodb', () => {
  for (const e of ['mysql', 'MariaDB', 'postgres', 'postgresql', 'sqlite']) {
    assert.equal(isSqlEngine(e), true, e);
  }
  for (const e of ['redis', 'mongodb', 'oracle', '']) {
    assert.equal(isSqlEngine(e), false, e);
  }
});

test('quoteIdent uses double quotes for PostgreSQL', () => {
  assert.equal(quoteIdent('postgres', 'users'), '"users"');
  assert.equal(quoteIdent('postgresql', 'user name'), '"user name"');
  // Embedded double quotes are doubled, not stripped.
  assert.equal(quoteIdent('postgres', 'we"ird'), '"we""ird"');
});

test('quoteIdent uses backticks for MySQL/MariaDB/SQLite', () => {
  assert.equal(quoteIdent('mysql', 'users'), '`users`');
  assert.equal(quoteIdent('mariadb', 'users'), '`users`');
  assert.equal(quoteIdent('sqlite', 'users'), '`users`');
  assert.equal(quoteIdent('sqlite', 'we`ird'), '`we``ird`');
});

test('quoteIdent leaves non-SQL engines unquoted', () => {
  assert.equal(quoteIdent('redis', 'session:123'), 'session:123');
  assert.equal(quoteIdent('mongodb', 'db.users'), 'db.users');
});

test('the old hardcoded backtick form is a PostgreSQL syntax error, the new one is not', () => {
  const name = 'select';
  assert.equal(quoteIdent('postgres', name), '"select"');
  assert.notEqual(quoteIdent('postgres', name), '`select`');
});

test('sqlLiteral renders NULL, numbers and quoted strings', () => {
  assert.equal(sqlLiteral('mysql', null), 'NULL');
  assert.equal(sqlLiteral('mysql', undefined), 'NULL');
  assert.equal(sqlLiteral('mysql', 42), '42');
  assert.equal(sqlLiteral('mysql', NaN), 'NULL');
  assert.equal(sqlLiteral('mysql', "O'Brien"), "'O''Brien'");
});

test('sqlLiteral uses native booleans for PostgreSQL and 1/0 elsewhere', () => {
  assert.equal(sqlLiteral('postgres', true), 'TRUE');
  assert.equal(sqlLiteral('postgres', false), 'FALSE');
  assert.equal(sqlLiteral('mysql', true), '1');
  assert.equal(sqlLiteral('sqlite', false), '0');
});

test('sqlLiteral escapes single quotes for every SQL engine', () => {
  for (const e of ['mysql', 'mariadb', 'postgres', 'sqlite']) {
    assert.equal(sqlLiteral(e, "it's"), "'it''s'", e);
  }
});

test('sqlLiteral escapes backslashes and control chars for MySQL/MariaDB only', () => {
  assert.equal(sqlLiteral('mysql', 'C:\\dir\\'), "'C:\\\\dir\\\\'");
  assert.equal(sqlLiteral('mariadb', "a\nb\rc\0"), "'a\\nb\\rc\\0'");
  assert.equal(sqlLiteral('postgres', 'C:\\dir\\'), "'C:\\dir\\'");
  assert.equal(sqlLiteral('sqlite', 'C:\\dir\\'), "'C:\\dir\\'");
});

test('sqlLiteral and formatCellValue serialize objects as JSON instead of [object Object]', () => {
  assert.equal(formatCellValue({ a: 1, b: 'x' }), '{"a":1,"b":"x"}');
  assert.equal(sqlLiteral('postgres', { a: 1 }), '\'{"a":1}\'');
  assert.equal(sqlLiteral('mysql', [1, 'a']), "'[1,\"a\"]'");
});

test('normalizeSqlDataType uppercases keywords while preserving ENUM literal case', () => {
  assert.equal(
    normalizeSqlDataType("enum('active', 'inActive')"),
    "ENUM('active', 'inActive')"
  );
  assert.equal(normalizeSqlDataType('varchar(255)'), 'VARCHAR(255)');
});

test('isStrictNumericLiteral rejects whitespace, hex, scientific, and Infinity', () => {
  assert.equal(isStrictNumericLiteral('0'), true);
  assert.equal(isStrictNumericLiteral('-42.5'), true);
  assert.equal(isStrictNumericLiteral('   '), false);
  assert.equal(isStrictNumericLiteral('0x10'), false);
  assert.equal(isStrictNumericLiteral('1e5'), false);
  assert.equal(isStrictNumericLiteral('Infinity'), false);
  assert.equal(escapeHtml('<b>"x"&\'y\'</b>'), '&lt;b&gt;&quot;x&quot;&amp;&#39;y&#39;&lt;/b&gt;');
});

test('supportsTruncate is true only where TRUNCATE exists', () => {
  assert.equal(supportsTruncate('mysql'), true);
  assert.equal(supportsTruncate('mariadb'), true);
  assert.equal(supportsTruncate('postgres'), true);
  assert.equal(supportsTruncate('postgresql'), true);
  assert.equal(supportsTruncate('sqlite'), false);
  assert.equal(supportsTruncate('redis'), false);
  assert.equal(supportsTruncate('mongodb'), false);
});

test('highlightSql formats comments, keywords, and strings with distinct classes', () => {
  assert.equal(highlightSql(''), '');
  const out1 = highlightSql('-- ini komentar\nSELECT * FROM users;');
  assert.match(out1, /<span class="text-slate-400 italic">-- ini komentar<\/span>/);
  assert.match(out1, /<span class="text-sky-400 font-semibold">SELECT<\/span>/);
  assert.match(out1, /<span class="text-sky-400 font-semibold">FROM<\/span>/);

  const out2 = highlightSql('/* blok komentar */ WHERE name = \'boba\'');
  assert.match(out2, /<span class="text-slate-400 italic">\/\* blok komentar \*\/<\/span>/);
  assert.match(out2, /<span class="text-emerald-400">&#39;boba&#39;<\/span>/);

  // Operator directly adjacent to string must not swallow quotes or bleed into subsequent queries
  const out3 = highlightSql("WHERE email='kharisnah20@gmail.com';\nSELECT ROUND(amount) FROM deposits;");
  assert.match(out3, /<span class="text-emerald-400">&#39;kharisnah20@gmail.com&#39;<\/span>/);
  assert.match(out3, /<span class="text-sky-400 font-semibold">SELECT<\/span>/);
  assert.match(out3, /<span class="text-amber-200 font-medium">ROUND<\/span>/);

  // Safety test: Huge text must not crash or hang, returns escaped text safely
  const hugeText = 'SELECT 1; '.repeat(20_000); // 200,000 characters
  const start = Date.now();
  const outHuge = highlightSql(hugeText);
  const elapsed = Date.now() - start;
  assert.ok(elapsed < 100, `Execution too slow: ${elapsed}ms`);
  assert.equal(outHuge.includes('SELECT 1;'), true);
});

test('buildSelectTableQuery builds queries with order, pagination, and where clauses', () => {
  // Basic query
  assert.equal(
    buildSelectTableQuery({ engine: 'mysql', table: 'users', limit: 100, offset: 0 }),
    'SELECT * FROM `users` LIMIT 100 OFFSET 0;'
  );

  // PostgreSQL identifier quotes and ORDER BY ASC
  assert.equal(
    buildSelectTableQuery({
      engine: 'postgres',
      table: 'users',
      orderByColumn: 'email',
      orderDirection: 'asc',
      limit: 50,
      offset: 0,
    }),
    'SELECT * FROM "users" ORDER BY "email" ASC LIMIT 50 OFFSET 0;'
  );

  // ORDER BY DESC with WHERE clause
  assert.equal(
    buildSelectTableQuery({
      engine: 'sqlite',
      table: 'orders',
      whereClause: '`status` = \'paid\'',
      orderByColumn: 'created_at',
      orderDirection: 'desc',
      limit: 25,
      offset: 50,
    }),
    'SELECT * FROM `orders` WHERE `status` = \'paid\' ORDER BY `created_at` DESC LIMIT 25 OFFSET 50;'
  );
});

test('getSqlSuggestions handles multi-word SHOW INDEXES with proper replaceStart', () => {
  const res = getSqlSuggestions({
    textBeforeCursor: 'SHOW ind',
    engine: 'mariadb',
    tables: ['users', 'orders'],
    columns: ['id', 'index_name'],
  });
  const values = res.map(r => r.value);
  assert.ok(values.includes('SHOW INDEXES'), `Expected SHOW INDEXES in ${values.join(', ')}`);
  assert.ok(values.includes('SHOW INDEXES FROM'), `Expected SHOW INDEXES FROM in ${values.join(', ')}`);
  const showIdx = res.find(r => r.value === 'SHOW INDEXES');
  assert.equal(showIdx?.replaceStart, 0);
  // Multi-word phrase replaces from start of SHOW, not just "ind"
  assert.equal('SHOW ind'.slice(0, showIdx!.replaceStart) + showIdx!.value, 'SHOW INDEXES');
});

test('getSqlSuggestions preserves replaceStart after previous semicolon statement', () => {
  const prefix = 'SELECT * FROM users;\nSHOW ind';
  const res = getSqlSuggestions({
    textBeforeCursor: prefix,
    engine: 'mysql',
    tables: ['users'],
    columns: ['id'],
  });
  const showIdx = res.find(r => r.value === 'SHOW INDEXES FROM');
  assert.ok(showIdx, 'Expected SHOW INDEXES FROM suggestion');
  assert.equal(prefix.slice(0, showIdx.replaceStart) + showIdx.value, 'SELECT * FROM users;\nSHOW INDEXES FROM');
});

test('getSqlSuggestions boosts tables after FROM and columns after WHERE', () => {
  const afterFrom = getSqlSuggestions({
    textBeforeCursor: 'SHOW INDEXES FROM u',
    engine: 'mysql',
    tables: ['users', 'user_roles'],
    columns: ['uuid'],
  });
  assert.equal(afterFrom[0]?.type, 'table');
  assert.equal(afterFrom[0]?.value, 'users');

  const afterWhere = getSqlSuggestions({
    textBeforeCursor: 'SELECT * FROM users WHERE em',
    engine: 'mysql',
    tables: ['emails'],
    columns: ['email'],
  });
  assert.equal(afterWhere[0]?.type, 'column');
  assert.equal(afterWhere[0]?.value, 'email');
});

test('getSqlSuggestions supports allowEmpty (Ctrl+Space) and engine scoping', () => {
  const mysqlShow = getSqlSuggestions({
    textBeforeCursor: 'SHOW ',
    engine: 'mysql',
    tables: ['users'],
    columns: ['id'],
    allowEmpty: true,
  });
  assert.ok(mysqlShow.some(r => r.value === 'SHOW INDEXES'));

  const mysqlPragma = getSqlSuggestions({
    textBeforeCursor: 'PRAG',
    engine: 'mysql',
    tables: [],
    columns: [],
  });
  assert.equal(mysqlPragma.some(r => r.value.startsWith('PRAGMA')), false);

  const sqlitePragma = getSqlSuggestions({
    textBeforeCursor: 'PRAG',
    engine: 'sqlite',
    tables: [],
    columns: [],
  });
  assert.ok(sqlitePragma.some(r => r.value === 'PRAGMA table_info()'));
});

test('highlightSql highlights SHOW INDEXES keywords', () => {
  const html = highlightSql('SHOW INDEXES FROM users;');
  assert.match(html, /<span class="text-sky-400 font-semibold">SHOW<\/span>/);
  assert.match(html, /<span class="text-sky-400 font-semibold">INDEXES<\/span>/);
  assert.match(html, /<span class="text-sky-400 font-semibold">FROM<\/span>/);
});

test('getSqlSuggestions matches 4- and 5-word SQL phrases cleanly', () => {
  const fullCols = getSqlSuggestions({
    textBeforeCursor: 'SHOW FULL COLUMNS fr',
    engine: 'mariadb',
    tables: [],
    columns: [],
  });
  const colItem = fullCols.find(r => r.value === 'SHOW FULL COLUMNS FROM');
  assert.ok(colItem, 'Expected SHOW FULL COLUMNS FROM');
  assert.equal('SHOW FULL COLUMNS fr'.slice(0, colItem.replaceStart) + colItem.value, 'SHOW FULL COLUMNS FROM');

  const createIfNot = getSqlSuggestions({
    textBeforeCursor: 'CREATE TABLE IF NOT ex',
    engine: 'mysql',
    tables: [],
    columns: [],
  });
  const createItem = createIfNot.find(r => r.value === 'CREATE TABLE IF NOT EXISTS');
  assert.ok(createItem, 'Expected CREATE TABLE IF NOT EXISTS');
  assert.equal('CREATE TABLE IF NOT ex'.slice(0, createItem.replaceStart) + createItem.value, 'CREATE TABLE IF NOT EXISTS');

  const onDup = getSqlSuggestions({
    textBeforeCursor: 'INSERT INTO t VALUES (1) ON DUPLICATE KEY up',
    engine: 'mysql',
    tables: [],
    columns: [],
  });
  const dupItem = onDup.find(r => r.value === 'ON DUPLICATE KEY UPDATE');
  assert.ok(dupItem, 'Expected ON DUPLICATE KEY UPDATE');
  assert.equal(
    'INSERT INTO t VALUES (1) ON DUPLICATE KEY up'.slice(0, dupItem.replaceStart) + dupItem.value,
    'INSERT INTO t VALUES (1) ON DUPLICATE KEY UPDATE'
  );
});

test('detectWriteDmlStatements detects DELETE and UPDATE safely without false positives', () => {
  // Non-destructive queries must return null
  assert.equal(detectWriteDmlStatements('SELECT id, deleted_at, updated_at FROM users'), null);
  assert.equal(detectWriteDmlStatements("SELECT * FROM users WHERE note = 'DELETE FROM users'"), null);
  assert.equal(detectWriteDmlStatements('SELECT * FROM users FOR UPDATE'), null);
  assert.equal(detectWriteDmlStatements('-- DELETE FROM users\nSELECT * FROM users'), null);
  assert.equal(detectWriteDmlStatements('/* /* UPDATE users SET a=1 */ */ SELECT 1'), null);
  assert.equal(detectWriteDmlStatements('ALTER TABLE posts ADD FOREIGN KEY (uid) REFERENCES users(id) ON DELETE CASCADE ON UPDATE NO ACTION'), null);
  assert.equal(detectWriteDmlStatements("SELECT $$foo; DELETE FROM users;$$ AS msg"), null);

  // Direct DELETE / UPDATE with and without WHERE
  assert.deepEqual(detectWriteDmlStatements('DELETE FROM users WHERE id = 1'), {
    operations: ['DELETE'],
    missingWhere: false,
    statementCount: 1,
  });
  assert.deepEqual(detectWriteDmlStatements('DELETE FROM users'), {
    operations: ['DELETE'],
    missingWhere: true,
    statementCount: 1,
  });
  assert.deepEqual(detectWriteDmlStatements("UPDATE users SET name = 'a' WHERE id = 1"), {
    operations: ['UPDATE'],
    missingWhere: false,
    statementCount: 1,
  });
  assert.deepEqual(detectWriteDmlStatements('UPDATE users SET active = 0'), {
    operations: ['UPDATE'],
    missingWhere: true,
    statementCount: 1,
  });

  // Multi-statement & CTE & upsert
  assert.deepEqual(detectWriteDmlStatements('SELECT 1; DELETE FROM a WHERE id = 1; UPDATE b SET x = 2'), {
    operations: ['DELETE', 'UPDATE'],
    missingWhere: true,
    statementCount: 2,
  });
  assert.deepEqual(detectWriteDmlStatements('WITH old AS (SELECT id FROM users WHERE x = 1) DELETE FROM users WHERE id IN (SELECT id FROM old)'), {
    operations: ['DELETE'],
    missingWhere: false,
    statementCount: 1,
  });
  assert.deepEqual(detectWriteDmlStatements('INSERT INTO t (id, v) VALUES (1, 2) ON DUPLICATE KEY UPDATE v = 3'), {
    operations: ['UPDATE'],
    missingWhere: false,
    statementCount: 1,
  });
});

test('buildUpdateUserSqlStatements handles MySQL/MariaDB rename, password, and global privileges safely', () => {
  // No changes -> empty statement list
  assert.deepEqual(
    buildUpdateUserSqlStatements({
      engine: 'mysql',
      originalUsername: 'app_user',
      originalHost: '%',
      newUsername: 'app_user',
      newHost: '%',
      newPassword: '',
      mysqlGlobalPrivilege: 'unchanged',
    }),
    []
  );

  // Rename + password + grant all: subsequent statements target the NEW user@host
  const renameAndGrant = buildUpdateUserSqlStatements({
    engine: 'mariadb',
    originalUsername: 'old_u',
    originalHost: '10.0.0.1',
    newUsername: 'new_u',
    newHost: '%',
    newPassword: "p'w\\1",
    mysqlGlobalPrivilege: 'all',
  });
  assert.equal(renameAndGrant.length, 4);
  assert.equal(renameAndGrant[0]?.sql, "RENAME USER 'old_u'@'10.0.0.1' TO 'new_u'@'%';");
  assert.equal(renameAndGrant[1]?.sql, "ALTER USER 'new_u'@'%' IDENTIFIED BY 'p''w\\\\1';");
  assert.equal(renameAndGrant[2]?.sql, "GRANT ALL PRIVILEGES ON *.* TO 'new_u'@'%' WITH GRANT OPTION;");
  assert.equal(renameAndGrant[3]?.sql, 'FLUSH PRIVILEGES;');
  assert.equal(renameAndGrant[1]?.targetUsername, 'new_u');
  assert.equal(renameAndGrant[1]?.targetHost, '%');

  // Revoke global privileges skips GRANT OPTION revoke when explicitly false
  const revokeOnly = buildUpdateUserSqlStatements({
    engine: 'mysql',
    originalUsername: 'app_user',
    originalHost: 'localhost',
    newUsername: 'app_user',
    newHost: 'localhost',
    mysqlGlobalPrivilege: 'usage',
    revokeGlobalGrantOption: false,
  });
  assert.deepEqual(
    revokeOnly.map(s => s.sql),
    [
      "REVOKE ALL PRIVILEGES ON *.* FROM 'app_user'@'localhost';",
      'FLUSH PRIVILEGES;',
    ]
  );

  // Empty newUsername returns nothing
  assert.deepEqual(
    buildUpdateUserSqlStatements({
      engine: 'mysql',
      originalUsername: 'app_user',
      originalHost: '%',
      newUsername: '   ',
    }),
    []
  );
});

test('buildUpdateUserSqlStatements handles PostgreSQL rename, password, and changed flags only', () => {
  const unchanged = buildUpdateUserSqlStatements({
    engine: 'postgres',
    originalUsername: 'app',
    newUsername: 'app',
    newPassword: '',
    originalPgFlags: { superuser: false, createdb: true, createrole: false, login: true },
    newPgFlags: { superuser: false, createdb: true, createrole: false, login: true },
  });
  assert.deepEqual(unchanged, []);

  const updated = buildUpdateUserSqlStatements({
    engine: 'postgresql',
    originalUsername: 'old"role',
    newUsername: 'new_role',
    newPassword: "it's",
    originalPgFlags: { superuser: false, createdb: false, createrole: false, login: true },
    newPgFlags: { superuser: true, createdb: true, createrole: false, login: true },
  });
  assert.equal(updated.length, 2);
  assert.equal(updated[0]?.sql, 'ALTER ROLE "old""role" RENAME TO "new_role";');
  assert.equal(
    updated[1]?.sql,
    'ALTER ROLE "new_role" WITH SUPERUSER CREATEDB PASSWORD \'it\'\'s\';'
  );
});
