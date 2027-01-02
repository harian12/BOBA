<template>
  <Teleport to="body">
    <div
      v-if="isOpen"
      class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4"
      @click.self="$emit('close')"
    >
      <div
        class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-5xl h-[90vh] flex flex-col overflow-hidden text-slate-200 select-none"
        @click.stop
      >
        <header class="bg-[#141824] border-b border-[#262c3d] px-4 py-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-amber-950/60 border border-amber-600/40 text-amber-300 flex items-center justify-center shrink-0">
              <Icon icon="lucide:bell-ring" class="w-5 h-5" />
            </div>
            <div class="min-w-0">
              <h2 class="text-sm font-bold text-slate-100">Alerting Webhook &amp; Watcher 24/7</h2>
              <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle || 'Desktop Relay' }}</p>
            </div>
          </div>
          <div class="flex items-center gap-2">
            <button
              @click="isGuideOpen = !isGuideOpen"
              :class="['h-8 px-2.5 border rounded-lg text-xs inline-flex items-center gap-1.5 cursor-pointer', isGuideOpen ? 'bg-amber-600/20 border-amber-500/60 text-amber-200' : 'bg-[#1e2333] border-[#2e374d] text-slate-300']"
            >
              <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
              <span>Panduan</span>
            </button>
            <button @click="$emit('close')" class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg cursor-pointer">
              <Icon icon="lucide:x" class="w-4 h-4" />
            </button>
          </div>
        </header>

        <AlertWebhookGuidePanel v-if="isGuideOpen" />

        <div class="px-4 border-b border-[#222a3d] bg-[#10141f] flex gap-1 pt-1 shrink-0 text-xs">
          <button @click="activeTab = 'channels'" :class="['px-3 py-2 rounded-t-lg border border-b-0 cursor-pointer', activeTab === 'channels' ? 'bg-[#0b0e15] text-amber-200 border-[#222a3d]' : 'text-slate-400 border-transparent']">Channel Desktop (Keyring)</button>
          <button @click="activeTab = 'watcher'" :class="['px-3 py-2 rounded-t-lg border border-b-0 cursor-pointer', activeTab === 'watcher' ? 'bg-[#0b0e15] text-amber-200 border-[#222a3d]' : 'text-slate-400 border-transparent']">Watcher Server 24/7</button>
          <button @click="activeTab = 'logs'" :class="['px-3 py-2 rounded-t-lg border border-b-0 cursor-pointer', activeTab === 'logs' ? 'bg-[#0b0e15] text-amber-200 border-[#222a3d]' : 'text-slate-400 border-transparent']">Log &amp; Riwayat</button>
        </div>

        <div class="flex-1 overflow-y-auto p-4 bg-[#0b0e15] text-xs space-y-4">
          <!-- Tab 1: Desktop Channels (8A) -->
          <div v-if="activeTab === 'channels'" class="space-y-4">
            <div class="bg-[#111622] border border-[#222b40] rounded-xl p-3.5 space-y-3">
              <div class="font-semibold text-amber-300">Tambah / Perbarui Channel Webhook</div>
              <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
                <input v-model="newCh.name" placeholder="Nama (mis. Telegram Ops)" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2.5 py-1.5" />
                <select v-model="newCh.kind" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2.5 py-1.5">
                  <option value="telegram">Telegram Bot</option>
                  <option value="discord">Discord Webhook</option>
                  <option value="slack">Slack Webhook</option>
                  <option value="generic">Generic JSON Webhook</option>
                </select>
                <select v-model="newCh.minLevel" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2.5 py-1.5">
                  <option value="warn">Min Level: Warn</option>
                  <option value="high">Min Level: High</option>
                  <option value="critical">Min Level: Critical</option>
                </select>
                <input
                  v-model="newChSecret"
                  type="password"
                  autocomplete="off"
                  :placeholder="newCh.kind === 'telegram' ? 'Bot Token Telegram (disimpan di OS Keyring)' : 'https://... Webhook URL (OS Keyring)'"
                  class="bg-[#0a0d14] border border-[#2a334a] rounded px-2.5 py-1.5 font-mono sm:col-span-2"
                />
                <input
                  v-if="newCh.kind === 'telegram'"
                  v-model="newCh.telegramChatId"
                  placeholder="Chat ID (mis. -100123456)"
                  class="bg-[#0a0d14] border border-[#2a334a] rounded px-2.5 py-1.5 font-mono"
                />
              </div>
              <div class="flex flex-wrap items-center justify-between gap-2">
                <label class="inline-flex items-center gap-2 text-slate-300 cursor-pointer">
                  <input type="checkbox" v-model="newCh.sendRecovery" class="rounded" />
                  <span>Kirim notifikasi saat metrik pulih (recovery)</span>
                </label>
                <button @click="addChannel" :disabled="isBusy" class="px-3.5 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white font-semibold cursor-pointer">Simpan ke Keyring</button>
              </div>
            </div>

            <div class="space-y-2">
              <div v-if="channels.length === 0" class="text-center text-slate-500 py-8 border border-dashed border-[#232b3e] rounded-xl">
                Belum ada channel webhook tersimpan.
              </div>
              <div v-for="ch in channels" :key="ch.id" class="bg-[#111622] border border-[#222b40] rounded-lg px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div class="font-semibold text-slate-100 flex items-center gap-2">
                    <span>{{ ch.name }}</span>
                    <span class="px-1.5 py-0.2 rounded text-[10px] font-mono bg-[#1a2234] text-cyan-300 uppercase">{{ ch.kind }}</span>
                    <span class="px-1.5 py-0.2 rounded text-[10px] bg-emerald-950/60 text-emerald-300 border border-emerald-800/40">{{ ch.hasSecret ? 'Keyring OK' : 'Secret kosong' }}</span>
                  </div>
                  <div class="text-[11px] text-slate-400">
                    Min: {{ ch.minLevel }} · Recovery: {{ ch.sendRecovery ? 'Ya' : 'Tidak' }}
                    <span v-if="ch.telegramChatId"> · Chat ID: <code class="font-mono">{{ ch.telegramChatId }}</code></span>
                  </div>
                </div>
                <div class="flex items-center gap-1.5">
                  <label class="inline-flex items-center gap-1 text-[11px] mr-1 cursor-pointer">
                    <input type="checkbox" :checked="ch.enabled" @change="toggleChannel(ch.id, $event)" class="rounded" />
                    <span>Aktif</span>
                  </label>
                  <button @click="sendTestChannel(ch)" :disabled="testingId === ch.id" class="px-2.5 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-emerald-300 text-[11px] cursor-pointer">
                    {{ testingId === ch.id ? 'Mengirim...' : 'Kirim Uji' }}
                  </button>
                  <button @click="removeChannel(ch.id)" class="px-2 py-1 rounded bg-rose-950/50 hover:bg-rose-900/70 text-rose-300 text-[11px] cursor-pointer">Hapus</button>
                </div>
              </div>
            </div>
          </div>

          <!-- Tab 2: Server Watcher 24/7 (8B) -->
          <div v-else-if="activeTab === 'watcher'" class="space-y-4">
            <div v-if="!sessionId" class="bg-amber-950/30 border border-amber-700/50 rounded-xl p-4 text-amber-200">
              Buka modal ini dari tab terminal SSH aktif untuk memasang atau mengelola Watcher 24/7 di server tertentu.
            </div>
            <template v-else>
              <div class="flex flex-wrap items-center justify-between gap-2 bg-[#111622] border border-[#222b40] rounded-lg px-3 py-2">
                <div class="flex flex-wrap items-center gap-2 text-[11px] font-mono">
                  <span :class="watcherStatus?.installed ? 'text-emerald-300' : 'text-slate-400'">Watcher: {{ watcherStatus?.installed ? 'Terpasang' : 'Belum' }}</span>
                  <span v-if="watcherStatus?.lastRunAt" class="text-slate-400">· Last run: {{ watcherStatus.lastRunAt }}</span>
                  <span class="text-slate-500">· curl={{ watcherStatus?.hasCurl ? 'OK' : 'NO' }} openssl={{ watcherStatus?.hasOpenSsl ? 'OK' : 'NO' }}</span>
                </div>
                <div class="flex items-center gap-2">
                  <label class="inline-flex items-center gap-1 cursor-pointer"><input type="checkbox" v-model="useSudo" class="rounded" /><span>sudo</span></label>
                  <input v-if="useSudo" v-model="sudoPass" type="password" autocomplete="off" placeholder="Password sudo" class="w-32 bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-0.5 text-[11px] font-mono" />
                  <button @click="loadWatcherStatus" class="px-2 py-1 rounded bg-[#182135] text-slate-200 text-[11px] cursor-pointer">Refresh</button>
                </div>
              </div>

              <div class="bg-[#111622] border border-[#222b40] rounded-xl p-3.5 space-y-3">
                <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">Interval (menit)</label>
                    <select v-model.number="watcherForm.intervalMinutes" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono">
                      <option :value="1">1</option><option :value="5">5</option><option :value="10">10</option><option :value="15">15</option><option :value="30">30</option>
                    </select>
                  </div>
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">CPU %</label>
                    <input v-model.number="watcherForm.cpuWarnPercent" type="number" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" />
                  </div>
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">RAM %</label>
                    <input v-model.number="watcherForm.ramWarnPercent" type="number" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" />
                  </div>
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">Disk %</label>
                    <input v-model.number="watcherForm.diskWarnPercent" type="number" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" />
                  </div>
                </div>
                <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">Service systemd (koma)</label>
                    <input v-model="servicesInput" placeholder="nginx, fail2ban, docker" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" />
                  </div>
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">Container Docker (koma)</label>
                    <input v-model="containersInput" placeholder="api, postgres" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" />
                  </div>
                  <div>
                    <label class="block text-[10px] text-slate-400 mb-1">Domain SSL (koma)</label>
                    <input v-model="domainsInput" placeholder="example.com" class="w-full bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" />
                  </div>
                </div>
                <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  <select v-model="watcherForm.channelKind" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5">
                    <option value="telegram">Telegram</option>
                    <option value="discord">Discord</option>
                    <option value="slack">Slack</option>
                    <option value="generic">Generic JSON</option>
                  </select>
                  <input v-model="watcherSecret" type="password" autocomplete="off" placeholder="Bot Token / Webhook URL (file 0600)" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
                  <input v-if="watcherForm.channelKind === 'telegram'" v-model="watcherForm.telegramChatId" placeholder="Chat ID Telegram" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1.5 font-mono" />
                </div>
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex items-center gap-2">
                    <select v-if="channels.length" @change="copySecretFromChannel($event)" class="bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 text-[11px] text-slate-300">
                      <option value="">Salin dari channel Desktop...</option>
                      <option v-for="ch in channels" :key="'cp_' + ch.id" :value="ch.id">{{ ch.name }} ({{ ch.kind }})</option>
                    </select>
                    <input v-model.number="watcherForm.fail2banSpikeThreshold" type="number" min="0" placeholder="0" class="w-20 bg-[#0a0d14] border border-[#2a334a] rounded px-2 py-1 font-mono" title="Ambang spike banned Fail2ban (0 = nonaktif)" />
                    <span class="text-[10px] text-slate-400">Ambang F2B</span>
                  </div>
                  <div class="flex gap-2">
                    <button v-if="watcherStatus?.installed" @click="removeWatcher" :disabled="isBusy" class="px-3 py-1.5 rounded-lg bg-rose-950/60 hover:bg-rose-900/70 disabled:opacity-50 text-rose-200 cursor-pointer">Hapus Watcher</button>
                    <button v-if="watcherStatus?.installed" @click="testRunWatcher" :disabled="isBusy" class="px-3 py-1.5 rounded-lg bg-[#182135] hover:bg-[#22304c] disabled:opacity-50 text-cyan-300 cursor-pointer">Uji Jalankan</button>
                    <button @click="installWatcher" :disabled="isBusy" class="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white font-semibold cursor-pointer">Pasang / Perbarui Watcher</button>
                  </div>
                </div>
              </div>
            </template>
          </div>

          <!-- Tab 3: Logs -->
          <div v-else class="space-y-3">
            <div>
              <div class="text-[11px] font-semibold text-slate-300 mb-1">Log Relay Desktop (Sesi Ini)</div>
              <pre class="bg-[#070a10] border border-[#1f2638] rounded-lg p-3 font-mono text-[11px] text-slate-300 max-h-48 overflow-y-auto whitespace-pre-wrap">{{ desktopLogs.join('\n') || '(belum ada pengiriman)' }}</pre>
            </div>
            <div>
              <div class="text-[11px] font-semibold text-slate-300 mb-1">Log Watcher Server (/var/log/boba-watcher.log)</div>
              <pre class="bg-[#070a10] border border-[#1f2638] rounded-lg p-3 font-mono text-[11px] text-slate-300 max-h-48 overflow-y-auto whitespace-pre-wrap">{{ watcherStatus?.recentLog || '(kosong atau watcher belum terpasang)' }}</pre>
            </div>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import AlertWebhookGuidePanel from './AlertWebhookGuidePanel.vue';
import {
  formatWebhookPayload,
  isValidWebhookSecret,
  isValidTelegramChatId,
  buildWatcherInstallCommand,
  buildWatcherStatusCommand,
  buildWatcherRemoveCommand,
  parseWatcherStatus,
  type WebhookChannelMeta,
  type WebhookChannelKind,
  type ServerWatcherConfig,
  type ServerWatcherStatus,
} from '../utils/alertWebhooks.js';

const CHANNELS_STATE_KEY = 'alert_channels.json';

const props = defineProps<{
  isOpen: boolean;
  sessionId?: string;
  hostTitle?: string;
  initialUseSudo?: boolean;
}>();

const emit = defineEmits(['close']);
const dialogStore = useDialogStore();

const isGuideOpen = ref(false);
const activeTab = ref<'channels' | 'watcher' | 'logs'>('channels');
const channels = ref<WebhookChannelMeta[]>([]);
const desktopLogs = ref<string[]>([]);
const testingId = ref('');
const isBusy = ref(false);
let watcherFetchSeq = 0;

const newCh = ref<{
  name: string;
  kind: WebhookChannelKind;
  telegramChatId: string;
  minLevel: 'warn' | 'high' | 'critical';
  sendRecovery: boolean;
}>({
  name: '',
  kind: 'telegram',
  telegramChatId: '',
  minLevel: 'high',
  sendRecovery: true,
});
const newChSecret = ref('');

const useSudo = ref(Boolean(props.initialUseSudo));
const sudoPass = ref('');
const watcherStatus = ref<ServerWatcherStatus | null>(null);
const watcherSecret = ref('');
const servicesInput = ref('nginx, fail2ban');
const containersInput = ref('');
const domainsInput = ref('');
const watcherForm = ref<ServerWatcherConfig>({
  enabled: true,
  intervalMinutes: 5,
  cooldownMinutes: 60,
  remindHours: 6,
  diskWarnPercent: 85,
  ramWarnPercent: 90,
  cpuWarnPercent: 90,
  loadRatioWarn: 1.5,
  watchedServices: ['nginx', 'fail2ban'],
  watchedContainers: [],
  sslDomains: [],
  sslWarnDays: 14,
  fail2banSpikeThreshold: 0,
  channelKind: 'telegram',
  telegramChatId: '',
});

async function loadChannels() {
  try {
    const raw = await tauriBridge.localStateLoad(CHANNELS_STATE_KEY);
    const list: WebhookChannelMeta[] = raw ? JSON.parse(raw) : [];
    const hydrated: WebhookChannelMeta[] = [];
    for (const ch of list) {
      const hasSecret = await tauriBridge.webhookHasSecret(ch.id).catch(() => false);
      hydrated.push({ ...ch, hasSecret });
    }
    channels.value = hydrated;
  } catch {
    channels.value = [];
  }
}

async function saveChannelsMeta() {
  const clean = channels.value.map(({ hasSecret: _hs, ...rest }) => ({ ...rest, hasSecret: true }));
  await tauriBridge.localStateSave(CHANNELS_STATE_KEY, JSON.stringify(clean));
}

async function addChannel() {
  if (isBusy.value) return;
  if (!newCh.value.name.trim()) {
    dialogStore.showToast('Nama channel wajib diisi.', 'warning');
    return;
  }
  const secretErr = isValidWebhookSecret(newCh.value.kind, newChSecret.value);
  if (secretErr) {
    dialogStore.showToast(secretErr, 'warning');
    return;
  }
  if (newCh.value.kind === 'telegram' && !isValidTelegramChatId(newCh.value.telegramChatId)) {
    dialogStore.showToast('Telegram Chat ID tidak valid.', 'warning');
    return;
  }
  const id = `wh_${Date.now().toString(36)}`;
  isBusy.value = true;
  try {
    await tauriBridge.webhookSetSecret(id, newChSecret.value.trim());
    channels.value.push({
      id,
      name: newCh.value.name.trim(),
      kind: newCh.value.kind,
      enabled: true,
      telegramChatId: newCh.value.kind === 'telegram' ? newCh.value.telegramChatId.trim() : undefined,
      minLevel: newCh.value.minLevel,
      sendRecovery: newCh.value.sendRecovery,
      hasSecret: true,
    });
    await saveChannelsMeta();
    newCh.value.name = '';
    newCh.value.telegramChatId = '';
    newChSecret.value = '';
    dialogStore.showToast('Channel webhook disimpan aman di OS Keyring.', 'success');
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyimpan secret ke Keyring: ${err}`, 'error');
  } finally {
    isBusy.value = false;
  }
}

async function toggleChannel(id: string, event?: Event) {
  const ch = channels.value.find((c) => c.id === id);
  if (!ch) return;
  if (ch.enabled) {
    const ok = await dialogStore.confirm({
      title: `Nonaktifkan Channel "${ch.name}"?`,
      description: 'Notifikasi alert tidak akan lagi dikirim ke channel ini sampai diaktifkan kembali.',
      confirmText: 'Nonaktifkan',
      cancelText: 'Batal',
      isDestructive: false,
    });
    if (!ok) {
      if (event?.target instanceof HTMLInputElement) event.target.checked = true;
      return;
    }
  }
  ch.enabled = !ch.enabled;
  await saveChannelsMeta();
}

async function removeChannel(id: string) {
  if (isBusy.value) return;
  const ch = channels.value.find((c) => c.id === id);
  const ok = await dialogStore.confirm({
    title: `Hapus Channel "${ch?.name || id}"?`,
    description: 'Secret webhook di OS Keyring dan konfigurasi channel akan dihapus permanen.',
    confirmText: 'Hapus',
    isDestructive: true,
  });
  if (!ok) return;
  isBusy.value = true;
  try {
    await tauriBridge.webhookDeleteSecret(id).catch(() => {});
    channels.value = channels.value.filter((c) => c.id !== id);
    await saveChannelsMeta();
    dialogStore.showToast('Channel webhook dihapus.', 'success');
  } finally {
    isBusy.value = false;
  }
}

async function sendTestChannel(ch: WebhookChannelMeta) {
  testingId.value = ch.id;
  try {
    const payload = formatWebhookPayload(ch.kind, {
      hostTitle: props.hostTitle || 'BOBA Desktop',
      kind: 'test',
      level: 'ok',
      title: 'Pesan Uji Webhook',
      body: `Koneksi alert channel "${ch.name}" berhasil diverifikasi.`,
      timestampIso: new Date().toISOString(),
    });
    const res = await tauriBridge.webhookSendAlert({
      channelId: ch.id,
      kind: ch.kind,
      telegramChatId: ch.telegramChatId || null,
      payloadJson: payload,
    });
    desktopLogs.value.unshift(`[OK] ${new Date().toLocaleTimeString()} ${ch.name}: ${res}`);
    dialogStore.showToast(`Pesan uji terkirim (${res}).`, 'success');
  } catch (err: any) {
    desktopLogs.value.unshift(`[ERR] ${new Date().toLocaleTimeString()} ${ch.name}: ${err}`);
    dialogStore.showToast(`Gagal kirim uji: ${err}`, 'error');
  } finally {
    testingId.value = '';
  }
}

async function execSudo(cmd: string) {
  if (!props.sessionId) throw new Error('Tidak ada sesi SSH aktif.');
  return await tauriBridge.sshExecSudoCommand(
    props.sessionId,
    cmd,
    useSudo.value,
    sudoPass.value || undefined,
  );
}

async function loadWatcherStatus() {
  if (!props.sessionId) return;
  const seq = ++watcherFetchSeq;
  try {
    const out = await execSudo(buildWatcherStatusCommand(useSudo.value && !sudoPass.value));
    if (seq !== watcherFetchSeq) return;
    watcherStatus.value = parseWatcherStatus(out);
  } catch (err: any) {
    if (seq !== watcherFetchSeq) return;
    dialogStore.showToast(`Gagal membaca status watcher: ${err}`, 'error');
  }
}

async function copySecretFromChannel(ev: Event) {
  const el = ev.target as HTMLSelectElement;
  const id = el.value;
  el.value = '';
  if (!id) return;
  const ch = channels.value.find((c) => c.id === id);
  if (!ch) return;
  const sec = await tauriBridge.webhookGetSecret(ch.id).catch(() => null);
  if (sec) {
    watcherForm.value.channelKind = ch.kind;
    watcherForm.value.telegramChatId = ch.telegramChatId || '';
    watcherSecret.value = sec;
    dialogStore.showToast(`Secret disalin sementara dari "${ch.name}".`, 'info');
  }
}

async function installWatcher() {
  if (isBusy.value) return;
  watcherForm.value.watchedServices = servicesInput.value.split(',').map((s) => s.trim()).filter(Boolean);
  watcherForm.value.watchedContainers = containersInput.value.split(',').map((s) => s.trim()).filter(Boolean);
  watcherForm.value.sslDomains = domainsInput.value.split(',').map((s) => s.trim()).filter(Boolean);
  isBusy.value = true;
  try {
    const cmd = buildWatcherInstallCommand(watcherForm.value, watcherSecret.value, useSudo.value && !sudoPass.value);
    await execSudo(cmd);
    watcherSecret.value = '';
    dialogStore.showToast('Watcher 24/7 berhasil dipasang (secret.env mode 0600).', 'success');
    await loadWatcherStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal memasang watcher: ${err}`, 'error');
  } finally {
    isBusy.value = false;
  }
}

async function testRunWatcher() {
  if (isBusy.value) return;
  isBusy.value = true;
  try {
    const s = useSudo.value && !sudoPass.value ? 'sudo -n ' : '';
    await execSudo(`${s}sh /usr/local/lib/boba-watcher/watch.sh && echo "OK"`);
    dialogStore.showToast('Watcher dijalankan sekali. Cek tab Log & Riwayat.', 'success');
    await loadWatcherStatus();
  } catch (err: any) {
    dialogStore.showToast(`Uji watcher gagal: ${err}`, 'error');
  } finally {
    isBusy.value = false;
  }
}

async function removeWatcher() {
  if (isBusy.value) return;
  const ok = await dialogStore.confirm({
    title: 'Hapus Watcher Server 24/7?',
    description: 'Jadwal cron, script watch.sh, dan file secret.env akan dihapus dari server.',
    confirmText: 'Hapus',
    isDestructive: true,
  });
  if (!ok) return;
  isBusy.value = true;
  try {
    await execSudo(buildWatcherRemoveCommand(useSudo.value && !sudoPass.value));
    dialogStore.showToast('Watcher dihapus bersih dari server.', 'success');
    await loadWatcherStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus watcher: ${err}`, 'error');
  } finally {
    isBusy.value = false;
  }
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || dialogStore.isOpen) return;
  if (e.key === 'Escape') {
    e.stopPropagation();
    emit('close');
  }
}

watch(
  () => props.isOpen,
  (val) => {
    if (val) {
      useSudo.value = Boolean(props.initialUseSudo);
      void loadChannels();
      if (props.sessionId) void loadWatcherStatus();
    } else {
      watcherFetchSeq += 1;
      watcherStatus.value = null;
      newChSecret.value = '';
      watcherSecret.value = '';
      sudoPass.value = '';
    }
  },
  { immediate: true },
);

onMounted(() => window.addEventListener('keydown', handleKeydown));
onUnmounted(() => {
  newChSecret.value = '';
  watcherSecret.value = '';
  sudoPass.value = '';
  window.removeEventListener('keydown', handleKeydown);
});
</script>
