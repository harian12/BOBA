<template>
  <div
    class="fixed inset-0 z-[60] flex items-center justify-center bg-black/70 backdrop-blur-sm p-3"
    @click.self="$emit('close')"
  >
    <div class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-2xl max-h-[90vh] flex flex-col overflow-hidden text-slate-200">
      <!-- Header -->
      <div class="px-5 py-3.5 border-b border-[#262c3d] bg-[#161a26] flex items-center justify-between gap-3 shrink-0">
        <div class="min-w-0">
          <h3 class="text-sm font-bold text-slate-100 flex items-center gap-2">
            <Icon icon="lucide:shield-plus" class="w-4 h-4 text-emerald-400" />
            <span>{{ isEdit ? `Edit Jail: ${form.name}` : preset ? `Aktifkan Preset: ${preset.label}` : 'Buat Jail Custom Baru' }}</span>
          </h3>
          <p class="text-[11px] text-slate-400 mt-0.5 truncate">
            {{ preset ? preset.description : 'Akan disimpan sebagai file drop-in /etc/fail2ban/jail.d/99-boba-<nama>.local' }}
          </p>
        </div>
        <button @click="$emit('close')" class="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-[#23293a] transition cursor-pointer">
          <Icon icon="lucide:x" class="w-4 h-4" />
        </button>
      </div>

      <!-- Body -->
      <form @submit.prevent="submit" class="flex-1 overflow-y-auto p-5 space-y-4 text-xs">
        <!-- Preset Helper Banner -->
        <div v-if="preset" class="p-3 rounded-lg bg-blue-950/30 border border-blue-800/40 space-y-1 text-[11px]">
          <div class="font-semibold text-blue-300">Catatan Preset</div>
          <p class="text-slate-300">{{ preset.usageNote }}</p>
          <p class="text-slate-400"><strong class="text-slate-300">Contoh ancaman:</strong> {{ preset.threatExample }}</p>
        </div>

        <!-- Missing filter warning -->
        <div v-if="isFilterMissing" class="p-3 rounded-lg bg-amber-950/40 border border-amber-700/50 flex items-start justify-between gap-3 text-[11px]">
          <div>
            <div class="font-semibold text-amber-300">Filter "{{ form.filter }}" belum ditemukan di /etc/fail2ban/filter.d/</div>
            <p class="text-slate-300 mt-0.5">Jail tidak akan bisa dimuat sampai file filter ini dibuat.</p>
          </div>
          <button
            v-if="preset?.customFilterTemplate"
            type="button"
            @click="$emit('create-filter-template', form.filter, preset.customFilterTemplate)"
            class="h-7 px-2.5 bg-amber-600 hover:bg-amber-500 text-white rounded-lg font-medium whitespace-nowrap shrink-0 cursor-pointer"
          >
            Buat dari Template
          </button>
        </div>

        <!-- Anti-lockout warning for sshd -->
        <div v-if="form.name === 'sshd' && form.enabled && clientIp && !clientIpIgnored" class="p-3 rounded-lg bg-rose-950/40 border border-rose-700/50 flex items-start gap-2 text-[11px]">
          <Icon icon="lucide:alert-octagon" class="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
          <div class="text-rose-200">
            IP koneksi Anda saat ini (<code class="font-mono text-white">{{ clientIp }}</code>) belum ada di <code class="font-mono">ignoreip</code> global maupun jail ini. Sebaiknya whitelist terlebih dahulu agar tidak terkunci.
          </div>
        </div>

        <!-- Name & Enable -->
        <div class="grid grid-cols-1 sm:grid-cols-3 gap-3 items-end">
          <div class="sm:col-span-2 space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Nama Jail</label>
            <input
              v-model="form.name"
              :disabled="isEdit"
              placeholder="contoh: sshd, nginx-botsearch, app-login"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-emerald-500 disabled:opacity-60"
            />
            <p class="text-[10px] text-slate-500">Hanya huruf, angka, tanda hubung (-), atau garis bawah (_).</p>
          </div>
          <label class="h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] flex items-center justify-between cursor-pointer">
            <span class="text-xs font-medium text-slate-200">Aktifkan Jail</span>
            <input type="checkbox" v-model="form.enabled" class="rounded bg-[#12151e] border-slate-600 text-emerald-500 focus:ring-0 cursor-pointer" />
          </label>
        </div>

        <!-- Filter & Port -->
        <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Nama Filter</label>
            <input
              v-model="form.filter"
              list="f2b-filter-options"
              placeholder="sshd"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-emerald-500"
            />
            <datalist id="f2b-filter-options">
              <option v-for="f in availableFilters" :key="f.name" :value="f.name" />
            </datalist>
            <p class="text-[10px] text-slate-500">File di <code class="text-slate-400">/etc/fail2ban/filter.d/</code> tanpa ekstensi.</p>
          </div>
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Port yang Diblokir</label>
            <input
              v-model="form.port"
              placeholder="ssh / http,https / 8080"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-emerald-500"
            />
            <p class="text-[10px] text-slate-500">Gunakan <code class="text-slate-400">all</code> untuk memblokir semua port.</p>
          </div>
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Backend Log</label>
            <select
              v-model="form.backend"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 text-xs focus:outline-none focus:border-emerald-500"
            >
              <option value="">Ikuti [DEFAULT]</option>
              <option value="systemd">systemd (journald)</option>
              <option value="auto">auto (file log)</option>
              <option value="pyinotify">pyinotify</option>
              <option value="polling">polling</option>
            </select>
            <p class="text-[10px] text-slate-500">Pilih systemd untuk sshd/mail di distro baru.</p>
          </div>
        </div>

        <!-- Logpath -->
        <div class="space-y-1">
          <label class="block text-[11px] font-medium text-slate-300">
            Logpath
            <span class="text-slate-500 font-normal">(opsional jika backend = systemd · 1 path per baris)</span>
          </label>
          <textarea
            v-model="form.logpath"
            :rows="logpathRows"
            spellcheck="false"
            placeholder="/var/log/nginx/access.log&#10;/var/log/nginx/app.access.log"
            class="w-full min-h-[2.75rem] px-3 py-2 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs leading-relaxed focus:outline-none focus:border-emerald-500 resize-y"
          />
          <p class="text-[10px] text-slate-500">
            Jika lebih dari 1 file log, pisahkan dengan baris baru (Enter). Klik saran di bawah untuk menambah/menghapus cepat.
          </p>
          <div v-if="suggestedLogPaths.length > 0" class="flex flex-wrap items-center gap-1.5 pt-1">
            <span class="text-[10px] text-slate-500">Saran cepat:</span>
            <button
              v-for="lp in suggestedLogPaths"
              :key="lp"
              type="button"
              @click="toggleSuggestedLogPath(lp)"
              :class="[
                'px-2 py-0.5 rounded border text-[10px] font-mono inline-flex items-center gap-1 transition cursor-pointer',
                selectedLogPaths.includes(lp)
                  ? 'bg-emerald-950/60 border-emerald-700/60 text-emerald-300 hover:bg-emerald-900/60'
                  : 'bg-[#1b2131] hover:bg-[#242c42] border-[#2d364d] text-slate-300'
              ]"
              :title="selectedLogPaths.includes(lp) ? 'Klik untuk menghapus dari daftar logpath' : 'Klik untuk menambahkan ke baris baru'"
            >
              <Icon :icon="selectedLogPaths.includes(lp) ? 'lucide:check' : 'lucide:plus'" class="w-2.5 h-2.5 shrink-0" />
              <span>{{ lp }}</span>
            </button>
          </div>
        </div>

        <!-- Maxretry, Findtime, Bantime -->
        <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Max Retry</label>
            <input
              v-model.number="form.maxretry"
              type="number"
              min="1"
              max="1000"
              placeholder="5"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-emerald-500"
            />
            <p class="text-[10px] text-slate-500">Batas gagal sebelum diban.</p>
          </div>
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Findtime</label>
            <input
              v-model="form.findtime"
              placeholder="10m"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-emerald-500"
            />
            <div class="flex flex-wrap gap-1 pt-0.5">
              <button
                v-for="opt in ['2m', '5m', '10m', '1h', '1d']"
                :key="opt"
                type="button"
                @click="form.findtime = opt"
                class="px-1.5 py-0.5 rounded bg-[#1a2030] hover:bg-[#242c42] text-[10px] font-mono text-slate-400 hover:text-white cursor-pointer"
              >
                {{ opt }}
              </button>
            </div>
          </div>
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">Bantime</label>
            <input
              v-model="form.bantime"
              placeholder="1h"
              class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs focus:outline-none focus:border-emerald-500"
            />
            <div class="flex flex-wrap gap-1 pt-0.5">
              <button
                v-for="opt in ['10m', '1h', '1d', '1w', '-1']"
                :key="opt"
                type="button"
                @click="form.bantime = opt"
                class="px-1.5 py-0.5 rounded bg-[#1a2030] hover:bg-[#242c42] text-[10px] font-mono text-slate-400 hover:text-white cursor-pointer"
              >
                {{ opt }}
              </button>
            </div>
          </div>
        </div>

        <!-- Optional Overrides -->
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">
              Ignore IP khusus jail <span class="text-slate-500 font-normal">(opsional · spasi / baris baru)</span>
            </label>
            <textarea
              v-model="form.ignoreip"
              :rows="ignoreipRows"
              spellcheck="false"
              placeholder="Kosongkan untuk ikut [DEFAULT]"
              class="w-full min-h-[2.75rem] px-3 py-2 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs leading-relaxed focus:outline-none focus:border-emerald-500 resize-y"
            />
          </div>
          <div class="space-y-1">
            <label class="block text-[11px] font-medium text-slate-300">
              Action khusus <span class="text-slate-500 font-normal">(opsional, mahir · 1 action/baris)</span>
            </label>
            <textarea
              v-model="form.action"
              :rows="actionRows"
              spellcheck="false"
              placeholder="Kosongkan untuk ikut banaction global"
              class="w-full min-h-[2.75rem] px-3 py-2 rounded-lg bg-[#0d1017] border border-[#2a3145] text-slate-100 font-mono text-xs leading-relaxed focus:outline-none focus:border-emerald-500 resize-y"
            />
          </div>
        </div>

        <div v-if="validationError" class="p-2.5 rounded-lg bg-rose-950/50 border border-rose-700/60 text-rose-300 text-[11px]">
          {{ validationError }}
        </div>
      </form>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-[#262c3d] bg-[#141824] flex items-center justify-between gap-3 shrink-0">
        <span class="text-[11px] text-slate-500">
          Otomatis diuji dengan <code class="text-slate-400">fail2ban-client -t</code> sebelum reload.
        </span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            @click="$emit('close')"
            class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 text-xs cursor-pointer"
          >
            Batal
          </button>
          <button
            type="button"
            @click="submit"
            :disabled="isSaving"
            class="h-8 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
          >
            <Icon v-if="isSaving" icon="lucide:loader-2" class="w-3.5 h-3.5 animate-spin" />
            <span>{{ isSaving ? 'Menyimpan...' : 'Simpan & Validasi' }}</span>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
import { Icon } from '@iconify/vue';
import type { Fail2banJailConfig, Fail2banFilterSummary } from '../utils/fail2banManager.js';
import type { Fail2banJailPreset } from '../utils/fail2banPresets.js';
import {
  isValidJailName,
  isValidFilterName,
  isValidPortSpec,
  isValidLogPathList,
  normalizeLogPathLines,
  normalizeIniLines,
  isValidDuration,
  validateIgnoreIpList,
  isIpCoveredByIgnoreList,
} from '../utils/fail2banManager.js';

const props = defineProps<{
  initialJail: Fail2banJailConfig | null;
  preset?: Fail2banJailPreset | null;
  isEdit: boolean;
  availableFilters: Fail2banFilterSummary[];
  existingLogPaths: string[];
  globalIgnoreIp: string;
  clientIp: string;
  detectedLogBackend?: 'auto' | 'systemd';
  isSaving: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'save', jail: Fail2banJailConfig): void;
  (e: 'create-filter-template', filterName: string, template: string): void;
}>();

const form = ref({
  name: '',
  enabled: true,
  filter: '',
  port: '',
  backend: '',
  logpath: '',
  maxretry: 5,
  findtime: '10m',
  bantime: '1h',
  ignoreip: '',
  action: '',
});

const validationError = ref('');

watch(
  () => [props.initialJail, props.preset],
  () => {
    validationError.value = '';
    if (props.initialJail) {
      form.value = {
        name: props.initialJail.name,
        enabled: props.initialJail.enabled,
        filter: props.initialJail.filter || props.initialJail.name,
        port: props.initialJail.port || '',
        backend: props.initialJail.backend || '',
        logpath: normalizeLogPathLines(props.initialJail.logpath || ''),
        maxretry: props.initialJail.maxretry || 5,
        findtime: props.initialJail.findtime || '10m',
        bantime: props.initialJail.bantime || '1h',
        ignoreip: normalizeIniLines(props.initialJail.ignoreip || ''),
        action: normalizeIniLines(props.initialJail.action || ''),
      };
    } else if (props.preset) {
      const matchedLog = props.preset.logpathCandidates.find((c) => props.existingLogPaths.includes(c));
      form.value = {
        name: props.preset.name,
        enabled: true,
        filter: props.preset.filter,
        port: props.preset.port,
        backend: props.preset.defaultBackend === 'systemd' && props.detectedLogBackend !== 'systemd'
          ? 'auto'
          : (props.preset.defaultBackend || ''),
        logpath: matchedLog || props.preset.logpathCandidates[0] || '',
        maxretry: props.preset.maxretry,
        findtime: props.preset.findtime,
        bantime: props.preset.bantime,
        ignoreip: '',
        action: normalizeIniLines(props.preset.action || ''),
      };
    } else {
      form.value = {
        name: '',
        enabled: true,
        filter: '',
        port: 'http,https',
        backend: 'auto',
        logpath: '',
        maxretry: 5,
        findtime: '10m',
        bantime: '1h',
        ignoreip: '',
        action: '',
      };
    }
  },
  { immediate: true }
);

const isFilterMissing = computed(() => {
  const f = form.value.filter.trim().replace(/\[[^\]]*\]$/, '');
  if (!f) return false;
  if (props.availableFilters.length === 0) return false;
  return !props.availableFilters.some((item) => item.name === f);
});

const selectedLogPaths = computed(() =>
  form.value.logpath
    .split(/\s+/)
    .map((p) => p.trim())
    .filter(Boolean)
);

const logpathRows = computed(() => {
  const lineCount = form.value.logpath ? form.value.logpath.split(/\r?\n/).length : 1;
  return Math.min(8, Math.max(2, lineCount));
});

const ignoreipRows = computed(() => {
  const lineCount = form.value.ignoreip ? form.value.ignoreip.split(/\r?\n/).length : 1;
  return Math.min(6, Math.max(2, lineCount));
});

const actionRows = computed(() => {
  const lineCount = form.value.action ? form.value.action.split(/\r?\n/).length : 1;
  return Math.min(6, Math.max(2, lineCount));
});

function toggleSuggestedLogPath(lp: string) {
  const current = selectedLogPaths.value;
  if (current.includes(lp)) {
    form.value.logpath = current.filter((item) => item !== lp).join('\n');
    return;
  }
  form.value.logpath = [...current, lp].join('\n');
}

const suggestedLogPaths = computed(() => {
  const list = props.preset?.logpathCandidates || [];
  return Array.from(new Set([...list, ...props.existingLogPaths])).slice(0, 6);
});

const clientIpIgnored = computed(() => {
  if (!props.clientIp) return true;
  return (
    isIpCoveredByIgnoreList(props.clientIp, props.globalIgnoreIp) ||
    isIpCoveredByIgnoreList(props.clientIp, form.value.ignoreip)
  );
});

function submit() {
  validationError.value = '';
  const name = form.value.name.trim();
  if (!isValidJailName(name)) {
    validationError.value = 'Nama jail tidak valid. Gunakan huruf, angka, "-" atau "_".';
    return;
  }
  const filter = form.value.filter.trim();
  if (filter && !isValidFilterName(filter)) {
    validationError.value = 'Nama filter tidak valid.';
    return;
  }
  const port = form.value.port.trim();
  if (port && !isValidPortSpec(port)) {
    validationError.value = 'Format port tidak valid (contoh: ssh, http,https, 8080, all).';
    return;
  }
  const logpath = normalizeLogPathLines(form.value.logpath);
  if (logpath && !isValidLogPathList(logpath)) {
    validationError.value = 'Logpath harus berupa path absolut yang aman (diawali /, pisahkan dengan baris baru jika lebih dari 1).';
    return;
  }
  if (!isValidDuration(form.value.findtime)) {
    validationError.value = 'Format findtime tidak valid (contoh: 5m, 10m, 1h).';
    return;
  }
  if (!isValidDuration(form.value.bantime)) {
    validationError.value = 'Format bantime tidak valid (contoh: 10m, 1h, 1d, -1).';
    return;
  }
  const ignoreip = normalizeIniLines(form.value.ignoreip);
  const action = normalizeIniLines(form.value.action);
  if (ignoreip) {
    const ig = validateIgnoreIpList(ignoreip);
    if (!ig.valid) {
      validationError.value = `ignoreip tidak valid: ${ig.invalidEntries.join(', ')}`;
      return;
    }
  }

  emit('save', {
    name,
    enabled: form.value.enabled,
    filter: filter || undefined,
    port: port || undefined,
    backend: form.value.backend || undefined,
    logpath: logpath || undefined,
    maxretry: form.value.maxretry && form.value.maxretry > 0 ? Math.floor(form.value.maxretry) : undefined,
    findtime: form.value.findtime.trim(),
    bantime: form.value.bantime.trim(),
    ignoreip: ignoreip || undefined,
    action: action || undefined,
  });
}
</script>
