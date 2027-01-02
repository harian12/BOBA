<template>
  <div
    class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-3"
    @click.self="$emit('close')"
  >
    <div class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-4xl max-h-[92vh] flex flex-col overflow-hidden text-slate-200">
      <!-- Header -->
      <div class="px-5 py-3.5 border-b border-[#262c3d] bg-[#161a26] flex items-center justify-between gap-3 shrink-0">
        <div class="min-w-0">
          <h3 class="text-sm font-bold text-slate-100 flex items-center gap-2">
            <Icon icon="lucide:file-code-2" class="w-4 h-4 text-violet-400" />
            <span>{{ isNew ? 'Buat Filter Baru' : `Edit Filter: ${localName}.${localKind}` }}</span>
          </h3>
          <p class="text-[11px] text-slate-400 mt-0.5 truncate">
            File target: <code class="text-slate-300 font-mono">/etc/fail2ban/filter.d/{{ localName || '<nama>' }}.{{ localKind }}</code>
          </p>
        </div>
        <button @click="$emit('close')" class="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-[#23293a] transition cursor-pointer">
          <Icon icon="lucide:x" class="w-4 h-4" />
        </button>
      </div>

      <!-- Body -->
      <div class="flex-1 overflow-y-auto p-5 space-y-4 text-xs">
        <div class="p-3 rounded-lg bg-violet-950/25 border border-violet-800/40 text-[11px] text-slate-300 leading-relaxed">
          <strong class="text-violet-300">Tips Filter:</strong>
          Gunakan placeholder <code class="text-white">&lt;HOST&gt;</code> di bagian <code class="text-white">failregex</code> untuk menangkap IP penyerang. Jika meng-override filter bawaan distro, simpan sebagai ekstensi <code class="text-white">.local</code> agar perubahan Anda tidak hilang saat update sistem.
        </div>

        <!-- Name & Kind -->
        <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
          <div class="sm:col-span-2 space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Nama Filter</label>
            <input
              v-model="localName"
              :disabled="!isNew"
              placeholder="contoh: my-app-login"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-violet-500 disabled:opacity-60"
            />
          </div>
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Jenis File</label>
            <select
              v-model="localKind"
              :disabled="!isNew"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 text-xs focus:outline-none focus:border-violet-500 disabled:opacity-60"
            >
              <option value="local">.local (Override / aman update)</option>
              <option value="conf">.conf (Filter baru)</option>
            </select>
          </div>
        </div>

        <!-- Content Editor -->
        <div class="space-y-1.5">
          <div class="flex items-center justify-between gap-2">
            <label class="text-[11px] font-medium text-slate-300">Isi Konfigurasi Filter</label>
            <button
              type="button"
              @click="applyStarterTemplate"
              class="h-7 px-2.5 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-[11px] text-slate-300 cursor-pointer"
            >
              Sisipkan Template Dasar
            </button>
          </div>
          <textarea
            v-model="localContent"
            rows="11"
            spellcheck="false"
            class="w-full p-3 rounded-lg bg-[#0b0e14] border border-[#2a3145] text-slate-100 font-mono text-[11px] leading-relaxed focus:outline-none focus:border-violet-500 resize-y"
          />
        </div>

        <!-- Live Regex Tester -->
        <div class="bg-[#0e121b] border border-[#262c3d] rounded-lg p-3.5 space-y-2.5">
          <div class="flex items-center justify-between gap-2 flex-wrap">
            <div class="flex items-center gap-2 text-xs font-semibold text-slate-200">
              <Icon icon="lucide:flask-conical" class="w-4 h-4 text-emerald-400" />
              <span>Uji Regex Live (fail2ban-regex)</span>
            </div>
            <span class="text-[10px] text-slate-500">Simpan filter dulu sebelum menguji perubahan terbaru.</span>
          </div>
          <div class="flex flex-col sm:flex-row gap-2">
            <input
              v-model="testLogSource"
              list="f2b-regex-logs"
              placeholder="/var/log/nginx/error.log atau systemd-journal"
              class="flex-1 h-8 px-3 rounded-lg bg-[#0a0d13] border border-[#2a3145] text-slate-100 font-mono text-[11px] focus:outline-none focus:border-emerald-500"
            />
            <datalist id="f2b-regex-logs">
              <option value="systemd-journal" />
              <option v-for="lp in suggestedTestLogs" :key="lp" :value="lp" />
            </datalist>
            <button
              type="button"
              @click="runTest"
              :disabled="isTesting || !localName.trim()"
              class="h-8 px-3.5 rounded-lg bg-emerald-600/20 hover:bg-emerald-600/30 border border-emerald-600/50 text-emerald-300 text-xs font-medium flex items-center justify-center gap-1.5 disabled:opacity-50 whitespace-nowrap cursor-pointer"
            >
              <Icon :icon="isTesting ? 'lucide:loader-2' : 'lucide:play'" :class="['w-3.5 h-3.5', isTesting ? 'animate-spin' : '']" />
              <span>{{ isTesting ? 'Menguji...' : 'Uji Regex' }}</span>
            </button>
          </div>
          <div v-if="suggestedTestLogs.length > 0" class="flex flex-wrap items-center gap-1.5">
            <span class="text-[10px] text-slate-500">Pilih log:</span>
            <button
              v-for="lp in suggestedTestLogs.slice(0, 6)"
              :key="lp"
              type="button"
              @click="testLogSource = lp"
              :class="[
                'px-2 py-0.5 rounded border text-[10px] font-mono transition cursor-pointer',
                testLogSource === lp
                  ? 'bg-emerald-950/60 border-emerald-700/60 text-emerald-300'
                  : 'bg-[#171c29] hover:bg-[#22293c] border-[#293247] text-slate-300'
              ]"
            >
              {{ lp }}
            </button>
          </div>

          <div v-if="testResult" class="space-y-2 pt-1">
            <div
              v-if="!testResult.ok"
              class="p-2 rounded-lg bg-rose-950/50 border border-rose-700/60 text-rose-300 text-[11px]"
            >
              Uji regex melaporkan error. Periksa sumber log atau sintaks filter di output bawah.
            </div>
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-2 text-center">
              <div class="bg-[#121622] rounded-lg p-2 border border-[#262c3d]">
                <div class="text-[10px] text-slate-400">Total Baris</div>
                <div class="text-sm font-bold text-slate-100 tabular-nums">{{ testResult.totalLines }}</div>
              </div>
              <div class="bg-emerald-950/30 rounded-lg p-2 border border-emerald-800/40">
                <div class="text-[10px] text-emerald-400">Cocok (Matched)</div>
                <div class="text-sm font-bold text-emerald-300 tabular-nums">{{ testResult.matched }}</div>
              </div>
              <div class="bg-amber-950/30 rounded-lg p-2 border border-amber-800/40">
                <div class="text-[10px] text-amber-400">Diabaikan (Ignored)</div>
                <div class="text-sm font-bold text-amber-300 tabular-nums">{{ testResult.ignored }}</div>
              </div>
              <div class="bg-[#121622] rounded-lg p-2 border border-[#262c3d]">
                <div class="text-[10px] text-slate-400">Tidak Cocok</div>
                <div class="text-sm font-bold text-slate-300 tabular-nums">{{ testResult.missed }}</div>
              </div>
            </div>
            <pre class="max-h-40 overflow-auto p-2.5 rounded-lg bg-[#090b10] border border-[#222839] text-[10px] font-mono text-slate-300 whitespace-pre-wrap">{{ testResult.rawOutput }}</pre>
          </div>
        </div>

        <div v-if="errorMsg" class="p-2.5 rounded-lg bg-rose-950/50 border border-rose-700/60 text-rose-300 text-[11px]">
          {{ errorMsg }}
        </div>
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-[#262c3d] bg-[#141824] flex items-center justify-end gap-2 shrink-0">
        <button
          type="button"
          @click="$emit('close')"
          class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 text-xs cursor-pointer"
        >
          Tutup
        </button>
        <button
          type="button"
          @click="save"
          :disabled="isSaving"
          class="h-8 px-4 rounded-lg bg-violet-600 hover:bg-violet-500 disabled:opacity-50 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
        >
          <Icon v-if="isSaving" icon="lucide:loader-2" class="w-3.5 h-3.5 animate-spin" />
          <span>{{ isSaving ? 'Menyimpan...' : 'Simpan Filter' }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { useDialogStore } from '../stores/dialogStore.js';
import { isValidFilterName, type Fail2banRegexTestResult } from '../utils/fail2banManager.js';

const props = defineProps<{
  name: string;
  kind: 'conf' | 'local';
  content: string;
  isNew: boolean;
  existingLogPaths: string[];
  preferredLogPaths?: string[];
  isSaving: boolean;
  isTesting: boolean;
  testResult: Fail2banRegexTestResult | null;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'save', payload: { name: string; kind: 'conf' | 'local'; content: string }): void;
  (e: 'test', payload: { filterName: string; logSource: string }): void;
}>();

const suggestedTestLogs = computed(() =>
  Array.from(new Set([...(props.preferredLogPaths || []), ...props.existingLogPaths].filter(Boolean)))
);

const localName = ref(props.name);
const localKind = ref<'conf' | 'local'>(props.kind);
const localContent = ref(props.content);
const testLogSource = ref(suggestedTestLogs.value[0] || 'systemd-journal');
const errorMsg = ref('');

watch(
  () => [props.name, props.kind, props.content, props.preferredLogPaths],
  () => {
    localName.value = props.name;
    localKind.value = props.kind;
    localContent.value = props.content;
    testLogSource.value = suggestedTestLogs.value[0] || 'systemd-journal';
    errorMsg.value = '';
  }
);

const dialogStore = useDialogStore();

async function applyStarterTemplate() {
  if (localContent.value.trim()) {
    const ok = await dialogStore.confirm({
      title: 'Ganti Isi Filter dengan Template Dasar?',
      description: 'Isi konfigurasi filter yang sedang tampil di editor akan diganti seluruhnya.',
      confirmText: 'Ganti',
      cancelText: 'Batal',
      isDestructive: false,
    });
    if (!ok) return;
  }
  localContent.value = `[Definition]
failregex = ^.*Failed login for .* from <HOST>.*$
ignoreregex =
`;
}

function save() {
  errorMsg.value = '';
  const name = localName.value.trim();
  if (!isValidFilterName(name)) {
    errorMsg.value = 'Nama filter tidak valid. Gunakan huruf, angka, ".", "-", atau "_".';
    return;
  }
  if (!localContent.value.trim()) {
    errorMsg.value = 'Isi konfigurasi filter tidak boleh kosong.';
    return;
  }
  emit('save', { name, kind: localKind.value, content: localContent.value });
}

function runTest() {
  errorMsg.value = '';
  const name = localName.value.trim();
  if (!isValidFilterName(name)) {
    errorMsg.value = 'Nama filter belum valid.';
    return;
  }
  if (!testLogSource.value.trim()) {
    errorMsg.value = 'Masukkan sumber log (path file atau systemd-journal).';
    return;
  }
  emit('test', { filterName: name, logSource: testLogSource.value.trim() });
}
</script>
