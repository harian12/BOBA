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
