import { isStrictNumericLiteral, normalizeEngine, quoteIdent, sqlLiteral } from './dbmsSql.ts';

export type ColumnInputKind =
  | 'boolean'
  | 'enum'
  | 'set'
  | 'date'
  | 'datetime'
  | 'time'
  | 'json'
  | 'numeric'
  | 'text';

export interface GridColumnMetaLike {
  name?: string;
  data_type?: string | null;
  is_nullable?: boolean;
  is_primary_key?: boolean;
  default_value?: string | null;
}

export interface GridPendingEditLike {
  rIdx: number;
  cIdx: number;
  colName: string;
  oldVal: any;
  newVal: any;
  rowSnapshot: any[];
}

export interface GridPendingNewRowLike {
  tempId: string;
  values: Record<string, any>;
}

const SAFE_SQL_DEFAULT_KEYWORDS = new Set([
  'CURRENT_TIMESTAMP',
  'CURRENT_TIMESTAMP()',
  'NOW()',
  'CURRENT_DATE',
  'CURRENT_TIME',
]);

/**
 * Classifies a SQL column data_type string into a practical editor input kind.
 * Treats TINYINT(1) / BOOL / BOOLEAN as boolean, preserving wider ints as numeric.
 */
export function detectColumnInputKind(dataType: string | undefined | null): ColumnInputKind {
  const raw = String(dataType || '').trim();
  if (!raw) return 'text';
  const upper = raw.toUpperCase();

  if (/\bENUM\s*\(/.test(upper)) return 'enum';
  if (/\bSET\s*\(/.test(upper)) return 'set';
  if (/\bJSONB?\b/.test(upper)) return 'json';
  if (/\b(BOOLEAN|BOOL)\b/.test(upper) || /\bTINYINT\s*\(\s*1\s*\)/.test(upper)) return 'boolean';
  if (/\b(DATETIME|TIMESTAMP|TIMESTAMPTZ|SMALLDATETIME)\b/.test(upper)) return 'datetime';
  if (/\bDATE\b/.test(upper)) return 'date';
  if (/\bTIME\b/.test(upper)) return 'time';
  if (/\b(TINYINT|SMALLINT|MEDIUMINT|INT|INTEGER|BIGINT|INT2|INT4|INT8|DECIMAL|NUMERIC|NUMBER|FLOAT|DOUBLE|REAL|SERIAL|BIGSERIAL|SMALLSERIAL|DOUBLE PRECISION|MONEY)\b/.test(upper)) {
    return 'numeric';
  }
  return 'text';
}

export function isIntegerColumnType(dataType: string | undefined | null): boolean {
  const upper = String(dataType || '').toUpperCase();
  return /\b(TINYINT|SMALLINT|MEDIUMINT|INT|INTEGER|BIGINT|INT2|INT4|INT8|SERIAL|BIGSERIAL|SMALLSERIAL)\b/.test(upper)
    && !/\b(DECIMAL|NUMERIC|FLOAT|DOUBLE|REAL|MONEY)\b/.test(upper);
}

/**
 * Parses values out of ENUM('a','b','c') or SET('x','y') column definitions.
 * Handles doubled single quotes ('') and backslash-escaped quotes (\').
 */
export function parseEnumSetOptions(dataType: string | undefined | null): string[] {
  const raw = String(dataType || '').trim();
  if (!/^(?:ENUM|SET)\s*\(/i.test(raw)) return [];
  const openIdx = raw.indexOf('(');
  const closeIdx = raw.lastIndexOf(')');
  if (openIdx === -1 || closeIdx <= openIdx) return [];

  const inner = raw.slice(openIdx + 1, closeIdx);
  const options: string[] = [];
  let i = 0;

  while (i < inner.length) {
    while (i < inner.length && /[\s,]/.test(inner[i]!)) i++;
    if (i >= inner.length) break;

    if (inner[i] === "'") {
      i++;
      let value = '';
      while (i < inner.length) {
        const ch = inner[i]!;
        if (ch === '\\' && i + 1 < inner.length) {
          value += inner[i + 1];
          i += 2;
        } else if (ch === "'") {
          if (inner[i + 1] === "'") {
            value += "'";
            i += 2;
          } else {
            i++;
            break;
          }
        } else {
          value += ch;
          i++;
        }
      }
      options.push(value);
    } else {
      const start = i;
      while (i < inner.length && inner[i] !== ',') i++;
      const token = inner.slice(start, i).trim();
      if (token) options.push(token);
    }
  }

  return options;
}

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

export function formatCurrentTimestampForKind(
  kind: 'date' | 'datetime' | 'time',
  now: Date = new Date()
): string {
  const datePart = `${now.getFullYear()}-${pad2(now.getMonth() + 1)}-${pad2(now.getDate())}`;
  const timePart = `${pad2(now.getHours())}:${pad2(now.getMinutes())}:${pad2(now.getSeconds())}`;
  if (kind === 'date') return datePart;
  if (kind === 'time') return timePart;
  return `${datePart} ${timePart}`;
}

export function toHtmlInputValue(value: unknown, kind: ColumnInputKind): string {
  if (value === null || value === undefined) return '';
  if (typeof value === 'object') {
    try {
      return JSON.stringify(value);
    } catch {
      return String(value);
    }
  }
  const str = String(value);
  if (kind === 'date') {
    const m = str.match(/^(\d{4}-\d{2}-\d{2})/);
    return m ? m[1]! : '';
  }
  if (kind === 'datetime') {
    const m = str.match(/^(\d{4}-\d{2}-\d{2})[ T](\d{2}:\d{2})(?::(\d{2}))?/);
    if (!m) return '';
    return m[3] ? `${m[1]}T${m[2]}:${m[3]}` : `${m[1]}T${m[2]}`;
  }
  if (kind === 'time') {
    const m = str.match(/^(\d{2}:\d{2})(?::(\d{2}))?/);
    if (!m) return '';
    return m[2] ? `${m[1]}:${m[2]}` : m[1]!;
  }
  if (kind === 'boolean') {
    const lower = str.trim().toLowerCase();
    if (value === true || lower === 'true' || lower === '1') return '1';
    if (value === false || lower === 'false' || lower === '0') return '0';
    return '';
  }
  return str;
}

export function fromHtmlInputValue(value: string, kind: ColumnInputKind): string {
  if (kind === 'datetime') {
    const m = value.match(/^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2})(?::(\d{2}))?$/);
    if (m) return `${m[1]} ${m[2]}:${m[3] || '00'}`;
    return value.replace('T', ' ');
  }
  if (kind === 'time') {
    if (/^\d{2}:\d{2}$/.test(value)) return `${value}:00`;
    return value;
  }
  return value;
}

export function cellValuesEqual(a: any, b: any): boolean {
  if (a === b) return true;
  const aNull = a === null || a === undefined;
  const bNull = b === null || b === undefined;
  if (aNull && bNull) return true;
  if (aNull || bNull) return false;
  if (typeof a === 'object' || typeof b === 'object') {
    try {
      return JSON.stringify(a) === JSON.stringify(b);
    } catch {
      return String(a) === String(b);
    }
  }
  return String(a) === String(b);
}

/**
 * Parses an edited cell string respecting explicit NULL vs empty string ('').
 * - String-like columns keep '' as empty string unless forceNull is true.
 * - Numeric, boolean, date, datetime, time columns coerce '' to null.
 */
export function parseCellValuePreservingEmpty(
  rawVal: string,
  colMeta?: GridColumnMetaLike | null,
  options?: { forceNull?: boolean; emptyAsNull?: boolean }
): any {
  if (options?.forceNull) return null;

  const kind = detectColumnInputKind(colMeta?.data_type);
  const nonStringEmptyToNull =
    kind === 'numeric' || kind === 'boolean' || kind === 'date' || kind === 'datetime' || kind === 'time';

  if (rawVal === '') {
    if (options?.emptyAsNull || nonStringEmptyToNull) return null;
    return '';
  }

  if (rawVal.trim() === '' && (options?.emptyAsNull || nonStringEmptyToNull)) {
    return null;
  }

  if (kind === 'numeric' && isStrictNumericLiteral(rawVal)) {
    return Number(rawVal.trim());
  }

  if (kind === 'boolean') {
    const lower = rawVal.trim().toLowerCase();
    if (lower === 'true' || lower === '1') return true;
    if (lower === 'false' || lower === '0') return false;
  }

  if (kind === 'datetime' && /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2})?$/.test(rawVal.trim())) {
    return fromHtmlInputValue(rawVal.trim(), 'datetime');
  }

  return rawVal;
}

function isValidCalendarDate(year: number, month: number, day: number): boolean {
  if (month < 1 || month > 12 || day < 1 || day > 31) return false;
  const d = new Date(Date.UTC(year, month - 1, day));
  return d.getUTCFullYear() === year && d.getUTCMonth() === month - 1 && d.getUTCDate() === day;
}

/**
 * Returns an Indonesian validation error message if the value is clearly incompatible
 * with the column schema, or null when valid / indeterminate.
 */
export function validateCellValueForColumn(
  value: unknown,
  colMeta?: GridColumnMetaLike | null,
  options?: { isInsert?: boolean }
): string | null {
  if (!colMeta) return null;

  const isNull = value === null || value === undefined;
  if (isNull) {
    if (colMeta.is_nullable === false) {
      if (options?.isInsert && (colMeta.is_primary_key || (colMeta.default_value !== null && colMeta.default_value !== undefined && String(colMeta.default_value).trim() !== ''))) {
        return null;
      }
      return `Kolom "${colMeta.name || ''}" bersifat NOT NULL (tidak boleh bernilai NULL).`;
    }
    return null;
  }

  const kind = detectColumnInputKind(colMeta.data_type);
  const str = typeof value === 'object' ? JSON.stringify(value) : String(value);

  if (kind === 'numeric') {
    if (typeof value === 'number') {
      if (!Number.isFinite(value)) return 'Nilai angka tidak valid.';
      if (isIntegerColumnType(colMeta.data_type) && !Number.isInteger(value)) {
        return 'Kolom bertipe bilangan bulat (INT), tidak boleh desimal.';
      }
      return null;
    }
    if (!isStrictNumericLiteral(str)) {
      return 'Harus berupa angka yang valid.';
    }
    if (isIntegerColumnType(colMeta.data_type) && str.trim().includes('.')) {
      return 'Kolom bertipe bilangan bulat (INT), tidak boleh desimal.';
    }
    return null;
  }

  if (kind === 'boolean') {
    if (typeof value === 'boolean') return null;
    const lower = str.trim().toLowerCase();
    if (['true', 'false', '1', '0'].includes(lower)) return null;
    return 'Nilai boolean harus TRUE, FALSE, 1, atau 0.';
  }

  if (kind === 'json') {
    if (typeof value === 'object') return null;
    try {
      JSON.parse(str);
      return null;
    } catch {
      return 'Format JSON tidak valid.';
    }
  }

  if (kind === 'enum') {
    const opts = parseEnumSetOptions(colMeta.data_type);
    if (opts.length > 0 && !opts.includes(str)) {
      return `Harus salah satu dari: ${opts.join(', ')}.`;
    }
    return null;
  }

  if (kind === 'set') {
    const opts = parseEnumSetOptions(colMeta.data_type);
    if (opts.length > 0 && str !== '') {
      const parts = str.split(',');
      const invalid = parts.filter(p => !opts.includes(p));
      if (invalid.length > 0) {
        return `Opsi SET tidak valid: ${invalid.join(', ')}.`;
      }
    }
    return null;
  }

  if (kind === 'date') {
    const m = str.trim().match(/^(\d{4})-(\d{2})-(\d{2})$/);
    if (!m) return 'Format tanggal harus YYYY-MM-DD.';
    if (!isValidCalendarDate(Number(m[1]), Number(m[2]), Number(m[3]))) {
      return `Tanggal "${str}" tidak ada di kalender.`;
    }
    return null;
  }

  if (kind === 'datetime') {
    const m = str.trim().match(/^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2})(?::(\d{2})(?:\.\d{1,6})?)?(?:Z|[+-]\d{2}:?\d{2})?$/);
    if (!m) return 'Format datetime harus YYYY-MM-DD HH:mm:ss.';
    if (!isValidCalendarDate(Number(m[1]), Number(m[2]), Number(m[3]))) {
      return `Tanggal "${m[1]}-${m[2]}-${m[3]}" tidak ada di kalender.`;
    }
    const hh = Number(m[4]);
    const mm = Number(m[5]);
    const ss = m[6] !== undefined ? Number(m[6]) : 0;
    if (hh > 23 || mm > 59 || ss > 59) return 'Jam/menit/detik tidak valid.';
    return null;
  }

  if (kind === 'time') {
    const m = str.trim().match(/^(\d{2}):(\d{2})(?::(\d{2})(?:\.\d{1,6})?)?$/);
    if (!m) return 'Format waktu harus HH:mm:ss.';
    if (Number(m[2]) > 59 || (m[3] !== undefined && Number(m[3]) > 59)) {
      return 'Menit/detik tidak valid.';
    }
    return null;
  }

  return null;
}

export function prettyFormatJson(raw: string): { ok: true; value: string } | { ok: false; error: string } {
  const trimmed = raw.trim();
  if (!trimmed) return { ok: false, error: 'Teks JSON kosong.' };
  try {
    const parsed = JSON.parse(trimmed);
    return { ok: true, value: JSON.stringify(parsed, null, 2) };
  } catch (err: any) {
    return { ok: false, error: err?.message || 'JSON tidak valid.' };
  }
}

/**
 * Parses clipboard text (single value or TSV matrix from Excel / Google Sheets).
 * Supports RFC-4180 quoted fields containing tabs or newlines.
 */
export function parseClipboardGridText(raw: string): string[][] {
  if (!raw) return [];
  const normalized = raw.replace(/\r\n/g, '\n').replace(/\r/g, '\n');

  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let inQuotes = false;

  for (let i = 0; i < normalized.length; i++) {
    const ch = normalized[i]!;
    if (inQuotes) {
      if (ch === '"') {
        if (normalized[i + 1] === '"') {
          field += '"';
          i++;
        } else {
          inQuotes = false;
        }
      } else {
        field += ch;
      }
      continue;
    }

    if (ch === '"' && field.length === 0) {
      inQuotes = true;
    } else if (ch === '\t') {
      row.push(field);
      field = '';
    } else if (ch === '\n') {
      row.push(field);
      rows.push(row);
      row = [];
      field = '';
    } else {
      field += ch;
    }
  }

  if (field.length > 0 || row.length > 0) {
    row.push(field);
    rows.push(row);
  }

  // Strip a single trailing empty row emitted by Excel/Sheets on copy
  if (rows.length > 1) {
    const last = rows[rows.length - 1]!;
    if (last.length === 1 && last[0] === '') {
      rows.pop();
    }
  }

  return rows;
}

export interface BuildCommitSqlInput {
  engine: string | undefined | null;
  tableName: string;
  columns: GridColumnMetaLike[];
  resultColumns: string[];
  edits: GridPendingEditLike[];
  draftRows: GridPendingNewRowLike[];
  buildPkWhereClause: (rowSnapshot: any[]) => { ok: true; whereClause: string } | { ok: false; reason: string };
  wrapInTransaction?: boolean;
}

export interface BuildCommitSqlResult {
  updateStatements: string[];
  insertStatements: string[];
  allStatements: string[];
  sqlText: string;
  validationErrors: string[];
  blockedError?: string;
}

export function buildPendingCommitStatements(input: BuildCommitSqlInput): BuildCommitSqlResult {
  const {
    engine,
    tableName,
    columns,
    resultColumns,
    edits,
    draftRows,
    buildPkWhereClause,
    wrapInTransaction = false,
  } = input;

  const engineNorm = normalizeEngine(engine);
  const tableIdent = quoteIdent(engineNorm, tableName);
  const colMetaMap = new Map<string, GridColumnMetaLike>();
  const defaultExprsByCol = new Map<string, string>();
  for (const col of columns) {
    if (col.name) {
      colMetaMap.set(col.name, col);
      if (col.default_value !== null && col.default_value !== undefined) {
        defaultExprsByCol.set(col.name, String(col.default_value).trim());
      }
    }
  }

  const updateStatements: string[] = [];
  const insertStatements: string[] = [];
  const validationErrors: string[] = [];

  const editsByRow = new Map<number, GridPendingEditLike[]>();
  for (const edit of edits) {
    const err = validateCellValueForColumn(edit.newVal, colMetaMap.get(edit.colName), { isInsert: false });
    if (err) {
      validationErrors.push(`Baris #${edit.rIdx + 1}, kolom "${edit.colName}": ${err}`);
    }
    const list = editsByRow.get(edit.rIdx) ?? [];
    list.push(edit);
    editsByRow.set(edit.rIdx, list);
  }

  for (const rowEdits of editsByRow.values()) {
    const rowSnap = rowEdits[0]?.rowSnapshot;
    if (!rowSnap) continue;
    const pkResult = buildPkWhereClause(rowSnap);
    if (!pkResult.ok) {
      return {
        updateStatements: [],
        insertStatements: [],
        allStatements: [],
        sqlText: '',
        validationErrors,
        blockedError: pkResult.reason,
      };
    }
    const setClauses = rowEdits.map(e => `${quoteIdent(engineNorm, e.colName)} = ${sqlLiteral(engineNorm, e.newVal)}`);
    updateStatements.push(`UPDATE ${tableIdent} SET ${setClauses.join(', ')} WHERE ${pkResult.whereClause};`);
  }

  draftRows.forEach((draftRow, draftIdx) => {
    const cols: string[] = [];
    const vals: string[] = [];

    for (const colName of resultColumns) {
      const hasProp = Object.prototype.hasOwnProperty.call(draftRow.values, colName);
      if (!hasProp) continue;
      const rawVal = draftRow.values[colName];
      if (rawVal === undefined) continue;

      if (rawVal === null) {
        const colMeta = colMetaMap.get(colName);
        if (colMeta && colMeta.is_nullable === false) {
          const err = validateCellValueForColumn(null, colMeta, { isInsert: true });
          if (err) validationErrors.push(`Baris draft #${draftIdx + 1}, kolom "${colName}": ${err}`);
          continue;
        }
        cols.push(quoteIdent(engineNorm, colName));
        vals.push('NULL');
        continue;
      }

      const valStr = typeof rawVal === 'string' ? rawVal : String(rawVal);
      if (valStr.trim() === '') continue;

      const colDefault = defaultExprsByCol.get(colName);
      if (colDefault !== undefined && valStr.trim() === colDefault) {
        continue;
      }

      const upperVal = valStr.trim().toUpperCase();
      if (upperVal === 'NULL') {
        cols.push(quoteIdent(engineNorm, colName));
        vals.push('NULL');
      } else if (SAFE_SQL_DEFAULT_KEYWORDS.has(upperVal)) {
        cols.push(quoteIdent(engineNorm, colName));
        vals.push(upperVal);
      } else {
        const colMeta = colMetaMap.get(colName);
        const parsed = parseCellValuePreservingEmpty(valStr, colMeta);
        const err = validateCellValueForColumn(parsed, colMeta, { isInsert: true });
        if (err) {
          validationErrors.push(`Baris draft #${draftIdx + 1}, kolom "${colName}": ${err}`);
        }
        cols.push(quoteIdent(engineNorm, colName));
        vals.push(sqlLiteral(engineNorm, parsed));
      }
    }

    if (cols.length > 0) {
      insertStatements.push(`INSERT INTO ${tableIdent} (${cols.join(', ')}) VALUES (${vals.join(', ')});`);
    }
  });

  const body = [...updateStatements, ...insertStatements];
  const allStatements =
    wrapInTransaction && body.length > 1
      ? ['BEGIN;', ...body, 'COMMIT;']
      : body;

  return {
    updateStatements,
    insertStatements,
    allStatements,
    sqlText: allStatements.join('\n'),
    validationErrors,
  };
}
