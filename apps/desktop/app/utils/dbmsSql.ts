export type SqlEngine = 'mysql' | 'mariadb' | 'postgres' | 'postgresql' | 'sqlite' | 'redis' | 'mongodb' | string;

export function normalizeEngine(engine: string | undefined | null): string {
  return (engine || '').toLowerCase();
}

export function isSqlEngine(engine: string | undefined | null): boolean {
  const e = normalizeEngine(engine);
  return ['mysql', 'mariadb', 'postgres', 'postgresql', 'sqlite'].includes(e);
}

export function quoteIdent(engine: string | undefined | null, name: string): string {
  const e = normalizeEngine(engine);
  const clean = String(name).replace(/\0/g, '');
  if (e === 'postgres' || e === 'postgresql') {
    return `"${clean.replace(/"/g, '""')}"`;
  }
  if (['mysql', 'mariadb', 'sqlite'].includes(e)) {
    return `\`${clean.replace(/`/g, '``')}\``;
  }
  return clean;
}

export function isStrictNumericLiteral(value: string): boolean {
  return /^-?\d+(?:\.\d+)?$/.test(value.trim());
}

export function formatCellValue(value: unknown): string {
  if (value === null || value === undefined) return '';
  if (typeof value === 'object') {
    try {
      return JSON.stringify(value);
    } catch {
      return String(value);
    }
  }
  return String(value);
}

/** Uppercases SQL type keywords while preserving quoted literals (e.g. ENUM('active','inactive')). */
export function normalizeSqlDataType(rawType: string): string {
  const input = rawType.trim();
  let out = '';
  let inSingle = false;
  for (let i = 0; i < input.length; i++) {
    const ch = input[i]!;
    if (inSingle) {
      out += ch;
      if (ch === '\\' && i + 1 < input.length) {
        out += input[++i];
      } else if (ch === "'") {
        if (input[i + 1] === "'") {
          out += input[++i];
        } else {
          inSingle = false;
        }
      }
    } else if (ch === "'") {
      inSingle = true;
      out += ch;
    } else {
      out += ch.toUpperCase();
    }
  }
  return out;
}

export function sqlLiteral(engine: string | undefined | null, value: unknown): string {
  const e = normalizeEngine(engine);
  if (value === null || value === undefined) return 'NULL';
  if (typeof value === 'number') return Number.isFinite(value) ? String(value) : 'NULL';
  if (typeof value === 'boolean') {
    if (e === 'postgres' || e === 'postgresql') return value ? 'TRUE' : 'FALSE';
    return value ? '1' : '0';
  }
  const str = typeof value === 'object' ? formatCellValue(value) : String(value);
  if (e === 'mysql' || e === 'mariadb') {
    return `'${str
      .replace(/\\/g, '\\\\')
      .replace(/\0/g, '\\0')
      .replace(/\n/g, '\\n')
      .replace(/\r/g, '\\r')
      .replace(/\x1a/g, '\\Z')
      .replace(/'/g, "''")}'`;
  }
  return `'${str.replace(/\0/g, '').replace(/'/g, "''")}'`;
}

/** Only MySQL/MariaDB and PostgreSQL implement TRUNCATE. */
export function supportsTruncate(engine: string | undefined | null): boolean {
  const e = normalizeEngine(engine);
  return ['mysql', 'mariadb', 'postgres', 'postgresql'].includes(e);
}

export interface BuildSelectQueryOptions {
  engine: string | undefined | null;
  table: string;
  columns?: string[];
  whereClause?: string;
  orderByColumn?: string | null;
  orderDirection?: 'asc' | 'desc' | 'ASC' | 'DESC';
  limit?: number;
  offset?: number;
}

export function buildSelectTableQuery(options: BuildSelectQueryOptions): string {
  const {
    engine,
    table,
    columns = ['*'],
    whereClause,
    orderByColumn,
    orderDirection = 'asc',
    limit,
    offset,
  } = options;

  const tableIdent = quoteIdent(engine, table);
  const cols = columns.length === 1 && columns[0] === '*'
    ? '*'
    : columns.map(c => (c === '*' ? '*' : quoteIdent(engine, c))).join(', ');

  const parts = [`SELECT ${cols} FROM ${tableIdent}`];

  if (whereClause && whereClause.trim()) {
    parts.push(`WHERE ${whereClause.trim()}`);
  }

  if (orderByColumn && orderByColumn.trim()) {
    const colIdent = quoteIdent(engine, orderByColumn.trim());
    const dir = String(orderDirection).toUpperCase() === 'DESC' ? 'DESC' : 'ASC';
    parts.push(`ORDER BY ${colIdent} ${dir}`);
  }

  if (typeof limit === 'number') {
    parts.push(`LIMIT ${limit}`);
  }

  if (typeof offset === 'number') {
    parts.push(`OFFSET ${offset}`);
  }

  return parts.join(' ') + ';';
}

export function escapeHtml(str: string): string {
  return str
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

const SQL_KEYWORDS_SET = new Set([
  'select', 'insert', 'update', 'delete', 'from', 'where', 'join', 'left', 'right',
  'inner', 'outer', 'cross', 'natural', 'full', 'on', 'using', 'group', 'order', 'by',
  'having', 'limit', 'offset', 'fetch', 'first', 'next', 'rows', 'only', 'and', 'or',
  'xor', 'not', 'in', 'is', 'null', 'like', 'ilike', 'rlike', 'regexp', 'escape',
  'as', 'table', 'tables', 'database', 'databases', 'schema', 'schemas', 'view',
  'index', 'indexes', 'keys', 'alter', 'create', 'drop', 'modify', 'change', 'rename',
  'add', 'column', 'columns', 'fields', 'set', 'into', 'values', 'truncate', 'use',
  'show', 'describe', 'desc', 'asc', 'nulls', 'explain', 'analyze', 'optimize',
  'repair', 'check', 'checksum', 'primary', 'foreign', 'key', 'unique', 'fulltext',
  'spatial', 'default', 'auto_increment', 'engine', 'charset', 'collate', 'comment',
  'unsigned', 'btree', 'hash', 'prepare', 'execute', 'deallocate', 'call', 'begin',
  'start', 'end', 'commit', 'rollback', 'savepoint', 'release', 'transaction', 'else',
  'then', 'case', 'when', 'union', 'intersect', 'except', 'all', 'distinct',
  'constraint', 'references', 'cascade', 'restrict', 'between', 'exists', 'true',
  'false', 'with', 'recursive', 'rollup', 'window', 'over', 'partition', 'filter',
  'returning', 'conflict', 'nothing', 'ignore', 'replace', 'duplicate', 'if',
  'temporary', 'materialized', 'refresh', 'trigger', 'triggers', 'event', 'events',
  'procedure', 'procedures', 'function', 'functions', 'processlist', 'variables',
  'status', 'global', 'session', 'engines', 'grants', 'grant', 'revoke', 'user',
  'warnings', 'errors', 'profiles', 'profile', 'collation', 'character', 'open',
  'master', 'slave', 'replica', 'binlog', 'binary', 'logs', 'flush', 'privileges',
  'lock', 'unlock', 'kill', 'query', 'pragma', 'vacuum', 'reindex', 'attach',
  'detach', 'for', 'format', 'innodb', 'names', 'generated', 'identity', 'serial',
  'without', 'to', 'copy', 'outfile'
]);

const SQL_FUNCTIONS_SET = new Set([
  'count', 'sum', 'avg', 'min', 'max', 'round', 'if', 'coalesce', 'ifnull', 'nullif',
  'concat', 'concat_ws', 'now', 'curdate', 'curtime', 'current_timestamp',
  'current_date', 'current_time', 'date', 'datediff', 'date_add', 'date_sub',
  'date_format', 'date_trunc', 'timestampdiff', 'timestampadd', 'str_to_date',
  'extract', 'year', 'month', 'day', 'hour', 'minute', 'second', 'strftime',
  'substr', 'substring', 'trim', 'ltrim', 'rtrim', 'lower', 'upper', 'replace',
  'left', 'right', 'lpad', 'rpad', 'locate', 'position', 'instr', 'split_part',
  'cast', 'convert', 'abs', 'ceil', 'ceiling', 'floor', 'mod', 'length',
  'char_length', 'group_concat', 'string_agg', 'array_agg', 'to_char', 'to_date',
  'greatest', 'least', 'uuid', 'md5', 'sha1', 'sha2', 'json_extract', 'json_object',
  'json_array', 'row_number', 'rank', 'dense_rank', 'lag', 'lead', 'first_value',
  'last_value', 'ntile'
]);

export function highlightSql(sql: string): string {
  if (!sql) return '';
  if (sql.length > 150_000) {
    return escapeHtml(sql);
  }

  const regex = /(--[^\r\n]*|#[^\r\n]*|\/\*[\s\S]*?(?:\*\/|$)|'(?:''|[^'\\]|\\.)*(?:'|$)|"(?:""|[^"\\]|\\.)*(?:"|$)|`(?:``|[^`\\]|\\.)*(?:`|$)|@[a-zA-Z0-9_]+|\b\d+(?:\.\d+)?\b|[a-zA-Z_][a-zA-Z0-9_]*|:=|<=|>=|!=|<>|<=>|->>|->|[+\-*/%<>=&|^~;,().[\]{}]|[^\s\w]|\s+)/g;

  let result = '';
  let match: RegExpExecArray | null;

  while ((match = regex.exec(sql)) !== null) {
    const token = match[0];
    if (!token) {
      regex.lastIndex++;
      continue;
    }
    if (token.startsWith('--') || token.startsWith('#') || token.startsWith('/*')) {
      result += `<span class="text-slate-400 italic">${escapeHtml(token)}</span>`;
    } else if (token.startsWith("'") || token.startsWith('"')) {
      result += `<span class="text-emerald-400">${escapeHtml(token)}</span>`;
    } else if (token.startsWith('`')) {
      result += `<span class="text-sky-300 font-mono">${escapeHtml(token)}</span>`;
    } else if (token.startsWith('@')) {
      result += `<span class="text-purple-400 font-mono">${escapeHtml(token)}</span>`;
    } else if (/^\d+(?:\.\d+)?$/.test(token)) {
      result += `<span class="text-amber-300">${escapeHtml(token)}</span>`;
    } else if (SQL_FUNCTIONS_SET.has(token.toLowerCase())) {
      result += `<span class="text-amber-200 font-medium">${escapeHtml(token)}</span>`;
    } else if (SQL_KEYWORDS_SET.has(token.toLowerCase())) {
      result += `<span class="text-sky-400 font-semibold">${escapeHtml(token)}</span>`;
    } else {
      result += escapeHtml(token);
    }
  }

  if (sql.endsWith('\n')) {
    result += '\n';
  }

  return result;
}

export function splitSqlStatements(sql: string): string[] {
  const statements: string[] = [];
  let buf = '';
  let inSingle = false;
  let inDouble = false;
  let inBacktick = false;
  let inLineComment = false;
  let inBlockComment = false;

  for (let i = 0; i < sql.length; i++) {
    const ch = sql[i]!;
    const next = sql[i + 1];

    if (inLineComment) {
      buf += ch;
      if (ch === '\n') inLineComment = false;
      continue;
    }
    if (inBlockComment) {
      buf += ch;
      if (ch === '*' && next === '/') {
        buf += '/';
        i++;
        inBlockComment = false;
      }
      continue;
    }
    if (inSingle) {
      buf += ch;
      if (ch === '\\' && next !== undefined) {
        buf += next;
        i++;
      } else if (ch === "'" && next === "'") {
        buf += "'";
        i++;
      } else if (ch === "'") {
        inSingle = false;
      }
      continue;
    }
    if (inDouble) {
      buf += ch;
      if (ch === '"' && next === '"') {
        buf += '"';
        i++;
      } else if (ch === '"') {
        inDouble = false;
      }
      continue;
    }
    if (inBacktick) {
      buf += ch;
      if (ch === '`' && next === '`') {
        buf += '`';
        i++;
      } else if (ch === '`') {
        inBacktick = false;
      }
      continue;
    }

    if (ch === '-' && next === '-') {
      buf += '--';
      i++;
      inLineComment = true;
      continue;
    }
    if (ch === '#') {
      buf += ch;
      inLineComment = true;
      continue;
    }
    if (ch === '/' && next === '*') {
      buf += '/*';
      i++;
      inBlockComment = true;
      continue;
    }
    if (ch === "'") {
      buf += ch;
      inSingle = true;
      continue;
    }
    if (ch === '"') {
      buf += ch;
      inDouble = true;
      continue;
    }
    if (ch === '`') {
      buf += ch;
      inBacktick = true;
      continue;
    }
    if (ch === ';') {
      const trimmed = buf.trim();
      if (trimmed) statements.push(trimmed);
      buf = '';
      continue;
    }
    buf += ch;
  }

  const tail = buf.trim();
  if (tail) statements.push(tail);
  return statements;
}

export interface WriteDmlDetection {
  operations: Array<'DELETE' | 'UPDATE'>;
  missingWhere: boolean;
  statementCount: number;
}

function stripSqlNoisePreservingSemicolons(sql: string): string {
  let out = '';
  for (let i = 0; i < sql.length; i++) {
    const ch = sql[i]!;
    const next = sql[i + 1];

    // Line comment: -- or #
    if ((ch === '-' && next === '-') || ch === '#') {
      out += ' ';
      i += ch === '-' ? 1 : 0;
      while (i + 1 < sql.length && sql[i + 1] !== '\n') i++;
      continue;
    }

    // Block comment: /* ... */ (supports PostgreSQL nested block comments)
    if (ch === '/' && next === '*') {
      out += ' ';
      let depth = 1;
      i += 2;
      while (i < sql.length && depth > 0) {
        if (sql[i] === '/' && sql[i + 1] === '*') {
          depth++;
          i += 2;
        } else if (sql[i] === '*' && sql[i + 1] === '/') {
          depth--;
          i += 2;
        } else {
          i++;
        }
      }
      i--;
      continue;
    }

    // Single-quoted string literal ('...' with '' and \' escapes)
    if (ch === "'") {
      out += ' ';
      i++;
      while (i < sql.length) {
        if (sql[i] === '\\' && i + 1 < sql.length) {
          i += 2;
        } else if (sql[i] === "'" && sql[i + 1] === "'") {
          i += 2;
        } else if (sql[i] === "'") {
          break;
        } else {
          i++;
        }
      }
      continue;
    }

    // Double-quoted identifier ("..." with "" escape)
    if (ch === '"') {
      out += ' ';
      i++;
      while (i < sql.length) {
        if (sql[i] === '"' && sql[i + 1] === '"') {
          i += 2;
        } else if (sql[i] === '"') {
          break;
        } else {
          i++;
        }
      }
      continue;
    }

    // Backtick-quoted identifier (`...` with `` escape)
    if (ch === '`') {
      out += ' ';
      i++;
      while (i < sql.length) {
        if (sql[i] === '`' && sql[i + 1] === '`') {
          i += 2;
        } else if (sql[i] === '`') {
          break;
        } else {
          i++;
        }
      }
      continue;
    }

    // PostgreSQL dollar-quoted string ($tag$...$tag$)
    if (ch === '$') {
      const m = sql.slice(i).match(/^\$[A-Za-z0-9_]*\$/);
      if (m) {
        const tag = m[0];
        out += ' ';
        const end = sql.indexOf(tag, i + tag.length);
        i = end === -1 ? sql.length : end + tag.length - 1;
        continue;
      }
    }

    out += ch;
  }
  return out;
}

/**
 * Detects DELETE or UPDATE DML statements outside SQL comments, string literals,
 * and quoted identifiers. Ignores DDL clauses (e.g. ON DELETE CASCADE) and
 * SELECT locking clauses (e.g. FOR UPDATE).
 */
export function detectWriteDmlStatements(sql: string): WriteDmlDetection | null {
  if (!sql || !sql.trim()) return null;
  const cleaned = stripSqlNoisePreservingSemicolons(sql);
  const rawStatements = cleaned.split(';');
  const ops = new Set<'DELETE' | 'UPDATE'>();
  let missingWhere = false;
  let statementCount = 0;

  for (const raw of rawStatements) {
    const stmt = raw.replace(/\s+/g, ' ').trim();
    if (!stmt) continue;

    const firstWord = stmt.match(/^([A-Z_]+)/i)?.[1]?.toUpperCase();
    if (!firstWord) continue;

    let stmtHasDelete = false;
    let stmtHasUpdate = false;

    if (firstWord === 'DELETE') {
      stmtHasDelete = true;
    } else if (firstWord === 'UPDATE') {
      stmtHasUpdate = true;
    } else if (firstWord === 'WITH') {
      stmtHasDelete = /(?<!\bON\s)\bDELETE\b/i.test(stmt);
      stmtHasUpdate = /(?<!\b(?:ON|FOR)\s)\bUPDATE\b/i.test(stmt);
    } else if (firstWord === 'INSERT') {
      stmtHasUpdate = /\bON\s+(?:DUPLICATE\s+KEY\s+UPDATE|CONFLICT\b[\s\S]*?\bDO\s+UPDATE)\b/i.test(stmt);
    }

    if (stmtHasDelete || stmtHasUpdate) {
      statementCount++;
      if (stmtHasDelete) ops.add('DELETE');
      if (stmtHasUpdate) ops.add('UPDATE');
      if (firstWord !== 'INSERT' && !/\bWHERE\b/i.test(stmt)) {
        missingWhere = true;
      }
    }
  }

  if (ops.size === 0) return null;
  const operations: Array<'DELETE' | 'UPDATE'> = [];
  if (ops.has('DELETE')) operations.push('DELETE');
  if (ops.has('UPDATE')) operations.push('UPDATE');
  return { operations, missingWhere, statementCount };
}

export function formatSql(sql: string): string {
  if (!sql || !sql.trim()) return '';

  const keywordsToNewline = [
    'LEFT OUTER JOIN', 'RIGHT OUTER JOIN', 'FULL OUTER JOIN',
    'INNER JOIN', 'CROSS JOIN', 'LEFT JOIN', 'RIGHT JOIN',
    'ORDER BY', 'GROUP BY', 'SELECT', 'FROM', 'WHERE',
    'AND', 'OR', 'HAVING', 'LIMIT', 'OFFSET', 'UNION ALL',
    'UNION', 'VALUES', 'SET'
  ];

  // Tokenize string literals and comments so formatting never splits inside them
  const placeholders: string[] = [];
  const mask = (seg: string) => {
    const id = `__BOBA_SQL_TOK_${placeholders.length}__`;
    placeholders.push(seg);
    return id;
  };
  const masked = sql.replace(
    /(--[^\r\n]*|#[^\r\n]*|\/\*[\s\S]*?\*\/|'(?:''|\\.|[^'\\])*'|"(?:""|\\.|[^"\\])*"|`(?:``|[^`])*`)/g,
    (m) => mask(m)
  );

  const lines = masked.split(/\r?\n/);
  const formattedLines: string[] = [];

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();
    if (!trimmed) continue;
    let processed = trimmed;
    for (const kw of keywordsToNewline) {
      const reg = new RegExp(`(?<=^|\\s)${kw.replace(/ /g, '\\s+')}(?=\\s|$)`, 'gi');
      processed = processed.replace(reg, `\n${kw}`);
    }
    formattedLines.push(...processed.split('\n').map(l => l.trim()).filter(Boolean));
  }

  return formattedLines
    .join('\n')
    .replace(/__BOBA_SQL_TOK_(\d+)__/g, (_, i) => placeholders[Number(i)] ?? '');
}

export type SqlSuggestionType = 'table' | 'column' | 'keyword' | 'function';

export interface SqlSuggestionItem {
  value: string;
  type: SqlSuggestionType;
  /** Index in textBeforeCursor where insertion should start replacing. */
  replaceStart: number;
}

interface SqlCatalogEntry {
  value: string;
  type: 'keyword' | 'function';
  engines?: Array<'mysql' | 'mariadb' | 'postgres' | 'sqlite'>;
}

const SQL_CATALOG_ENTRIES: SqlCatalogEntry[] = [
  // Query & DML
  ...([
    'SELECT', 'SELECT * FROM', 'SELECT DISTINCT', 'SELECT COUNT(*) FROM',
    'INSERT INTO', 'INSERT IGNORE INTO', 'REPLACE INTO', 'UPDATE',
    'DELETE FROM', 'TRUNCATE TABLE', 'WITH', 'WITH RECURSIVE',
    'VALUES', 'SET', 'ON DUPLICATE KEY UPDATE', 'ON CONFLICT',
    'DO NOTHING', 'DO UPDATE SET', 'RETURNING', 'INTO', 'DEFAULT VALUES',
  ] as const).map(value => ({ value, type: 'keyword' as const })),

  // Clauses & Joins
  ...([
    'FROM', 'WHERE', 'AND', 'OR', 'XOR', 'NOT', 'IN', 'NOT IN',
    'BETWEEN', 'LIKE', 'NOT LIKE', 'ILIKE', 'RLIKE', 'REGEXP',
    'IS NULL', 'IS NOT NULL', 'EXISTS', 'NOT EXISTS',
    'CASE WHEN', 'WHEN', 'THEN', 'ELSE', 'END', 'AS', 'ON', 'USING',
    'JOIN', 'INNER JOIN', 'LEFT JOIN', 'LEFT OUTER JOIN',
    'RIGHT JOIN', 'RIGHT OUTER JOIN', 'FULL OUTER JOIN',
    'CROSS JOIN', 'NATURAL JOIN',
    'GROUP BY', 'WITH ROLLUP', 'HAVING', 'ORDER BY',
    'ASC', 'DESC', 'NULLS FIRST', 'NULLS LAST',
    'LIMIT', 'OFFSET', 'FETCH FIRST', 'UNION', 'UNION ALL',
    'INTERSECT', 'EXCEPT', 'DISTINCT', 'OVER', 'PARTITION BY',
    'WINDOW', 'FOR UPDATE',
  ] as const).map(value => ({ value, type: 'keyword' as const })),

  // Introspection / SHOW / EXPLAIN
  ...([
    'SHOW', 'SHOW INDEXES', 'SHOW INDEXES FROM', 'SHOW INDEX', 'SHOW INDEX FROM',
    'SHOW KEYS FROM', 'SHOW TABLES', 'SHOW FULL TABLES', 'SHOW TABLE STATUS',
    'SHOW DATABASES', 'SHOW SCHEMAS', 'SHOW COLUMNS FROM', 'SHOW FULL COLUMNS FROM',
    'SHOW FIELDS FROM', 'SHOW CREATE TABLE', 'SHOW CREATE VIEW',
    'SHOW CREATE DATABASE', 'SHOW CREATE PROCEDURE', 'SHOW CREATE FUNCTION',
    'SHOW CREATE TRIGGER', 'SHOW PROCESSLIST', 'SHOW FULL PROCESSLIST',
    'SHOW VARIABLES', 'SHOW GLOBAL VARIABLES', 'SHOW SESSION VARIABLES',
    'SHOW STATUS', 'SHOW GLOBAL STATUS', 'SHOW SESSION STATUS',
    'SHOW ENGINE INNODB STATUS', 'SHOW ENGINES', 'SHOW GRANTS', 'SHOW GRANTS FOR',
    'SHOW TRIGGERS', 'SHOW EVENTS', 'SHOW PROCEDURE STATUS', 'SHOW FUNCTION STATUS',
    'SHOW WARNINGS', 'SHOW ERRORS', 'SHOW COLLATION', 'SHOW CHARACTER SET',
    'SHOW OPEN TABLES', 'SHOW MASTER STATUS', 'SHOW SLAVE STATUS',
    'SHOW REPLICA STATUS', 'SHOW BINLOG EVENTS', 'SHOW BINARY LOGS',
    'SHOW PROFILES', 'SHOW PROFILE',
  ] as const).map(value => ({
    value,
    type: 'keyword' as const,
    engines: ['mysql', 'mariadb'] as Array<'mysql' | 'mariadb'>,
  })),

  ...([
    'DESCRIBE', 'DESC', 'EXPLAIN', 'EXPLAIN ANALYZE', 'EXPLAIN FORMAT=JSON',
  ] as const).map(value => ({ value, type: 'keyword' as const })),

  // DDL & Indexes
  ...([
    'CREATE TABLE', 'CREATE TABLE IF NOT EXISTS', 'CREATE TEMPORARY TABLE',
    'CREATE VIEW', 'CREATE OR REPLACE VIEW', 'CREATE DATABASE',
    'CREATE DATABASE IF NOT EXISTS', 'CREATE SCHEMA',
    'CREATE INDEX', 'CREATE UNIQUE INDEX', 'CREATE FULLTEXT INDEX', 'CREATE SPATIAL INDEX',
    'CREATE TRIGGER', 'CREATE PROCEDURE', 'CREATE FUNCTION', 'CREATE USER',
    'DROP TABLE', 'DROP TABLE IF EXISTS', 'DROP VIEW', 'DROP VIEW IF EXISTS',
    'DROP DATABASE', 'DROP DATABASE IF EXISTS', 'DROP INDEX', 'DROP INDEX IF EXISTS',
    'DROP TRIGGER', 'DROP USER',
    'ALTER TABLE', 'ADD COLUMN', 'ADD INDEX', 'ADD UNIQUE INDEX',
    'ADD FULLTEXT INDEX', 'ADD PRIMARY KEY', 'ADD FOREIGN KEY', 'ADD CONSTRAINT',
    'MODIFY COLUMN', 'CHANGE COLUMN', 'RENAME COLUMN', 'RENAME TABLE', 'RENAME TO',
    'DROP COLUMN', 'DROP PRIMARY KEY', 'DROP FOREIGN KEY', 'DROP CONSTRAINT',
    'ALTER COLUMN', 'SET DEFAULT', 'DROP DEFAULT',
    'PRIMARY KEY', 'FOREIGN KEY', 'REFERENCES', 'UNIQUE', 'UNIQUE KEY',
    'INDEX', 'INDEXES', 'KEY', 'FULLTEXT', 'SPATIAL', 'CONSTRAINT',
    'CHECK', 'DEFAULT', 'NOT NULL', 'NULL', 'AUTO_INCREMENT',
    'ON DELETE CASCADE', 'ON DELETE SET NULL', 'ON DELETE RESTRICT', 'ON UPDATE CASCADE',
    'COMMENT', 'ENGINE=InnoDB', 'DEFAULT CHARSET=utf8mb4', 'COLLATE',
  ] as const).map(value => ({ value, type: 'keyword' as const })),

  // Maintenance, Admin, Transactions
  ...([
    'ANALYZE TABLE', 'OPTIMIZE TABLE', 'REPAIR TABLE', 'CHECK TABLE', 'CHECKSUM TABLE',
    'FLUSH PRIVILEGES', 'FLUSH TABLES', 'FLUSH LOGS',
    'LOCK TABLES', 'UNLOCK TABLES', 'KILL', 'KILL QUERY',
    'USE', 'CALL', 'BEGIN', 'START TRANSACTION', 'COMMIT', 'ROLLBACK',
    'SAVEPOINT', 'RELEASE SAVEPOINT', 'SET NAMES', 'SET GLOBAL', 'SET SESSION',
    'SET FOREIGN_KEY_CHECKS', 'SET UNIQUE_CHECKS', 'GRANT', 'REVOKE',
    'REFRESH MATERIALIZED VIEW',
  ] as const).map(value => ({ value, type: 'keyword' as const })),

  // SQLite-specific helpers
  ...([
    'PRAGMA', 'PRAGMA table_info()', 'PRAGMA index_list()', 'PRAGMA index_info()',
    'PRAGMA foreign_keys', 'VACUUM', 'REINDEX', 'ATTACH DATABASE', 'DETACH DATABASE',
  ] as const).map(value => ({
    value,
    type: 'keyword' as const,
    engines: ['sqlite'] as Array<'sqlite'>,
  })),

  // Common SQL Functions
  ...([
    'COUNT(*)', 'COUNT()', 'SUM()', 'AVG()', 'MIN()', 'MAX()',
    'ROUND()', 'ABS()', 'CEIL()', 'FLOOR()', 'MOD()',
    'COALESCE()', 'IFNULL()', 'NULLIF()', 'IF()',
    'CONCAT()', 'CONCAT_WS()', 'SUBSTRING()', 'TRIM()', 'LTRIM()', 'RTRIM()',
    'LOWER()', 'UPPER()', 'LENGTH()', 'CHAR_LENGTH()', 'REPLACE()',
    'LEFT()', 'RIGHT()', 'LPAD()', 'RPAD()', 'GROUP_CONCAT()', 'STRING_AGG()',
    'ARRAY_AGG()', 'NOW()', 'CURDATE()', 'CURTIME()',
    'CURRENT_TIMESTAMP', 'CURRENT_DATE', 'DATE()', 'DATE_FORMAT()',
    'DATEDIFF()', 'DATE_ADD()', 'DATE_SUB()', 'TIMESTAMPDIFF()', 'TIMESTAMPADD()',
    'DATE_TRUNC()', 'EXTRACT()', 'YEAR()', 'MONTH()', 'DAY()',
    'HOUR()', 'MINUTE()', 'SECOND()', 'STRFTIME()',
    'CAST()', 'CONVERT()', 'JSON_EXTRACT()', 'JSON_OBJECT()', 'JSON_ARRAY()',
    'ROW_NUMBER()', 'RANK()', 'DENSE_RANK()', 'LAG()', 'LEAD()',
    'UUID()', 'MD5()', 'SHA2()', 'GREATEST()', 'LEAST()',
  ] as const).map(value => ({ value, type: 'function' as const })),
];

const TABLE_CONTEXT_WORDS = new Set([
  'from', 'join', 'into', 'update', 'table', 'tables', 'describe', 'desc', 'truncate', 'references',
]);

const COLUMN_CONTEXT_WORDS = new Set([
  'select', 'where', 'and', 'or', 'on', 'set', 'by', 'having', 'distinct',
]);

const PHRASE_CONTEXT_LEADERS = new Set([
  'show', 'create', 'drop', 'alter', 'explain', 'analyze', 'optimize',
  'repair', 'check', 'checksum', 'flush', 'lock', 'unlock', 'kill',
  'start', 'release', 'refresh', 'pragma', 'attach', 'detach',
  'insert', 'replace', 'delete', 'truncate', 'rename', 'modify',
  'change', 'add', 'left', 'right', 'inner', 'outer', 'cross',
  'natural', 'full', 'group', 'order', 'union', 'is', 'not', 'on',
  'with', 'case', 'for', 'set', 'default', 'primary', 'foreign',
  'unique', 'fulltext', 'spatial', 'fetch', 'do', 'nulls',
]);

export interface GetSqlSuggestionsOptions {
  textBeforeCursor: string;
  engine?: string;
  tables: string[];
  columns: string[];
  /** When true (e.g. Ctrl+Space), allow suggestions even right after whitespace. */
  allowEmpty?: boolean;
  limit?: number;
}

export function getSqlSuggestions(options: GetSqlSuggestionsOptions): SqlSuggestionItem[] {
  const { textBeforeCursor, tables, columns, allowEmpty = false, limit = 15 } = options;
  const eng = normalizeEngine(options.engine);

  // Extract trailing statement slice (after last semicolon) so prior statements don't confuse context.
  const lastSemi = textBeforeCursor.lastIndexOf(';');
  const stmtOffset = lastSemi >= 0 ? lastSemi + 1 : 0;
  const stmt = textBeforeCursor.slice(stmtOffset);

  const tokenMatch = stmt.match(/([a-zA-Z0-9_]+)$/);
  const currentToken = tokenMatch?.[1] ?? '';
  const tokenStart = textBeforeCursor.length - currentToken.length;

  const beforeToken = stmt.slice(0, stmt.length - currentToken.length);
  const wordsBefore = beforeToken.trim().split(/\s+/).filter(Boolean);
  const prevWordRaw = wordsBefore[wordsBefore.length - 1] ?? '';
  const prevWord = prevWordRaw.replace(/[^a-zA-Z0-9_]/g, '').toLowerCase();

  // Extract multi-word phrase prefixes (last 1..5 words before current token + current token)
  const phraseCandidates: Array<{ phraseLower: string; replaceStart: number }> = [];
  if (currentToken || (allowEmpty && prevWord)) {
    const wordPattern = '[a-zA-Z_][a-zA-Z0-9_]*';
    for (let wordCount = 4; wordCount >= 1; wordCount--) {
      const prefixWords = Array.from({ length: wordCount }, () => wordPattern).join('\\s+');
      const regex = new RegExp(`(${prefixWords}\\s+[a-zA-Z0-9_]*)$`);
      const match = stmt.match(regex);
      if (match?.[1]) {
        const normalized = match[1].replace(/\s+/g, ' ').toLowerCase();
        phraseCandidates.push({
          phraseLower: normalized,
          replaceStart: textBeforeCursor.length - match[1].length,
        });
      }
    }
  }

  if (!currentToken && !allowEmpty) {
    return [];
  }

  const q = currentToken.toLowerCase();
  const preferTables = TABLE_CONTEXT_WORDS.has(prevWord);
  const preferColumns = COLUMN_CONTEXT_WORDS.has(prevWord);
  const preferPhrases =
    PHRASE_CONTEXT_LEADERS.has(prevWord) ||
    phraseCandidates.some(p => p.phraseLower.includes(' '));

  const seen = new Set<string>();
  const scored: Array<{ item: SqlSuggestionItem; score: number }> = [];

  const pushScored = (item: SqlSuggestionItem, score: number) => {
    const key = `${item.type}:${item.value.toLowerCase()}`;
    if (seen.has(key)) return;
    seen.add(key);
    scored.push({ item, score });
  };

  // 1. Multi-word & single-word SQL catalog keywords/functions
  for (const entry of SQL_CATALOG_ENTRIES) {
    if (entry.engines && eng && !entry.engines.includes(eng as 'mysql' | 'mariadb' | 'postgres' | 'sqlite')) {
      continue;
    }
    const lowerVal = entry.value.toLowerCase();

    // Check multi-word phrase match first (e.g. "SHOW ind" -> "SHOW INDEXES FROM")
    let matchedPhrase: { phraseLower: string; replaceStart: number } | null = null;
    for (const cand of phraseCandidates) {
      if (lowerVal.startsWith(cand.phraseLower) && lowerVal !== cand.phraseLower) {
        matchedPhrase = cand;
        break;
      }
      if (lowerVal === cand.phraseLower && allowEmpty) {
        matchedPhrase = cand;
        break;
      }
    }

    if (matchedPhrase) {
      const baseScore = preferPhrases ? 120 : 100;
      const wordDepthBonus = matchedPhrase.phraseLower.split(' ').length * 8;
      // Shorter exact-ish completions rank higher (e.g. SHOW INDEXES before SHOW INDEXES FROM)
      const lenPenalty = Math.min(20, Math.floor(entry.value.length / 4));
      pushScored(
        { value: entry.value, type: entry.type, replaceStart: matchedPhrase.replaceStart },
        baseScore + wordDepthBonus - lenPenalty
      );
      continue;
    }

    if (!q) {
      if (allowEmpty && prevWord && lowerVal.startsWith(`${prevWord} `)) {
        // Search only inside the current statement (not previous statements before ';')
        const prevInStmt = stmt.toLowerCase().lastIndexOf(prevWord.toLowerCase());
        const replaceAt = prevInStmt >= 0 ? stmtOffset + prevInStmt : tokenStart;
        pushScored(
          { value: entry.value, type: entry.type, replaceStart: replaceAt },
          110 - Math.min(20, Math.floor(entry.value.length / 4))
        );
      }
      continue;
    }

    if (lowerVal.startsWith(q)) {
      const base = entry.type === 'function' ? 68 : 74;
      const exactBonus = lowerVal === q ? 12 : 0;
      const singleWordBonus = !lowerVal.includes(' ') ? 6 : 0;
      pushScored(
        { value: entry.value, type: entry.type, replaceStart: tokenStart },
        base + exactBonus + singleWordBonus
      );
    }
  }

  // 2. Table names
  for (const tbl of tables) {
    const lowerTbl = tbl.toLowerCase();
    if (!q) {
      if (allowEmpty && preferTables) {
        pushScored({ value: tbl, type: 'table', replaceStart: tokenStart }, 130);
      }
      continue;
    }
    if (lowerTbl.startsWith(q)) {
      pushScored({ value: tbl, type: 'table', replaceStart: tokenStart }, preferTables ? 140 : 88);
    } else if (lowerTbl.includes(q)) {
      pushScored({ value: tbl, type: 'table', replaceStart: tokenStart }, preferTables ? 115 : 58);
    }
  }

  // 3. Column names
  for (const col of columns) {
    const lowerCol = col.toLowerCase();
    if (!q) {
      if (allowEmpty && preferColumns) {
        pushScored({ value: col, type: 'column', replaceStart: tokenStart }, 125);
      }
      continue;
    }
    if (lowerCol.startsWith(q)) {
      pushScored({ value: col, type: 'column', replaceStart: tokenStart }, preferColumns ? 132 : 82);
    } else if (lowerCol.includes(q)) {
      pushScored({ value: col, type: 'column', replaceStart: tokenStart }, preferColumns ? 105 : 52);
    }
  }

  scored.sort((a, b) => {
    if (b.score !== a.score) return b.score - a.score;
    if (a.item.value.length !== b.item.value.length) return a.item.value.length - b.item.value.length;
    return a.item.value.localeCompare(b.item.value);
  });

  return scored.slice(0, limit).map(entry => entry.item);
}

export type MysqlGlobalPrivilegeMode = 'unchanged' | 'all' | 'usage';

export interface PostgresRoleFlags {
  superuser: boolean;
  createrole: boolean;
  createdb: boolean;
  login: boolean;
}

export interface BuildUpdateUserSqlOptions {
  engine: string | undefined | null;
  originalUsername: string;
  originalHost?: string;
  newUsername: string;
  newHost?: string;
  newPassword?: string;
  mysqlGlobalPrivilege?: MysqlGlobalPrivilegeMode;
  revokeGlobalGrantOption?: boolean;
  originalPgFlags?: PostgresRoleFlags;
  newPgFlags?: PostgresRoleFlags;
}

export interface BuiltUserSqlStatement {
  sql: string;
  kind: 'rename' | 'password' | 'privilege' | 'flush';
  targetUsername: string;
  targetHost: string;
}

/**
 * Builds ordered, individually executable SQL statements for updating a
 * MySQL/MariaDB user or PostgreSQL role. Only changed fields emit statements so
 * untouched passwords and database-scoped grants are preserved.
 */
export function buildUpdateUserSqlStatements(options: BuildUpdateUserSqlOptions): BuiltUserSqlStatement[] {
  const e = normalizeEngine(options.engine);
  const isPg = e === 'postgres' || e === 'postgresql';
  const oldUser = options.originalUsername;
  const newUser = options.newUsername.trim();
  const password = options.newPassword ?? '';
  const statements: BuiltUserSqlStatement[] = [];

  if (!newUser) return statements;

  if (isPg) {
    let targetUser = oldUser;
    if (newUser !== oldUser) {
      statements.push({
        sql: `ALTER ROLE ${quoteIdent(e, oldUser)} RENAME TO ${quoteIdent(e, newUser)};`,
        kind: 'rename',
        targetUsername: newUser,
        targetHost: '%',
      });
      targetUser = newUser;
    }

    const alterOpts: string[] = [];
    let hasPrivilegeChange = false;
    if (options.originalPgFlags && options.newPgFlags) {
      const o = options.originalPgFlags;
      const n = options.newPgFlags;
      if (n.superuser !== o.superuser) {
        alterOpts.push(n.superuser ? 'SUPERUSER' : 'NOSUPERUSER');
        hasPrivilegeChange = true;
      }
      if (n.createdb !== o.createdb) {
        alterOpts.push(n.createdb ? 'CREATEDB' : 'NOCREATEDB');
        hasPrivilegeChange = true;
      }
      if (n.createrole !== o.createrole) {
        alterOpts.push(n.createrole ? 'CREATEROLE' : 'NOCREATEROLE');
        hasPrivilegeChange = true;
      }
      if (n.login !== o.login) {
        alterOpts.push(n.login ? 'LOGIN' : 'NOLOGIN');
        hasPrivilegeChange = true;
      }
    }
    if (password.length > 0) {
      alterOpts.push(`PASSWORD ${sqlLiteral(e, password)}`);
    }

    if (alterOpts.length > 0) {
      statements.push({
        sql: `ALTER ROLE ${quoteIdent(e, targetUser)} WITH ${alterOpts.join(' ')};`,
        kind: password.length > 0 ? 'password' : (hasPrivilegeChange ? 'privilege' : 'password'),
        targetUsername: targetUser,
        targetHost: '%',
      });
    }
    return statements;
  }

  // MySQL / MariaDB
  const oldHost = options.originalHost ?? '%';
  const newHost = (options.newHost ?? '%').trim() || '%';
  let targetUser = oldUser;
  let targetHost = oldHost;

  if (newUser !== oldUser || newHost !== oldHost) {
    statements.push({
      sql: `RENAME USER ${sqlLiteral(e, oldUser)}@${sqlLiteral(e, oldHost)} TO ${sqlLiteral(e, newUser)}@${sqlLiteral(e, newHost)};`,
      kind: 'rename',
      targetUsername: newUser,
      targetHost: newHost,
    });
    targetUser = newUser;
    targetHost = newHost;
  }

  const userHost = `${sqlLiteral(e, targetUser)}@${sqlLiteral(e, targetHost)}`;

  if (password.length > 0) {
    statements.push({
      sql: `ALTER USER ${userHost} IDENTIFIED BY ${sqlLiteral(e, password)};`,
      kind: 'password',
      targetUsername: targetUser,
      targetHost: targetHost,
    });
  }

  if (options.mysqlGlobalPrivilege === 'all') {
    statements.push({
      sql: `GRANT ALL PRIVILEGES ON *.* TO ${userHost} WITH GRANT OPTION;`,
      kind: 'privilege',
      targetUsername: targetUser,
      targetHost: targetHost,
    });
    statements.push({
      sql: 'FLUSH PRIVILEGES;',
      kind: 'flush',
      targetUsername: targetUser,
      targetHost: targetHost,
    });
  } else if (options.mysqlGlobalPrivilege === 'usage') {
    statements.push({
      sql: `REVOKE ALL PRIVILEGES ON *.* FROM ${userHost};`,
      kind: 'privilege',
      targetUsername: targetUser,
      targetHost: targetHost,
    });
    if (options.revokeGlobalGrantOption !== false) {
      statements.push({
        sql: `REVOKE GRANT OPTION ON *.* FROM ${userHost};`,
        kind: 'privilege',
        targetUsername: targetUser,
        targetHost: targetHost,
      });
    }
    statements.push({
      sql: 'FLUSH PRIVILEGES;',
      kind: 'flush',
      targetUsername: targetUser,
      targetHost: targetHost,
    });
  }

  return statements;
}

