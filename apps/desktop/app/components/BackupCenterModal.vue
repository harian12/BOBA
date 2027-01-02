<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4"
    @click.self="$emit('close')"
    @click.stop
  >
    <div
      class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-6xl h-[92vh] flex flex-col overflow-hidden text-slate-200 select-none"
      @click.stop
    >
      <!-- Header -->
      <header class="bg-[#141824] border-b border-[#262c3d] px-4 py-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div class="flex items-center gap-3 min-w-0">
          <div class="w-9 h-9 rounded-lg bg-amber-950/60 border border-amber-600/40 text-amber-300 flex items-center justify-center shrink-0">
            <Icon icon="lucide:archive-restore" class="w-5 h-5" />
          </div>
          <div class="min-w-0">
            <h2 class="text-sm font-bold text-slate-100">Pusat Backup &amp; Restore Terjadwal</h2>
            <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle }}</p>
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <label class="inline-flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
            <input type="checkbox" v-model="useSudo" class="rounded bg-[#0c1018] border-[#33405c] text-amber-500" />
            <span>sudo</span>
          </label>
          <input
            v-if="useSudo"
            v-model="sudoPass"
            type="password"
            autocomplete="off"
            placeholder="Password sudo"
            class="w-36 bg-[#161c2a] border border-[#2a334a] rounded-lg px-2 py-1 text-[11px] font-mono"
          />
          <button
            @click="isGuideOpen = !isGuideOpen"
            :class="[
              'h-8 px-2.5 border rounded-lg text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer',
              isGuideOpen ? 'bg-amber-600/20 border-amber-500/60 text-amber-200' : 'bg-[#1e2333] border-[#2e374d] text-slate-300'
            ]"
          >
            <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
            <span>Panduan</span>
          </button>
          <button
            @click="refreshStatus"
            :disabled="isLoading"
            class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-xs inline-flex items-center gap-1.5 cursor-pointer"
          >
            <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin' : '']" />
            <span>Refresh</span>
          </button>
          <button @click="$emit('close')" class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg cursor-pointer">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>
      </header>

      <BackupGuidePanel v-if="isGuideOpen" />

      <div v-if="errorMsg" class="px-4 py-2 bg-rose-950/50 border-b border-rose-800/60 text-xs text-rose-200 shrink-0">{{ errorMsg }}</div>
      <div v-else-if="status && status.warnings.length > 0" class="px-4 py-1.5 bg-amber-950/30 border-b border-amber-800/40 text-[11px] text-amber-200 shrink-0">
        <span v-for="(w, i) in status.warnings" :key="i" class="mr-4">• {{ w }}</span>
      </div>

      <!-- Tabs -->
      <div class="px-4 border-b border-[#222a3d] bg-[#10141f] flex items-center justify-between gap-2 shrink-0 text-xs">
        <div class="flex items-center gap-1 pt-1">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            @click="activeTab = tab.id"
            :class="[
              'px-3 py-2 rounded-t-lg font-medium border border-b-0 cursor-pointer',
              activeTab === tab.id ? 'bg-[#0b0e15] text-amber-200 border-[#222a3d]' : 'bg-transparent text-slate-400 border-transparent hover:text-slate-200'
            ]"
          >{{ tab.label }}</button>
        </div>
        <div class="text-[11px] font-mono text-slate-400">
          Disk: <span :class="(status?.env.diskUsedPercent || 0) >= 90 ? 'text-rose-300 font-bold' : 'text-emerald-300'">{{ status?.env.diskAvailHuman || '-' }} bebas ({{ status?.env.diskUsedPercent || 0 }}%)</span>
        </div>
      </div>

      <!-- Content -->
      <div class="flex-1 overflow-y-auto p-4 bg-[#0b0e15] text-xs">
        <!-- Tab 1: Jobs -->
        <div v-if="activeTab === 'jobs'" class="space-y-3">
          <div class="flex justify-between items-center">
            <div class="text-[11px] text-slate-400">Job berjalan lewat cron server (24/7 meski laptop mati) dengan file secret mode 0600.</div>
            <button @click="openNewJob" class="px-3 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 text-white font-semibold cursor-pointer">+ Tambah Job Backup</button>
          </div>
          <div v-if="!status || status.jobs.length === 0" class="text-center text-slate-400 py-12 px-4 border border-dashed border-[#232b3e] rounded-xl space-y-2">
            <div class="font-semibold text-slate-200">Belum Ada Job Backup Terjadwal</div>
            <p class="max-w-lg mx-auto text-[11px] text-slate-500 leading-relaxed">
              Klik <strong class="text-amber-300">+ Tambah Job Backup</strong> untuk menjadwalkan backup otomatis file/folder atau database (SQLite, MySQL, PostgreSQL) via cron server. Bila ingin menyimpan salinan ke cloud, tambahkan target S3 atau Cloudflare R2 di tab <strong>Storage</strong> terlebih dahulu.
            </p>
          </div>
          <div v-else class="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div v-for="job in status.jobs" :key="job.id" class="bg-[#111622] border border-[#222b40] rounded-xl p-3.5 space-y-2.5">
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0">
                  <div class="font-bold text-slate-100 flex items-center gap-2">
                    <span>{{ job.name }}</span>
                    <span class="text-[10px] font-mono px-1.5 py-0.2 rounded bg-[#1b2336] text-amber-300">{{ job.sourceType }}</span>
                    <span v-if="job.encrypt" class="text-[10px] px-1.5 py-0.2 rounded bg-emerald-950/60 text-emerald-300 border border-emerald-800/50">AES-256</span>
                  </div>
                  <div class="text-[11px] font-mono text-slate-400 mt-0.5">{{ job.id }} · {{ describeBackupSchedule(job.schedule) }}</div>
                </div>
                <span class="px-2 py-0.5 rounded-full text-[10px]" :class="job.enabled ? 'bg-emerald-950/70 text-emerald-300 border border-emerald-700/50' : 'bg-slate-800 text-slate-400'">
                  {{ job.enabled ? 'Aktif' : 'Nonaktif' }}
                </span>
              </div>
              <div class="text-[11px] text-slate-400">
                Retensi: {{ job.keepLast }} terakhir / {{ job.keepDays }} hari · Target: <span class="font-mono text-slate-200">{{ job.storageTargetId }}</span>
              </div>
              <div v-if="latestHistoryFor(job.id)" class="text-[10px] font-mono px-2 py-1 rounded bg-[#0a0d14] border border-[#1d2538]" :class="latestHistoryFor(job.id)!.status === 'success' ? 'text-emerald-300' : 'text-rose-300'">
                Terakhir: {{ latestHistoryFor(job.id)!.status }} · {{ formatBackupBytes(latestHistoryFor(job.id)!.sizeBytes) }} · {{ latestHistoryFor(job.id)!.durationSec }}s
              </div>
              <div class="flex flex-wrap gap-1.5 pt-1 border-t border-[#1e2638]">
                <button @click="runJobNow(job)" :disabled="busyJobs.has(job.id)" class="px-2.5 py-1 rounded bg-emerald-950/60 hover:bg-emerald-900/70 border border-emerald-700/50 text-emerald-200 text-[11px] cursor-pointer">Jalankan Sekarang</button>
                <button @click="viewArchivesFor(job)" class="px-2.5 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-cyan-300 text-[11px] cursor-pointer">Arsip</button>
                <button @click="openEditJob(job)" class="px-2.5 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-slate-200 text-[11px] cursor-pointer">Edit</button>
                <button @click="deleteJob(job)" class="px-2.5 py-1 rounded bg-rose-950/50 hover:bg-rose-900/70 text-rose-300 text-[11px] cursor-pointer">Hapus</button>
              </div>
            </div>
          </div>
        </div>

        <!-- Tab 2: Archives & Restore -->
        <div v-else-if="activeTab === 'archives'" class="space-y-3">
          <div class="flex items-center gap-2">
            <select v-model="selectedArchiveJobId" @change="loadArchives" class="bg-[#151a27] border border-[#2a334a] rounded-lg px-2.5 py-1.5 text-slate-200">
              <option value="">Pilih job...</option>
              <option v-for="j in status?.jobs || []" :key="j.id" :value="j.id">{{ j.name }} ({{ j.id }})</option>
            </select>
            <button @click="loadArchives" :disabled="!selectedArchiveJobId" class="px-2.5 py-1.5 rounded-lg bg-[#1e2333] border border-[#2e374d] text-slate-200 cursor-pointer">Muat Ulang</button>
          </div>
          <div v-if="archives.length === 0" class="text-center text-slate-500 py-12">Belum ada arsip ditemukan untuk job ini.</div>
          <div v-else class="overflow-x-auto border border-[#1e2638] rounded-xl">
            <table class="w-full text-left">
              <thead class="bg-[#121725] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
                <tr>
                  <th class="px-3 py-2">Nama File</th>
                  <th class="px-3 py-2">Lokasi</th>
                  <th class="px-3 py-2 text-right">Ukuran</th>
                  <th class="px-3 py-2">Waktu</th>
                  <th class="px-3 py-2 text-right">Aksi</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[#181f30]">
                <tr v-for="ar in archives" :key="ar.location + ':' + ar.filename">
                  <td class="px-3 py-2 font-mono text-slate-100">
                    {{ ar.filename }}
                    <span v-if="ar.encrypted" class="ml-1 text-[9px] px-1 rounded bg-emerald-950/60 text-emerald-300">ENC</span>
                  </td>
                  <td class="px-3 py-2 uppercase text-[10px]" :class="ar.location === 'remote' ? 'text-cyan-300' : 'text-amber-300'">{{ ar.location }}</td>
                  <td class="px-3 py-2 text-right font-mono">{{ ar.sizeLabel }}</td>
                  <td class="px-3 py-2 font-mono text-slate-400">{{ ar.modifiedAt }}</td>
                  <td class="px-3 py-2 text-right">
                    <div v-if="ar.location === 'local'" class="inline-flex gap-1">
                      <button @click="verifyArchive(ar)" :disabled="isActionBusy" class="px-2 py-0.5 rounded bg-[#182135] hover:bg-[#22304c] disabled:opacity-40 text-emerald-300 text-[10px] cursor-pointer">Verifikasi</button>
                      <button @click="restoreToStaging(ar)" :disabled="isActionBusy" class="px-2 py-0.5 rounded bg-amber-950/60 hover:bg-amber-900/70 disabled:opacity-40 border border-amber-700/50 text-amber-200 text-[10px] cursor-pointer">Restore Staging</button>
                    </div>
                    <span v-else class="text-[10px] text-slate-500">Remote S3/R2</span>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <!-- Tab 3: History -->
        <div v-else-if="activeTab === 'history'" class="overflow-x-auto border border-[#1e2638] rounded-xl">
          <table class="w-full text-left">
            <thead class="bg-[#121725] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
              <tr>
                <th class="px-3 py-2">Job</th>
                <th class="px-3 py-2">Status</th>
                <th class="px-3 py-2">Arsip</th>
                <th class="px-3 py-2 text-right">Ukuran</th>
                <th class="px-3 py-2 text-right">Durasi</th>
                <th class="px-3 py-2">Pesan</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-[#181f30]">
              <tr v-for="(h, i) in status?.history || []" :key="i">
                <td class="px-3 py-2 font-mono text-slate-200">{{ h.jobId }}</td>
                <td class="px-3 py-2">
                  <span class="px-1.5 py-0.5 rounded text-[10px]" :class="h.status === 'success' ? 'bg-emerald-950/70 text-emerald-300' : 'bg-rose-950/70 text-rose-300'">{{ h.status }}</span>
                </td>
                <td class="px-3 py-2 font-mono text-slate-300">{{ h.archiveName }}</td>
                <td class="px-3 py-2 text-right font-mono">{{ formatBackupBytes(h.sizeBytes) }}</td>
                <td class="px-3 py-2 text-right font-mono">{{ h.durationSec }}s</td>
                <td class="px-3 py-2 text-slate-400">{{ h.message }}</td>
              </tr>
              <tr v-if="!status || status.history.length === 0">
                <td colspan="6" class="px-3 py-8 text-center text-slate-500">Belum ada riwayat eksekusi backup.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <!-- Tab 4: Storage Targets -->
        <div v-else class="space-y-4">
          <div class="flex flex-wrap gap-2 text-[11px] font-mono">
            <span class="px-2 py-1 rounded border" :class="status?.env.hasRclone ? 'border-emerald-700/50 text-emerald-300 bg-emerald-950/30' : 'border-slate-700 text-slate-400'">rclone: {{ status?.env.hasRclone ? 'OK' : 'Belum' }}</span>
            <span class="px-2 py-1 rounded border" :class="status?.env.hasMysqldump || status?.env.hasMariadbDump ? 'border-emerald-700/50 text-emerald-300 bg-emerald-950/30' : 'border-slate-700 text-slate-400'">mysqldump: {{ status?.env.hasMysqldump || status?.env.hasMariadbDump ? 'OK' : 'Belum' }}</span>
            <span class="px-2 py-1 rounded border" :class="status?.env.hasPgDump ? 'border-emerald-700/50 text-emerald-300 bg-emerald-950/30' : 'border-slate-700 text-slate-400'">pg_dump: {{ status?.env.hasPgDump ? 'OK' : 'Belum' }}</span>
            <span class="px-2 py-1 rounded border" :class="status?.env.hasOpenssl ? 'border-emerald-700/50 text-emerald-300 bg-emerald-950/30' : 'border-slate-700 text-slate-400'">openssl: {{ status?.env.hasOpenssl ? 'OK' : 'Belum' }}</span>
          </div>

          <div class="bg-[#111622] border border-[#222b40] rounded-xl p-3.5 space-y-2.5">
            <div class="font-semibold text-amber-300">Tambah / Perbarui Target S3 / Cloudflare R2 (via rclone)</div>
            <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
              <input v-model="newTarget.id" placeholder="ID (mis. r2prod)" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
              <input v-model="newTarget.name" placeholder="Nama (mis. Cloudflare R2)" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5" />
              <input v-model="newTarget.bucket" placeholder="Bucket" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
              <input v-model="newTarget.endpointUrl" placeholder="https://<acct>.r2.cloudflarestorage.com" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono sm:col-span-2" />
              <input v-model="newTarget.region" placeholder="Region (auto)" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
              <input v-model="newTargetAccessKey" placeholder="Access Key ID" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
              <input v-model="newTargetSecretKey" type="password" autocomplete="off" placeholder="Secret Access Key" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
              <button @click="saveTarget" :disabled="isActionBusy" class="px-3 py-1.5 rounded bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white font-semibold cursor-pointer">Simpan Target</button>
            </div>
          </div>

          <div class="space-y-2">
            <div v-for="t in allTargets" :key="t.id" class="bg-[#111622] border border-[#222b40] rounded-lg px-3.5 py-2.5 flex items-center justify-between gap-2">
              <div>
                <div class="font-semibold text-slate-100">{{ t.name }} <span class="text-[10px] font-mono text-amber-300">({{ t.type }})</span></div>
                <div class="text-[11px] font-mono text-slate-400">{{ t.type === 'local' ? t.localDir : `${t.bucket} @ ${t.endpointUrl || t.region || 'default'}` }}</div>
              </div>
              <button @click="testTarget(t)" :disabled="isActionBusy" class="px-2.5 py-1 rounded bg-[#182135] hover:bg-[#22304c] disabled:opacity-40 text-emerald-300 text-[11px] cursor-pointer">Uji Koneksi</button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <BackupJobFormModal
      :is-open="isJobFormOpen"
      :initial-job="editingJob"
      :targets="allTargets"
      :is-saving="isSavingJob"
      :save-error="jobSaveError"
      @close="isJobFormOpen = false"
      @save="handleSaveJob"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import BackupGuidePanel from './BackupGuidePanel.vue';
import BackupJobFormModal from './BackupJobFormModal.vue';
import {
  buildBackupEnvCheckCommand,
  buildUpsertBackupJobCommand,
  buildDeleteBackupJobCommand,
  buildRunBackupJobNowCommand,
  buildSaveStorageTargetCommand,
  buildListArchivesCommand,
  buildVerifyArchiveCommand,
  buildRestoreFilesToStagingCommand,
  buildStorageTestCommand,
  parseBackupCenterStatus,
  parseArchiveList,
  describeBackupSchedule,
  validateBackupJob,
  formatBackupBytes,
  type BackupCenterStatus,
  type BackupJobConfig,
  type BackupStorageTarget,
  type BackupArchiveItem,
} from '../utils/backupCenter.js';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  hostTitle: string;
  initialUseSudo?: boolean;
}>();

const emit = defineEmits(['close']);
const dialogStore = useDialogStore();

const isGuideOpen = ref(false);
const isLoading = ref(false);
const isActionBusy = ref(false);
const errorMsg = ref('');
const useSudo = ref(Boolean(props.initialUseSudo));
const sudoPass = ref('');
const activeTab = ref<'jobs' | 'archives' | 'history' | 'targets'>('jobs');
const status = ref<BackupCenterStatus | null>(null);
const busyJobs = ref<Set<string>>(new Set());

const isJobFormOpen = ref(false);
const editingJob = ref<BackupJobConfig | null>(null);
const isSavingJob = ref(false);
const jobSaveError = ref('');

const selectedArchiveJobId = ref('');
const archives = ref<BackupArchiveItem[]>([]);

const newTarget = ref<BackupStorageTarget>({
  id: '',
  name: '',
  type: 's3_rclone',
  endpointUrl: '',
  region: 'auto',
  bucket: '',
  prefix: '',
  hasCredentials: false,
});
const newTargetAccessKey = ref('');
const newTargetSecretKey = ref('');

let fetchSeq = 0;

const tabs = [
  { id: 'jobs' as const, label: 'Jobs Terjadwal' },
  { id: 'archives' as const, label: 'Arsip & Restore' },
  { id: 'history' as const, label: 'Riwayat Eksekusi' },
  { id: 'targets' as const, label: 'Target Storage' },
];

const isRootEffective = computed(() => status.value?.env.isRoot ?? (!useSudo.value ? false : true));
const allTargets = computed<BackupStorageTarget[]>(() => {
  const localDefault: BackupStorageTarget = {
    id: 'local-default',
    name: 'Disk Server Lokal',
    type: 'local',
    localDir: isRootEffective.value ? '/var/backups/boba-center' : '$HOME/.boba-backup/archives',
    hasCredentials: false,
  };
  const list = status.value?.targets || [];
  return list.some((t) => t.id === 'local-default') ? list : [localDefault, ...list];
});

function latestHistoryFor(jobId: string) {
  return status.value?.history.find((h) => h.jobId === jobId) || null;
}

async function execSudo(cmd: string): Promise<string> {
  return await tauriBridge.sshExecSudoCommand(
    props.sessionId,
    cmd,
    useSudo.value,
    sudoPass.value || undefined,
  );
}

async function refreshStatus() {
  if (!props.sessionId) return;
  const seq = ++fetchSeq;
  isLoading.value = true;
  errorMsg.value = '';
  try {
    const cmd = buildBackupEnvCheckCommand(useSudo.value && !sudoPass.value, isRootEffective.value);
    const out = await execSudo(cmd);
    if (seq !== fetchSeq) return;
    status.value = parseBackupCenterStatus(out);
  } catch (err: any) {
    if (seq !== fetchSeq) return;
    errorMsg.value = `Gagal memuat status Backup Center: ${err}`;
  } finally {
    if (seq === fetchSeq) isLoading.value = false;
  }
}

function openNewJob() {
  editingJob.value = null;
  jobSaveError.value = '';
  isJobFormOpen.value = true;
}

function openEditJob(job: BackupJobConfig) {
  editingJob.value = job;
  jobSaveError.value = '';
  isJobFormOpen.value = true;
}

async function handleSaveJob(payload: { job: BackupJobConfig; dbPassword?: string; encryptionPassphrase?: string }) {
  jobSaveError.value = '';
  const target = allTargets.value.find((t) => t.id === payload.job.storageTargetId);
  if (!target) {
    jobSaveError.value = 'Target storage tidak ditemukan.';
    return;
  }
  const errs = validateBackupJob(payload.job, target);
  if (errs.length > 0) {
    jobSaveError.value = errs.join(' ');
    return;
  }
  isSavingJob.value = true;
  try {
    const cmd = buildUpsertBackupJobCommand(
      payload.job,
      target,
      { dbPassword: payload.dbPassword, encryptionPassphrase: payload.encryptionPassphrase },
      { useSudo: useSudo.value && !sudoPass.value, isRoot: isRootEffective.value },
    );
    await execSudo(cmd);
    dialogStore.showToast(`Job backup "${payload.job.name}" disimpan.`, 'success');
    isJobFormOpen.value = false;
    await refreshStatus();
  } catch (err: any) {
    jobSaveError.value = String(err);
  } finally {
    isSavingJob.value = false;
  }
}

async function runJobNow(job: BackupJobConfig) {
  const ok = await dialogStore.confirm({
    title: `Jalankan Backup "${job.name}" Sekarang?`,
    description: 'Proses backup akan langsung dimulai di background pada server.',
    confirmText: 'Jalankan',
    cancelText: 'Batal',
    isDestructive: false,
  });
  if (!ok) return;
  const next = new Set(busyJobs.value);
  next.add(job.id);
  busyJobs.value = next;
  try {
    const cmd = buildRunBackupJobNowCommand(job.id, {
      useSudo: useSudo.value && !sudoPass.value,
      isRoot: isRootEffective.value,
    });
    await execSudo(cmd);
    dialogStore.showToast(`Backup "${job.name}" dijalankan di background. Klik Refresh untuk melihat hasil.`, 'success');
  } catch (err: any) {
    dialogStore.showToast(`Gagal menjalankan backup: ${err}`, 'error');
  } finally {
    const done = new Set(busyJobs.value);
    done.delete(job.id);
    busyJobs.value = done;
  }
}

async function deleteJob(job: BackupJobConfig) {
  const ok = await dialogStore.confirm({
    title: `Hapus Job "${job.name}"?`,
    description: 'Jadwal cron dan file secret akan dihapus. Arsip backup lama tetap dipertahankan.',
    confirmText: 'Hapus Job',
    isDestructive: true,
  });
  if (!ok) return;
  try {
    const cmd = buildDeleteBackupJobCommand(job.id, {
      useSudo: useSudo.value && !sudoPass.value,
      isRoot: isRootEffective.value,
      deleteArchives: false,
    });
    await execSudo(cmd);
    dialogStore.showToast('Job backup dihapus (arsip lama aman).', 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus job: ${err}`, 'error');
  }
}

function viewArchivesFor(job: BackupJobConfig) {
  selectedArchiveJobId.value = job.id;
  activeTab.value = 'archives';
  void loadArchives();
}

async function loadArchives() {
  const job = status.value?.jobs.find((j) => j.id === selectedArchiveJobId.value);
  if (!job) return;
  const target = allTargets.value.find((t) => t.id === job.storageTargetId) || allTargets.value[0]!;
  try {
    const out = await execSudo(
      buildListArchivesCommand(job, target, { useSudo: useSudo.value && !sudoPass.value, isRoot: isRootEffective.value }),
    );
    archives.value = parseArchiveList(out);
  } catch (err: any) {
    dialogStore.showToast(`Gagal membaca daftar arsip: ${err}`, 'error');
  }
}

function resolveLocalArchivePath(job: BackupJobConfig, filename: string): string {
  const target = allTargets.value.find((t) => t.id === job.storageTargetId);
  if (target?.localDir && target.localDir.startsWith('/')) {
    const cleanDir = target.localDir.replace(/\/+$/, '');
    return `${cleanDir}/${job.id}/${filename}`;
  }
  return isRootEffective.value
    ? `/var/backups/boba-center/${job.id}/${filename}`
    : `$HOME/.boba-backup/archives/${job.id}/${filename}`;
}

async function verifyArchive(ar: BackupArchiveItem) {
  if (isActionBusy.value) return;
  const job = status.value?.jobs.find((j) => j.id === selectedArchiveJobId.value);
  if (!job) return;
  isActionBusy.value = true;
  try {
    const fullPath = resolveLocalArchivePath(job, ar.filename);
    const out = await execSudo(
      buildVerifyArchiveCommand(fullPath, {
        useSudo: useSudo.value && !sudoPass.value,
        isEncrypted: ar.encrypted,
        jobId: job.id,
        filename: ar.filename,
        isRoot: isRootEffective.value,
      }),
    );
    dialogStore.showToast(`Integritas arsip valid: ${out.trim()}`, 'success');
  } catch (err: any) {
    dialogStore.showToast(`Verifikasi gagal: ${err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function restoreToStaging(ar: BackupArchiveItem) {
  if (isActionBusy.value) return;
  const job = status.value?.jobs.find((j) => j.id === selectedArchiveJobId.value);
  if (!job) return;
  const ok = await dialogStore.confirm({
    title: 'Restore ke Folder Staging?',
    description: `Arsip ${ar.filename} akan diekstrak ke folder staging aman di /tmp/boba-restore-${job.id}-... (tidak menimpa file produksi).`,
    confirmText: 'Restore Staging',
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const fullPath = resolveLocalArchivePath(job, ar.filename);
    const out = await execSudo(
      buildRestoreFilesToStagingCommand(job.id, fullPath, ar.filename, {
        useSudo: useSudo.value && !sudoPass.value,
        isEncrypted: ar.encrypted,
        isRoot: isRootEffective.value,
      }),
    );
    dialogStore.showToast(out.trim() || 'Restore staging selesai.', 'success');
  } catch (err: any) {
    dialogStore.showToast(`Restore gagal: ${err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function saveTarget() {
  if (isActionBusy.value) return;
  isActionBusy.value = true;
  try {
    const cleaned: BackupStorageTarget = {
      ...newTarget.value,
      id: newTarget.value.id.trim(),
      name: newTarget.value.name.trim(),
      bucket: (newTarget.value.bucket || '').trim(),
      endpointUrl: (newTarget.value.endpointUrl || '').trim() || undefined,
      region: (newTarget.value.region || '').trim() || 'auto',
    };
    const cmd = buildSaveStorageTargetCommand(
      cleaned,
      newTargetAccessKey.value && newTargetSecretKey.value
        ? { accessKeyId: newTargetAccessKey.value, secretAccessKey: newTargetSecretKey.value }
        : null,
      { useSudo: useSudo.value && !sudoPass.value, isRoot: isRootEffective.value },
    );
    await execSudo(cmd);
    newTargetAccessKey.value = '';
    newTargetSecretKey.value = '';
    dialogStore.showToast('Target storage disimpan (mode 0600).', 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyimpan target: ${err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function testTarget(t: BackupStorageTarget) {
  if (isActionBusy.value) return;
  isActionBusy.value = true;
  try {
    const out = await execSudo(buildStorageTestCommand(t, { useSudo: useSudo.value && !sudoPass.value, isRoot: isRootEffective.value }));
    dialogStore.showToast(out.includes('STORAGE_OK') ? `Koneksi target "${t.name}" OK.` : out.trim(), 'success');
  } catch (err: any) {
    dialogStore.showToast(`Uji koneksi gagal: ${err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || dialogStore.isOpen) return;
  if (e.key === 'Escape') {
    e.stopPropagation();
    if (isJobFormOpen.value) {
      isJobFormOpen.value = false;
      return;
    }
    emit('close');
  }
}

watch(
  () => props.isOpen,
  (val) => {
    if (val) {
      useSudo.value = Boolean(props.initialUseSudo);
      void refreshStatus();
    } else {
      sudoPass.value = '';
      newTargetAccessKey.value = '';
      newTargetSecretKey.value = '';
    }
  },
  { immediate: true },
);

onMounted(() => window.addEventListener('keydown', handleKeydown));
onUnmounted(() => {
  sudoPass.value = '';
  newTargetAccessKey.value = '';
  newTargetSecretKey.value = '';
  window.removeEventListener('keydown', handleKeydown);
});
</script>
