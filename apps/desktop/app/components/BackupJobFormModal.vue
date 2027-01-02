<template>
  <Teleport to="body">
    <div
      v-if="isOpen"
      class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-3"
      @click.self="$emit('close')"
    >
      <div class="bg-[#131722] border border-[#2a334a] rounded-xl shadow-2xl w-full max-w-2xl max-h-[90vh] flex flex-col overflow-hidden text-slate-200">
        <header class="px-4 py-3 border-b border-[#232b3e] flex items-center justify-between bg-[#151a27]">
          <h3 class="text-sm font-bold text-slate-100">{{ initialJob ? 'Edit Job Backup' : 'Tambah Job Backup Baru' }}</h3>
          <button @click="$emit('close')" class="text-slate-400 hover:text-rose-400 cursor-pointer">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </header>

        <div class="flex-1 overflow-y-auto p-4 space-y-4 text-xs">
          <div v-if="saveError" class="bg-rose-950/60 border border-rose-700/60 rounded-lg px-3 py-2 text-rose-200">
            {{ saveError }}
          </div>

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">ID Job (huruf kecil/angka/-/_)</label>
              <input
                v-model="form.id"
                :disabled="Boolean(initialJob)"
                type="text"
                placeholder="web-harian"
                class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono text-slate-100 disabled:opacity-50"
              />
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Nama Tampilan</label>
              <input v-model="form.name" type="text" placeholder="Backup Web & Nginx" class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5 text-slate-100" />
            </div>
          </div>

          <!-- Source Section -->
          <div class="border border-[#20293e] rounded-lg p-3 space-y-2.5 bg-[#0e121b]">
            <div class="font-semibold text-amber-300">1. Sumber Backup</div>
            <div class="flex flex-wrap gap-2">
              <button
                v-for="src in sourceTypes"
                :key="src.id"
                type="button"
                @click="form.sourceType = src.id"
                :class="[
                  'px-2.5 py-1 rounded-lg border text-[11px] cursor-pointer',
                  form.sourceType === src.id
                    ? 'bg-amber-950/60 border-amber-500/60 text-amber-200'
                    : 'bg-[#151a27] border-[#263047] text-slate-400'
                ]"
              >{{ src.label }}</button>
            </div>

            <template v-if="form.sourceType === 'files'">
              <div>
                <label class="block text-[11px] text-slate-300 mb-1">Daftar Path Absolut (1 path per baris)</label>
                <textarea v-model="pathsText" rows="3" placeholder="/var/www/app&#10;/etc/nginx" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono text-slate-100"></textarea>
              </div>
              <div>
                <label class="block text-[11px] text-slate-300 mb-1">Pola Exclude (1 per baris, opsional)</label>
                <textarea v-model="excludesText" rows="2" placeholder="node_modules&#10;vendor&#10;*.log" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono text-slate-100"></textarea>
              </div>
            </template>

            <template v-else-if="form.sourceType === 'sqlite'">
              <div>
                <label class="block text-[11px] text-slate-300 mb-1">Path File SQLite</label>
                <input v-model="form.sqlitePath" type="text" placeholder="/var/www/app/database/database.sqlite" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono text-slate-100" />
              </div>
            </template>

            <template v-else>
              <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
                <div class="col-span-2">
                  <label class="block text-[11px] text-slate-300 mb-1">Host DB</label>
                  <input v-model="form.dbHost" type="text" placeholder="127.0.0.1" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
                </div>
                <div>
                  <label class="block text-[11px] text-slate-300 mb-1">Port</label>
                  <input v-model.number="form.dbPort" type="number" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
                </div>
                <div>
                  <label class="block text-[11px] text-slate-300 mb-1">User DB</label>
                  <input v-model="form.dbUser" type="text" placeholder="root" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
                </div>
              </div>
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
                <div>
                  <label class="block text-[11px] text-slate-300 mb-1">Nama Database (atau centang semua)</label>
                  <div class="flex items-center gap-2">
                    <input v-model="form.dbName" :disabled="allDatabases" type="text" placeholder="myapp_prod" class="flex-1 bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono disabled:opacity-50" />
                    <label class="inline-flex items-center gap-1 text-[10px] text-slate-300 shrink-0 cursor-pointer">
                      <input type="checkbox" v-model="allDatabases" class="rounded bg-[#0a0d14] border-[#33405c]" />
                      <span>Semua</span>
                    </label>
                  </div>
                </div>
                <div>
                  <label class="block text-[11px] text-slate-300 mb-1">Password DB (disimpan ke file 0600)</label>
                  <input v-model="dbPassword" type="password" autocomplete="off" placeholder="Kosongkan jika tetap pakai lama" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
                </div>
              </div>
            </template>
          </div>

          <!-- Schedule & Retention -->
          <div class="border border-[#20293e] rounded-lg p-3 space-y-2.5 bg-[#0e121b]">
            <div class="font-semibold text-cyan-300">2. Jadwal &amp; Retensi</div>
            <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
              <div class="sm:col-span-2">
                <label class="block text-[11px] text-slate-300 mb-1">Cron Schedule ({{ scheduleDesc }})</label>
                <input v-model="form.schedule" type="text" placeholder="0 3 * * *" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
              </div>
              <div class="flex items-end pb-1">
                <label class="inline-flex items-center gap-2 text-xs text-slate-200 cursor-pointer">
                  <input type="checkbox" v-model="form.enabled" class="rounded bg-[#0a0d14] border-[#33405c] text-emerald-500" />
                  <span>Jadwal Aktif</span>
                </label>
              </div>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div>
                <label class="block text-[11px] text-slate-300 mb-1">Simpan N Arsip Terakhir</label>
                <input v-model.number="form.keepLast" type="number" min="1" max="365" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
              </div>
              <div>
                <label class="block text-[11px] text-slate-300 mb-1">Hapus Lebih Tua Dari (hari)</label>
                <input v-model.number="form.keepDays" type="number" min="1" max="3650" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
              </div>
            </div>
          </div>

          <!-- Destination & Encryption -->
          <div class="border border-[#20293e] rounded-lg p-3 space-y-2.5 bg-[#0e121b]">
            <div class="font-semibold text-emerald-300">3. Tujuan Storage &amp; Enkripsi</div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Target Storage</label>
              <select v-model="form.storageTargetId" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 text-slate-200">
                <option v-for="t in targets" :key="t.id" :value="t.id">{{ t.name }} ({{ t.type }})</option>
              </select>
            </div>
            <div class="flex flex-wrap items-center gap-3">
              <label class="inline-flex items-center gap-2 cursor-pointer">
                <input type="checkbox" v-model="form.encrypt" class="rounded bg-[#0a0d14] border-[#33405c] text-emerald-500" />
                <span>Enkripsi Arsip (AES-256-CBC PBKDF2)</span>
              </label>
            </div>
            <div v-if="form.encrypt">
              <label class="block text-[11px] text-slate-300 mb-1">Passphrase Enkripsi (file 0600 — simpan salinan di luar server!)</label>
              <input v-model="encryptionPassphrase" type="password" autocomplete="off" placeholder="Passphrase minimal 12 karakter" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Webhook Notifikasi (opsional)</label>
              <input v-model="form.webhookUrl" type="url" placeholder="https://..." class="w-full bg-[#0a0d14] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
              <div class="flex gap-4 mt-1.5 text-[11px]">
                <label class="inline-flex items-center gap-1.5 cursor-pointer">
                  <input type="checkbox" v-model="form.notifyOnFailure" class="rounded" />
                  <span>Saat Gagal</span>
                </label>
                <label class="inline-flex items-center gap-1.5 cursor-pointer">
                  <input type="checkbox" v-model="form.notifyOnSuccess" class="rounded" />
                  <span>Saat Sukses</span>
                </label>
              </div>
            </div>
          </div>
        </div>

        <footer class="px-4 py-3 border-t border-[#232b3e] bg-[#151a27] flex justify-end gap-2">
          <button @click="$emit('close')" class="px-3 py-1.5 rounded-lg bg-[#1e2436] hover:bg-[#283148] text-xs cursor-pointer">Batal</button>
          <button
            @click="submit"
            :disabled="isSaving"
            class="px-4 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white text-xs font-semibold cursor-pointer"
          >{{ isSaving ? 'Menyimpan...' : 'Simpan Job' }}</button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { Icon } from '@iconify/vue';
import {
  describeBackupSchedule,
  validateBackupJob,
  type BackupJobConfig,
  type BackupStorageTarget,
  type BackupSourceType,
} from '../utils/backupCenter.js';

const props = defineProps<{
  isOpen: boolean;
  initialJob: BackupJobConfig | null;
  targets: BackupStorageTarget[];
  isSaving: boolean;
  saveError: string;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'save', payload: { job: BackupJobConfig; dbPassword?: string; encryptionPassphrase?: string }): void;
}>();

const sourceTypes: Array<{ id: BackupSourceType; label: string }> = [
  { id: 'files', label: 'Files / Folder' },
  { id: 'mysql', label: 'MySQL / MariaDB' },
  { id: 'postgres', label: 'PostgreSQL' },
  { id: 'sqlite', label: 'SQLite' },
];

const form = ref<BackupJobConfig>({
  id: '',
  name: '',
  enabled: true,
  schedule: '0 3 * * *',
  sourceType: 'files',
  paths: [],
  excludes: ['node_modules', '*.log'],
  dbHost: '127.0.0.1',
  dbPort: 3306,
  dbUser: 'root',
  dbName: '',
  sqlitePath: '',
  storageTargetId: 'local-default',
  encrypt: false,
  keepLast: 7,
  keepDays: 30,
  webhookUrl: '',
  notifyOnSuccess: false,
  notifyOnFailure: true,
  timeoutSeconds: 1800,
  createdAt: new Date().toISOString(),
});

const pathsText = ref('/var/www');
const excludesText = ref('node_modules\n*.log');
const allDatabases = ref(false);
const dbPassword = ref('');
const encryptionPassphrase = ref('');

const scheduleDesc = computed(() => describeBackupSchedule(form.value.schedule));

watch(
  () => props.isOpen,
  (val) => {
    if (!val) {
      dbPassword.value = '';
      encryptionPassphrase.value = '';
      return;
    }
    if (props.initialJob) {
      form.value = JSON.parse(JSON.stringify(props.initialJob));
      pathsText.value = (form.value.paths || []).join('\n');
      excludesText.value = (form.value.excludes || []).join('\n');
      allDatabases.value = form.value.dbName === '--all-databases';
    } else {
      form.value = {
        id: `bk-${Date.now().toString(36).slice(-5)}`,
        name: '',
        enabled: true,
        schedule: '0 3 * * *',
        sourceType: 'files',
        paths: [],
        excludes: ['node_modules', '*.log'],
        dbHost: '127.0.0.1',
        dbPort: 3306,
        dbUser: 'root',
        dbName: '',
        sqlitePath: '',
        storageTargetId: props.targets[0]?.id || 'local-default',
        encrypt: false,
        keepLast: 7,
        keepDays: 30,
        webhookUrl: '',
        notifyOnSuccess: false,
        notifyOnFailure: true,
        timeoutSeconds: 1800,
        createdAt: new Date().toISOString(),
      };
      pathsText.value = '/var/www';
      excludesText.value = 'node_modules\n*.log';
      allDatabases.value = false;
    }
    dbPassword.value = '';
    encryptionPassphrase.value = '';
  },
  { immediate: true },
);

watch(
  () => form.value.sourceType,
  (st) => {
    if (st === 'postgres' && form.value.dbPort === 3306) form.value.dbPort = 5432;
    if (st === 'mysql' && form.value.dbPort === 5432) form.value.dbPort = 3306;
  },
);

function submit() {
  const job: BackupJobConfig = {
    ...form.value,
    id: form.value.id.trim(),
    name: form.value.name.trim(),
    schedule: form.value.schedule.trim(),
    paths: pathsText.value.split('\n').map((s) => s.trim()).filter(Boolean),
    excludes: excludesText.value.split('\n').map((s) => s.trim()).filter(Boolean),
    dbName: allDatabases.value ? '--all-databases' : (form.value.dbName || '').trim(),
    sqlitePath: (form.value.sqlitePath || '').trim(),
    webhookUrl: (form.value.webhookUrl || '').trim() || undefined,
  };
  const target = props.targets.find((t) => t.id === job.storageTargetId);
  const errs = validateBackupJob(job, target);
  if (errs.length > 0) {
    emit('save', { job });
    return;
  }
  emit('save', {
    job,
    dbPassword: dbPassword.value || undefined,
    encryptionPassphrase: encryptionPassphrase.value || undefined,
  });
}
</script>
