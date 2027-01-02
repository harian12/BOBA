<template>
  <Teleport to="body">
    <div
      v-if="isOpen"
      class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-3"
      @click.self="requestClose"
    >
      <div class="bg-[#131722] border border-[#2a334a] rounded-xl shadow-2xl w-full max-w-3xl max-h-[90vh] flex flex-col overflow-hidden text-slate-200">
        <header class="px-4 py-3 border-b border-[#232b3e] flex items-center justify-between bg-[#151a27]">
          <h3 class="text-sm font-bold text-slate-100">{{ initialProfile ? 'Edit Profil Deploy' : 'Profil Deploy Baru' }}</h3>
          <button @click="requestClose" class="text-slate-400 hover:text-rose-400 cursor-pointer">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </header>

        <div class="flex-1 overflow-y-auto p-4 space-y-4 text-xs">
          <div v-if="errorMsg" class="bg-rose-950/60 border border-rose-700/60 rounded-lg px-3 py-2 text-rose-200">{{ errorMsg }}</div>
          <div v-if="risks.length > 0" class="bg-amber-950/40 border border-amber-700/60 rounded-lg px-3 py-2 text-amber-200 space-y-1">
            <div class="font-semibold">Peringatan Perintah Berisiko:</div>
            <ul class="list-disc pl-4 text-[11px]"><li v-for="(r, i) in risks" :key="i">{{ r }}</li></ul>
          </div>

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Nama Profil</label>
              <input v-model="form.name" placeholder="API Produksi" class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5" />
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Stack Preset</label>
              <div class="flex gap-2">
                <select v-model="form.preset" class="flex-1 bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5">
                  <option v-for="p in DEPLOY_PRESETS" :key="p.id" :value="p.id">{{ p.label }}</option>
                </select>
                <button type="button" @click="applyPresetSteps" class="px-2.5 py-1 rounded-lg bg-[#1e2638] hover:bg-[#28334a] text-indigo-300 text-[11px] cursor-pointer">Muat Step</button>
              </div>
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Path Aplikasi (Absolut)</label>
              <input v-model="form.app_path" placeholder="/var/www/myapp" class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Branch Git</label>
              <input v-model="form.branch" placeholder="main" class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">Health Check URL (Opsional)</label>
              <input v-model="form.health_check_url" placeholder="http://127.0.0.1:3000/health" class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
            </div>
            <div>
              <label class="block text-[11px] text-slate-300 mb-1">HTTP Status Diharapkan</label>
              <input v-model.number="form.health_check_expect_status" type="number" class="w-full bg-[#0b0e15] border border-[#2a334a] rounded-lg px-2.5 py-1.5 font-mono" />
            </div>
          </div>

          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <div class="font-semibold text-indigo-300">Pipeline Steps</div>
              <button type="button" @click="addStep" class="px-2.5 py-1 rounded bg-indigo-950/60 hover:bg-indigo-900/70 border border-indigo-700/60 text-indigo-200 text-[11px] cursor-pointer">+ Tambah Step</button>
            </div>
            <div v-for="(st, idx) in form.steps" :key="st.id" class="bg-[#0d111a] border border-[#20293e] rounded-lg p-2.5 space-y-2">
              <div class="flex items-center gap-2">
                <input type="checkbox" v-model="st.enabled" class="rounded bg-[#0a0d14] border-[#33405c] text-indigo-500" />
                <input v-model="st.label" placeholder="Nama step" class="flex-1 bg-[#141926] border border-[#28334a] rounded px-2 py-1 text-xs" />
                <button type="button" @click="moveStep(idx, -1)" :disabled="idx === 0" class="px-1.5 py-0.5 rounded bg-[#182032] disabled:opacity-30 cursor-pointer">↑</button>
                <button type="button" @click="moveStep(idx, 1)" :disabled="idx === form.steps.length - 1" class="px-1.5 py-0.5 rounded bg-[#182032] disabled:opacity-30 cursor-pointer">↓</button>
                <button type="button" @click="form.steps.splice(idx, 1)" class="px-1.5 py-0.5 rounded text-rose-400 hover:bg-rose-950/50 cursor-pointer">✕</button>
              </div>
              <input v-model="st.command" placeholder="Perintah shell" class="w-full bg-[#090c13] border border-[#242e45] rounded px-2.5 py-1 font-mono text-[11px]" />
              <div class="flex gap-4 text-[10px] text-slate-400">
                <label class="inline-flex items-center gap-1 cursor-pointer">
                  <input type="checkbox" v-model="st.continue_on_error" class="rounded" />
                  <span>Lanjut walau gagal</span>
                </label>
                <label class="inline-flex items-center gap-1 cursor-pointer">
                  <input type="checkbox" v-model="st.use_sudo" class="rounded" />
                  <span>Jalankan dengan sudo -n</span>
                </label>
              </div>
            </div>
          </div>
        </div>

        <footer class="px-4 py-3 border-t border-[#232b3e] bg-[#151a27] flex justify-end gap-2">
          <button @click="requestClose" class="px-3 py-1.5 rounded-lg bg-[#1e2436] text-xs cursor-pointer">Batal</button>
          <button @click="submit" class="px-4 py-1.5 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-xs font-semibold cursor-pointer">Simpan Profil</button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { useDialogStore } from '../stores/dialogStore.js';
import {
  DEPLOY_PRESETS,
  createStepsForPreset,
  validateDeployProfile,
  assessDeployCommandRisks,
  type DeployProfile,
} from '../utils/deployProfiles.js';

const dialogStore = useDialogStore();

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  initialProfile: DeployProfile | null;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'save', profile: DeployProfile): void;
}>();

const errorMsg = ref('');
const initialSnapshot = ref('');
const form = ref<DeployProfile>({
  id: '',
  session_id: '',
  name: '',
  preset: 'laravel',
  app_path: '/var/www/app',
  branch: 'main',
  use_flock: true,
  lock_timeout_sec: 900,
  health_check_url: '',
  health_check_expect_status: 200,
  steps: createStepsForPreset('laravel'),
  created_at: new Date().toISOString(),
  updated_at: new Date().toISOString(),
});

const risks = computed(() => assessDeployCommandRisks(form.value.steps));

watch(
  () => props.isOpen,
  (val) => {
    if (!val) return;
    errorMsg.value = '';
    if (props.initialProfile) {
      form.value = JSON.parse(JSON.stringify(props.initialProfile));
    } else {
      const now = new Date().toISOString();
      form.value = {
        id: `dp_${Date.now().toString(36)}`,
        session_id: props.sessionId,
        name: '',
        preset: 'laravel',
        app_path: '/var/www/app',
        branch: 'main',
        use_flock: true,
        lock_timeout_sec: 900,
        health_check_url: '',
        health_check_expect_status: 200,
        steps: createStepsForPreset('laravel'),
        created_at: now,
        updated_at: now,
      };
    }
    initialSnapshot.value = JSON.stringify(form.value);
  },
  { immediate: true },
);

const isDirty = computed(() => Boolean(initialSnapshot.value) && JSON.stringify(form.value) !== initialSnapshot.value);

async function requestClose() {
  if (isDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Buang Perubahan Profil?',
      description: 'Perubahan pada profil deploy belum disimpan. Tetap tutup form?',
      confirmText: 'Buang',
      isDestructive: true,
    });
    if (!ok) return;
  }
  emit('close');
}

function applyPresetSteps() {
  form.value.steps = createStepsForPreset(form.value.preset);
}

function addStep() {
  form.value.steps.push({
    id: `st_custom_${Date.now().toString(36)}`,
    label: 'Step Baru',
    command: '',
    enabled: true,
  });
}

function moveStep(idx: number, delta: number) {
  const target = idx + delta;
  if (target < 0 || target >= form.value.steps.length) return;
  const copy = [...form.value.steps];
  const [item] = copy.splice(idx, 1);
  if (item) copy.splice(target, 0, item);
  form.value.steps = copy;
}

function submit() {
  const payload: DeployProfile = {
    ...form.value,
    name: form.value.name.trim(),
    app_path: form.value.app_path.trim(),
    branch: form.value.branch.trim(),
    health_check_url: (form.value.health_check_url || '').trim() || undefined,
    updated_at: new Date().toISOString(),
  };
  const errs = validateDeployProfile(payload);
  if (errs.length > 0) {
    errorMsg.value = errs.join(' ');
    return;
  }
  emit('save', payload);
}

defineExpose({ requestClose });
</script>
