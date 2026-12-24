import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  buildPendingCommitStatements,
  cellValuesEqual,
  detectColumnInputKind,
  formatCurrentTimestampForKind,
  fromHtmlInputValue,
  isIntegerColumnType,
  parseCellValuePreservingEmpty,
  parseClipboardGridText,
  parseEnumSetOptions,
  prettyFormatJson,
  toHtmlInputValue,
  validateCellValueForColumn,
} from '../app/utils/dbmsGridEdit.ts';

test('detectColumnInputKind classifies SQL types accurately', () => {
  assert.equal(detectColumnInputKind('TINYINT(1)'), 'boolean');
  assert.equal(detectColumnInputKind('tinyint(1) unsigned'), 'boolean');
  assert.equal(detectColumnInputKind('BOOLEAN'), 'boolean');
  assert.equal(detectColumnInputKind('TINYINT(4)'), 'numeric');
  assert.equal(detectColumnInputKind('BIGINT'), 'numeric');
  assert.equal(detectColumnInputKind('DECIMAL(12,2)'), 'numeric');
  assert.equal(detectColumnInputKind('INT4'), 'numeric');
  assert.equal(detectColumnInputKind("enum('pending','paid','failed')"), 'enum');
  assert.equal(detectColumnInputKind("SET('read','write')"), 'set');
  assert.equal(detectColumnInputKind('JSON'), 'json');
  assert.equal(detectColumnInputKind('JSONB'), 'json');
  assert.equal(detectColumnInputKind('date'), 'date');
  assert.equal(detectColumnInputKind('datetime'), 'datetime');
  assert.equal(detectColumnInputKind('TIMESTAMPTZ'), 'datetime');
  assert.equal(detectColumnInputKind('time'), 'time');
  assert.equal(detectColumnInputKind('VARCHAR(255)'), 'text');
  assert.equal(detectColumnInputKind('TEXT'), 'text');
  assert.equal(detectColumnInputKind(null), 'text');
});

test('isIntegerColumnType distinguishes integers from decimals', () => {
  assert.equal(isIntegerColumnType('INT'), true);
  assert.equal(isIntegerColumnType('bigint unsigned'), true);
  assert.equal(isIntegerColumnType('INTEGER'), true);
  assert.equal(isIntegerColumnType('DECIMAL(10,2)'), false);
  assert.equal(isIntegerColumnType('FLOAT'), false);
  assert.equal(isIntegerColumnType('DOUBLE'), false);
});

test('parseEnumSetOptions handles normal and escaped quotes', () => {
  assert.deepEqual(parseEnumSetOptions("ENUM('active','inactive','pending')"), [
    'active',
    'inactive',
    'pending',
  ]);
  assert.deepEqual(parseEnumSetOptions("enum('it''s', 'a\\'b', 'plain')"), [
    "it's",
    "a'b",
    'plain',
  ]);
  assert.deepEqual(parseEnumSetOptions('VARCHAR(100)'), []);
});

test('date/datetime/time HTML conversion and current timestamp formatting', () => {
  const fixed = new Date(2026, 11, 24, 9, 5, 7);
  assert.equal(formatCurrentTimestampForKind('date', fixed), '2026-12-24');
  assert.equal(formatCurrentTimestampForKind('datetime', fixed), '2026-12-24 09:05:07');
  assert.equal(formatCurrentTimestampForKind('time', fixed), '09:05:07');

  assert.equal(toHtmlInputValue('2026-12-24 09:05:07', 'datetime'), '2026-12-24T09:05:07');
  assert.equal(toHtmlInputValue('2026-12-24', 'date'), '2026-12-24');
  assert.equal(toHtmlInputValue('09:05:07', 'time'), '09:05:07');
  assert.equal(toHtmlInputValue(true, 'boolean'), '1');
  assert.equal(toHtmlInputValue(false, 'boolean'), '0');
  assert.equal(toHtmlInputValue(null, 'boolean'), '');

  assert.equal(fromHtmlInputValue('2026-12-24T09:05', 'datetime'), '2026-12-24 09:05:00');
  assert.equal(fromHtmlInputValue('2026-12-24T09:05:33', 'datetime'), '2026-12-24 09:05:33');
  assert.equal(fromHtmlInputValue('09:05', 'time'), '09:05:00');
});

test('parseCellValuePreservingEmpty distinguishes empty string from NULL', () => {
  assert.equal(parseCellValuePreservingEmpty('', { data_type: 'VARCHAR(100)' }), '');
  assert.equal(parseCellValuePreservingEmpty('', { data_type: 'TEXT' }), '');
  assert.equal(parseCellValuePreservingEmpty('NULL', { data_type: 'VARCHAR(100)' }), 'NULL');
  assert.equal(parseCellValuePreservingEmpty('', { data_type: 'VARCHAR(100)' }, { forceNull: true }), null);

  assert.equal(parseCellValuePreservingEmpty('', { data_type: 'INT' }), null);
  assert.equal(parseCellValuePreservingEmpty('42', { data_type: 'INT' }), 42);
  assert.equal(parseCellValuePreservingEmpty('08123456', { data_type: 'VARCHAR(20)' }), '08123456');
  assert.equal(parseCellValuePreservingEmpty('1', { data_type: 'TINYINT(1)' }), true);
  assert.equal(parseCellValuePreservingEmpty('0', { data_type: 'TINYINT(1)' }), false);
  assert.equal(parseCellValuePreservingEmpty('', { data_type: 'DATE' }), null);
  assert.equal(parseCellValuePreservingEmpty('2026-12-24T10:11', { data_type: 'DATETIME' }), '2026-12-24 10:11:00');
});

test('cellValuesEqual keeps NULL and empty string distinct', () => {
  assert.equal(cellValuesEqual(null, null), true);
  assert.equal(cellValuesEqual(null, ''), false);
  assert.equal(cellValuesEqual('', ''), true);
  assert.equal(cellValuesEqual({ a: 1 }, { a: 1 }), true);
  assert.equal(cellValuesEqual(10, '10'), true);
});

test('validateCellValueForColumn catches NOT NULL, type, date, enum, and JSON errors', () => {
  assert.match(
    validateCellValueForColumn(null, { name: 'email', data_type: 'VARCHAR(100)', is_nullable: false }) || '',
    /NOT NULL/
  );
  assert.equal(
    validateCellValueForColumn(null, { name: 'id', data_type: 'INT', is_nullable: false, is_primary_key: true }, { isInsert: true }),
    null
  );
  assert.match(
    validateCellValueForColumn(null, { name: 'id', data_type: 'INT', is_nullable: false, is_primary_key: true }, { isInsert: false }) || '',
    /NOT NULL/
  );

  assert.match(validateCellValueForColumn('abc', { name: 'age', data_type: 'INT', is_nullable: true }) || '', /angka/);
  assert.match(validateCellValueForColumn(3.14, { name: 'age', data_type: 'INT', is_nullable: true }) || '', /bilangan bulat/);
  assert.equal(validateCellValueForColumn(3.14, { name: 'price', data_type: 'DECIMAL(10,2)', is_nullable: true }), null);

  assert.match(validateCellValueForColumn('2012-02-30', { name: 'dob', data_type: 'DATE', is_nullable: true }) || '', /kalender/);
  assert.equal(validateCellValueForColumn('2012-02-29', { name: 'dob', data_type: 'DATE', is_nullable: true }), null);

  assert.match(validateCellValueForColumn('{bad', { name: 'meta', data_type: 'JSON', is_nullable: true }) || '', /JSON/);
  assert.equal(validateCellValueForColumn('{"ok":true}', { name: 'meta', data_type: 'JSON', is_nullable: true }), null);

  assert.match(validateCellValueForColumn('unknown', { name: 'status', data_type: "ENUM('a','b')", is_nullable: true }) || '', /a, b/);
  assert.equal(validateCellValueForColumn('a', { name: 'status', data_type: "ENUM('a','b')", is_nullable: true }), null);
});

test('prettyFormatJson formats valid JSON and reports invalid JSON', () => {
  const ok = prettyFormatJson('{"a":1,"b":[2,3]}');
  assert.equal(ok.ok, true);
  if (ok.ok) assert.equal(ok.value, '{\n  "a": 1,\n  "b": [\n    2,\n    3\n  ]\n}');

  const bad = prettyFormatJson('{broken');
  assert.equal(bad.ok, false);
});

test('parseClipboardGridText handles single values, TSV matrix, CRLF, and quoted multiline fields', () => {
  assert.deepEqual(parseClipboardGridText('hello'), [['hello']]);
  assert.deepEqual(parseClipboardGridText('a\tb\r\nc\td\r\n'), [['a', 'b'], ['c', 'd']]);
  assert.deepEqual(parseClipboardGridText('"line1\nline2"\t"a""b"\nnext\tval'), [
    ['line1\nline2', 'a"b'],
    ['next', 'val'],
  ]);
  assert.deepEqual(parseClipboardGridText(''), []);
});

test('buildPendingCommitStatements builds atomic SQL preview and reports validation errors', () => {
  const plan = buildPendingCommitStatements({
    engine: 'mysql',
    tableName: 'users',
    columns: [
      { name: 'id', data_type: 'INT', is_nullable: false, is_primary_key: true },
      { name: 'name', data_type: 'VARCHAR(100)', is_nullable: false },
      { name: 'age', data_type: 'INT', is_nullable: true },
    ],
    resultColumns: ['id', 'name', 'age'],
    edits: [
      { rIdx: 0, cIdx: 1, colName: 'name', oldVal: 'Alice', newVal: '', rowSnapshot: [1, 'Alice', 20] },
      { rIdx: 0, cIdx: 2, colName: 'age', oldVal: 20, newVal: 'oops', rowSnapshot: [1, 'Alice', 20] },
    ],
    draftRows: [
      { tempId: 'd1', values: { name: 'Bob', age: '30' } },
    ],
    buildPkWhereClause: (snap) => ({ ok: true, whereClause: `\`id\` = ${snap[0]}` }),
    wrapInTransaction: true,
  });

  assert.equal(plan.updateStatements.length, 1);
  assert.equal(plan.insertStatements.length, 1);
  assert.equal(plan.allStatements[0], 'BEGIN;');
  assert.equal(plan.allStatements[plan.allStatements.length - 1], 'COMMIT;');
  assert.match(plan.updateStatements[0]!, /SET `name` = '', `age` = 'oops' WHERE `id` = 1;/);
  assert.match(plan.insertStatements[0]!, /INSERT INTO `users` \(`name`, `age`\) VALUES \('Bob', 30\);/);
  assert.equal(plan.validationErrors.length, 1);
  assert.match(plan.validationErrors[0]!, /age/);
});
