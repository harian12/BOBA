<template>
  <div v-if="isOpen" class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 select-none animate-in fade-in duration-150">
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-3xl w-full p-6 shadow-2xl space-y-4 max-h-[88vh] overflow-y-auto font-sans">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-boba-800 pb-3">
        <div class="flex items-center space-x-2.5">
          <div class="w-8 h-8 rounded-lg bg-amber-500/10 border border-amber-500/30 flex items-center justify-center text-amber-400">
            <Icon icon="lucide:users" class="w-4 h-4" />
          </div>
          <div>
            <h3 class="text-base font-bold text-slate-100">Database User & Privileges Manager</h3>
            <p class="text-[11px] text-slate-400">Kelola akun pengguna database dan hak akses izin (Privileges)</p>
          </div>
        </div>
        <div class="flex items-center space-x-2">
          <button
            @click="loadUsers"
            :disabled="loading"
            class="px-3 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded-lg text-xs transition flex items-center space-x-1.5"
          >
            <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', loading ? 'animate-spin' : '']" />
            <span>Refresh</span>
          </button>
          <button
            @click="$emit('close')"
            class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition text-sm"
          >
            ✕
          </button>
        </div>
      </div>

      <!-- SQLite notice -->
      <div v-if="isSqlite" class="p-3 bg-amber-950/40 border border-amber-700/60 rounded-xl text-xs text-amber-200">
        SQLite tidak memiliki manajemen user/role berbasis server. Gunakan izin file sistem operasi untuk membatasi akses file database.
      </div>

      <!-- Edit Existing User Panel -->
      <div v-else-if="editingUser" class="p-3.5 bg-sky-950/20 border border-sky-700/60 rounded-xl space-y-3">
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center space-x-2 min-w-0">
            <Icon icon="lucide:user-cog" class="w-4 h-4 text-sky-400 shrink-0" />
            <span class="text-xs font-semibold text-sky-300 truncate">
              Edit {{ isPostgres ? 'Role' : 'User' }}:
              <span class="font-mono text-slate-100">{{ editingUser.username }}{{ isPostgres ? '' : `@${editingUser.host}` }}</span>
            </span>
            <span
              v-if="editingUser.is_superuser"
              class="px-1.5 py-0.2 rounded text-[10px] font-mono bg-amber-950 text-amber-300 border border-amber-800 shrink-0"
            >
              {{ isPostgres ? 'SUPERUSER' : 'ALL PRIVILEGES' }}
            </span>
          </div>
          <button
            @click="cancelEdit"
            :disabled="submitting"
            class="px-2 py-0.5 text-[11px] text-slate-400 hover:text-slate-100 hover:bg-boba-800 rounded transition shrink-0"
          >
            Batal
          </button>
        </div>

        <div
          v-if="editingUser.is_superuser || editingUser.username.toLowerCase() === 'root'"
          class="px-2.5 py-1.5 rounded-lg bg-amber-950/40 border border-amber-700/50 text-[11px] text-amber-200 flex items-start space-x-1.5"
        >
          <Icon icon="lucide:alert-triangle" class="w-3.5 h-3.5 text-amber-400 shrink-0 mt-0.5" />
          <span>Perhatian: mengubah nama, host, password, atau hak akses akun admin/superuser dapat memutus koneksi yang sedang aktif.</span>
        </div>

        <!-- Identity & Password Inputs -->
        <div :class="['grid gap-2', isPostgres ? 'grid-cols-2' : 'grid-cols-3']">
          <div class="space-y-1">
            <label class="text-[10px] uppercase tracking-wider text-slate-400 font-semibold">Username</label>
            <input
              v-model="editForm.username"
              :disabled="submitting"
              placeholder="Username..."
              class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none"
            />
          </div>
          <div v-if="!isPostgres" class="space-y-1">
            <label class="text-[10px] uppercase tracking-wider text-slate-400 font-semibold">Host</label>
            <input
              v-model="editForm.host"
              :disabled="submitting"
              placeholder="% atau localhost"
              class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none"
            />
          </div>
          <div class="space-y-1">
            <label class="text-[10px] uppercase tracking-wider text-slate-400 font-semibold">Password Baru</label>
            <div class="relative">
              <input
                v-model="editForm.password"
                :disabled="submitting"
                :type="showEditPassword ? 'text' : 'password'"
                placeholder="Kosongkan jika tetap"
                class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded pl-2.5 pr-7 py-1 text-xs text-slate-100 font-mono focus:outline-none"
              />
              <button
                type="button"
                @click="showEditPassword = !showEditPassword"
                class="absolute right-1.5 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-200 p-0.5"
                :title="showEditPassword ? 'Sembunyikan password' : 'Tampilkan password'"
              >
                <Icon :icon="showEditPassword ? 'lucide:eye-off' : 'lucide:eye'" class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>

        <!-- MySQL / MariaDB Global Privilege Selector & Current Grants Preview -->
        <div v-if="!isPostgres" class="space-y-2">
          <div class="space-y-1">
            <label class="text-[10px] uppercase tracking-wider text-slate-400 font-semibold">Hak Akses Global (*.*)</label>
            <select
              v-model="editForm.mysqlGlobalPrivilege"
              :disabled="submitting"
              class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1 text-xs text-slate-100 font-sans focus:outline-none"
            >
              <option value="unchanged">Tidak diubah (pertahankan hak akses saat ini)</option>
              <option value="all">ALL PRIVILEGES (*.*) WITH GRANT OPTION</option>
              <option value="usage">USAGE (cabut hak akses global *.*)</option>
            </select>
          </div>

          <div class="p-2 rounded-lg bg-boba-950/90 border border-boba-800 space-y-1">
            <div class="flex items-center justify-between text-[10px] text-slate-400">
              <span class="uppercase tracking-wider font-semibold">Grants Saat Ini (SHOW GRANTS)</span>
              <span v-if="loadingEditDetails" class="text-sky-400">Memuat...</span>
            </div>
            <div v-if="editDetailsError" class="text-[11px] text-slate-500 italic">{{ editDetailsError }}</div>
            <div v-else-if="editGrants.length > 0" class="max-h-24 overflow-y-auto space-y-0.5 font-mono text-[10.5px] text-slate-300 select-text">
              <div v-for="(g, idx) in editGrants" :key="idx" class="break-all leading-relaxed">{{ g }}</div>
            </div>
            <div v-else-if="!loadingEditDetails" class="text-[11px] text-slate-500 italic">Tidak ada data grants.</div>
          </div>
        </div>

        <!-- PostgreSQL Role Attributes -->
        <div v-else class="space-y-1.5">
          <div class="flex items-center justify-between">
            <label class="text-[10px] uppercase tracking-wider text-slate-400 font-semibold">Atribut Role</label>
            <span v-if="loadingEditDetails" class="text-[10px] text-sky-400">Memuat atribut...</span>
          </div>
          <div class="grid grid-cols-4 gap-2 text-xs font-mono">
            <label class="flex items-center space-x-1.5 px-2.5 py-1.5 rounded bg-boba-900 border border-boba-800 cursor-pointer hover:border-boba-700">
              <input v-model="editForm.pgFlags.login" type="checkbox" :disabled="submitting || loadingEditDetails" class="accent-sky-500" />
              <span class="text-slate-200 text-[11px]">LOGIN</span>
            </label>
            <label class="flex items-center space-x-1.5 px-2.5 py-1.5 rounded bg-boba-900 border border-boba-800 cursor-pointer hover:border-boba-700">
              <input v-model="editForm.pgFlags.createdb" type="checkbox" :disabled="submitting || loadingEditDetails" class="accent-sky-500" />
              <span class="text-slate-200 text-[11px]">CREATEDB</span>
            </label>
            <label class="flex items-center space-x-1.5 px-2.5 py-1.5 rounded bg-boba-900 border border-boba-800 cursor-pointer hover:border-boba-700">
              <input v-model="editForm.pgFlags.createrole" type="checkbox" :disabled="submitting || loadingEditDetails" class="accent-sky-500" />
              <span class="text-slate-200 text-[11px]">CREATEROLE</span>
            </label>
            <label class="flex items-center space-x-1.5 px-2.5 py-1.5 rounded bg-boba-900 border border-amber-800/60 cursor-pointer hover:border-amber-700">
              <input v-model="editForm.pgFlags.superuser" type="checkbox" :disabled="submitting || loadingEditDetails" class="accent-amber-500" />
              <span class="text-amber-300 text-[11px]">SUPERUSER</span>
            </label>
          </div>
          <div v-if="editDetailsError" class="text-[11px] text-amber-300/90">{{ editDetailsError }}</div>
        </div>

        <!-- SQL Preview -->
        <div class="p-2 rounded-lg bg-[#090d16] border border-boba-800 space-y-1">
          <div class="text-[10px] uppercase tracking-wider text-slate-500 font-semibold">Pratinjau SQL</div>
          <div v-if="editSqlStatements.length === 0" class="text-[11px] text-slate-500 italic">
            Belum ada perubahan. Ubah username, host, password, atau hak akses untuk menyimpan.
          </div>
          <pre v-else class="text-[10.5px] font-mono text-sky-300/90 whitespace-pre-wrap break-all m-0 leading-relaxed select-text">{{ editSqlStatements.map(s => s.sql).join('\n') }}</pre>
        </div>

        <div class="flex items-center justify-end space-x-2">
          <button
            @click="cancelEdit"
            :disabled="submitting"
            class="px-3 py-1 bg-boba-800 hover:bg-boba-700 disabled:opacity-50 text-slate-200 rounded text-xs transition"
          >
            Batal
          </button>
          <button
            @click="handleSaveEditUser"
            :disabled="submitting || loadingEditDetails || !editForm.username.trim() || editSqlStatements.length === 0"
            class="px-3 py-1 bg-sky-600 hover:bg-sky-500 disabled:opacity-50 text-white rounded text-xs font-semibold transition flex items-center space-x-1.5"
          >
            <Icon :icon="submitting ? 'lucide:loader-2' : 'lucide:save'" :class="['w-3.5 h-3.5', submitting ? 'animate-spin' : '']" />
            <span>{{ submitting ? 'Menyimpan...' : 'Simpan Perubahan' }}</span>
          </button>
        </div>
      </div>

      <!-- Create New User Quick Bar -->
      <div v-else class="p-3 bg-boba-950/80 border border-boba-800 rounded-xl space-y-2">
        <div class="text-xs font-semibold text-emerald-400">Tambah Akun User Baru:</div>
        <div :class="['grid gap-2', isPostgres ? 'grid-cols-2' : 'grid-cols-3']">
          <input
            v-model="newUser.username"
            placeholder="Username (misal: app_user)"
            class="bg-boba-900 border border-boba-700 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none"
          />
          <input
            v-if="!isPostgres"
            v-model="newUser.host"
            placeholder="Host (% atau localhost)"
            class="bg-boba-900 border border-boba-700 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none"
          />
          <input
            v-model="newUser.password"
            type="password"
            placeholder="Password..."
            class="bg-boba-900 border border-boba-700 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none"
          />
        </div>
        <div class="flex justify-end">
          <button
            @click="handleCreateUser"
            :disabled="submitting || !newUser.username.trim()"
            class="px-3 py-1 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded text-xs font-semibold transition"
          >
            {{ submitting ? 'Membuat...' : '+ Buat User' }}
          </button>
        </div>
      </div>

      <!-- Users List Table -->
      <div class="border border-boba-800 rounded-xl overflow-hidden bg-boba-950/80 font-mono text-xs">
        <div v-if="loading" class="py-12 text-center text-slate-500 text-xs">
          Memuat daftar user database...
        </div>

        <div v-else-if="loadError" class="py-8 px-4 text-center space-y-2 font-sans">
          <div class="text-xs text-rose-300">Gagal memuat daftar user: {{ loadError }}</div>
          <button
            @click="loadUsers"
            class="px-3 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded text-xs transition"
          >
            Coba Lagi
          </button>
        </div>

        <div v-else-if="users.length === 0" class="py-12 text-center text-slate-500 text-xs">
          Tidak ada data user.
        </div>

        <div v-else class="overflow-x-auto max-h-[45vh]">
          <table class="w-full text-left border-collapse">
            <thead class="bg-[#141a29] sticky top-0 border-b border-boba-800 text-slate-300">
              <tr>
                <th class="px-3 py-2 border-r border-boba-800">User</th>
                <th class="px-3 py-2 border-r border-boba-800">Host</th>
                <th class="px-3 py-2 border-r border-boba-800">Role / Privileges</th>
                <th class="px-3 py-2 text-center w-32">Aksi</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-boba-850">
              <tr
                v-for="u in users"
                :key="`${u.username}_${u.host}`"
                :class="[
                  'transition group',
                  isEditingUser(u) ? 'bg-sky-950/40' : 'hover:bg-boba-800/40'
                ]"
              >
                <td class="px-3 py-1.5 font-bold text-sky-300 border-r border-boba-850">{{ u.username }}</td>
                <td class="px-3 py-1.5 text-slate-400 border-r border-boba-850">{{ u.host }}</td>
                <td class="px-3 py-1.5 border-r border-boba-850">
                  <span
                    v-for="p in u.privileges"
                    :key="p"
                    class="px-1.5 py-0.2 mr-1 rounded text-[10px]"
                    :class="u.is_superuser ? 'bg-amber-950 text-amber-300 border border-amber-800' : 'bg-boba-900 text-slate-300'"
                  >
                    {{ p }}
                  </span>
                </td>
                <td class="px-2 py-1.5 text-center">
                  <div class="inline-flex items-center space-x-1.5">
                    <button
                      @click="startEditUser(u)"
                      :disabled="submitting"
                      class="px-2 py-0.5 bg-sky-950/80 hover:bg-sky-700 disabled:opacity-50 text-sky-300 hover:text-white rounded border border-sky-800 text-[11px] transition"
                      title="Edit data user ini"
                    >
                      Edit
                    </button>
                    <button
                      @click="handleDropUser(u)"
                      :disabled="submitting"
                      class="px-2 py-0.5 bg-rose-950/80 hover:bg-rose-700 disabled:opacity-50 text-rose-300 hover:text-white rounded border border-rose-800 text-[11px] transition"
                      title="Hapus akun user ini"
                    >
                      Hapus
                    </button>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <!-- Footer -->
      <div class="border-t border-boba-800 pt-3 flex items-center justify-between text-xs text-slate-400">
        <div>Total: <strong class="text-slate-200">{{ users.length }}</strong> user terdaftar</div>
        <button
          @click="$emit('close')"
          class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded-lg text-xs"
        >
          Tutup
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
import {
  normalizeEngine,
  quoteIdent,
  sqlLiteral,
  buildUpdateUserSqlStatements,
  type MysqlGlobalPrivilegeMode,
  type PostgresRoleFlags,
} from '../utils/dbmsSql.js';
import type { DbConnectionConfig, DbUserItem } from '../types/index.js';

const props = defineProps<{
  isOpen: boolean;
  dbConfig?: DbConnectionConfig | null;
}>();

defineEmits(['close']);

const dialogStore = useDialogStore();

const loading = ref(false);
const submitting = ref(false);
const loadError = ref<string | null>(null);
const users = ref<DbUserItem[]>([]);
const newUser = ref({
  username: '',
  host: '%',
  password: '',
});

const editingUser = ref<DbUserItem | null>(null);
const showEditPassword = ref(false);
const loadingEditDetails = ref(false);
const editDetailsError = ref<string | null>(null);
const editGrants = ref<string[]>([]);
const editOriginalPgFlags = ref<PostgresRoleFlags>({
  superuser: false,
  createrole: false,
  createdb: false,
  login: false,
});
const editForm = ref<{
  username: string;
  host: string;
  password: string;
  mysqlGlobalPrivilege: MysqlGlobalPrivilegeMode;
  pgFlags: PostgresRoleFlags;
}>({
  username: '',
  host: '%',
  password: '',
  mysqlGlobalPrivilege: 'unchanged',
  pgFlags: {
    superuser: false,
    createrole: false,
    createdb: false,
    login: false,
  },
});

const engine = computed(() => normalizeEngine(props.dbConfig?.engine));
const isPostgres = computed(() => engine.value === 'postgres' || engine.value === 'postgresql');
const isSqlite = computed(() => engine.value === 'sqlite');

const hasGlobalGrantOption = computed(() =>
  Boolean(editingUser.value?.is_superuser) ||
  editGrants.value.some((g) => /ON\s+\*\.\*.*WITH GRANT OPTION/i.test(g))
);

const editSqlStatements = computed(() => {
  if (!editingUser.value) return [];
  return buildUpdateUserSqlStatements({
    engine: engine.value,
    originalUsername: editingUser.value.username,
    originalHost: editingUser.value.host,
    newUsername: editForm.value.username,
    newHost: editForm.value.host,
    newPassword: editForm.value.password,
    mysqlGlobalPrivilege: editForm.value.mysqlGlobalPrivilege,
    revokeGlobalGrantOption: hasGlobalGrantOption.value,
    originalPgFlags: isPostgres.value ? editOriginalPgFlags.value : undefined,
    newPgFlags: isPostgres.value ? editForm.value.pgFlags : undefined,
  });
});

watch(
  () => props.isOpen,
  (open) => {
    if (open) {
      cancelEdit();
      loadUsers();
    } else {
      cancelEdit();
    }
  }
);

function isEditingUser(u: DbUserItem): boolean {
  return (
    editingUser.value !== null &&
    editingUser.value.username === u.username &&
    editingUser.value.host === u.host
  );
}

function derivePgFlagsFromUser(u: DbUserItem): PostgresRoleFlags {
  return {
    superuser: u.is_superuser || u.privileges.includes('SUPERUSER'),
    createrole: u.privileges.includes('CREATEROLE'),
    createdb: u.privileges.includes('CREATEDB'),
    login: u.privileges.includes('LOGIN') || u.is_superuser,
  };
}

function cancelEdit() {
  editingUser.value = null;
  showEditPassword.value = false;
  loadingEditDetails.value = false;
  editDetailsError.value = null;
  editGrants.value = [];
  editForm.value = {
    username: '',
    host: '%',
    password: '',
    mysqlGlobalPrivilege: 'unchanged',
    pgFlags: {
      superuser: false,
      createrole: false,
      createdb: false,
      login: false,
    },
  };
}

async function startEditUser(u: DbUserItem) {
  if (!props.dbConfig || isSqlite.value || submitting.value) return;

  editingUser.value = { ...u, privileges: [...u.privileges] };
  showEditPassword.value = false;
  editDetailsError.value = null;
  editGrants.value = [];

  const initialPgFlags = derivePgFlagsFromUser(u);
  editOriginalPgFlags.value = { ...initialPgFlags };
  editForm.value = {
    username: u.username,
    host: u.host,
    password: '',
    mysqlGlobalPrivilege: 'unchanged',
    pgFlags: { ...initialPgFlags },
  };

  loadingEditDetails.value = true;
  const targetIdentity = `${u.username}@${u.host}`;
  try {
    if (isPostgres.value) {
      const sql = `SELECT rolsuper, rolcreaterole, rolcreatedb, rolcanlogin FROM pg_roles WHERE rolname = ${sqlLiteral(engine.value, u.username)} LIMIT 1;`;
      const results = await tauriBridge.dbmsExecuteQuery(props.dbConfig, undefined, sql);
      if (!editingUser.value || `${editingUser.value.username}@${editingUser.value.host}` !== targetIdentity) return;
      const res = results?.[0];
      if (res?.error) throw new Error(res.error);
      const row = res?.rows?.[0];
      if (row && row.length >= 4) {
        const toBool = (v: unknown) => v === true || v === 'true' || v === 't' || v === 1 || v === '1';
        const exact: PostgresRoleFlags = {
          superuser: toBool(row[0]),
          createrole: toBool(row[1]),
          createdb: toBool(row[2]),
          login: toBool(row[3]),
        };
        editOriginalPgFlags.value = { ...exact };
        editForm.value.pgFlags = { ...exact };
      }
    } else {
      const sql = `SHOW GRANTS FOR ${sqlLiteral(engine.value, u.username)}@${sqlLiteral(engine.value, u.host)};`;
      const results = await tauriBridge.dbmsExecuteQuery(props.dbConfig, undefined, sql);
      if (!editingUser.value || `${editingUser.value.username}@${editingUser.value.host}` !== targetIdentity) return;
      const res = results?.[0];
      if (res?.error) throw new Error(res.error);
      editGrants.value = (res?.rows || [])
        .map((r: any[]) => (r && r[0] != null ? String(r[0]) : ''))
        .filter(Boolean);
    }
  } catch (err: any) {
    if (!editingUser.value || `${editingUser.value.username}@${editingUser.value.host}` !== targetIdentity) return;
    editDetailsError.value = isPostgres.value
      ? `Gagal membaca atribut lengkap pg_roles (menggunakan ringkasan daftar): ${String(err?.message || err)}`
      : `Tidak dapat membaca SHOW GRANTS: ${String(err?.message || err)}`;
  } finally {
    if (editingUser.value && `${editingUser.value.username}@${editingUser.value.host}` === targetIdentity) {
      loadingEditDetails.value = false;
    }
  }
}

async function handleSaveEditUser() {
  if (!props.dbConfig || !editingUser.value || isSqlite.value || submitting.value) return;
  const statements = editSqlStatements.value;
  if (statements.length === 0) return;

  const orig = editingUser.value;
  const pgFlagsChanged =
    isPostgres.value &&
    (editOriginalPgFlags.value.superuser !== editForm.value.pgFlags.superuser ||
      editOriginalPgFlags.value.createrole !== editForm.value.pgFlags.createrole ||
      editOriginalPgFlags.value.createdb !== editForm.value.pgFlags.createdb ||
      editOriginalPgFlags.value.login !== editForm.value.pgFlags.login);
  const isRisky =
    Boolean(editForm.value.password) ||
    statements.some((s) => s.kind === 'rename') ||
    pgFlagsChanged ||
    (!isPostgres.value && editForm.value.mysqlGlobalPrivilege !== 'unchanged');

  if (isRisky) {
    const confirmed = await dialogStore.confirm({
      title: `Konfirmasi Perubahan User ${orig.username}?`,
      description: 'Perubahan ini mengubah identitas, password, atau hak akses akun database. Pastikan tidak memutus koneksi aplikasi yang aktif.',
      confirmText: 'Simpan Perubahan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!confirmed) return;
  }

  submitting.value = true;
  let currentUsername = orig.username;
  let currentHost = orig.host;
  let executedCount = 0;

  try {
    for (const stmt of statements) {
      const results = await tauriBridge.dbmsExecuteQuery(props.dbConfig, undefined, stmt.sql);
      const stmtErr = results?.find((r) => r.error)?.error;
      if (stmtErr) throw new Error(stmtErr);
      executedCount++;
      currentUsername = stmt.targetUsername;
      currentHost = stmt.targetHost;
    }

    const displayName = isPostgres.value ? currentUsername : `${currentUsername}@${currentHost}`;
    dialogStore.showToast(`User ${displayName} berhasil diperbarui!`, 'success', 2500);
    cancelEdit();
    await loadUsers();
  } catch (err: any) {
    const partialNote =
      executedCount > 0
        ? `\n\n${executedCount} dari ${statements.length} perintah sudah berhasil dijalankan sebelumnya (akun saat ini: ${isPostgres.value ? currentUsername : `${currentUsername}@${currentHost}`}).`
        : '';

    await dialogStore.alert({
      title: 'Gagal Memperbarui User',
      description: `${String(err?.message || err)}${partialNote}`,
      variant: 'error',
    });

    if (executedCount > 0) {
      editingUser.value = {
        ...orig,
        username: currentUsername,
        host: currentHost,
      };
      editForm.value.username = currentUsername;
      editForm.value.host = currentHost;
      await loadUsers();
    }
  } finally {
    submitting.value = false;
  }
}

async function loadUsers() {
  if (!props.dbConfig || isSqlite.value) {
    users.value = [];
    loadError.value = null;
    return;
  }
  loading.value = true;
  loadError.value = null;

  try {
    const list = await tauriBridge.dbmsGetDatabaseUsers(props.dbConfig);
    users.value = list;
  } catch (err: any) {
    loadError.value = String(err?.message || err);
    users.value = [];
  } finally {
    loading.value = false;
  }
}

async function handleCreateUser() {
  if (!props.dbConfig || isSqlite.value || submitting.value) return;
  const username = newUser.value.username.trim();
  const host = (newUser.value.host || '%').trim() || '%';
  const password = newUser.value.password;
  if (!username) return;

  const sql = isPostgres.value
    ? `CREATE USER ${quoteIdent(engine.value, username)} WITH PASSWORD ${sqlLiteral(engine.value, password)};`
    : `CREATE USER ${sqlLiteral(engine.value, username)}@${sqlLiteral(engine.value, host)} IDENTIFIED BY ${sqlLiteral(engine.value, password)};`;

  submitting.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(props.dbConfig, undefined, sql);
    dialogStore.showToast(`User ${username} berhasil dibuat!`, 'success', 2500);
    newUser.value = { username: '', host: '%', password: '' };
    await loadUsers();
  } catch (err: any) {
    await dialogStore.alert({
      title: 'Gagal Membuat User',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    submitting.value = false;
  }
}

async function handleDropUser(u: DbUserItem) {
  if (!props.dbConfig || isSqlite.value || submitting.value) return;
  const confirm = await dialogStore.confirm({
    title: `Hapus User ${u.username}?`,
    description: 'User ini akan dihapus dari database server.',
    confirmText: 'Hapus User',
    isDestructive: true,
  });

  if (confirm) {
    const sql = isPostgres.value
      ? `DROP USER ${quoteIdent(engine.value, u.username)};`
      : `DROP USER ${sqlLiteral(engine.value, u.username)}@${sqlLiteral(engine.value, u.host)};`;

    submitting.value = true;
    try {
      await tauriBridge.dbmsExecuteQuery(props.dbConfig, undefined, sql);
      dialogStore.showToast(`User ${u.username} berhasil dihapus!`, 'success', 2000);
      if (isEditingUser(u)) {
        cancelEdit();
      }
      await loadUsers();
    } catch (err: any) {
      await dialogStore.alert({
        title: 'Gagal Menghapus User',
        description: String(err?.message || err),
        variant: 'error',
      });
    } finally {
      submitting.value = false;
    }
  }
}
</script>
