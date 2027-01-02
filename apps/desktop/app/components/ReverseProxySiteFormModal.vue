<template>
  <div
    class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-2 sm:p-4"
    @click.self="$emit('close')"
    @click.stop
  >
    <div
      class="bg-[#12151e] border border-[#2a3145] rounded-xl shadow-2xl w-full max-w-4xl max-h-[90vh] flex flex-col overflow-hidden text-slate-200 select-none"
      @click.stop
    >
      <header class="flex items-center justify-between px-4 sm:px-5 py-3 bg-[#141824] border-b border-[#262c3d] shrink-0">
        <div class="flex items-center gap-2.5 min-w-0">
          <div class="w-8 h-8 rounded-lg bg-cyan-950/60 border border-cyan-600/40 text-cyan-400 flex items-center justify-center shrink-0">
            <Icon :icon="isEditing ? 'lucide:pencil' : 'lucide:plus-circle'" class="w-4 h-4" />
          </div>
          <div class="min-w-0">
            <h3 class="text-sm font-bold text-slate-100 truncate">
              {{ isEditing ? `Edit Site (${engineLabel})` : `Tambah Site Baru (${engineLabel})` }}
            </h3>
            <p class="text-[11px] text-slate-400">
              Konfigurasi otomatis divalidasi dengan <code class="text-slate-300">{{ draft.engine === 'nginx' ? 'nginx -t' : 'caddy validate' }}</code> sebelum reload.
            </p>
          </div>
        </div>
        <button
          @click="$emit('close')"
          class="h-8 w-8 flex items-center justify-center rounded-lg text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 transition cursor-pointer"
          title="Tutup"
        >
          <Icon icon="lucide:x" class="w-4 h-4" />
        </button>
      </header>

      <div class="flex-1 overflow-y-auto p-4 sm:p-5 grid grid-cols-1 lg:grid-cols-12 gap-4">
        <!-- Left Form -->
        <div class="lg:col-span-7 space-y-3.5 text-xs">
          <!-- Engine Selector (if both installed & adding new) -->
          <div v-if="!isEditing && bothEnginesAvailable" class="space-y-1">
            <label class="text-[11px] font-semibold text-slate-300">Engine Reverse Proxy</label>
            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                @click="draft.engine = 'nginx'"
                :class="[
                  'h-8 rounded-lg border text-xs font-medium transition cursor-pointer',
                  draft.engine === 'nginx'
                    ? 'bg-cyan-600/20 border-cyan-500 text-cyan-200'
                    : 'bg-[#171b27] border-[#293146] text-slate-400 hover:text-slate-200'
                ]"
              >
                Nginx
              </button>
              <button
                type="button"
                @click="draft.engine = 'caddy'"
                :class="[
                  'h-8 rounded-lg border text-xs font-medium transition cursor-pointer',
                  draft.engine === 'caddy'
                    ? 'bg-emerald-600/20 border-emerald-500 text-emerald-200'
                    : 'bg-[#171b27] border-[#293146] text-slate-400 hover:text-slate-200'
                ]"
              >
                Caddy (Auto HTTPS)
              </button>
            </div>
          </div>

          <!-- Domains -->
          <div class="space-y-1">
            <label class="text-[11px] font-semibold text-slate-300">Domain (pisahkan spasi atau koma)</label>
            <input
              v-model="domainsInput"
              type="text"
              placeholder="Contoh: app.example.com www.app.example.com"
              class="w-full h-9 px-3 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
            />
          </div>

          <!-- Nginx Filename -->
          <div v-if="draft.engine === 'nginx'" class="space-y-1">
            <label class="text-[11px] font-semibold text-slate-300">
              Nama File Config ({{ nginxLayout === 'debian' ? 'sites-available' : nginxLayout }})
            </label>
            <input
              v-model="draft.siteName"
              :disabled="isEditing"
              type="text"
              placeholder="Contoh: app.example.com.conf"
              class="w-full h-9 px-3 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 disabled:opacity-60 select-text"
            />
          </div>

          <!-- Mode Selector -->
          <div class="space-y-1">
            <label class="text-[11px] font-semibold text-slate-300">Mode Site</label>
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-1.5">
              <button
                v-for="m in modeOptions"
                :key="m.value"
                type="button"
                @click="draft.mode = m.value"
                :class="[
                  'h-8 px-2 rounded-lg border text-[11px] font-medium transition cursor-pointer',
                  draft.mode === m.value
                    ? 'bg-cyan-600/20 border-cyan-500 text-cyan-200'
                    : 'bg-[#171b27] border-[#293146] text-slate-400 hover:text-slate-200'
                ]"
              >
                {{ m.label }}
              </button>
            </div>
          </div>

          <!-- Proxy Upstream -->
          <div v-if="draft.mode === 'proxy'" class="space-y-1.5">
            <label class="text-[11px] font-semibold text-slate-300">Upstream URL Aplikasi</label>
            <input
              v-model="draft.upstreamUrl"
              type="text"
              placeholder="http://127.0.0.1:3000"
              class="w-full h-9 px-3 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
            />
            <div v-if="upstreamHints.length > 0" class="flex items-center flex-wrap gap-1.5">
              <span class="text-[10px] text-slate-500">Port terdeteksi:</span>
              <button
                v-for="hint in upstreamHints.slice(0, 8)"
                :key="hint.port"
                type="button"
                @click="draft.upstreamUrl = hint.address"
                class="px-2 py-0.5 rounded bg-[#1b2030] hover:bg-[#252d42] border border-[#2c344a] text-[10px] font-mono text-cyan-300 cursor-pointer"
              >
                {{ hint.label }}
              </button>
            </div>
          </div>

          <!-- Static / PHP Root -->
          <div v-if="draft.mode === 'static' || draft.mode === 'php'" class="space-y-1">
            <label class="text-[11px] font-semibold text-slate-300">Root Path Direktori</label>
            <input
              v-model="draft.rootPath"
              type="text"
              :placeholder="draft.mode === 'php' ? '/var/www/app/public' : '/var/www/html'"
              class="w-full h-9 px-3 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
            />
          </div>

          <!-- PHP-FPM Socket -->
          <div v-if="draft.mode === 'php'" class="space-y-1.5">
            <label class="text-[11px] font-semibold text-slate-300">PHP-FPM Socket / Endpoint</label>
            <input
              v-model="draft.phpSocket"
              type="text"
              placeholder="/run/php/php8.3-fpm.sock"
              class="w-full h-9 px-3 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
            />
            <div v-if="phpFpmSockets.length > 0" class="flex items-center flex-wrap gap-1.5">
              <span class="text-[10px] text-slate-500">Socket tersedia:</span>
              <button
                v-for="sock in phpFpmSockets"
                :key="sock"
                type="button"
                @click="draft.phpSocket = sock"
                class="px-2 py-0.5 rounded bg-[#1b2030] hover:bg-[#252d42] border border-[#2c344a] text-[10px] font-mono text-emerald-300 cursor-pointer"
              >
                {{ sock }}
              </button>
            </div>
          </div>

          <!-- Redirect -->
          <div v-if="draft.mode === 'redirect'" class="grid grid-cols-1 sm:grid-cols-4 gap-2">
            <div class="sm:col-span-3 space-y-1">
              <label class="text-[11px] font-semibold text-slate-300">URL Tujuan Redirect</label>
              <input
                v-model="draft.redirectTarget"
                type="text"
                placeholder="https://example.com"
                class="w-full h-9 px-3 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
              />
            </div>
            <div class="space-y-1">
              <label class="text-[11px] font-semibold text-slate-300">Kode</label>
              <select
                v-model.number="draft.redirectCode"
                class="w-full h-9 px-2 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs text-slate-100 focus:outline-none focus:border-cyan-500 cursor-pointer"
              >
                <option :value="301">301 (Permanen)</option>
                <option :value="302">302 (Sementara)</option>
              </select>
            </div>
          </div>

          <!-- Options Row -->
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
            <div class="space-y-1">
              <label class="text-[11px] font-semibold text-slate-300">
                {{ draft.engine === 'caddy' ? 'Batas Upload (request_body max_size)' : 'Batas Upload (client_max_body_size)' }}
              </label>
              <input
                v-model="draft.clientMaxBodySize"
                type="text"
                placeholder="50m (kosongkan untuk default)"
                class="w-full h-8 px-2.5 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
              />
            </div>
            <div class="flex flex-col justify-end gap-1.5 pb-0.5 text-[11px]">
              <label v-if="draft.engine === 'nginx' && draft.mode === 'proxy'" class="inline-flex items-center gap-2 cursor-pointer text-slate-300">
                <input type="checkbox" v-model="draft.websocketSupport" class="rounded bg-[#181d2c] border-slate-600 text-cyan-500 focus:ring-0" />
                <span>Dukung WebSocket (Upgrade)</span>
              </label>
              <label class="inline-flex items-center gap-2 cursor-pointer text-slate-300">
                <input type="checkbox" v-model="draft.gzipEnabled" class="rounded bg-[#181d2c] border-slate-600 text-cyan-500 focus:ring-0" />
                <span>Aktifkan Kompresi Gzip</span>
              </label>
            </div>
          </div>

          <div class="flex items-center flex-wrap gap-4 text-[11px]">
            <label class="inline-flex items-center gap-2 cursor-pointer text-slate-300">
              <input type="checkbox" v-model="draft.securityHeaders" class="rounded bg-[#181d2c] border-slate-600 text-cyan-500 focus:ring-0" />
              <span>Tambah Security Headers dasar</span>
            </label>
            <label v-if="draft.engine === 'nginx'" class="inline-flex items-center gap-2 cursor-pointer text-slate-300">
              <input type="checkbox" v-model="draft.enableImmediately" class="rounded bg-[#181d2c] border-slate-600 text-cyan-500 focus:ring-0" />
              <span>Langsung aktifkan site</span>
            </label>
          </div>

          <!-- Extra Directives -->
          <div class="space-y-1">
            <label class="text-[11px] font-semibold text-slate-300">Direktif Tambahan (Opsional)</label>
            <textarea
              v-model="draft.extraDirectives"
              rows="2"
              placeholder="# Tambahkan aturan kustom jika diperlukan"
              class="w-full px-3 py-2 rounded-lg bg-[#161a26] border border-[#2b3246] text-[11px] font-mono text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text resize-y"
            ></textarea>
          </div>

          <!-- Warning when editing an SSL-enabled or multi-server Nginx site -->
          <div v-if="isEditing && editingHasSsl && draft.engine === 'nginx'" class="rounded-lg bg-amber-950/40 border border-amber-700/50 p-2.5 text-[11px] text-amber-200 flex items-start gap-2">
            <Icon icon="lucide:alert-triangle" class="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
            <span>
              Site ini sudah memiliki blok SSL (<code>listen 443 ssl</code>). Menyimpan lewat form visual akan menulis ulang config ke template HTTP. Untuk mempertahankan blok Certbot SSL secara utuh, gunakan tab <strong>Raw Config</strong>.
            </span>
          </div>
          <div v-if="isEditing && editingIsMultiServer && draft.engine === 'nginx'" class="rounded-lg bg-amber-950/40 border border-amber-700/50 p-2.5 text-[11px] text-amber-200 flex items-start gap-2">
            <Icon icon="lucide:alert-triangle" class="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
            <span>
              File ini berisi {{ editingSite?.serverBlockCount }} blok <code>server &#123; ... &#125;</code>. Menyimpan lewat form visual akan menggantinya dengan satu blok server saja. Gunakan <strong>Raw Config</strong> untuk mengedit tanpa menghapus blok lain.
            </span>
          </div>

          <!-- Server Save Error (shown inline inside modal) -->
          <div v-if="saveError" class="rounded-lg bg-rose-950/50 border border-rose-700/60 p-2.5 text-[11px] text-rose-200 space-y-1">
            <div class="font-semibold text-rose-300 flex items-center gap-1.5">
              <Icon icon="lucide:alert-circle" class="w-3.5 h-3.5 shrink-0" />
              <span>Gagal Menyimpan ke Server</span>
            </div>
            <pre class="font-mono whitespace-pre-wrap break-words max-h-28 overflow-auto text-rose-100/90">{{ saveError }}</pre>
          </div>

          <!-- Validation Errors -->
          <div v-if="validationErrors.length > 0" class="rounded-lg bg-rose-950/40 border border-rose-800/50 p-2.5 text-[11px] text-rose-200 space-y-1">
            <div v-for="(err, idx) in validationErrors" :key="idx" class="flex items-start gap-1.5">
              <Icon icon="lucide:x-circle" class="w-3.5 h-3.5 text-rose-400 shrink-0 mt-0.5" />
              <span>{{ err }}</span>
            </div>
          </div>
        </div>

        <!-- Right Live Preview -->
        <div class="lg:col-span-5 flex flex-col min-h-[240px]">
          <div class="flex items-center justify-between mb-1.5">
            <span class="text-[11px] font-semibold text-slate-300 flex items-center gap-1.5">
              <Icon icon="lucide:file-code-2" class="w-3.5 h-3.5 text-cyan-400" />
              <span>Pratinjau Konfigurasi</span>
            </span>
            <span class="text-[10px] font-mono text-slate-500">{{ draft.engine === 'nginx' ? 'Nginx' : 'Caddyfile' }}</span>
          </div>
          <pre class="flex-1 rounded-xl bg-[#0a0d14] border border-[#242b3d] p-3 text-[11px] font-mono text-cyan-100 overflow-auto whitespace-pre select-text leading-relaxed">{{ previewConfig }}</pre>
        </div>
      </div>

      <footer class="flex items-center justify-end gap-2 px-4 sm:px-5 py-3 bg-[#141824] border-t border-[#262c3d] shrink-0">
        <button
          type="button"
          @click="$emit('close')"
          class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 text-xs font-medium transition cursor-pointer"
        >
          Batal
        </button>
        <button
          type="button"
          :disabled="isSaving || validationErrors.length > 0"
          @click="submit"
          class="h-8 px-4 rounded-lg bg-cyan-600 hover:bg-cyan-500 disabled:opacity-50 text-white text-xs font-semibold transition inline-flex items-center gap-1.5 cursor-pointer"
        >
          <Icon :icon="isSaving ? 'lucide:loader-2' : 'lucide:check'" :class="['w-3.5 h-3.5', isSaving ? 'animate-spin' : '']" />
          <span>{{ isSaving ? 'Menyimpan...' : 'Validasi & Simpan' }}</span>
        </button>
      </footer>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { useDialogStore } from '../stores/dialogStore.js';
import {
  generateCaddySiteBlock,
  generateNginxServerBlock,
  validateSiteDraft,
  type NginxLayout,
  type ProxySiteMode,
  type ReverseProxySite,
  type ReverseProxySiteDraft,
  type ReverseProxyUpstreamHint,
} from '../utils/reverseProxyManager.js';

const props = defineProps<{
  defaultEngine: 'nginx' | 'caddy';
  bothEnginesAvailable: boolean;
  nginxLayout: NginxLayout;
  editingSite: ReverseProxySite | null;
  upstreamHints: ReverseProxyUpstreamHint[];
  phpFpmSockets: string[];
  isSaving: boolean;
  saveError?: string;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'save', payload: { draft: ReverseProxySiteDraft; siteId?: string }): void;
}>();

const modeOptions: Array<{ value: ProxySiteMode; label: string }> = [
  { value: 'proxy', label: 'Reverse Proxy' },
  { value: 'static', label: 'Static Site' },
  { value: 'php', label: 'PHP-FPM' },
  { value: 'redirect', label: 'Redirect' },
];

const isEditing = computed(() => Boolean(props.editingSite));
const editingHasSsl = computed(() => Boolean(props.editingSite?.sslEnabled));
const editingIsMultiServer = computed(() => (props.editingSite?.serverBlockCount ?? 1) > 1);

const draft = reactive<ReverseProxySiteDraft>({
  engine: props.editingSite?.engine || props.defaultEngine,
  siteName: props.editingSite?.filename || '',
  domains: props.editingSite?.domains ? [...props.editingSite.domains] : [],
  mode: props.editingSite?.mode || 'proxy',
  upstreamUrl: props.editingSite?.upstreamUrl || (props.upstreamHints[0]?.address || 'http://127.0.0.1:3000'),
  rootPath: props.editingSite?.rootPath || '/var/www/html',
  phpSocket: props.editingSite?.phpSocket || (props.phpFpmSockets[0] || '/run/php/php8.3-fpm.sock'),
  redirectTarget: props.editingSite?.redirectTarget || 'https://example.com',
  redirectCode: props.editingSite?.redirectCode || 301,
  websocketSupport: props.editingSite?.websocketSupport ?? true,
  clientMaxBodySize: props.editingSite ? (props.editingSite.clientMaxBodySize ?? '') : '50m',
  forceHttps: props.editingSite?.forceHttps ?? false,
  gzipEnabled: props.editingSite?.gzipEnabled ?? true,
  securityHeaders: props.editingSite?.securityHeaders ?? true,
  extraDirectives: '',
  enableImmediately: props.editingSite?.enabled ?? true,
});

const domainsInput = ref((props.editingSite?.domains || []).join(' '));
const siteNameTouched = ref(Boolean(props.editingSite));

watch(domainsInput, (val) => {
  draft.domains = val
    .split(/[\s,]+/)
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
  syncSuggestedSiteName();
});

watch(() => draft.siteName, () => {
  if (draft.siteName.trim()) siteNameTouched.value = true;
});

function syncSuggestedSiteName() {
  if (isEditing.value || draft.engine !== 'nginx' || siteNameTouched.value) return;
  const first = draft.domains[0];
  if (!first) return;
  const cleaned = first.replace(/[^a-zA-Z0-9._-]/g, '-');
  draft.siteName = (props.nginxLayout === 'confd' || props.nginxLayout === 'http.d') ? `${cleaned}.conf` : cleaned;
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    e.stopPropagation();
    emit('close');
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
});

const engineLabel = computed(() => (draft.engine === 'nginx' ? 'Nginx' : 'Caddy'));

const validationErrors = computed(() => validateSiteDraft(draft));

const previewConfig = computed(() => {
  if (validationErrors.value.length > 0) {
    return '# Lengkapi atau perbaiki kolom form untuk melihat pratinjau config valid.';
  }
  try {
    return draft.engine === 'nginx'
      ? generateNginxServerBlock(draft)
      : generateCaddySiteBlock(draft, props.editingSite?.id);
  } catch (e: any) {
    return `# Error: ${e?.message || e}`;
  }
});

const dialogStore = useDialogStore();

async function submit() {
  if (validationErrors.value.length > 0) return;
  if (isEditing.value && draft.engine === 'nginx' && (editingHasSsl.value || editingIsMultiServer.value)) {
    const reasons: string[] = [];
    if (editingHasSsl.value) reasons.push('blok SSL (listen 443 ssl)');
    if (editingIsMultiServer.value) reasons.push(`${props.editingSite?.serverBlockCount} blok server { ... }`);
    const ok = await dialogStore.confirm({
      title: 'Timpa Config Nginx Melalui Form Visual?',
      description: `File ini berisi ${reasons.join(' dan ')}. Menyimpan dari form visual akan menggantinya dengan satu blok HTTP standar. Gunakan Raw Config jika ingin mempertahankan config SSL/multi-server.`,
      confirmText: 'Tetap Timpa',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  emit('save', {
    draft: {
      ...draft,
      domains: [...draft.domains],
    },
    siteId: props.editingSite?.id,
  });
}
</script>
