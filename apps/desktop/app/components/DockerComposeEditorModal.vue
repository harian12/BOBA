<template>
  <Teleport to="body">
    <div
      v-if="isOpen"
      class="fixed inset-0 z-[75] flex items-center justify-center bg-black/75 backdrop-blur-sm p-3 sm:p-5"
      @click.self="requestClose"
      @click.stop
    >
      <div
        class="bg-[#12151e] border border-[#2a3247] rounded-xl shadow-2xl w-full max-w-4xl max-h-[92vh] flex flex-col overflow-hidden text-slate-200"
        @click.stop
      >
        <!-- Header -->
        <div class="px-4 py-3 bg-[#161a26] border-b border-[#23293a] flex items-center justify-between gap-3 shrink-0">
          <div class="flex items-center space-x-2.5 min-w-0">
            <div class="w-8 h-8 rounded-lg bg-sky-500/20 border border-sky-500/30 text-sky-400 flex items-center justify-center shrink-0">
              <Icon :icon="mode === 'create' ? 'lucide:file-plus-2' : 'lucide:file-code-2'" class="w-4 h-4" />
            </div>
            <div class="min-w-0">
              <h3 class="text-sm font-bold text-white truncate">
                {{ mode === 'create' ? 'Buat Stack Docker Compose Baru' : 'Edit Stack Docker Compose' }}
              </h3>
              <p class="text-[11px] font-mono text-slate-400 truncate">
                {{ composePath || 'Tentukan path compose.yaml absolut di server' }}
              </p>
            </div>
          </div>
          <button
            @click="requestClose"
            class="w-7 h-7 flex items-center justify-center rounded-lg text-slate-400 hover:text-white hover:bg-[#23293a] transition cursor-pointer"
          >
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>

        <!-- Body -->
        <div class="flex-1 overflow-auto p-4 space-y-3 bg-[#0d1017]">
          <div v-if="isLoading" class="py-12 text-center text-slate-400 text-xs flex items-center justify-center gap-2">
            <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin text-sky-400" />
            <span>Membaca file compose.yaml dan .env dari server...</span>
          </div>

          <template v-else>
            <!-- Override file notice -->
            <div
              v-if="mode === 'edit' && overrideFiles.length > 1"
              class="p-2.5 rounded-lg bg-sky-950/35 border border-sky-800/50 text-[11px] text-sky-200 flex items-start gap-2"
            >
              <Icon icon="lucide:info" class="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
              <span>
                Stack ini memakai {{ overrideFiles.length }} file compose ({{ overrideFiles.join(', ') }}). Editor ini mengubah file utama pertama; opsi <strong>Up -d</strong> setelah simpan tetap menyertakan seluruh file override.
              </span>
            </div>

            <!-- Truncated warning -->
            <div
              v-if="yamlTruncated || envTruncated"
              class="p-2.5 rounded-lg bg-rose-950/50 border border-rose-700/60 text-[11px] text-rose-200 flex items-start gap-2"
            >
              <Icon icon="lucide:alert-triangle" class="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
              <span>
                {{ yamlTruncated ? 'File compose.yaml melebihi batas baca 512 KiB sehingga terpotong; penyimpanan dinonaktifkan demi mencegah kehilangan data.' : 'File .env melebihi batas baca 128 KiB sehingga terpotong; penulisan .env dinonaktifkan demi mencegah kehilangan data.' }}
              </span>
            </div>

            <!-- Create Mode: Preset Picker -->
            <div v-if="mode === 'create'" class="space-y-1.5">
              <div class="text-[11px] font-semibold text-slate-400">Template Cepat (Opsional)</div>
              <div class="flex flex-wrap gap-1.5">
                <button
                  v-for="preset in COMPOSE_PRESETS"
                  :key="preset.id"
                  type="button"
                  @click="selectPreset(preset)"
                  :class="[
                    'px-2.5 py-1 rounded-lg border text-[11px] font-medium transition cursor-pointer',
                    selectedPresetId === preset.id
                      ? 'bg-sky-500/20 border-sky-500/60 text-sky-300'
                      : 'bg-[#161a26] border-[#262d40] text-slate-300 hover:border-sky-500/40'
                  ]"
                  :title="preset.description"
                >
                  {{ preset.label }}
                </button>
              </div>
            </div>

            <!-- Project Name & Compose File Path -->
            <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <div class="space-y-1">
                <label class="text-[11px] text-slate-400 font-medium">Nama Project</label>
                <input
                  v-model="projectName"
                  type="text"
                  :disabled="mode === 'edit'"
                  placeholder="mis. my-app"
                  class="w-full px-2.5 py-1.5 rounded-lg bg-[#161a26] border border-[#2a3247] text-xs font-mono text-slate-100 focus:outline-none focus:border-sky-500 disabled:opacity-60"
                />
              </div>
              <div class="sm:col-span-2 space-y-1">
                <label class="text-[11px] text-slate-400 font-medium">Path File Compose (.yml / .yaml)</label>
                <input
                  v-model="composePath"
                  type="text"
                  :disabled="mode === 'edit'"
                  placeholder="/opt/my-app/compose.yaml"
                  class="w-full px-2.5 py-1.5 rounded-lg bg-[#161a26] border border-[#2a3247] text-xs font-mono text-slate-100 focus:outline-none focus:border-sky-500 disabled:opacity-60"
                />
              </div>
            </div>

            <!-- Editor Tabs -->
            <div class="flex items-center justify-between gap-2 border-b border-[#22283a] pb-2">
              <div class="flex items-center space-x-1.5">
                <button
                  type="button"
                  @click="editorTab = 'yaml'"
                  :class="[
                    'px-3 py-1 rounded-md text-xs font-mono font-medium transition cursor-pointer',
                    editorTab === 'yaml'
                      ? 'bg-sky-500/20 text-sky-300 border border-sky-500/40'
                      : 'text-slate-400 hover:text-slate-200 border border-transparent'
                  ]"
                >
                  compose.yaml
                </button>
                <button
                  type="button"
                  @click="editorTab = 'env'"
                  :class="[
                    'px-3 py-1 rounded-md text-xs font-mono font-medium transition flex items-center gap-1.5 cursor-pointer',
                    editorTab === 'env'
                      ? 'bg-amber-500/20 text-amber-300 border border-amber-500/40'
                      : 'text-slate-400 hover:text-slate-200 border border-transparent'
                  ]"
                >
                  <span>.env</span>
                  <span v-if="secretCount > 0" class="text-[10px] px-1.5 rounded-full bg-amber-950 text-amber-300 border border-amber-700/50">
                    {{ secretCount }} rahasia
                  </span>
                </button>
              </div>

              <button
                type="button"
                @click="validateYaml"
                :disabled="isValidating || isSaving || loadFailed || yamlTruncated"
                class="px-2.5 py-1 rounded-md bg-[#1a2030] hover:bg-[#242c42] border border-[#2f3952] text-xs text-slate-200 transition inline-flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
              >
                <Icon :icon="isValidating ? 'lucide:loader-2' : 'lucide:shield-check'" :class="['w-3.5 h-3.5 text-emerald-400', isValidating ? 'animate-spin' : '']" />
                <span>Validasi (config -q)</span>
              </button>
            </div>

            <!-- YAML Editor -->
            <div v-if="editorTab === 'yaml'" class="space-y-1.5">
              <textarea
                v-model="yamlContent"
                :disabled="loadFailed || yamlTruncated"
                spellcheck="false"
                rows="16"
                placeholder="services:&#10;  app:&#10;    image: nginx:alpine"
                class="w-full p-3 rounded-lg bg-[#090b10] border border-[#252d42] text-xs font-mono text-slate-100 leading-relaxed focus:outline-none focus:border-sky-500 resize-y disabled:opacity-50"
              ></textarea>
              <p class="text-[11px] text-slate-500">
                Saat disimpan, file lama dibackup ke <code class="text-slate-400">.boba.bak</code> dan divalidasi atomik dengan <code class="text-slate-400">docker compose config -q</code> sebelum menimpa file asli.
              </p>
            </div>

            <!-- .env Editor with Safe Masking Default -->
            <div v-else class="space-y-2">
              <div class="flex flex-wrap items-center justify-between gap-2 text-[11px] bg-amber-950/25 border border-amber-800/40 rounded-lg px-3 py-2">
                <div class="flex items-center gap-2 text-amber-200">
                  <Icon icon="lucide:lock" class="w-3.5 h-3.5 text-amber-400 shrink-0" />
                  <span>
                    {{ revealEnvSecrets ? 'Mode edit aktif: nilai rahasia terlihat di editor.' : 'Nilai sensitif (PASSWORD/PASS/SECRET/TOKEN/KEY/URI) otomatis dimasking.' }}
                  </span>
                </div>
                <button
                  type="button"
                  :disabled="loadFailed || envTruncated"
                  @click="toggleRevealEnv"
                  class="px-2 py-0.5 rounded bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-amber-200 font-medium cursor-pointer disabled:opacity-50"
                >
                  {{ revealEnvSecrets ? 'Sembunyikan Nilai' : 'Tampilkan / Edit Asli' }}
                </button>
              </div>

              <pre
                v-if="!revealEnvSecrets"
                class="w-full min-h-[240px] max-h-[340px] overflow-auto p-3 rounded-lg bg-[#090b10] border border-[#252d42] text-xs font-mono text-slate-300 leading-relaxed whitespace-pre-wrap select-text"
              >{{ maskedEnvPreview || '# File .env kosong atau belum ada. Klik "Tampilkan / Edit Asli" untuk menambahkan variabel.' }}</pre>
              <textarea
                v-else
                v-model="envContent"
                :disabled="loadFailed || envTruncated"
                @input="saveEnv = true; hasEditedEnv = true"
                spellcheck="false"
                rows="12"
                placeholder="KEY=VALUE"
                class="w-full p-3 rounded-lg bg-[#090b10] border border-amber-700/50 text-xs font-mono text-slate-100 leading-relaxed focus:outline-none focus:border-amber-400 resize-y disabled:opacity-50"
              ></textarea>

              <label class="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                <input
                  type="checkbox"
                  v-model="saveEnv"
                  :disabled="loadFailed || envTruncated || (mode === 'edit' && envExists && !hasEditedEnv && !revealEnvSecrets)"
                  class="rounded bg-[#12151e] border-slate-600 text-amber-500 focus:ring-0 disabled:opacity-50"
                />
                <span>Tulis file <code class="text-amber-300">.env</code> di folder stack (izin otomatis <code class="text-amber-300">chmod 600</code>)</span>
              </label>
            </div>

            <!-- Validation / Error Feedback -->
            <div
              v-if="validationState === 'ok'"
              class="p-2.5 rounded-lg bg-emerald-950/40 border border-emerald-700/50 text-emerald-300 text-xs flex items-center gap-2"
            >
              <Icon icon="lucide:check-circle-2" class="w-4 h-4 shrink-0" />
              <span>Konfigurasi YAML valid dan siap disimpan.</span>
            </div>
            <div
              v-else-if="errorMessage"
              class="p-2.5 rounded-lg bg-rose-950/40 border border-rose-700/50 text-rose-200 text-xs space-y-1"
            >
              <div class="font-semibold flex items-center gap-1.5 text-rose-300">
                <Icon icon="lucide:alert-circle" class="w-4 h-4 shrink-0" />
                <span>Terjadi Kesalahan</span>
              </div>
              <pre class="text-[11px] font-mono whitespace-pre-wrap break-words text-rose-200/90 max-h-36 overflow-auto">{{ errorMessage }}</pre>
            </div>
          </template>
        </div>

        <!-- Footer -->
        <div class="px-4 py-3 bg-[#161a26] border-t border-[#23293a] flex flex-col sm:flex-row sm:items-center justify-between gap-2 shrink-0">
          <label class="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
            <input
              type="checkbox"
              v-model="upAfterSave"
              class="rounded bg-[#12151e] border-slate-600 text-sky-500 focus:ring-0"
            />
            <span>Jalankan <code class="text-sky-300">up -d</code> (live stream) setelah simpan</span>
          </label>

          <div class="flex items-center justify-end gap-2">
            <button
              type="button"
              @click="requestClose"
              class="px-3 py-1.5 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-xs text-slate-300 transition cursor-pointer"
            >
              Batal
            </button>
            <button
              type="button"
              @click="saveFiles"
              :disabled="isSaving || isLoading || loadFailed || yamlTruncated"
              class="px-3.5 py-1.5 rounded-lg bg-sky-500 hover:bg-sky-400 text-slate-950 font-semibold text-xs transition inline-flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
            >
              <Icon :icon="isSaving ? 'lucide:loader-2' : 'lucide:save'" :class="['w-3.5 h-3.5', isSaving ? 'animate-spin' : '']" />
              <span>{{ upAfterSave ? 'Simpan & Up -d' : 'Simpan File' }}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge';
import { useDialogStore } from '../stores/dialogStore';
import {
  COMPOSE_PRESETS,
  buildReadComposeFilesRequest,
  buildSaveComposeFilesCommands,
  buildValidateComposeYamlCommands,
  countEnvSecretKeys,
  isValidComposeFilePath,
  maskEnvSecrets,
  parseReadComposeFiles,
  type ComposePreset,
} from '../utils/dockerCompose';
import { isValidComposeProjectName } from '../utils/shellSafe';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  useSudo: boolean;
  sudoPass: string;
  mode: 'create' | 'edit';
  initialComposePath?: string;
  initialProjectName?: string;
  initialConfigFiles?: string[];
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'saved', payload: { composePath: string; projectName: string; configFiles: string[]; upAfterSave: boolean }): void;
}>();

const dialogStore = useDialogStore();

const editorTab = ref<'yaml' | 'env'>('yaml');
const selectedPresetId = ref('');
const projectName = ref('');
const composePath = ref('');
const yamlContent = ref('');
const envContent = ref('');
const originalYaml = ref('');
const originalEnv = ref('');
const envExists = ref(false);
const hasEditedEnv = ref(false);
const revealEnvSecrets = ref(false);
const saveEnv = ref(false);
const upAfterSave = ref(false);
const loadFailed = ref(false);
const yamlTruncated = ref(false);
const envTruncated = ref(false);

const isLoading = ref(false);
const isValidating = ref(false);
const isSaving = ref(false);
const validationState = ref<'idle' | 'ok' | 'error'>('idle');
const errorMessage = ref('');
let loadFilesGen = 0;

const effSudoPrefix = computed(() => props.useSudo && !props.sudoPass);
const maskedEnvPreview = computed(() => maskEnvSecrets(envContent.value));
const secretCount = computed(() => countEnvSecretKeys(envContent.value));
const overrideFiles = computed(() => props.initialConfigFiles ?? []);
const isDirty = computed(
  () => yamlContent.value !== originalYaml.value || (saveEnv.value && envContent.value !== originalEnv.value),
);

function toggleRevealEnv() {
  revealEnvSecrets.value = !revealEnvSecrets.value;
}

function applyPreset(preset: ComposePreset) {
  selectedPresetId.value = preset.id;
  projectName.value = preset.defaultProject;
  composePath.value = `${preset.defaultDir}/compose.yaml`;
  yamlContent.value = preset.yamlTemplate;
  envContent.value = preset.envTemplate ?? '';
  originalYaml.value = preset.yamlTemplate;
  originalEnv.value = preset.envTemplate ?? '';
  saveEnv.value = Boolean(preset.envTemplate);
  hasEditedEnv.value = Boolean(preset.envTemplate);
  revealEnvSecrets.value = false;
  validationState.value = 'idle';
  errorMessage.value = '';
}

async function selectPreset(preset: ComposePreset) {
  if (isDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Ganti template?',
      description: 'Perubahan yang belum disimpan di editor akan diganti dengan template baru.',
      confirmText: 'Ganti Template',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  applyPreset(preset);
}

async function loadExistingFiles() {
  if (!props.initialComposePath) return;
  const gen = ++loadFilesGen;
  isLoading.value = true;
  loadFailed.value = false;
  yamlTruncated.value = false;
  envTruncated.value = false;
  errorMessage.value = '';
  try {
    const req = buildReadComposeFilesRequest(props.initialComposePath, effSudoPrefix.value);
    const out = await tauriBridge.sshExecSudoCommand(props.sessionId, req.command, props.useSudo, props.sudoPass);
    if (gen !== loadFilesGen) return;
    const parsed = parseReadComposeFiles(out, req.nonce);
    yamlContent.value = parsed.yaml;
    envContent.value = parsed.env;
    originalYaml.value = parsed.yaml;
    originalEnv.value = parsed.env;
    envExists.value = parsed.envExists;
    yamlTruncated.value = parsed.yamlTruncated;
    envTruncated.value = parsed.envTruncated;
    saveEnv.value = false;
    hasEditedEnv.value = false;
  } catch (err: any) {
    if (gen !== loadFilesGen) return;
    loadFailed.value = true;
    errorMessage.value = `Gagal membaca file compose: ${err?.message || err}`;
  } finally {
    if (gen === loadFilesGen) isLoading.value = false;
  }
}

function validateFormInputs(): string | null {
  if (props.mode === 'create' && !isValidComposeProjectName(projectName.value.trim())) {
    return 'Nama project harus huruf kecil, angka, "-" atau "_" (diawali huruf/angka, maks 63 karakter).';
  }
  if (!isValidComposeFilePath(composePath.value.trim())) {
    return 'Path file harus absolut (diawali "/"), tanpa "..", dan berakhiran .yml atau .yaml.';
  }
  if (!yamlContent.value.trim()) {
    return 'Isi compose.yaml tidak boleh kosong.';
  }
  if (yamlTruncated.value) {
    return 'File compose.yaml terpotong (melebihi 512 KiB) sehingga tidak aman disimpan.';
  }
  if (saveEnv.value && envTruncated.value) {
    return 'File .env terpotong (melebihi 128 KiB) sehingga tidak aman ditimpa.';
  }
  return null;
}

async function execSequential(cmds: string[], expectMarker: string): Promise<string> {
  let out = '';
  for (let i = 0; i < cmds.length; i++) {
    out = await tauriBridge.sshExecSudoCommand(props.sessionId, cmds[i]!, props.useSudo, props.sudoPass);
    if (i < cmds.length - 1 && !/(?:^|\n)STAGE_OK(?:\r?\n|$)/.test(out)) {
      throw new Error(`Staging payload chunk ${i + 1} gagal: ${out.trim()}`);
    }
  }
  if (!new RegExp(`(?:^|\\n)${expectMarker}(?:\\r?\\n|$)`).test(out)) {
    throw new Error(out.trim() || `Marker ${expectMarker} tidak ditemukan.`);
  }
  return out;
}

async function validateYaml() {
  const inputErr = validateFormInputs();
  if (inputErr) {
    validationState.value = 'error';
    errorMessage.value = inputErr;
    return;
  }

  isValidating.value = true;
  validationState.value = 'idle';
  errorMessage.value = '';
  try {
    const cmds = buildValidateComposeYamlCommands({
      composePath: composePath.value.trim(),
      yamlContent: yamlContent.value,
      envContent: envContent.value,
      saveEnv: saveEnv.value,
      projectName: isValidComposeProjectName(projectName.value.trim()) ? projectName.value.trim() : undefined,
      useSudo: effSudoPrefix.value,
    });
    await execSequential(cmds, 'VALID_OK');
    validationState.value = 'ok';
  } catch (err: any) {
    validationState.value = 'error';
    errorMessage.value = `${err?.message || err}`;
  } finally {
    isValidating.value = false;
  }
}

async function saveFiles() {
  const inputErr = validateFormInputs();
  if (inputErr) {
    validationState.value = 'error';
    errorMessage.value = inputErr;
    return;
  }

  isSaving.value = true;
  validationState.value = 'idle';
  errorMessage.value = '';
  try {
    const cleanPath = composePath.value.trim();
    const cleanProject = projectName.value.trim();
    // Always decouple `up -d` from save so long pulls run in parent live stream without 120s timeout
    const cmds = buildSaveComposeFilesCommands({
      composePath: cleanPath,
      yamlContent: yamlContent.value,
      saveEnv: saveEnv.value,
      envContent: envContent.value,
      projectName: isValidComposeProjectName(cleanProject) ? cleanProject : undefined,
      useSudo: effSudoPrefix.value,
      upAfterSave: false,
    });
    await execSequential(cmds, 'SAVE_OK');
    originalYaml.value = yamlContent.value;
    originalEnv.value = envContent.value;
    dialogStore.showToast(
      upAfterSave.value ? 'File tersimpan, memulai up -d di live stream...' : 'File compose berhasil disimpan & tervalidasi',
      'success',
      3000,
    );
    const configFiles = overrideFiles.value.length > 0 ? [...overrideFiles.value] : [cleanPath];
    emit('saved', { composePath: cleanPath, projectName: cleanProject, configFiles, upAfterSave: upAfterSave.value });
    revealEnvSecrets.value = false;
    emit('close');
  } catch (err: any) {
    validationState.value = 'error';
    errorMessage.value = `${err?.message || err}`;
  } finally {
    isSaving.value = false;
  }
}

async function requestClose() {
  if (isDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Abaikan perubahan belum disimpan?',
      description: 'Perubahan pada compose.yaml / .env akan hilang jika Anda menutup editor ini.',
      confirmText: 'Tutup & Abaikan',
      cancelText: 'Kembali',
      isDestructive: true,
    });
    if (!ok) return;
  }
  revealEnvSecrets.value = false;
  emit('close');
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.isOpen && !dialogStore.isOpen) {
    e.stopPropagation();
    void requestClose();
  }
}

watch(
  () => props.isOpen,
  (open) => {
    if (!open) {
      loadFilesGen++;
      return;
    }
    editorTab.value = 'yaml';
    revealEnvSecrets.value = false;
    validationState.value = 'idle';
    errorMessage.value = '';
    loadFailed.value = false;
    yamlTruncated.value = false;
    envTruncated.value = false;
    if (props.mode === 'create') {
      upAfterSave.value = true;
      selectedPresetId.value = '';
      envExists.value = false;
      applyPreset(COMPOSE_PRESETS[0]!);
    } else {
      upAfterSave.value = false;
      projectName.value = props.initialProjectName ?? '';
      composePath.value = props.initialComposePath ?? '';
      yamlContent.value = '';
      envContent.value = '';
      originalYaml.value = '';
      originalEnv.value = '';
      saveEnv.value = false;
      hasEditedEnv.value = false;
      void loadExistingFiles();
    }
  },
  { immediate: true },
);

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
});
</script>
