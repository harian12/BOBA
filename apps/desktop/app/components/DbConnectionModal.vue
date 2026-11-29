<template>
  <div v-if="isOpen" class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 select-none animate-in fade-in duration-150">
    <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-lg w-full p-6 shadow-2xl space-y-4 max-h-[90vh] overflow-y-auto font-sans">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-boba-800 pb-3">
        <div class="flex items-center space-x-2.5">
          <div class="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/30 flex items-center justify-center text-sky-400">
            <Icon icon="lucide:database" class="w-4 h-4" />
          </div>
          <div>
            <h3 class="text-base font-bold text-slate-100">
              {{ form.id ? 'Edit Koneksi Database' : 'Koneksi Database Baru' }}
            </h3>
            <p class="text-[11px] text-slate-400">Tersimpan aman dengan E2EE Master Key</p>
          </div>
        </div>
        <button
          @click="$emit('close')"
          class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-slate-100 hover:bg-boba-800 transition text-sm"
        >
          ✕
        </button>
      </div>

      <!-- Engine Selector Grid -->
      <div class="space-y-1.5">
        <label class="block text-[11px] font-semibold text-slate-300 uppercase tracking-wider">Pilih Engine Database</label>
        <div class="grid grid-cols-5 gap-1.5">
          <button
            v-for="eng in engines"
            :key="eng.id"
            type="button"
            :disabled="'disabled' in eng && eng.disabled"
            :title="'disabled' in eng && eng.disabled ? 'MongoDB belum didukung pada versi ini' : eng.label"
            @click="selectEngine(eng.id)"
            :class="[
              'p-2 rounded-lg border text-center transition flex flex-col items-center justify-center space-y-1 relative',
              'disabled' in eng && eng.disabled
                ? 'opacity-45 cursor-not-allowed bg-boba-950 border-boba-800 text-slate-500'
                : form.engine === eng.id
                  ? 'bg-sky-950/80 border-sky-500 text-sky-200 ring-1 ring-sky-500/40 shadow-sm'
                  : 'bg-boba-950 border-boba-800 text-slate-400 hover:bg-boba-850 hover:text-slate-200'
            ]"
          >
            <Icon :icon="eng.icon" class="w-5 h-5" />
            <span class="text-[10px] font-semibold tracking-tight">{{ eng.label }}</span>
            <span v-if="'disabled' in eng && eng.disabled" class="text-[8px] text-amber-400 font-mono">Soon</span>
          </button>
        </div>
      </div>

      <!-- General Info -->
      <div class="grid grid-cols-3 gap-3">
        <div class="col-span-2 space-y-1">
          <label class="block text-xs font-semibold text-slate-300">Nama Koneksi *</label>
          <input
            v-model="form.name"
            type="text"
            placeholder="Contoh: Production DB / App Cache"
            class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none transition"
          />
        </div>
        <div class="space-y-1" v-if="form.engine !== 'sqlite'">
          <label class="block text-xs font-semibold text-slate-300">Port *</label>
          <input
            v-model.number="form.port"
            type="number"
            class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none font-mono"
          />
        </div>
      </div>

      <!-- Folder & Color Tag -->
      <div class="grid grid-cols-2 gap-3 pt-1">
        <div class="space-y-1">
          <label class="block text-xs font-semibold text-slate-300">Folder Database</label>
          <select
            v-model="form.folder_id"
            class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none transition"
          >
            <option :value="null">-- Tanpa Folder (Root) --</option>
            <option v-for="fld in dbFolders" :key="fld.id" :value="fld.id">
              📁 {{ fld.name }}
            </option>
          </select>
        </div>

        <div class="space-y-1">
          <label class="block text-xs font-semibold text-slate-300">Warna Tag / Aksen</label>
          <div class="flex items-center space-x-1.5 pt-1">
            <button
              v-for="c in colorOptions"
              :key="c.id"
              type="button"
              @click="form.color = c.id"
              :class="[
                'w-5 h-5 rounded-full transition transform hover:scale-110 flex items-center justify-center',
                c.bg,
                (form.color || '') === c.id ? 'ring-2 ring-white ring-offset-2 ring-offset-boba-900 scale-110' : 'opacity-60 hover:opacity-100'
              ]"
              :title="c.label"
            >
              <span v-if="(form.color || '') === c.id" class="w-1.5 h-1.5 rounded-full bg-black/70"></span>
            </button>
          </div>
        </div>
      </div>

      <!-- SQLite Specific Field -->
      <div v-if="form.engine === 'sqlite'" class="space-y-1">
        <label class="block text-xs font-semibold text-slate-300">Path File Database (.db / .sqlite / .sqlite3) *</label>
        <div class="flex space-x-2">
          <input
            v-model="form.sqlite_path"
            type="text"
            placeholder="D:/data/app.sqlite atau C:/data/db.sqlite3"
            class="flex-1 bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none font-mono"
          />
          <input
            ref="sqliteFileInputRef"
            type="file"
            accept=".db,.sqlite,.sqlite3,.db3,.s3db,*"
            class="hidden"
            @change="handleSqliteFileSelected"
          />
          <button
            type="button"
            @click="browseSqliteFile"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded-lg text-xs font-medium transition flex items-center space-x-1.5"
          >
            <Icon icon="lucide:folder-open" class="w-3.5 h-3.5 text-sky-400" />
            <span>Browse</span>
          </button>
        </div>
      </div>

      <!-- Network DB Fields (MySQL, Postgres, Redis, Mongo) -->
      <template v-else>
        <div class="grid grid-cols-2 gap-3">
          <div class="space-y-1">
            <label class="block text-xs font-semibold text-slate-300">Host / IP Address *</label>
            <input
              v-model="form.host"
              type="text"
              placeholder="127.0.0.1 atau remote.host.com"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none font-mono"
            />
          </div>
          <div class="space-y-1" v-if="form.engine !== 'redis'">
            <label class="block text-xs font-semibold text-slate-300">Database / Schema Default</label>
            <input
              v-model="form.database"
              type="text"
              :placeholder="form.engine === 'postgres' ? 'postgres' : 'boba_db'"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none font-mono"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div class="space-y-1" v-if="form.engine !== 'redis'">
            <label class="block text-xs font-semibold text-slate-300">Username</label>
            <input
              v-model="form.username"
              type="text"
              placeholder="root / postgres"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 focus:outline-none font-mono"
            />
          </div>
          <div class="space-y-1" :class="form.engine === 'redis' ? 'col-span-2' : ''">
            <label class="block text-xs font-semibold text-slate-300">
              {{ form.engine === 'redis' ? 'Redis Password / AUTH (opsional)' : 'Password' }}
            </label>
            <div class="relative">
              <input
                v-model="form.password"
                :type="showPassword ? 'text' : 'password'"
                placeholder="••••••••"
                class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg pl-3 pr-9 py-1.5 text-xs text-slate-100 focus:outline-none font-mono"
              />
              <button
                type="button"
                @click="showPassword = !showPassword"
                tabindex="-1"
                class="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-200 transition focus:outline-none"
                :title="showPassword ? 'Sembunyikan password' : 'Lihat password'"
              >
                <Icon :icon="showPassword ? 'lucide:eye-off' : 'lucide:eye'" class="w-4 h-4" />
              </button>
            </div>
          </div>
        </div>
      </template>

      <!-- SSH Tunneling & SSL Options -->
      <div v-if="form.engine !== 'sqlite'" class="bg-boba-950/70 border border-boba-800 rounded-xl p-3.5 space-y-2.5">
        <div v-if="form.engine === 'mysql' || form.engine === 'postgres'" class="flex items-center justify-between pb-2 border-b border-boba-800/60">
          <label class="flex items-center space-x-2 cursor-pointer">
            <input
              v-model="form.ssl"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-950 text-emerald-500 focus:ring-0"
            />
            <span class="text-xs font-semibold text-slate-200">Gunakan SSL / TLS</span>
          </label>
          <span class="text-[10px] text-emerald-400 font-mono">Enkripsi Koneksi DB</span>
        </div>

        <div class="flex items-center justify-between">
          <label class="flex items-center space-x-2 cursor-pointer">
            <input
              v-model="form.ssh_tunnel_enabled"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-950 text-sky-500 focus:ring-0"
            />
            <span class="text-xs font-semibold text-slate-200">Gunakan SSH Tunneling</span>
          </label>
          <span class="text-[10px] text-sky-400 font-mono">Port Forwarding via SSH</span>
        </div>

        <div v-if="form.ssh_tunnel_enabled" class="space-y-1 pt-1 border-t border-boba-800">
          <label class="block text-[11px] text-slate-400">Pilih Sesi SSH Terproteksi:</label>
          <select
            v-model="form.ssh_session_id"
            class="w-full bg-boba-900 border border-boba-700 rounded-lg px-3 py-1.5 text-xs text-slate-200 focus:outline-none"
          >
            <option value="">-- Pilih Sesi SSH Terdaftar --</option>
            <option
              v-for="sess in vaultStore.vault.sessions"
              :key="sess.id"
              :value="sess.id"
            >
              {{ sess.name || sess.host }} ({{ sess.username }}@{{ sess.host }}:{{ sess.port }})
            </option>
          </select>
        </div>
      </div>

      <!-- Test Connection Result Banner -->
      <div v-if="testResult" class="p-3 rounded-lg text-xs font-mono" :class="testResult.success ? 'bg-emerald-950/60 border border-emerald-800 text-emerald-300' : 'bg-rose-950/60 border border-rose-800 text-rose-300'">
        <div class="flex items-start space-x-2">
          <Icon :icon="testResult.success ? 'lucide:check-circle-2' : 'lucide:alert-triangle'" class="w-4 h-4 shrink-0 mt-0.5" />
          <span class="break-all">{{ testResult.message }}</span>
        </div>
      </div>

      <!-- Actions -->
      <div class="border-t border-boba-800 pt-3 flex items-center justify-between">
        <button
          type="button"
          @click="handleTestConnection"
          :disabled="testing"
          class="px-3.5 py-1.5 bg-boba-800 hover:bg-boba-700 disabled:opacity-50 text-slate-200 rounded-lg text-xs font-medium transition flex items-center space-x-1.5 border border-boba-700"
        >
          <Icon v-if="testing" icon="lucide:loader-2" class="w-3.5 h-3.5 animate-spin text-sky-400" />
          <Icon v-else icon="lucide:zap" class="w-3.5 h-3.5 text-amber-400" />
          <span>{{ testing ? 'Menguji...' : 'Test Koneksi' }}</span>
        </button>

        <div class="flex items-center space-x-2">
          <button
            type="button"
            @click="$emit('close')"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded-lg text-xs transition"
          >
            Batal
          </button>
          <button
            type="button"
            @click="handleSave"
            class="px-4 py-1.5 bg-boba-accent hover:bg-boba-accent-hover text-white rounded-lg text-xs font-medium shadow-md transition"
          >
            Simpan Koneksi
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, watch, computed } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useDbmsStore } from '../stores/dbmsStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import type { DbConnectionConfig } from '../types/index.js';

const props = defineProps<{
  isOpen: boolean;
  dbConfig?: DbConnectionConfig | null;
}>();

const emit = defineEmits(['close', 'saved']);

const vaultStore = useVaultStore();
const dbmsStore = useDbmsStore();
const dialogStore = useDialogStore();

const engines = [
  { id: 'mysql', label: 'MySQL', icon: 'logos:mysql', defaultPort: 3306, defaultUser: 'root' },
  { id: 'postgres', label: 'PostgreSQL', icon: 'logos:postgresql', defaultPort: 5432, defaultUser: 'postgres' },
  { id: 'sqlite', label: 'SQLite', icon: 'logos:sqlite', defaultPort: 0, defaultUser: '' },
  { id: 'redis', label: 'Redis', icon: 'logos:redis', defaultPort: 6379, defaultUser: '' },
  { id: 'mongodb', label: 'MongoDB', icon: 'logos:mongodb-icon', defaultPort: 27017, defaultUser: '', disabled: true },
] as const;

const form = ref<DbConnectionConfig>({
  id: '',
  name: '',
  engine: 'mysql',
  host: '127.0.0.1',
  port: 3306,
  username: 'root',
  password: '',
  database: '',
  ssl: false,
  sqlite_path: '',
  ssh_tunnel_enabled: false,
  ssh_session_id: '',
  folder_id: null,
  color: '',
});

const dbFolders = computed(() => (vaultStore.vault?.folders || []).filter(f => f.type === 'db'));
const colorOptions = [
  { id: '', label: 'Default', bg: 'bg-slate-500' },
  { id: 'emerald', label: 'Emerald', bg: 'bg-emerald-400' },
  { id: 'sky', label: 'Sky', bg: 'bg-sky-400' },
  { id: 'amber', label: 'Amber', bg: 'bg-amber-400' },
  { id: 'rose', label: 'Rose', bg: 'bg-rose-400' },
  { id: 'purple', label: 'Purple', bg: 'bg-purple-400' },
  { id: 'indigo', label: 'Indigo', bg: 'bg-indigo-400' },
  { id: 'cyan', label: 'Cyan', bg: 'bg-cyan-400' },
];

const testing = ref(false);
const testResult = ref<{ success: boolean; message: string } | null>(null);
const showPassword = ref(false);

function selectEngine(engId: any) {
  form.value.engine = engId;
  const eng = engines.find(e => e.id === engId);
  if (eng) {
    if (eng.defaultPort > 0) form.value.port = eng.defaultPort;
    if (eng.defaultUser) form.value.username = eng.defaultUser;
  }
}

watch(
  () => props.isOpen,
  (open) => {
    if (open) {
      showPassword.value = false;
      testResult.value = null;
      if (props.dbConfig && props.dbConfig.id) {
        form.value = JSON.parse(JSON.stringify(props.dbConfig));
      } else {
        form.value = {
          id: `db_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`,
          name: '',
          engine: 'mysql',
          host: '127.0.0.1',
          port: 3306,
          username: 'root',
          password: '',
          database: '',
          ssl: false,
          sqlite_path: '',
          ssh_tunnel_enabled: false,
          ssh_session_id: '',
          folder_id: props.dbConfig?.folder_id || null,
          color: '',
        };
      }
    }
  }
);

const sqliteFileInputRef = ref<HTMLInputElement | null>(null);

async function browseSqliteFile() {
  try {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [
        {
          name: 'SQLite Database',
          extensions: ['db', 'sqlite', 'sqlite3', 'db3', 's3db'],
        },
        {
          name: 'All Files',
          extensions: ['*'],
        },
      ],
    });

    if (selected && typeof selected === 'string') {
      form.value.sqlite_path = selected;
      if (!form.value.name) {
        const parts = selected.replace(/\\/g, '/').split('/');
        const fileName = parts[parts.length - 1] || 'SQLite DB';
        form.value.name = fileName;
      }
      return;
    }
  } catch {
    // Fallback if plugin-dialog is not active
  }

  sqliteFileInputRef.value?.click();
}

function handleSqliteFileSelected(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;

  const path = (file as any).path || file.name;
  form.value.sqlite_path = path;
  if (!form.value.name) {
    form.value.name = file.name.replace(/\.[^/.]+$/, '') || 'SQLite DB';
  }
  input.value = '';
}

async function handleTestConnection() {
  if (!form.value.name) form.value.name = `${form.value.engine.toUpperCase()} Test`;
  testing.value = true;
  testResult.value = null;

  try {
    const res = await tauriBridge.dbmsTestConnection(form.value);
    testResult.value = { success: true, message: res };
  } catch (err: any) {
    testResult.value = { success: false, message: String(err?.message || err) };
  } finally {
    testing.value = false;
  }
}

async function handleSave() {
  if (!form.value.name.trim()) {
    await dialogStore.alert({
      title: 'Nama Koneksi Diperlukan',
      description: 'Harap berikan nama untuk koneksi database ini.',
      variant: 'error',
    });
    return;
  }

  if (form.value.engine === 'sqlite' && !form.value.sqlite_path?.trim()) {
    await dialogStore.alert({
      title: 'Path SQLite Diperlukan',
      description: 'Harap tentukan path file database SQLite lokal.',
      variant: 'error',
    });
    return;
  }

  await dbmsStore.saveDatabase(form.value);
  emit('saved', form.value);
  emit('close');
}
</script>
