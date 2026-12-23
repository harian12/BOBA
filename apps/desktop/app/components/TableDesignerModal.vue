<template>
  <div v-if="isOpen" class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 select-none animate-in fade-in duration-150">
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-3xl w-full p-6 shadow-2xl space-y-4 max-h-[90vh] overflow-y-auto font-sans">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-boba-800 pb-3">
        <div class="flex items-center space-x-2.5">
          <div class="w-8 h-8 rounded-lg bg-indigo-500/10 border border-indigo-500/30 flex items-center justify-center text-indigo-400">
            <Icon icon="lucide:table-properties" class="w-4 h-4" />
          </div>
          <div>
            <h3 class="text-base font-bold text-slate-100">
              {{ tableToEdit ? `Modifikasi Struktur Tabel: ${tableToEdit.name}` : 'Desain Tabel Baru (GUI)' }}
            </h3>
            <p class="text-[11px] text-slate-400">Atur kolom, tipe data, primary key, dan constraint secara visual</p>
          </div>
        </div>
        <button
          @click="$emit('close')"
          class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition text-sm"
        >
          ✕
        </button>
      </div>

      <!-- Table Name Input (if new) -->
      <div class="space-y-1" v-if="!tableToEdit">
        <label class="block text-xs font-semibold text-slate-300">Nama Tabel Baru *</label>
        <input
          v-model="tableName"
          type="text"
          placeholder="Contoh: users, orders, product_items"
          class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 font-mono focus:outline-none"
        />
      </div>

      <!-- Columns Designer Table -->
      <div class="space-y-2">
        <div class="flex items-center justify-between">
          <span class="text-xs font-semibold uppercase tracking-wider text-slate-400">Daftar Kolom ({{ columns.length }})</span>
          <button
            type="button"
            @click="addColumn"
            class="px-2.5 py-1 bg-indigo-900/60 hover:bg-indigo-700 text-indigo-200 rounded text-xs font-medium border border-indigo-700/50 transition flex items-center space-x-1.5"
          >
            <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            <span>Tambah Kolom</span>
          </button>
        </div>

        <div class="border border-boba-800 rounded-xl overflow-hidden bg-boba-950 text-xs font-mono">
          <table class="w-full text-left border-collapse">
            <thead class="bg-[#141a29] border-b border-boba-800 text-slate-300">
              <tr>
                <th class="px-2 py-2 border-r border-boba-800 w-8 text-center" title="Urutan / Drag Handle">#</th>
                <th class="px-3 py-2 border-r border-boba-800">Nama Kolom</th>
                <th class="px-3 py-2 border-r border-boba-800">Tipe Data</th>
                <th class="px-3 py-2 border-r border-boba-800 text-center w-16">PK</th>
                <th class="px-3 py-2 border-r border-boba-800 text-center w-20">Nullable</th>
                <th class="px-3 py-2 border-r border-boba-800">Default Value</th>
                <th class="px-2 py-2 text-center w-12">Hapus</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-boba-850">
              <tr
                v-for="(col, idx) in columns"
                :key="col._uid"
                draggable="true"
                @dragstart="onColDragStart(idx, $event)"
                @dragover.prevent="onColDragOver(idx)"
                @drop="onColDrop(idx)"
                @dragend="onColDragEnd"
                :class="[
                  'hover:bg-boba-800/40 transition-colors',
                  draggedColIdx === idx ? 'opacity-40 bg-indigo-950/60' : '',
                  dragOverColIdx === idx && draggedColIdx !== idx ? 'border-t-2 border-indigo-400 bg-indigo-950/30' : ''
                ]"
              >
                <td class="p-1 border-r border-boba-850 text-center cursor-grab active:cursor-grabbing text-slate-500 hover:text-indigo-300 select-none">
                  <div class="flex items-center justify-center space-x-1">
                    <Icon icon="lucide:grip-vertical" class="w-3.5 h-3.5" />
                    <span class="text-[10px]">{{ idx + 1 }}</span>
                  </div>
                </td>
                <td class="p-1 border-r border-boba-850">
                  <input
                    v-model="col.name"
                    placeholder="nama_kolom"
                    class="w-full bg-boba-900 border border-boba-700 rounded px-2 py-1 text-xs text-sky-300 focus:outline-none"
                  />
                </td>
                <td class="p-1 border-r border-boba-850">
                  <div class="flex items-center space-x-1">
                    <select
                      :value="col.data_type"
                      @change="handleColumnDataTypeSelect(col, ($event.target as HTMLSelectElement).value)"
                      class="w-1/2 bg-boba-900 border border-boba-700 rounded px-1.5 py-1 text-xs text-amber-300 focus:outline-none font-mono"
                    >
                      <optgroup v-for="grp in engineDataTypes" :key="grp.category" :label="grp.category">
                        <option v-for="t in grp.options" :key="t" :value="t">{{ t }}</option>
                      </optgroup>
                    </select>

                    <input
                      v-model="col.data_type"
                      placeholder="Tipe data custom..."
                      class="w-1/2 bg-boba-900 border border-boba-700 rounded px-2 py-1 text-xs text-amber-200 focus:outline-none font-mono"
                    />

                    <!-- Tombol Builder jika tipe ENUM / SET -->
                    <button
                      v-if="isEnumOrSet(col.data_type)"
                      type="button"
                      @click="openEnumBuilder(col)"
                      class="p-1 bg-emerald-950/80 hover:bg-emerald-800 border border-emerald-600/70 text-emerald-300 rounded transition shrink-0"
                      title="Buka Builder Opsi ENUM / SET"
                    >
                      <Icon icon="lucide:list-plus" class="w-3.5 h-3.5" />
                    </button>
                  </div>
                </td>
                <td class="p-1 text-center border-r border-boba-850">
                  <input
                    v-model="col.is_primary_key"
                    type="checkbox"
                    class="rounded border-boba-700 bg-boba-900 text-amber-500 focus:ring-0 cursor-pointer"
                  />
                </td>
                <td class="p-1 text-center border-r border-boba-850">
                  <input
                    v-model="col.is_nullable"
                    type="checkbox"
                    class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0 cursor-pointer"
                  />
                </td>
                <td class="p-1 border-r border-boba-850">
                  <input
                    v-model="col.default_value"
                    placeholder="NULL / CURRENT_TIMESTAMP"
                    class="w-full bg-boba-900 border border-boba-700 rounded px-2 py-1 text-xs text-slate-300 focus:outline-none"
                  />
                </td>
                <td class="p-1 text-center">
                  <button
                    v-if="columns.length > 1"
                    @click="removeColumn(idx)"
                    class="p-1 hover:bg-rose-950 text-slate-500 hover:text-rose-400 rounded transition"
                  >
                    ✕
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

        <!-- DDL Preview -->
        <div class="space-y-1">
          <div class="text-[11px] font-semibold text-slate-400 uppercase">
            Preview {{ tableToEdit ? 'ALTER TABLE' : 'DDL' }} Script ({{ engine || 'unknown engine' }}):
          </div>
          <pre class="bg-black/60 border border-boba-800 rounded-lg p-3 text-xs font-mono text-emerald-300 max-h-32 overflow-auto whitespace-pre-wrap">{{ generatedDdl }}</pre>
          <div v-if="unsupportedChanges.length > 0" class="text-[11px] text-amber-300 space-y-0.5">
            <div v-for="(issue, i) in unsupportedChanges" :key="i">⚠ {{ issue }}</div>
          </div>
        </div>

        <!-- ENUM / SET Option Builder Popup Modal -->
        <div
          v-if="enumBuilderCol"
          class="p-3 bg-boba-950 border border-emerald-700/60 rounded-xl space-y-2.5 shadow-lg animate-in fade-in duration-150"
        >
          <div class="flex items-center justify-between border-b border-boba-800 pb-2">
            <div class="flex items-center space-x-1.5 text-emerald-400 text-xs font-semibold">
              <Icon icon="lucide:list-plus" class="w-4 h-4" />
              <span>Opsi ENUM / SET untuk kolom: <strong class="text-white font-mono">{{ enumBuilderCol.name || 'Kolom' }}</strong></span>
            </div>
            <div class="flex items-center space-x-2">
              <button
                type="button"
                @click="addEnumOption"
                class="px-2 py-0.5 bg-emerald-700 hover:bg-emerald-600 text-white rounded text-[10px] font-medium transition flex items-center space-x-1"
              >
                <Icon icon="lucide:plus" class="w-3 h-3" />
                <span>Tambah Opsi</span>
              </button>
              <button
                type="button"
                @click="closeEnumBuilder"
                class="text-slate-400 hover:text-white p-1 rounded hover:bg-boba-800 text-xs"
              >
                ✕
              </button>
            </div>
          </div>

          <div class="grid grid-cols-2 gap-2 max-h-36 overflow-y-auto pr-1">
            <div v-for="(_, optIdx) in enumBuilderOptions" :key="optIdx" class="flex items-center space-x-1.5">
              <span class="text-[10px] text-slate-500 font-mono w-4 text-right">{{ optIdx + 1 }}.</span>
              <input
                v-model="enumBuilderOptions[optIdx]"
                @input="syncEnumBuilder"
                type="text"
                placeholder="Nilai opsi (misal: active)"
                class="flex-1 bg-boba-900 border border-boba-700 focus:border-emerald-500 rounded px-2 py-1 text-xs text-slate-100 font-mono focus:outline-none transition"
              />
              <button
                type="button"
                @click="setTableDesignerDefaultEnumValue(enumBuilderOptions[optIdx] || '')"
                :disabled="!(enumBuilderOptions[optIdx] && enumBuilderOptions[optIdx]?.trim())"
                :class="(enumBuilderCol?.default_value === enumBuilderOptions[optIdx] || enumBuilderCol?.default_value === `'${enumBuilderOptions[optIdx]}'`) && enumBuilderOptions[optIdx]?.trim() ? 'bg-emerald-600 text-white border-emerald-500' : 'bg-boba-900 text-slate-400 hover:text-emerald-300 border-boba-700 hover:border-emerald-600/60'"
                class="px-2 py-0.5 border rounded text-[10px] font-sans transition shrink-0 flex items-center space-x-1 disabled:opacity-30 disabled:pointer-events-none"
                title="Jadikan nilai ini sebagai Default Value"
              >
                <Icon icon="lucide:check-circle-2" class="w-3 h-3" />
                <span>{{ (enumBuilderCol?.default_value === enumBuilderOptions[optIdx] || enumBuilderCol?.default_value === `'${enumBuilderOptions[optIdx]}'`) && enumBuilderOptions[optIdx]?.trim() ? 'Default' : 'Set Default' }}</span>
              </button>
              <button
                type="button"
                @click="removeEnumOption(optIdx)"
                :disabled="enumBuilderOptions.length <= 1"
                class="p-1 text-slate-500 hover:text-red-400 disabled:opacity-30 disabled:hover:text-slate-500 transition rounded"
                title="Hapus opsi"
              >
                <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>

      <!-- Actions -->
      <div class="border-t border-boba-800 pt-3 flex items-center justify-end space-x-2">
        <button
          type="button"
          @click="$emit('close')"
          class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded-lg text-xs transition"
        >
          Batal
        </button>
        <button
          type="button"
          @click="handleExecuteDdl"
          :disabled="executing || (!tableToEdit && !tableName.trim())"
          class="px-4 py-1.5 bg-indigo-600 hover:bg-indigo-500 disabled:opacity-50 text-white rounded-lg text-xs font-semibold shadow-md transition flex items-center space-x-1.5"
        >
          <span v-if="executing" class="w-3 h-3 border border-white border-t-transparent rounded-full animate-spin"></span>
          <span>{{ executing ? 'Mengeksekusi...' : (tableToEdit ? 'Eksekusi Perubahan' : 'Buat Tabel (CREATE)') }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { useDialogStore } from '../stores/dialogStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import { quoteIdent, normalizeEngine, sqlLiteral, normalizeSqlDataType } from '../utils/dbmsSql.js';
import type { DbConnectionConfig, DbTableMeta, DbColumnMeta } from '../types/index.js';

interface DesignerColumn extends DbColumnMeta {
  _uid: string;
  _origName?: string;
}

let designerUidSeq = 1;
function nextDesignerUid(): string {
  return `col_uid_${designerUidSeq++}`;
}

const props = defineProps<{
  isOpen: boolean;
  dbConfig?: DbConnectionConfig | null;
  activeDb?: string;
  tableToEdit?: DbTableMeta | null;
}>();

const emit = defineEmits(['close', 'saved']);

const dialogStore = useDialogStore();

const tableName = ref('');
const columns = ref<DesignerColumn[]>([]);
const originalColumns = ref<DesignerColumn[]>([]);
const executing = ref(false);

// Drag and drop column reordering
const draggedColIdx = ref<number | null>(null);
const dragOverColIdx = ref<number | null>(null);

function onColDragStart(idx: number, e: DragEvent) {
  draggedColIdx.value = idx;
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', String(idx));
  }
}

function onColDragOver(idx: number) {
  dragOverColIdx.value = idx;
}

function onColDrop(targetIdx: number) {
  if (draggedColIdx.value === null || draggedColIdx.value === targetIdx) return;
  const item = columns.value.splice(draggedColIdx.value, 1)[0];
  if (item) {
    columns.value.splice(targetIdx, 0, item);
  }
  onColDragEnd();
}

function onColDragEnd() {
  draggedColIdx.value = null;
  dragOverColIdx.value = null;
}

const engine = computed(() => normalizeEngine(props.dbConfig?.engine));
const isSqlite = computed(() => engine.value === 'sqlite');

// ENUM / SET Builder State
const enumBuilderCol = ref<DbColumnMeta | null>(null);
const enumBuilderOptions = ref<string[]>(['active', 'inactive']);

function isEnumOrSet(dataType: string): boolean {
  const upper = dataType?.trim().toUpperCase() || '';
  return upper.startsWith('ENUM') || upper.startsWith('SET');
}

function openEnumBuilder(col: DbColumnMeta) {
  enumBuilderCol.value = col;
  const match = col.data_type.match(/\((.*)\)/);
  if (match && match[1]) {
    const items = match[1]
      .split(',')
      .map(s => s.trim().replace(/^['"]|['"]$/g, ''))
      .filter(s => s.length > 0);
    enumBuilderOptions.value = items.length > 0 ? items : [''];
  } else {
    enumBuilderOptions.value = ['active', 'inactive'];
  }
}

function closeEnumBuilder() {
  enumBuilderCol.value = null;
}

function addEnumOption() {
  enumBuilderOptions.value.push('');
}

function setTableDesignerDefaultEnumValue(val: string) {
  if (!enumBuilderCol.value || !val || !val.trim()) return;
  enumBuilderCol.value.default_value = `'${val.trim()}'`;
}

function removeEnumOption(idx: number) {
  if (enumBuilderOptions.value.length > 1) {
    const removed = enumBuilderOptions.value[idx];
    enumBuilderOptions.value.splice(idx, 1);
    if (enumBuilderCol.value && (enumBuilderCol.value.default_value === removed || enumBuilderCol.value.default_value === `'${removed}'`)) {
      enumBuilderCol.value.default_value = null;
    }
    syncEnumBuilder();
  }
}

function syncEnumBuilder() {
  if (!enumBuilderCol.value) return;
  const isSet = enumBuilderCol.value.data_type.trim().toUpperCase().startsWith('SET');
  const tag = isSet ? 'SET' : 'ENUM';
  const formatted = enumBuilderOptions.value
    .map(v => v.trim())
    .filter(v => v.length > 0)
    .map(v => sqlLiteral(engine.value, v))
    .join(', ');
  enumBuilderCol.value.data_type = `${tag}(${formatted || "''"})`;
}

function handleColumnDataTypeSelect(col: DbColumnMeta, val: string) {
  col.data_type = val;
  const upper = val.trim().toUpperCase();
  if (upper.startsWith('ENUM') || upper.startsWith('SET')) {
    openEnumBuilder(col);
  }
}

const engineDataTypes = computed(() => {
  const eng = engine.value;
  if (eng === 'postgres' || eng === 'postgresql') {
    return [
      {
        category: 'Teks & Karakter',
        options: [
          'VARCHAR(255)', 'VARCHAR(100)', 'VARCHAR(50)', 'TEXT', 'CHAR(1)', 'CHAR(36)', 'CITEXT'
        ]
      },
      {
        category: 'Numerik & Angka',
        options: [
          'INTEGER', 'BIGINT', 'SMALLINT', 'SERIAL', 'BIGSERIAL', 'NUMERIC(10,2)', 'DECIMAL(10,2)', 'REAL', 'DOUBLE PRECISION', 'BOOLEAN'
        ]
      },
      {
        category: 'Tanggal & Waktu',
        options: [
          'TIMESTAMP WITH TIME ZONE', 'TIMESTAMP WITHOUT TIME ZONE', 'TIMESTAMPTZ', 'TIMESTAMP', 'DATE', 'TIME', 'INTERVAL'
        ]
      },
      {
        category: 'JSON, UUID & Khusus',
        options: [
          'JSONB', 'JSON', 'UUID', 'BYTEA', 'INET', 'CIDR', 'MACADDR', 'XML'
        ]
      }
    ];
  }

  if (eng === 'sqlite') {
    return [
      {
        category: 'Tipe Data Standar SQLite',
        options: [
          'TEXT', 'INTEGER', 'REAL', 'BLOB', 'NUMERIC', 'BOOLEAN', 'DATETIME', 'VARCHAR(255)'
        ]
      }
    ];
  }

  // MySQL & MariaDB default
  return [
    {
      category: 'Teks & String',
      options: [
        'VARCHAR(255)', 'VARCHAR(100)', 'VARCHAR(50)', 'TEXT', 'MEDIUMTEXT', 'LONGTEXT', 'CHAR(36)', 'CHAR(1)'
      ]
    },
    {
      category: 'ENUM & Pilihan Nilai',
      options: [
        "ENUM('active', 'inactive')",
        "ENUM('pending', 'approved', 'rejected')",
        "ENUM('yes', 'no')",
        "ENUM('draft', 'published', 'archived')",
        "SET('a', 'b', 'c')"
      ]
    },
    {
      category: 'Numerik & Angka',
      options: [
        'INT', 'BIGINT', 'TINYINT', 'SMALLINT', 'DECIMAL(10,2)', 'FLOAT', 'DOUBLE', 'BOOLEAN'
      ]
    },
    {
      category: 'Tanggal & Waktu',
      options: [
        'DATETIME', 'TIMESTAMP', 'DATE', 'TIME', 'YEAR'
      ]
    },
    {
      category: 'Biner, JSON & Khusus',
      options: [
        'JSON', 'UUID', 'BLOB', 'LONGBLOB', 'VARBINARY(255)'
      ]
    }
  ];
});

watch(
  () => props.isOpen,
  (open) => {
    if (open) {
      enumBuilderCol.value = null;
      draggedColIdx.value = null;
      dragOverColIdx.value = null;
      if (props.tableToEdit) {
        tableName.value = props.tableToEdit.name;
        const cloned: DesignerColumn[] = props.tableToEdit.columns.map(c => ({
          ...JSON.parse(JSON.stringify(c)),
          _uid: nextDesignerUid(),
          _origName: c.name,
        }));
        columns.value = cloned;
        originalColumns.value = cloned.map(c => ({ ...c }));
      } else {
        tableName.value = '';
        columns.value = [
          { _uid: nextDesignerUid(), name: 'id', data_type: 'BIGINT', is_nullable: false, is_primary_key: true, default_value: null },
          { _uid: nextDesignerUid(), name: 'created_at', data_type: 'DATETIME', is_nullable: true, is_primary_key: false, default_value: 'CURRENT_TIMESTAMP' },
          { _uid: nextDesignerUid(), name: 'updated_at', data_type: 'DATETIME', is_nullable: true, is_primary_key: false, default_value: 'CURRENT_TIMESTAMP' },
        ];
        originalColumns.value = [];
      }
    }
  }
);

function addColumn() {
  columns.value.push({
    _uid: nextDesignerUid(),
    name: `col_${columns.value.length + 1}`,
    data_type: 'VARCHAR(255)',
    is_nullable: true,
    is_primary_key: false,
    default_value: null,
  });
}

function removeColumn(idx: number) {
  columns.value.splice(idx, 1);
}

function qi(name: string): string {
  return quoteIdent(engine.value, name);
}

function columnClause(c: DbColumnMeta, includeInlinePk = false): string {
  let def = `${qi(c.name.trim())} ${normalizeSqlDataType(c.data_type)}`;
  if (!c.is_nullable) def += ' NOT NULL';
  if (c.default_value && String(c.default_value).trim()) def += ` DEFAULT ${String(c.default_value).trim()}`;
  if (includeInlinePk && c.is_primary_key) def += ' PRIMARY KEY';
  return def;
}

interface ColumnDiff {
  added: DesignerColumn[];
  removed: DesignerColumn[];
  modified: { before: DesignerColumn; after: DesignerColumn; renamed: boolean }[];
}

function diffColumns(): ColumnDiff {
  const beforeByUid = new Map(originalColumns.value.map(c => [c._uid, c]));
  const afterByUid = new Map(columns.value.map(c => [c._uid, c]));

  const added = columns.value.filter(c => !beforeByUid.has(c._uid));
  const removed = originalColumns.value.filter(c => !afterByUid.has(c._uid));
  const modified: ColumnDiff['modified'] = [];

  for (const [uid, prev] of beforeByUid) {
    const next = afterByUid.get(uid);
    if (!next) continue;
    const renamed = prev.name.trim() !== next.name.trim();
    const changed =
      renamed ||
      prev.data_type.toUpperCase() !== next.data_type.toUpperCase() ||
      prev.is_nullable !== next.is_nullable ||
      (prev.default_value ?? null) !== (next.default_value ?? null) ||
      prev.is_primary_key !== next.is_primary_key;
    if (changed) modified.push({ before: prev, after: next, renamed });
  }

  return { added, removed, modified };
}

const unsupportedChanges = computed<string[]>(() => {
  if (!props.tableToEdit) return [];
  const { modified } = diffColumns();
  const problems: string[] = [];

  if (isSqlite.value) {
    const sqliteUnsupported = modified.filter(
      m =>
        m.before.data_type.toUpperCase() !== m.after.data_type.toUpperCase() ||
        m.before.is_nullable !== m.after.is_nullable ||
        (m.before.default_value ?? null) !== (m.after.default_value ?? null)
    );
    if (sqliteUnsupported.length > 0) {
      problems.push(
        'SQLite tidak mendukung ALTER COLUMN, sehingga tipe data, nullability, dan default pada kolom yang sudah ada tidak dapat diubah. Kolom: ' +
          sqliteUnsupported.map(m => m.after.name).join(', ')
      );
    }
  }

  const pkChanges = modified.filter(m => m.before.is_primary_key !== m.after.is_primary_key);
  if (pkChanges.length > 0) {
    problems.push(
      'Perubahan primary key harus lewat constraint terpisah dan tidak didukung di designer ini. Kolom: ' +
        pkChanges.map(m => m.after.name).join(', ')
    );
  }

  return problems;
});

function alterStatements(): string[] {
  const table = qi(tableName.value.trim());
  const { added, removed, modified } = diffColumns();
  const stmts: string[] = [];

  for (const c of added) {
    stmts.push(`ALTER TABLE ${table} ADD COLUMN ${columnClause(c, false)};`);
  }

  for (const { before, after, renamed } of modified) {
    if (engine.value === 'postgres' || engine.value === 'postgresql') {
      if (renamed) {
        stmts.push(`ALTER TABLE ${table} RENAME COLUMN ${qi(before.name)} TO ${qi(after.name.trim())};`);
      }
      if (normalizeSqlDataType(before.data_type) !== normalizeSqlDataType(after.data_type)) {
        stmts.push(`ALTER TABLE ${table} ALTER COLUMN ${qi(after.name.trim())} TYPE ${normalizeSqlDataType(after.data_type)};`);
      }
      if (before.is_nullable !== after.is_nullable) {
        stmts.push(`ALTER TABLE ${table} ALTER COLUMN ${qi(after.name.trim())} ${after.is_nullable ? 'DROP NOT NULL' : 'SET NOT NULL'};`);
      }
      if ((before.default_value ?? null) !== (after.default_value ?? null)) {
        stmts.push(
          after.default_value && String(after.default_value).trim()
            ? `ALTER TABLE ${table} ALTER COLUMN ${qi(after.name.trim())} SET DEFAULT ${String(after.default_value).trim()};`
            : `ALTER TABLE ${table} ALTER COLUMN ${qi(after.name.trim())} DROP DEFAULT;`
        );
      }
    } else if (engine.value === 'mysql' || engine.value === 'mariadb') {
      if (renamed) {
        stmts.push(`ALTER TABLE ${table} CHANGE COLUMN ${qi(before.name)} ${columnClause(after, false)};`);
      } else {
        stmts.push(`ALTER TABLE ${table} MODIFY COLUMN ${columnClause(after, false)};`);
      }
    } else if (isSqlite.value && renamed) {
      stmts.push(`ALTER TABLE ${table} RENAME COLUMN ${qi(before.name)} TO ${qi(after.name.trim())};`);
    }
  }

  for (const c of removed) {
    stmts.push(`ALTER TABLE ${table} DROP COLUMN ${qi(c.name)};`);
  }

  return stmts;
}

const generatedDdl = computed(() => {
  const name = tableName.value.trim() || 'nama_tabel';

  if (!props.tableToEdit) {
    const pkCols = columns.value.filter(c => c.is_primary_key);
    const useTablePk = pkCols.length > 1;
    const lines = columns.value.map(c => `  ${columnClause(c, !useTablePk)}`);
    if (useTablePk) {
      lines.push(`  PRIMARY KEY (${pkCols.map(c => qi(c.name.trim())).join(', ')})`);
    }
    return `CREATE TABLE ${qi(name)} (\n${lines.join(',\n')}\n);`;
  }

  const stmts = alterStatements();
  if (stmts.length === 0) {
    return `-- Tidak ada perubahan struktur untuk tabel ${name}`;
  }
  return stmts.join('\n');
});

async function handleExecuteDdl() {
  if (!props.dbConfig) return;

  const trimmedNames = columns.value.map(c => c.name.trim());
  if (trimmedNames.some(n => !n)) {
    await dialogStore.alert({
      title: 'Nama Kolom Kosong',
      description: 'Semua kolom harus memiliki nama yang valid.',
      variant: 'error',
    });
    return;
  }
  const lowerSet = new Set<string>();
  for (const n of trimmedNames) {
    const key = n.toLowerCase();
    if (lowerSet.has(key)) {
      await dialogStore.alert({
        title: 'Nama Kolom Duplikat',
        description: `Nama kolom "${n}" muncul lebih dari sekali.`,
        variant: 'error',
      });
      return;
    }
    lowerSet.add(key);
  }

  if (unsupportedChanges.value.length > 0) {
    await dialogStore.alert({
      title: 'Perubahan Tidak Didukung Engine',
      description: unsupportedChanges.value.join('\n'),
      variant: 'error',
    });
    return;
  }

  const statements = props.tableToEdit ? alterStatements() : [generatedDdl.value];
  if (statements.length === 0 && props.tableToEdit) {
    await dialogStore.alert({
      title: 'Tidak Ada Perubahan',
      description: 'Tidak ada perubahan struktur yang perlu dieksekusi.',
      variant: 'error',
    });
    return;
  }

  executing.value = true;

  try {
    for (const stmt of statements) {
      await tauriBridge.dbmsExecuteQuery(props.dbConfig, props.activeDb, stmt);
    }
    dialogStore.showToast(`Tabel ${tableName.value} berhasil diproses!`, 'success', 2500);
    emit('saved');
    emit('close');
  } catch (err: any) {
    await dialogStore.alert({
      title: 'Gagal Mengeksekusi DDL',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}
</script>
