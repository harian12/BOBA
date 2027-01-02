<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4 animate-fade-in"
    @click.self="$emit('close')"
    @click.stop
  >
    <div
      class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-5xl h-[92vh] flex flex-col overflow-hidden text-slate-200 select-none"
      @click.stop
    >
      <!-- Header Row 1 -->
      <header class="bg-[#141824] border-b border-[#262c3d] shrink-0">
        <div class="flex items-center justify-between gap-3 px-4 sm:px-5 py-3">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-emerald-950/60 border border-emerald-600/40 text-emerald-400 flex items-center justify-center shrink-0">
              <Icon icon="lucide:shield-ban" class="w-5 h-5" />
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2 flex-wrap">
                <h2 class="text-sm font-bold text-slate-100 whitespace-nowrap leading-tight">Fail2ban Manager</h2>
                <span
                  v-if="hasLoadedOnce && !status.isInstalled"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-rose-950/70 text-rose-300 border border-rose-700/50"
                >
                  Belum Terpasang
                </span>
                <span
                  v-else-if="status.configAccessDenied"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-amber-950/70 text-amber-300 border border-amber-700/50"
                >
                  Butuh Sudo
                </span>
                <span
                  v-else-if="status.isInstalled && status.isActive"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-emerald-950/70 text-emerald-300 border border-emerald-700/50 inline-flex items-center gap-1.5"
                >
                  <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                  <span>Aktif</span>
                </span>
                <span
                  v-else-if="status.isInstalled"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-amber-950/70 text-amber-300 border border-amber-700/50"
                >
                  Berhenti ({{ status.serviceState }})
                </span>
                <span
                  v-if="status.version"
                  class="px-2 py-0.5 rounded-full text-[10px] font-mono whitespace-nowrap shrink-0 bg-[#1b2030] text-slate-400 border border-[#2c344a]"
                >
                  {{ status.version }}
                </span>
              </div>
              <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle }}</p>
            </div>
          </div>

          <div class="flex items-center gap-2 shrink-0">
            <button
              @click="$emit('open-security-log')"
              class="h-8 px-2.5 bg-[#1e2333] hover:bg-rose-950/60 border border-[#2e374d] hover:border-rose-700/60 text-rose-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer"
              title="Investigasi log serangan & brute-force"
            >
              <Icon icon="lucide:radar" class="w-3.5 h-3.5" />
              <span class="hidden md:inline">Log Serangan</span>
            </button>
            <button
              @click="isGuideOpen = !isGuideOpen"
              :class="[
                'h-8 px-2.5 border rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer',
                isGuideOpen
                  ? 'bg-emerald-600/20 border-emerald-500/60 text-emerald-300'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border-[#2e374d] text-slate-300'
              ]"
              title="Buka panduan penggunaan Fail2ban"
            >
              <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Panduan</span>
            </button>
            <button
              @click="refreshStatus()"
              :disabled="isLoading"
              class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap disabled:opacity-50 cursor-pointer"
              title="Segarkan data"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin text-emerald-400' : '']" />
              <span class="hidden sm:inline">Refresh</span>
            </button>
            <button
              @click="$emit('close')"
              class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg transition cursor-pointer"
              title="Tutup (Esc)"
            >
              <Icon icon="lucide:x" class="w-4 h-4" />
            </button>
          </div>
        </div>

        <!-- Header Row 2: Sudo & Auto-Refresh control strip -->
        <div class="flex items-center justify-between gap-3 px-4 sm:px-5 py-2 bg-[#10131d] border-t border-[#202636] flex-wrap">
          <div class="flex items-center gap-2">
            <label class="inline-flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                v-model="useSudo"
                @change="(!useSudo || sudoPass) ? refreshStatus() : undefined"
                class="rounded bg-[#181d2c] border-slate-600 text-emerald-500 focus:ring-0 cursor-pointer"
              />
              <span class="font-mono text-[11px] font-semibold text-emerald-400">sudo</span>
            </label>
            <input
              v-if="useSudo"
              v-model="sudoPass"
              type="password"
              placeholder="Password sudo (opsional)"
              class="h-7 w-44 px-2.5 rounded-md bg-[#161a26] border border-[#2b3246] text-[11px] text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500 select-text"
              @keydown.enter="refreshStatus()"
            />
          </div>
          <div class="flex items-center gap-2 text-[11px] text-slate-400">
            <span class="inline-flex items-center gap-1.5">
              <span :class="['w-1.5 h-1.5 rounded-full', autoRefreshSec > 0 ? 'bg-emerald-400 animate-pulse' : 'bg-slate-600']"></span>
              <span>Auto-Refresh:</span>
            </span>
            <select
              v-model.number="autoRefreshSec"
              class="h-7 px-2 rounded-md bg-[#161a26] border border-[#2b3246] text-[11px] text-slate-200 focus:outline-none focus:border-emerald-500 cursor-pointer"
            >
              <option :value="0">Off</option>
              <option :value="5">5 detik</option>
              <option :value="10">10 detik</option>
            </select>
          </div>
        </div>
      </header>

      <!-- Collapsible Beginner Guide -->
      <Fail2banGuidePanel v-if="isGuideOpen" @close="isGuideOpen = false" />

      <!-- Flash Feedback -->
      <div
        v-if="feedbackMsg"
        :class="[
          'px-4 py-2 text-xs flex items-center justify-between gap-2 border-b shrink-0',
          feedbackType === 'error'
            ? 'bg-rose-950/50 border-rose-800/50 text-rose-200'
            : 'bg-emerald-950/50 border-emerald-800/50 text-emerald-200'
        ]"
      >
        <div class="flex items-center gap-2 min-w-0">
          <Icon :icon="feedbackType === 'error' ? 'lucide:alert-circle' : 'lucide:check-circle-2'" class="w-4 h-4 shrink-0" />
          <span class="truncate">{{ feedbackMsg }}</span>
        </div>
        <button @click="feedbackMsg = ''" class="text-slate-400 hover:text-white text-xs cursor-pointer shrink-0">✕</button>
      </div>

      <!-- Not Installed State -->
      <div v-if="hasLoadedOnce && !status.isInstalled && !isLoading" class="flex-1 flex items-center justify-center p-6">
        <div class="max-w-md w-full bg-[#151925] border border-[#262c3d] rounded-xl p-6 text-center space-y-4">
          <div class="w-12 h-12 rounded-xl bg-rose-950/50 border border-rose-700/40 text-rose-400 flex items-center justify-center mx-auto">
            <Icon icon="lucide:shield-off" class="w-6 h-6" />
          </div>
          <div class="space-y-1.5">
            <h3 class="text-sm font-bold text-slate-100">Fail2ban Belum Terpasang di Server</h3>
            <p class="text-xs text-slate-400 leading-relaxed">
              Fail2ban melindungi server Anda dari brute-force SSH, Nginx, Apache, database, dan layanan lain dengan memblokir IP penyerang secara otomatis.
            </p>
          </div>
          <button
            @click="installFail2ban"
            :disabled="isInstalling"
            class="h-9 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-2 cursor-pointer"
          >
            <Icon :icon="isInstalling ? 'lucide:loader-2' : 'lucide:download'" :class="['w-4 h-4', isInstalling ? 'animate-spin' : '']" />
            <span>{{ isInstalling ? 'Memasang Fail2ban...' : 'Install Fail2ban Sekarang' }}</span>
          </button>
          <p class="text-[10px] text-slate-500">Mendukung apt (Debian/Ubuntu), dnf/yum (RHEL/Alma), apk (Alpine), dan pacman (Arch).</p>
          <pre v-if="installLog" class="text-left max-h-36 overflow-auto p-2.5 rounded-lg bg-[#0b0e14] border border-[#222839] text-[10px] font-mono text-slate-300 whitespace-pre-wrap">{{ installLog }}</pre>
        </div>
      </div>

      <!-- Access Denied Banner -->
      <div v-else-if="status.configAccessDenied && !isLoading" class="flex-1 flex items-center justify-center p-6">
        <div class="max-w-md w-full bg-[#151925] border border-amber-700/40 rounded-xl p-6 text-center space-y-3">
          <div class="w-11 h-11 rounded-xl bg-amber-950/60 border border-amber-700/50 text-amber-400 flex items-center justify-center mx-auto">
            <Icon icon="lucide:lock" class="w-5 h-5" />
          </div>
          <h3 class="text-sm font-bold text-slate-100">Akses Membutuhkan Hak Sudo</h3>
          <p class="text-xs text-slate-400 leading-relaxed">
            Aktifkan centang <code class="text-emerald-400 font-mono">sudo</code> pada bar di atas (dan isi password sudo jika diperlukan), lalu klik <strong class="text-slate-200">Refresh</strong>.
          </p>
          <button
            @click="useSudo = true; refreshStatus()"
            class="h-8 px-4 rounded-lg bg-amber-600 hover:bg-amber-500 text-white text-xs font-semibold cursor-pointer"
          >
            Aktifkan Sudo & Coba Lagi
          </button>
        </div>
      </div>

      <!-- Main Body -->
      <div v-else class="flex flex-1 overflow-hidden">
        <!-- Sidebar Navigation -->
        <nav class="w-44 sm:w-52 border-r border-[#262c3d] bg-[#141724] p-2 flex flex-col gap-1 shrink-0 overflow-y-auto">
          <button
            v-for="tab in navTabs"
            :key="tab.id"
            @click="switchTab(tab.id)"
            :class="[
              'flex items-center justify-between gap-2 px-3 py-2 rounded-lg text-xs transition text-left cursor-pointer',
              activeTab === tab.id
                ? 'bg-[#1d2436] text-emerald-300 font-semibold border border-emerald-700/40'
                : 'text-slate-400 hover:bg-[#191f2f] hover:text-slate-200 border border-transparent'
            ]"
          >
            <div class="flex items-center gap-2 min-w-0">
              <Icon :icon="tab.icon" class="w-4 h-4 shrink-0" />
              <span class="truncate">{{ tab.label }}</span>
            </div>
            <span
              v-if="tab.badge !== undefined && tab.badge > 0"
              :class="[
                'text-[10px] px-1.5 py-0.5 rounded-full tabular-nums shrink-0',
                tab.id === 'banned' ? 'bg-rose-950/80 text-rose-300 border border-rose-800/50' : 'bg-[#20273a] text-slate-300'
              ]"
            >
              {{ tab.badge }}
            </span>
          </button>

          <div class="mt-auto pt-3 px-2 border-t border-[#22283a] text-[10px] text-slate-500 space-y-1">
            <div class="flex items-center justify-between">
              <span>Backend Log</span>
              <span class="font-mono text-slate-400">{{ status.detectedLogBackend }}</span>
            </div>
            <div class="flex items-center justify-between" v-if="status.clientIp">
              <span>IP Anda</span>
              <span class="font-mono text-slate-400 truncate max-w-[95px]" :title="status.clientIp">{{ status.clientIp }}</span>
            </div>
          </div>
        </nav>

        <!-- Content Area -->
        <main class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-4 select-text">
          <!-- Loading Overlay when first fetch -->
          <div v-if="isLoading && !hasLoadedOnce" class="h-full flex flex-col items-center justify-center gap-2 text-slate-400 text-xs">
            <Icon icon="lucide:loader-2" class="w-6 h-6 animate-spin text-emerald-400" />
            <span>Membaca status & konfigurasi Fail2ban...</span>
          </div>

          <!-- TAB: OVERVIEW & JAILS -->
          <template v-else-if="activeTab === 'jails'">
            <!-- Anti-lockout banner -->
            <div
              v-if="status.clientIp && !isClientIpIgnored"
              class="p-3 rounded-xl bg-amber-950/35 border border-amber-700/50 flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
            >
              <div class="flex items-start gap-2.5">
                <Icon icon="lucide:shield-alert" class="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                <div>
                  <div class="font-semibold text-amber-200">IP koneksi Anda belum ada di ignoreip</div>
                  <p class="text-[11px] text-slate-300">
                    IP <code class="font-mono text-white">{{ status.clientIp }}</code> berisiko ikut ter-ban jika salah login SSH berkali-kali.
                  </p>
                </div>
              </div>
              <button
                @click="whitelistClientIp"
                :disabled="isActionBusy"
                class="h-8 px-3 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white text-xs font-semibold whitespace-nowrap shrink-0 cursor-pointer"
              >
                + Whitelist IP Saya
              </button>
            </div>

            <!-- Metrics Grid -->
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-3">
              <div class="bg-[#151925] border border-[#262c3d] rounded-xl p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-400">Jail Aktif</div>
                <div class="text-xl font-bold text-emerald-300 mt-1 tabular-nums">{{ status.runtimeJails.length }}</div>
                <div class="text-[10px] text-slate-500">{{ status.configuredJails.length }} terkonfigurasi</div>
              </div>
              <div class="bg-[#151925] border border-[#262c3d] rounded-xl p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-400">IP Sedang Diban</div>
                <div class="text-xl font-bold text-rose-300 mt-1 tabular-nums">{{ totalCurrentlyBanned }}</div>
                <div class="text-[10px] text-slate-500">lintas semua jail</div>
              </div>
              <div class="bg-[#151925] border border-[#262c3d] rounded-xl p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-400">Total Histori Ban</div>
                <div class="text-xl font-bold text-slate-100 mt-1 tabular-nums">{{ totalHistoricalBanned }}</div>
                <div class="text-[10px] text-slate-500">{{ totalHistoricalFailed }} percobaan gagal</div>
              </div>
              <div class="bg-[#151925] border border-[#262c3d] rounded-xl p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-400">Firewall / Banaction</div>
                <div class="text-sm font-bold text-blue-300 mt-2 font-mono truncate">{{ status.defaultConfig.banaction }}</div>
                <div class="text-[10px] text-slate-500">bantime: {{ status.defaultConfig.bantime }}</div>
              </div>
            </div>

            <!-- Action Toolbar -->
            <div class="flex items-center justify-between gap-2 flex-wrap bg-[#151925] border border-[#262c3d] rounded-xl p-2.5">
              <div class="flex items-center gap-1.5 flex-wrap">
                <button
                  v-if="status.isActive"
                  @click="runServiceAction('stop')"
                  :disabled="isActionBusy"
                  class="h-8 px-3 rounded-lg bg-amber-950/60 hover:bg-amber-900/60 border border-amber-700/50 text-amber-300 text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:square" class="w-3.5 h-3.5" />
                  <span>Stop</span>
                </button>
                <button
                  v-else
                  @click="runServiceAction('start')"
                  :disabled="isActionBusy"
                  class="h-8 px-3 rounded-lg bg-emerald-950/60 hover:bg-emerald-900/60 border border-emerald-700/50 text-emerald-300 text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:play" class="w-3.5 h-3.5" />
                  <span>Start</span>
                </button>
                <button
                  @click="runServiceAction('restart')"
                  :disabled="isActionBusy"
                  class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:rotate-cw" class="w-3.5 h-3.5" />
                  <span>Restart</span>
                </button>
                <button
                  @click="runServiceAction('reload')"
                  :disabled="isActionBusy"
                  class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:refresh-ccw" class="w-3.5 h-3.5" />
                  <span>Reload</span>
                </button>
                <button
                  @click="runServiceAction('test')"
                  :disabled="isActionBusy"
                  class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-blue-300 text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                  title="Jalankan fail2ban-client -t untuk memeriksa validitas konfigurasi"
                >
                  <Icon icon="lucide:check-check" class="w-3.5 h-3.5" />
                  <span>Uji Config</span>
                </button>
              </div>
              <div class="flex items-center gap-2">
                <button
                  @click="activeTab = 'presets'"
                  class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-emerald-300 text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:layout-grid" class="w-3.5 h-3.5" />
                  <span>Dari Preset</span>
                </button>
                <button
                  @click="openNewCustomJail"
                  class="h-8 px-3 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
                  <span>Jail Custom</span>
                </button>
              </div>
            </div>

            <!-- Jail List -->
            <div class="space-y-2.5">
              <div class="flex items-center justify-between gap-2">
                <h3 class="text-xs font-bold text-slate-200 flex items-center gap-2">
                  <span>Daftar Jail</span>
                  <span class="px-1.5 py-0.5 rounded-full bg-[#1d2233] text-[10px] text-slate-400 tabular-nums">{{ mergedJails.length }}</span>
                </h3>
                <input
                  v-model="jailSearch"
                  placeholder="Cari jail..."
                  class="h-8 w-48 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500"
                />
              </div>

              <div v-if="filteredMergedJails.length === 0" class="bg-[#151925] border border-dashed border-[#2c344a] rounded-xl p-8 text-center space-y-2">
                <p class="text-xs text-slate-400">Belum ada jail yang cocok atau aktif.</p>
                <button
                  @click="activeTab = 'presets'"
                  class="h-8 px-3.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold cursor-pointer"
                >
                  Pilih dari Katalog Preset
                </button>
              </div>

              <div
                v-for="item in filteredMergedJails"
                :key="item.name"
                class="bg-[#151925] border border-[#262c3d] hover:border-[#343d57] rounded-xl p-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3 transition"
              >
                <div class="min-w-0 space-y-1">
                  <div class="flex items-center gap-2 flex-wrap">
                    <span :class="['w-2 h-2 rounded-full shrink-0', item.isRunning ? 'bg-emerald-400' : item.enabled ? 'bg-amber-400' : 'bg-slate-600']"></span>
                    <span class="font-mono text-xs font-bold text-slate-100">{{ item.name }}</span>
                    <span
                      :class="[
                        'px-1.5 py-0.5 rounded text-[10px] font-semibold',
                        item.isRunning ? 'bg-emerald-950/70 text-emerald-300 border border-emerald-800/50'
                          : item.enabled ? 'bg-amber-950/70 text-amber-300 border border-amber-800/50'
                          : 'bg-[#1f2536] text-slate-400'
                      ]"
                    >
                      {{ item.isRunning ? 'Berjalan' : item.enabled ? 'Enabled (belum aktif)' : 'Nonaktif' }}
                    </span>
                    <span v-if="item.isManagedByBoba" class="px-1.5 py-0.5 rounded text-[10px] bg-blue-950/60 text-blue-300 border border-blue-800/40">
                      BOBA
                    </span>
                    <span v-if="item.currentlyBanned > 0" class="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-rose-950/70 text-rose-300 border border-rose-800/50 tabular-nums">
                      {{ item.currentlyBanned }} banned
                    </span>
                  </div>
                  <div class="text-[11px] text-slate-400 flex items-center gap-x-2 gap-y-0.5 flex-wrap font-mono">
                    <span v-if="item.port">port: <span class="text-slate-300">{{ item.port }}</span></span>
                    <span v-if="item.filter">· filter: <span class="text-slate-300">{{ item.filter }}</span></span>
                    <span v-if="item.maxretry || item.findtime || item.bantime">
                      · <span class="text-slate-300">{{ item.maxretry || status.defaultConfig.maxretry }}x/{{ item.findtime || status.defaultConfig.findtime }} → ban {{ item.bantime || status.defaultConfig.bantime }}</span>
                    </span>
                    <span v-if="item.runtime && item.runtime.fileList.length > 0">· <span class="text-slate-300 tabular-nums">{{ item.runtime.fileList.length }} log</span></span>
                    <span v-if="item.runtime">· gagal: <span class="text-amber-300 tabular-nums">{{ item.runtime.currentlyFailed }}/{{ item.runtime.totalFailed }}</span></span>
                    <span v-if="item.runtime">· ban total: <span class="text-rose-300 tabular-nums">{{ item.runtime.totalBanned }}</span></span>
                  </div>
                  <div v-if="item.sourceFile" class="text-[10px] text-slate-500 font-mono truncate">
                    {{ item.sourceFile }}
                  </div>
                </div>

                <div class="flex items-center gap-1.5 shrink-0 flex-wrap">
                  <button
                    @click="toggleJail(item)"
                    :disabled="isActionBusy"
                    class="h-8 px-2.5 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-[11px] text-slate-200 cursor-pointer"
                    :title="item.enabled ? 'Nonaktifkan jail' : 'Aktifkan jail'"
                  >
                    {{ item.enabled ? 'Nonaktifkan' : 'Aktifkan' }}
                  </button>
                  <button
                    v-if="item.filter && hasFilter(stripFilterParams(item.filter))"
                    @click="openFilterForJail(item)"
                    class="h-8 px-2.5 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-[11px] text-violet-300 inline-flex items-center gap-1 cursor-pointer"
                    title="Lihat aturan regex filter & uji terhadap log jail ini"
                  >
                    <Icon icon="lucide:file-code-2" class="w-3.5 h-3.5" />
                    <span>Filter</span>
                  </button>
                  <button
                    @click="openEditJail(item)"
                    class="h-8 px-2.5 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-[11px] text-blue-300 inline-flex items-center gap-1 cursor-pointer"
                    title="Edit konfigurasi jail"
                  >
                    <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
                    <span>Edit</span>
                  </button>
                  <button
                    v-if="item.currentlyBanned > 0"
                    @click="unbanAllInJail(item.name)"
                    :disabled="isActionBusy"
                    class="h-8 px-2.5 rounded-lg bg-amber-950/50 hover:bg-amber-900/60 border border-amber-700/40 text-[11px] text-amber-300 cursor-pointer"
                    title="Lepas semua blokir IP di jail ini"
                  >
                    Unban All
                  </button>
                  <button
                    v-if="item.isManagedByBoba"
                    @click="deleteJailDropIn(item.name)"
                    :disabled="isActionBusy"
                    class="h-8 w-8 rounded-lg bg-rose-950/40 hover:bg-rose-900/50 border border-rose-800/40 text-rose-400 flex items-center justify-center cursor-pointer"
                    title="Hapus file override BOBA untuk jail ini"
                  >
                    <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </template>

          <!-- TAB: BANNED IPS -->
          <template v-else-if="activeTab === 'banned'">
            <div class="bg-[#151925] border border-[#262c3d] rounded-xl p-3.5 space-y-2.5">
              <div class="text-xs font-semibold text-slate-200 flex items-center gap-2">
                <Icon icon="lucide:ban" class="w-4 h-4 text-rose-400" />
                <span>Blokir IP Manual</span>
              </div>
              <div class="flex flex-col sm:flex-row gap-2">
                <select
                  v-model="manualBanJail"
                  class="h-8 px-2.5 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs text-slate-200 focus:outline-none focus:border-rose-500"
                >
                  <option value="" disabled>Pilih jail aktif</option>
                  <option v-for="j in status.runtimeJails" :key="j.name" :value="j.name">{{ j.name }}</option>
                </select>
                <input
                  v-model="manualBanIp"
                  placeholder="Contoh: 203.0.113.50"
                  class="flex-1 h-8 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs font-mono text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-rose-500"
                  @keydown.enter="manualBan"
                />
                <button
                  @click="manualBan"
                  :disabled="isActionBusy || !manualBanJail || !manualBanIp.trim()"
                  class="h-8 px-4 rounded-lg bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-white text-xs font-semibold cursor-pointer whitespace-nowrap"
                >
                  Ban IP
                </button>
              </div>
            </div>

            <div class="flex items-center justify-between gap-2 flex-wrap">
              <input
                v-model="bannedSearch"
                placeholder="Cari IP atau nama jail..."
                class="h-8 w-60 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500"
              />
              <button
                v-if="allBannedRows.length > 0"
                @click="unbanAllEverywhere"
                :disabled="isActionBusy"
                class="h-8 px-3 rounded-lg bg-rose-950/60 hover:bg-rose-900/60 border border-rose-700/50 text-rose-300 text-xs font-medium cursor-pointer"
              >
                Unban Semua IP ({{ allBannedRows.length }})
              </button>
            </div>

            <div v-if="filteredBannedRows.length === 0" class="bg-[#151925] border border-dashed border-[#2c344a] rounded-xl p-10 text-center text-xs text-slate-400">
              Tidak ada IP yang sedang diblokir saat ini.
            </div>
            <div v-else class="bg-[#151925] border border-[#262c3d] rounded-xl overflow-hidden">
              <table class="w-full text-xs text-left">
                <thead class="bg-[#111520] text-[10px] uppercase tracking-wider text-slate-400 border-b border-[#262c3d]">
                  <tr>
                    <th class="px-4 py-2.5">Alamat IP</th>
                    <th class="px-4 py-2.5">Jail</th>
                    <th class="px-4 py-2.5 text-right">Aksi</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-[#202636]">
                  <tr v-for="row in filteredBannedRows" :key="`${row.jail}:${row.ip}`" class="hover:bg-[#191f2e]">
                    <td class="px-4 py-2.5 font-mono text-rose-300 font-semibold">{{ row.ip }}</td>
                    <td class="px-4 py-2.5 font-mono text-slate-300">{{ row.jail }}</td>
                    <td class="px-4 py-2.5 text-right space-x-1.5">
                      <button
                        @click="whitelistAndUnban(row.jail, row.ip)"
                        :disabled="isActionBusy"
                        class="h-7 px-2.5 rounded-md bg-blue-950/60 hover:bg-blue-900/60 border border-blue-700/40 text-blue-300 text-[11px] cursor-pointer"
                        title="Tambahkan ke ignoreip global dan lepas blokir"
                      >
                        Whitelist
                      </button>
                      <button
                        @click="unbanIp(row.jail, row.ip)"
                        :disabled="isActionBusy"
                        class="h-7 px-2.5 rounded-md bg-emerald-950/60 hover:bg-emerald-900/60 border border-emerald-700/40 text-emerald-300 text-[11px] cursor-pointer"
                      >
                        Unban
                      </button>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>

          <!-- TAB: PRESET KATALOG -->
          <template v-else-if="activeTab === 'presets'">
            <div class="space-y-1">
              <h3 class="text-xs font-bold text-slate-100">Katalog Preset Jail Siap Pakai</h3>
              <p class="text-[11px] text-slate-400">
                Pilih preset sesuai layanan yang berjalan di server Anda. Sistem otomatis mendeteksi ketersediaan filter dan file log di server.
              </p>
            </div>

            <div class="flex items-center gap-1.5 flex-wrap">
              <button
                @click="presetCategory = 'all'"
                :class="[
                  'h-7 px-3 rounded-full text-[11px] border transition cursor-pointer',
                  presetCategory === 'all' ? 'bg-emerald-600/20 border-emerald-500 text-emerald-300 font-semibold' : 'bg-[#171c29] border-[#293147] text-slate-400 hover:text-slate-200'
                ]"
              >
                Semua ({{ FAIL2BAN_JAIL_PRESETS.length }})
              </button>
              <button
                v-for="cat in FAIL2BAN_PRESET_CATEGORIES"
                :key="cat.id"
                @click="presetCategory = cat.id"
                :class="[
                  'h-7 px-3 rounded-full text-[11px] border transition inline-flex items-center gap-1.5 cursor-pointer',
                  presetCategory === cat.id ? 'bg-emerald-600/20 border-emerald-500 text-emerald-300 font-semibold' : 'bg-[#171c29] border-[#293147] text-slate-400 hover:text-slate-200'
                ]"
              >
                <Icon :icon="cat.icon" :class="['w-3 h-3', cat.colorClass]" />
                <span>{{ cat.label }}</span>
              </button>
            </div>

            <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
              <div
                v-for="preset in filteredPresets"
                :key="preset.name"
                class="bg-[#151925] border border-[#262c3d] rounded-xl p-3.5 flex flex-col justify-between gap-3"
              >
                <div class="space-y-1.5">
                  <div class="flex items-start justify-between gap-2">
                    <div>
                      <div class="text-xs font-bold text-slate-100">{{ preset.label }}</div>
                      <div class="text-[10px] font-mono text-slate-500">[{{ preset.name }}] · port {{ preset.port }}</div>
                    </div>
                    <span
                      v-if="isPresetEnabled(preset.name)"
                      class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-950/70 text-emerald-300 border border-emerald-700/50 shrink-0"
                    >
                      Aktif
                    </span>
                  </div>
                  <p class="text-[11px] text-slate-300 leading-relaxed">{{ preset.description }}</p>
                  <p class="text-[10px] text-slate-400 leading-relaxed">
                    <strong class="text-slate-300">Ancaman:</strong> {{ preset.threatExample }}
                  </p>
                  <div class="flex items-center gap-1.5 flex-wrap pt-0.5">
                    <span
                      :class="[
                        'px-1.5 py-0.5 rounded text-[10px] border',
                        hasFilter(preset.filter)
                          ? 'bg-emerald-950/40 text-emerald-300 border-emerald-800/40'
                          : 'bg-amber-950/40 text-amber-300 border-amber-800/40'
                      ]"
                    >
                      {{ hasFilter(preset.filter) ? 'Filter Tersedia' : 'Filter Belum Ada' }}
                    </span>
                    <span
                      v-if="preset.defaultBackend === 'systemd' && status.detectedLogBackend === 'systemd'"
                      class="px-1.5 py-0.5 rounded text-[10px] bg-blue-950/40 text-blue-300 border border-blue-800/40"
                    >
                      Support systemd
                    </span>
                    <span
                      v-else-if="presetHasLog(preset)"
                      class="px-1.5 py-0.5 rounded text-[10px] bg-blue-950/40 text-blue-300 border border-blue-800/40"
                    >
                      Log Ditemukan
                    </span>
                    <span class="px-1.5 py-0.5 rounded text-[10px] bg-[#1d2233] text-slate-400 font-mono">
                      {{ preset.maxretry }}x / {{ preset.findtime }} → ban {{ preset.bantime }}
                    </span>
                  </div>
                </div>
                <div class="flex items-center justify-end gap-2 pt-1 border-t border-[#22283a]">
                  <button
                    v-if="!hasFilter(preset.filter) && preset.customFilterTemplate"
                    @click="openFilterFromTemplate(preset.filter, preset.customFilterTemplate)"
                    class="h-7 px-2.5 rounded-lg bg-amber-950/60 hover:bg-amber-900/60 border border-amber-700/50 text-amber-300 text-[11px] font-medium cursor-pointer"
                  >
                    Buat Filter Template
                  </button>
                  <button
                    @click="openPresetJail(preset)"
                    class="h-7 px-3 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-semibold cursor-pointer"
                  >
                    {{ isPresetEnabled(preset.name) ? 'Konfigurasi' : 'Aktifkan' }}
                  </button>
                </div>
              </div>
            </div>
          </template>

          <!-- TAB: CONFIG [DEFAULT] -->
          <template v-else-if="activeTab === 'default'">
            <div class="space-y-1">
              <h3 class="text-xs font-bold text-slate-100">Konfigurasi Global [DEFAULT]</h3>
              <p class="text-[11px] text-slate-400">
                Disimpan ke <code class="text-slate-300 font-mono">/etc/fail2ban/jail.local</code>. Bagian jail manual di bawah <code class="font-mono">[DEFAULT]</code> tetap dipertahankan utuh.
              </p>
            </div>

            <div class="bg-[#151925] border border-[#262c3d] rounded-xl p-4 space-y-4 text-xs">
              <!-- IgnoreIP -->
              <div class="space-y-1.5">
                <div class="flex items-center justify-between gap-2 flex-wrap">
                  <label class="text-[11px] font-semibold text-slate-200">ignoreip (Daftar Whitelist)</label>
                  <button
                    v-if="status.clientIp && !isIpCoveredByIgnoreList(status.clientIp, defaultForm.ignoreip)"
                    type="button"
                    @click="appendClientIpToDefaultForm"
                    class="h-6 px-2 rounded bg-amber-950/60 hover:bg-amber-900/60 border border-amber-700/50 text-amber-300 text-[10px] font-semibold cursor-pointer"
                  >
                    + Tambahkan IP Saya ({{ status.clientIp }})
                  </button>
                </div>
                <textarea
                  v-model="defaultForm.ignoreip"
                  rows="2"
                  placeholder="127.0.0.1/8 ::1 10.7.0.0/24"
                  class="w-full p-2.5 rounded-lg bg-[#0d1017] border border-[#2a3145] font-mono text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                />
                <p class="text-[10px] text-slate-500">Pisahkan dengan spasi. IP/CIDR di sini tidak akan pernah diblokir Fail2ban.</p>
              </div>

              <!-- bantime, findtime, maxretry -->
              <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
                <div class="space-y-1">
                  <label class="text-[11px] font-semibold text-slate-200">bantime</label>
                  <input
                    v-model="defaultForm.bantime"
                    class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] font-mono text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <div class="flex flex-wrap gap-1">
                    <button
                      v-for="opt in DURATION_QUICK_OPTIONS"
                      :key="opt.value"
                      type="button"
                      @click="defaultForm.bantime = opt.value"
                      class="px-1.5 py-0.5 rounded bg-[#1b2131] hover:bg-[#252d42] text-[10px] text-slate-400 hover:text-white cursor-pointer"
                    >
                      {{ opt.value }}
                    </button>
                  </div>
                </div>
                <div class="space-y-1">
                  <label class="text-[11px] font-semibold text-slate-200">findtime</label>
                  <input
                    v-model="defaultForm.findtime"
                    class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] font-mono text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <p class="text-[10px] text-slate-500">Rentang waktu hitung percobaan gagal (misal: 10m).</p>
                </div>
                <div class="space-y-1">
                  <label class="text-[11px] font-semibold text-slate-200">maxretry</label>
                  <input
                    v-model.number="defaultForm.maxretry"
                    type="number"
                    min="1"
                    max="1000"
                    class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] font-mono text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  />
                  <p class="text-[10px] text-slate-500">Maksimal gagal sebelum diblokir.</p>
                </div>
              </div>

              <!-- backend & banaction -->
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div class="space-y-1">
                  <label class="text-[11px] font-semibold text-slate-200">backend (Sumber Log)</label>
                  <select
                    v-model="defaultForm.backend"
                    class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  >
                    <option value="auto">auto (deteksi file log)</option>
                    <option value="systemd">systemd (journald - direkomendasikan di distro baru)</option>
                    <option value="pyinotify">pyinotify</option>
                    <option value="polling">polling</option>
                  </select>
                  <p class="text-[10px] text-slate-500">Server terdeteksi: <span class="font-mono text-slate-300">{{ status.detectedLogBackend }}</span></p>
                </div>
                <div class="space-y-1">
                  <label class="text-[11px] font-semibold text-slate-200">banaction (Firewall)</label>
                  <select
                    v-model="defaultForm.banaction"
                    class="w-full h-9 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                  >
                    <option v-for="opt in BANACTION_OPTIONS" :key="opt.value" :value="opt.value">
                      {{ opt.label }}{{ status.availableBanActions.includes(opt.value) ? ' ✓' : '' }}
                    </option>
                  </select>
                  <p class="text-[10px] text-slate-500">Pilih <code class="text-slate-400">ufw</code> jika Anda mengelola firewall lewat UFW.</p>
                </div>
              </div>

              <!-- Incremental Bantime -->
              <div class="p-3 rounded-lg bg-[#10141f] border border-[#232a3d] space-y-2.5">
                <label class="inline-flex items-center gap-2 cursor-pointer">
                  <input type="checkbox" v-model="defaultForm.bantimeIncrement" class="rounded bg-[#181d2c] border-slate-600 text-emerald-500 focus:ring-0 cursor-pointer" />
                  <span class="text-xs font-semibold text-slate-200">Aktifkan bantime.increment (Ban makin lama untuk penyerang berulang)</span>
                </label>
                <div v-if="defaultForm.bantimeIncrement" class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
                  <div class="space-y-1">
                    <label class="text-[10px] text-slate-400">bantime.factor</label>
                    <input
                      v-model="defaultForm.bantimeFactor"
                      placeholder="1 atau 2"
                      class="w-full h-8 px-2.5 rounded-md bg-[#0b0e14] border border-[#2a3145] font-mono text-xs text-slate-100"
                    />
                  </div>
                  <div class="space-y-1">
                    <label class="text-[10px] text-slate-400">bantime.maxtime</label>
                    <input
                      v-model="defaultForm.bantimeMaxtime"
                      placeholder="5w"
                      class="w-full h-8 px-2.5 rounded-md bg-[#0b0e14] border border-[#2a3145] font-mono text-xs text-slate-100"
                    />
                  </div>
                </div>
              </div>

              <div class="flex items-center justify-end gap-2 pt-2 border-t border-[#23293a]">
                <button
                  @click="resetDefaultForm"
                  class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 text-xs cursor-pointer"
                >
                  Reset
                </button>
                <button
                  @click="saveDefaultConfig"
                  :disabled="isActionBusy"
                  class="h-8 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon v-if="isActionBusy" icon="lucide:loader-2" class="w-3.5 h-3.5 animate-spin" />
                  <span>Simpan & Validasi</span>
                </button>
              </div>
            </div>
          </template>

          <!-- TAB: FILTERS -->
          <template v-else-if="activeTab === 'filters'">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div>
                <h3 class="text-xs font-bold text-slate-100">Custom Filters (/etc/fail2ban/filter.d/)</h3>
                <p class="text-[11px] text-slate-400">Kelola regex pencocokan log atau uji filter langsung dengan <code class="font-mono">fail2ban-regex</code>.</p>
              </div>
              <button
                @click="openNewFilter"
                class="h-8 px-3 rounded-lg bg-violet-600 hover:bg-violet-500 text-white text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
              >
                <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
                <span>Filter Baru</span>
              </button>
            </div>

            <input
              v-model="filterSearch"
              placeholder="Cari nama filter (contoh: nginx, sshd, apache)..."
              class="h-8 w-full sm:w-72 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-violet-500"
            />

            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
              <div
                v-for="f in filteredFilters"
                :key="f.name"
                class="bg-[#151925] border border-[#262c3d] rounded-lg p-3 flex items-center justify-between gap-2"
              >
                <div class="min-w-0">
                  <div class="font-mono text-xs text-slate-100 truncate">{{ f.name }}</div>
                  <div class="flex items-center gap-1 mt-1">
                    <span v-if="f.hasConf" class="px-1.5 py-0.5 rounded text-[9px] bg-[#20263a] text-slate-400">.conf</span>
                    <span v-if="f.hasLocal" class="px-1.5 py-0.5 rounded text-[9px] bg-violet-950/70 text-violet-300 border border-violet-800/40">.local</span>
                  </div>
                </div>
                <div class="flex items-center gap-1 shrink-0">
                  <button
                    @click="openEditFilter(f.name, f.hasLocal ? 'local' : 'conf')"
                    class="h-7 px-2 rounded bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-[10px] text-slate-200 cursor-pointer"
                  >
                    {{ f.hasLocal ? 'Edit' : 'Lihat' }}
                  </button>
                  <button
                    v-if="f.hasLocal"
                    @click="deleteLocalFilter(f.name)"
                    class="h-7 w-7 rounded bg-rose-950/40 hover:bg-rose-900/50 border border-rose-800/40 text-rose-400 flex items-center justify-center cursor-pointer"
                    title="Hapus override .local"
                  >
                    <Icon icon="lucide:trash-2" class="w-3 h-3" />
                  </button>
                </div>
              </div>
            </div>
          </template>

          <!-- TAB: RAW CONFIG -->
          <template v-else-if="activeTab === 'raw'">
            <div class="space-y-1">
              <h3 class="text-xs font-bold text-slate-100">Editor Raw Config</h3>
              <p class="text-[11px] text-slate-400">
                Edit file <code class="font-mono">jail.local</code> atau <code class="font-mono">jail.d/*</code> langsung. Setiap simpan wajib lolos <code class="font-mono">fail2ban-client -t</code> dan rollback otomatis bila error.
              </p>
            </div>
            <div class="flex flex-col sm:flex-row gap-2">
              <select
                v-model="selectedRawFile"
                @change="loadRawFile"
                class="flex-1 h-8 px-3 rounded-lg bg-[#0d1017] border border-[#2a3145] font-mono text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
              >
                <option value="/etc/fail2ban/jail.local">/etc/fail2ban/jail.local</option>
                <option v-for="fp in otherConfigFiles" :key="fp" :value="fp">{{ fp }}</option>
              </select>
              <button
                @click="loadRawFile"
                :disabled="isRawLoading"
                class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-xs text-slate-200 cursor-pointer"
              >
                Muat Ulang
              </button>
              <button
                @click="saveRawFile"
                :disabled="isActionBusy"
                class="h-8 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-semibold cursor-pointer"
              >
                Simpan & Validasi
              </button>
            </div>
            <textarea
              v-model="rawFileContent"
              rows="20"
              spellcheck="false"
              class="w-full p-3.5 rounded-xl bg-[#0b0e14] border border-[#262c3d] text-slate-100 font-mono text-xs leading-relaxed focus:outline-none focus:border-emerald-500 resize-y"
            />
          </template>

          <!-- TAB: LOGS & BACKUP -->
          <template v-else-if="activeTab === 'logs'">
            <!-- Logs -->
            <div class="space-y-2">
              <div class="flex items-center justify-between gap-2 flex-wrap">
                <h3 class="text-xs font-bold text-slate-100">Log Service Fail2ban</h3>
                <div class="flex items-center gap-2">
                  <select
                    v-model.number="logLineCount"
                    @change="loadLogs"
                    class="h-7 px-2 rounded-md bg-[#0d1017] border border-[#2a3145] text-[11px] text-slate-200"
                  >
                    <option :value="100">100 baris</option>
                    <option :value="250">250 baris</option>
                    <option :value="500">500 baris</option>
                  </select>
                  <button
                    @click="loadLogs"
                    :disabled="isLogLoading"
                    class="h-7 px-2.5 rounded-md bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-[11px] text-slate-200 cursor-pointer"
                  >
                    Refresh Log
                  </button>
                </div>
              </div>
              <pre class="h-64 overflow-auto p-3 rounded-xl bg-[#0b0e14] border border-[#262c3d] text-[11px] font-mono text-slate-300 whitespace-pre-wrap">{{ logOutput || 'Klik Refresh Log untuk memuat catatan aktivitas Fail2ban.' }}</pre>
            </div>

            <!-- Backups -->
            <div class="space-y-2.5 pt-2 border-t border-[#22283a]">
              <div class="flex items-center justify-between gap-2 flex-wrap">
                <div>
                  <h3 class="text-xs font-bold text-slate-100">Backup & Restore (/etc/fail2ban)</h3>
                  <p class="text-[10px] text-slate-500">Arsip disimpan aman di <code class="font-mono">{{ FAIL2BAN_BACKUP_DIR }}</code>.</p>
                </div>
                <div class="flex items-center gap-2">
                  <button
                    @click="loadBackups"
                    class="h-8 px-3 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-xs text-slate-200 cursor-pointer"
                  >
                    Refresh
                  </button>
                  <button
                    @click="createBackup"
                    :disabled="isActionBusy"
                    class="h-8 px-3 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white text-xs font-semibold cursor-pointer"
                  >
                    + Buat Backup
                  </button>
                </div>
              </div>

              <div v-if="backups.length === 0" class="bg-[#151925] border border-dashed border-[#2c344a] rounded-xl p-6 text-center text-xs text-slate-400">
                Belum ada arsip backup tersimpan.
              </div>
              <div v-else class="bg-[#151925] border border-[#262c3d] rounded-xl divide-y divide-[#202636]">
                <div v-for="b in backups" :key="b.filename" class="px-4 py-2.5 flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="font-mono text-xs text-slate-200 truncate">{{ b.filename }}</div>
                    <div class="text-[10px] text-slate-500">{{ b.createdAt }} · {{ b.size }}</div>
                  </div>
                  <div class="flex items-center gap-1.5 shrink-0">
                    <button
                      @click="restoreBackup(b.filename)"
                      :disabled="isActionBusy"
                      class="h-7 px-2.5 rounded-md bg-emerald-950/60 hover:bg-emerald-900/60 border border-emerald-700/40 text-emerald-300 text-[11px] cursor-pointer"
                    >
                      Restore
                    </button>
                    <button
                      @click="deleteBackup(b.filename)"
                      :disabled="isActionBusy"
                      class="h-7 w-7 rounded-md bg-rose-950/40 hover:bg-rose-900/50 border border-rose-800/40 text-rose-400 flex items-center justify-center cursor-pointer"
                    >
                      <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              </div>
            </div>
          </template>
        </main>
      </div>

      <!-- Footer -->
      <footer class="px-4 sm:px-5 py-2 bg-[#10131d] border-t border-[#22283a] flex items-center justify-between text-[10px] text-slate-500 shrink-0">
        <span>Fail2ban Intrusion Prevention · Drop-in aman di <code class="font-mono">/etc/fail2ban/jail.d/99-boba-*.local</code></span>
        <span class="tabular-nums">{{ status.filters.length }} filter terdeteksi</span>
      </footer>
    </div>

    <!-- Jail Create/Edit Sub-Modal -->
    <Fail2banJailFormModal
      v-if="jailModalOpen"
      :initialJail="editingJail"
      :runtimeJail="editingJailRuntime"
      :preset="selectedPreset"
      :isEdit="isEditingJail"
      :availableFilters="status.filters"
      :existingLogPaths="status.existingLogPaths"
      :globalIgnoreIp="status.defaultConfig.ignoreip"
      :clientIp="status.clientIp"
      :detectedLogBackend="status.detectedLogBackend"
      :isSaving="isActionBusy"
      :filterRefreshKey="filterRefreshKey"
      :loadFilterPreview="fetchFilterPreview"
      @close="jailModalOpen = false"
      @save="saveJailFromModal"
      @create-filter-template="openFilterFromTemplate"
      @create-filter-new="openNewFilterWithName"
      @edit-filter="openFilterFromJailModal"
      @open-banned-tab="openBannedFromJailModal"
    />

    <!-- Filter Editor Sub-Modal -->
    <Fail2banFilterEditorModal
      v-if="filterModalOpen"
      :name="filterModalName"
      :kind="filterModalKind"
      :content="filterModalContent"
      :isNew="filterModalIsNew"
      :existingLogPaths="status.existingLogPaths"
      :preferredLogPaths="filterModalPreferredLogs"
      :isSaving="isActionBusy"
      :isTesting="isRegexTesting"
      :testResult="regexTestResult"
      @close="filterModalOpen = false"
      @save="saveFilterFromModal"
      @test="runRegexTest"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import Fail2banGuidePanel from './Fail2banGuidePanel.vue';
import Fail2banJailFormModal from './Fail2banJailFormModal.vue';
import Fail2banFilterEditorModal from './Fail2banFilterEditorModal.vue';
import {
  FAIL2BAN_PRESET_CATEGORIES,
  FAIL2BAN_JAIL_PRESETS,
  getFail2banPreset,
  type Fail2banPresetCategory,
  type Fail2banJailPreset,
} from '../utils/fail2banPresets.js';
import {
  FAIL2BAN_BACKUP_DIR,
  DEFAULT_FAIL2BAN_CONFIG,
  DURATION_QUICK_OPTIONS,
  BANACTION_OPTIONS,
  stripFilterParams,
  isIpCoveredByIgnoreList,
  buildFail2banStatusCommand,
  parseFail2banStatus,
  buildInstallFail2banScript,
  buildFail2banServiceCommand,
  buildBanIpCommand,
  buildUnbanIpCommand,
  buildUnbanAllCommand,
  buildSaveDefaultConfigCommand,
  buildSaveJailConfigCommand,
  buildDeleteJailDropInCommand,
  buildReadConfigFileCommand,
  buildSaveRawConfigFileCommand,
  buildReadFilterCommand,
  buildSaveFilterCommand,
  buildDeleteFilterCommand,
  buildRegexTestCommand,
  parseRegexTestOutput,
  buildFail2banLogsCommand,
  buildFail2banListBackupsCommand,
  parseFail2banBackupList,
  buildFail2banCreateBackupCommand,
  buildFail2banRestoreBackupCommand,
  buildFail2banDeleteBackupCommand,
  type Fail2banStatus,
  type Fail2banDefaultConfig,
  type Fail2banJailConfig,
  type Fail2banRuntimeJail,
  type Fail2banBackupItem,
  type Fail2banRegexTestResult,
  type Fail2banServiceAction,
} from '../utils/fail2banManager.js';

type TabId = 'jails' | 'banned' | 'presets' | 'default' | 'filters' | 'raw' | 'logs';

interface MergedJailItem extends Fail2banJailConfig {
  isRunning: boolean;
  currentlyBanned: number;
  runtime?: Fail2banRuntimeJail;
}

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  hostTitle: string;
  initialUseSudo?: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'open-security-log'): void;
}>();

const dialogStore = useDialogStore();

const useSudo = ref(props.initialUseSudo ?? true);
const sudoPass = ref('');
const effSudo = computed(() => useSudo.value && sudoPass.value.length === 0);
const autoRefreshSec = ref(0);
let refreshTimer: ReturnType<typeof setInterval> | null = null;
let isSilentRefreshing = false;
let statusRequestSeq = 0;

const isGuideOpen = ref(false);
const activeTab = ref<TabId>('jails');
const isLoading = ref(false);
const hasLoadedOnce = ref(false);
const isActionBusy = ref(false);
const isInstalling = ref(false);
const installLog = ref('');

const feedbackMsg = ref('');
const feedbackType = ref<'success' | 'error'>('success');

const status = ref<Fail2banStatus>({
  isInstalled: false,
  version: '',
  isActive: false,
  serviceState: 'unknown',
  configAccessDenied: false,
  clientIp: '',
  detectedLogBackend: 'auto',
  availableBanActions: [],
  runtimeJails: [],
  configuredJails: [],
  defaultConfig: { ...DEFAULT_FAIL2BAN_CONFIG },
  filters: [],
  existingLogPaths: [],
  configFiles: [],
});

const defaultForm = ref<Fail2banDefaultConfig>({ ...DEFAULT_FAIL2BAN_CONFIG });
const jailSearch = ref('');
const bannedSearch = ref('');
const filterSearch = ref('');
const presetCategory = ref<'all' | Fail2banPresetCategory>('all');
const manualBanJail = ref('');
const manualBanIp = ref('');

// Raw Config
const selectedRawFile = ref('/etc/fail2ban/jail.local');
const rawFileContent = ref('');
const isRawLoading = ref(false);

// Logs & Backups
const logLineCount = ref(100);
const logOutput = ref('');
const isLogLoading = ref(false);
const backups = ref<Fail2banBackupItem[]>([]);

// Sub-modal Jail Form
const jailModalOpen = ref(false);
const isEditingJail = ref(false);
const editingJail = ref<Fail2banJailConfig | null>(null);
const selectedPreset = ref<Fail2banJailPreset | null>(null);
const filterRefreshKey = ref(0);

// Sub-modal Filter Editor
const filterModalOpen = ref(false);
const filterModalName = ref('');
const filterModalKind = ref<'conf' | 'local'>('local');
const filterModalContent = ref('');
const filterModalIsNew = ref(false);
const filterModalPreferredLogs = ref<string[]>([]);
const isRegexTesting = ref(false);
const regexTestResult = ref<Fail2banRegexTestResult | null>(null);

const editingJailRuntime = computed<Fail2banRuntimeJail | null>(() => {
  const name = editingJail.value?.name;
  if (!name) return null;
  return status.value.runtimeJails.find((j) => j.name === name) || null;
});

function showFeedback(msg: string, type: 'success' | 'error' = 'success') {
  feedbackMsg.value = msg;
  feedbackType.value = type;
  if (type === 'success') {
    setTimeout(() => {
      if (feedbackMsg.value === msg) feedbackMsg.value = '';
    }, 5000);
  }
}

// Computed
const isClientIpIgnored = computed(() => {
  if (!status.value.clientIp) return true;
  return isIpCoveredByIgnoreList(status.value.clientIp, status.value.defaultConfig.ignoreip);
});

const totalCurrentlyBanned = computed(() =>
  status.value.runtimeJails.reduce((acc, j) => acc + j.currentlyBanned, 0)
);

const totalHistoricalBanned = computed(() =>
  status.value.runtimeJails.reduce((acc, j) => acc + j.totalBanned, 0)
);

const totalHistoricalFailed = computed(() =>
  status.value.runtimeJails.reduce((acc, j) => acc + j.totalFailed, 0)
);

const mergedJails = computed<MergedJailItem[]>(() => {
  const map = new Map<string, MergedJailItem>();
  for (const cfg of status.value.configuredJails) {
    map.set(cfg.name, {
      ...cfg,
      isRunning: false,
      currentlyBanned: 0,
    });
  }
  for (const rt of status.value.runtimeJails) {
    const existing = map.get(rt.name);
    if (existing) {
      existing.isRunning = true;
      existing.enabled = true;
      existing.currentlyBanned = rt.currentlyBanned;
      existing.runtime = rt;
    } else {
      map.set(rt.name, {
        name: rt.name,
        enabled: true,
        isRunning: true,
        currentlyBanned: rt.currentlyBanned,
        runtime: rt,
      });
    }
  }
  return Array.from(map.values()).sort((a, b) => Number(b.isRunning) - Number(a.isRunning) || a.name.localeCompare(b.name));
});

const filteredMergedJails = computed(() => {
  const q = jailSearch.value.trim().toLowerCase();
  if (!q) return mergedJails.value;
  return mergedJails.value.filter(
    (j) =>
      j.name.toLowerCase().includes(q) ||
      (j.filter || '').toLowerCase().includes(q) ||
      (j.port || '').toLowerCase().includes(q)
  );
});

const allBannedRows = computed(() => {
  const rows: Array<{ jail: string; ip: string }> = [];
  for (const j of status.value.runtimeJails) {
    for (const ip of j.bannedIps) {
      rows.push({ jail: j.name, ip });
    }
  }
  return rows;
});

const filteredBannedRows = computed(() => {
  const q = bannedSearch.value.trim().toLowerCase();
  if (!q) return allBannedRows.value;
  return allBannedRows.value.filter(
    (r) => r.ip.toLowerCase().includes(q) || r.jail.toLowerCase().includes(q)
  );
});

const filteredPresets = computed(() => {
  if (presetCategory.value === 'all') return FAIL2BAN_JAIL_PRESETS;
  return FAIL2BAN_JAIL_PRESETS.filter((p) => p.category === presetCategory.value);
});

const filteredFilters = computed(() => {
  const q = filterSearch.value.trim().toLowerCase();
  if (!q) return status.value.filters;
  return status.value.filters.filter((f) => f.name.toLowerCase().includes(q));
});

const otherConfigFiles = computed(() =>
  status.value.configFiles.filter((f) => f !== '/etc/fail2ban/jail.local')
);

const navTabs = computed(() => [
  { id: 'jails' as TabId, label: 'Overview & Jails', icon: 'lucide:shield-check', badge: status.value.runtimeJails.length },
  { id: 'banned' as TabId, label: 'Banned IPs', icon: 'lucide:ban', badge: totalCurrentlyBanned.value },
  { id: 'presets' as TabId, label: 'Preset Katalog', icon: 'lucide:layout-grid', badge: FAIL2BAN_JAIL_PRESETS.length },
  { id: 'default' as TabId, label: 'Config [DEFAULT]', icon: 'lucide:sliders-horizontal' },
  { id: 'filters' as TabId, label: 'Filters (filter.d)', icon: 'lucide:file-code-2' },
  { id: 'raw' as TabId, label: 'Raw Config', icon: 'lucide:file-text' },
  { id: 'logs' as TabId, label: 'Log & Backup', icon: 'lucide:scroll-text' },
]);

function hasFilter(filterName: string): boolean {
  return status.value.filters.some((f) => f.name === filterName);
}

function isPresetEnabled(name: string): boolean {
  return mergedJails.value.some((j) => j.name === name && (j.enabled || j.isRunning));
}

function presetHasLog(preset: Fail2banJailPreset): boolean {
  return preset.logpathCandidates.some((c) => status.value.existingLogPaths.includes(c));
}

async function exec(cmd: string): Promise<string> {
  return tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPass.value);
}

function isWriteSucceeded(out: string): boolean {
  return out.includes('CONFIG_SAVED_OK') && !out.includes('CONFIG_TEST_FAILED') && !out.includes('CONFIG_WRITE_FAILED');
}

async function refreshStatus(silent = false) {
  if (silent && isSilentRefreshing) return;
  const seq = ++statusRequestSeq;
  if (silent) isSilentRefreshing = true;
  else isLoading.value = true;
  try {
    const cmd = buildFail2banStatusCommand(effSudo.value);
    const out = await exec(cmd);
    if (seq !== statusRequestSeq) return;
    const parsed = parseFail2banStatus(out);
    status.value = parsed;
    hasLoadedOnce.value = true;
    // Never clobber unsaved edits while user is on the [DEFAULT] tab during silent auto-refresh
    if (!silent || activeTab.value !== 'default') {
      defaultForm.value = { ...parsed.defaultConfig };
    }
    if (!manualBanJail.value && parsed.runtimeJails.length > 0) {
      manualBanJail.value = parsed.runtimeJails[0]!.name;
    }
  } catch (err: any) {
    if (seq !== statusRequestSeq) return;
    if (!silent) showFeedback(`Gagal membaca status Fail2ban: ${err?.message || err}`, 'error');
  } finally {
    if (silent) isSilentRefreshing = false;
    else isLoading.value = false;
  }
}

async function switchTab(tab: TabId) {
  activeTab.value = tab;
  if (tab === 'raw') {
    await loadRawFile();
  }
  if (tab === 'logs') {
    await Promise.all([loadLogs(), loadBackups()]);
  }
}

async function installFail2ban() {
  isInstalling.value = true;
  installLog.value = '';
  try {
    const script = buildInstallFail2banScript(effSudo.value);
    const out = await exec(script);
    installLog.value = out;
    if (out.includes('FAIL2BAN_INSTALLED_OK')) {
      showFeedback('Fail2ban berhasil dipasang dan dijalankan.');
      await refreshStatus();
    } else {
      showFeedback('Pemasangan selesai dengan peringatan. Periksa log output.', 'error');
    }
  } catch (err: any) {
    showFeedback(`Gagal memasang Fail2ban: ${err?.message || err}`, 'error');
  } finally {
    isInstalling.value = false;
  }
}

async function runServiceAction(action: Fail2banServiceAction) {
  if (action === 'stop') {
    const ok = await dialogStore.confirm({
      title: 'Hentikan service Fail2ban?',
      description: 'Selama Fail2ban berhenti, perlindungan brute-force sementara tidak aktif.',
      confirmText: 'Hentikan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  } else if (action === 'restart') {
    const ok = await dialogStore.confirm({
      title: 'Restart service Fail2ban?',
      description: 'Perlindungan brute-force akan berhenti sesaat selama Fail2ban dimulai ulang.',
      confirmText: 'Restart',
      cancelText: 'Batal',
      isDestructive: false,
    });
    if (!ok) return;
  }
  isActionBusy.value = true;
  try {
    const out = await exec(buildFail2banServiceCommand(action, effSudo.value));
    if (action === 'test') {
      if (/error|failed|exception/i.test(out)) {
        showFeedback(`Validasi config gagal: ${out.slice(0, 220)}`, 'error');
      } else {
        showFeedback('Konfigurasi Fail2ban valid (OK).');
      }
      return;
    }
    showFeedback(`Perintah service "${action}" selesai dijalankan.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Aksi "${action}" gagal: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

function resetDefaultForm() {
  defaultForm.value = { ...status.value.defaultConfig };
}

function appendClientIpToDefaultForm() {
  const ip = status.value.clientIp.trim();
  if (!ip) return;
  const cur = defaultForm.value.ignoreip.trim();
  defaultForm.value.ignoreip = cur ? `${cur} ${ip}` : `127.0.0.1/8 ::1 ${ip}`;
}

async function whitelistClientIp() {
  const ip = status.value.clientIp.trim();
  if (!ip) return;
  const ok = await dialogStore.confirm({
    title: `Whitelist IP Anda (${ip})?`,
    description: 'IP ini akan ditambahkan ke ignoreip global di /etc/fail2ban/jail.local dan Fail2ban akan di-reload.',
    confirmText: 'Whitelist',
    cancelText: 'Batal',
    isDestructive: false,
  });
  if (!ok) return;
  appendClientIpToDefaultForm();
  await saveDefaultConfig();
}

async function saveDefaultConfig(): Promise<boolean> {
  isActionBusy.value = true;
  try {
    let safeExisting = '';
    try {
      const existing = await exec(buildReadConfigFileCommand('/etc/fail2ban/jail.local', effSudo.value));
      safeExisting = /No such file|cannot open/i.test(existing) ? '' : existing;
    } catch (readErr: any) {
      const msg = String(readErr?.message || readErr || '');
      if (!/No such file|cannot open/i.test(msg)) throw readErr;
    }
    const cmd = buildSaveDefaultConfigCommand(defaultForm.value, safeExisting, effSudo.value);
    const out = await exec(cmd);
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Validasi gagal (rollback otomatis): ${out.replace('CONFIG_TEST_FAILED', '').trim().slice(0, 220)}`, 'error');
      return false;
    }
    if (!isWriteSucceeded(out)) {
      showFeedback(`Gagal menulis konfigurasi [DEFAULT]: ${out.trim().slice(0, 220) || 'tanpa konfirmasi CONFIG_SAVED_OK'}`, 'error');
      return false;
    }
    showFeedback('Konfigurasi [DEFAULT] tersimpan dan berhasil di-reload.');
    await refreshStatus(true);
    return true;
  } catch (err: any) {
    showFeedback(`Gagal menyimpan [DEFAULT]: ${err?.message || err}`, 'error');
    return false;
  } finally {
    isActionBusy.value = false;
  }
}

// Jail actions
function openNewCustomJail() {
  editingJail.value = null;
  selectedPreset.value = null;
  isEditingJail.value = false;
  jailModalOpen.value = true;
}

function openPresetJail(preset: Fail2banJailPreset) {
  const existing = status.value.configuredJails.find((j) => j.name === preset.name) || null;
  editingJail.value = existing ? { ...existing } : null;
  selectedPreset.value = preset;
  isEditingJail.value = !!existing;
  jailModalOpen.value = true;
}

function openEditJail(item: MergedJailItem) {
  editingJail.value = { ...item };
  selectedPreset.value = getFail2banPreset(item.name) || null;
  isEditingJail.value = true;
  jailModalOpen.value = true;
}

async function saveJailFromModal(jail: Fail2banJailConfig) {
  if (editingJail.value?.enabled && !jail.enabled) {
    const ok = await dialogStore.confirm({
      title: `Nonaktifkan Jail "${jail.name}"?`,
      description: `Menyimpan perubahan ini akan mematikan proteksi otomatis untuk jail "${jail.name}" dan me-reload Fail2ban.`,
      confirmText: 'Nonaktifkan & Simpan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  isActionBusy.value = true;
  try {
    const out = await exec(buildSaveJailConfigCommand(jail, effSudo.value));
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Konfigurasi jail invalid (rollback otomatis): ${out.replace('CONFIG_TEST_FAILED', '').trim().slice(0, 240)}`, 'error');
      return;
    }
    if (!isWriteSucceeded(out)) {
      showFeedback(`Gagal menyimpan jail "${jail.name}": ${out.trim().slice(0, 240) || 'tanpa konfirmasi CONFIG_SAVED_OK'}`, 'error');
      return;
    }
    jailModalOpen.value = false;
    showFeedback(`Jail "${jail.name}" berhasil disimpan dan dimuat ulang.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal menyimpan jail: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function toggleJail(item: MergedJailItem) {
  if (item.enabled) {
    const ok = await dialogStore.confirm({
      title: `Nonaktifkan Jail "${item.name}"?`,
      description: `Proteksi otomatis untuk jail "${item.name}" akan dimatikan dan konfigurasi Fail2ban akan di-reload.`,
      confirmText: 'Nonaktifkan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  isActionBusy.value = true;
  try {
    const next: Fail2banJailConfig = {
      name: item.name,
      enabled: !item.enabled,
      port: item.port,
      protocol: item.protocol,
      filter: item.filter,
      logpath: item.logpath,
      backend: item.backend,
      maxretry: item.maxretry,
      findtime: item.findtime,
      bantime: item.bantime,
      ignoreip: item.ignoreip,
      action: item.action,
    };
    const out = await exec(buildSaveJailConfigCommand(next, effSudo.value));
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Gagal mengubah status jail (rollback): ${out.slice(0, 200)}`, 'error');
    } else if (!isWriteSucceeded(out)) {
      showFeedback(`Gagal mengubah status jail "${item.name}": ${out.trim().slice(0, 200) || 'tanpa konfirmasi'}`, 'error');
    } else {
      showFeedback(`Jail "${item.name}" sekarang ${next.enabled ? 'aktif' : 'nonaktif'}.`);
      await refreshStatus(true);
    }
  } catch (err: any) {
    showFeedback(`Gagal toggle jail: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function deleteJailDropIn(name: string) {
  const ok = await dialogStore.confirm({
    title: `Hapus Konfigurasi BOBA: ${name}`,
    description: `File /etc/fail2ban/jail.d/99-boba-${name}.local akan dihapus dan Fail2ban akan di-reload.`,
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildDeleteJailDropInCommand(name, effSudo.value));
    if (!out.includes('JAIL_DELETED_OK')) {
      throw new Error(out.trim() || 'Penghapusan jail tidak terkonfirmasi.');
    }
    showFeedback(`Drop-in jail "${name}" berhasil dihapus.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal menghapus jail: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

// IP Ban / Unban
async function manualBan() {
  if (!manualBanJail.value || !manualBanIp.value.trim()) return;
  const ip = manualBanIp.value.trim();
  const ok = await dialogStore.confirm({
    title: `Blokir IP ${ip}?`,
    description: `IP ${ip} akan langsung diblokir di jail "${manualBanJail.value}". Pastikan ini bukan IP Anda sendiri atau layanan penting.`,
    confirmText: 'Ban IP',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    await exec(buildBanIpCommand(manualBanJail.value, ip, effSudo.value));
    manualBanIp.value = '';
    showFeedback(`IP ${ip} berhasil diblokir di jail "${manualBanJail.value}".`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal memblokir IP: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function unbanIp(jail: string, ip: string) {
  const ok = await dialogStore.confirm({
    title: `Unban IP ${ip}?`,
    description: `Blokir untuk IP ${ip} di jail "${jail}" akan langsung dilepas sehingga IP tersebut dapat mengakses server kembali.`,
    confirmText: 'Unban',
    cancelText: 'Batal',
    isDestructive: false,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    await exec(buildUnbanIpCommand(jail, ip, effSudo.value));
    showFeedback(`Blokir IP ${ip} di "${jail}" telah dilepas.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal unban IP: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function whitelistAndUnban(jail: string, ip: string) {
  const ok = await dialogStore.confirm({
    title: `Whitelist & Unban ${ip}?`,
    description: `IP ${ip} akan ditambahkan ke ignoreip [DEFAULT] dan dilepas blokirnya di jail "${jail}".`,
    confirmText: 'Whitelist & Unban',
    cancelText: 'Batal',
  });
  if (!ok) return;
  const prevIgnore = defaultForm.value.ignoreip;
  if (!isIpCoveredByIgnoreList(ip, prevIgnore)) {
    defaultForm.value.ignoreip = `${prevIgnore.trim()} ${ip}`.trim();
    const saved = await saveDefaultConfig();
    if (!saved) {
      defaultForm.value.ignoreip = prevIgnore;
      return;
    }
  }
  await unbanIp(jail, ip);
}

async function unbanAllInJail(jail: string) {
  const ok = await dialogStore.confirm({
    title: `Unban semua IP di "${jail}"?`,
    description: 'Semua IP yang sedang diblokir di jail ini akan langsung dibuka kembali.',
    confirmText: 'Unban All',
    cancelText: 'Batal',
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    await exec(buildUnbanAllCommand(jail, effSudo.value));
    showFeedback(`Semua blokir IP di jail "${jail}" berhasil dilepas.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal unban all: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function unbanAllEverywhere() {
  const ok = await dialogStore.confirm({
    title: 'Unban semua IP di seluruh jail?',
    description: 'Tindakan ini akan melepaskan blokir untuk semua IP yang sedang ter-ban.',
    confirmText: 'Unban Semua',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    await exec(buildUnbanAllCommand('all', effSudo.value));
    showFeedback('Seluruh blokir IP berhasil dilepas.');
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal unban semua IP: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

function openFilterFromJailModal(payload: { name: string; kind: 'conf' | 'local'; logPaths: string[] }) {
  const mergedLogs = Array.from(new Set([...payload.logPaths, ...(editingJailRuntime.value?.fileList || [])]));
  openEditFilter(payload.name, payload.kind, mergedLogs);
}

function openFilterForJail(item: MergedJailItem) {
  if (!item.filter) return;
  const baseName = stripFilterParams(item.filter);
  const entry = status.value.filters.find((f) => f.name === baseName);
  const kind: 'conf' | 'local' = entry?.hasLocal ? 'local' : 'conf';
  const fromConfig = (item.logpath || '').split(/\s+/).map((p) => p.trim()).filter(Boolean);
  const preferred = Array.from(new Set([...fromConfig, ...(item.runtime?.fileList || [])]));
  openEditFilter(baseName, kind, preferred);
}

function openBannedFromJailModal() {
  jailModalOpen.value = false;
  activeTab.value = 'banned';
}

async function fetchFilterPreview(name: string, kind: 'conf' | 'local'): Promise<string> {
  return exec(buildReadFilterCommand(name, kind, effSudo.value));
}

// Filters
function openNewFilter() {
  filterModalName.value = '';
  filterModalKind.value = 'conf';
  filterModalContent.value = `[Definition]\nfailregex = ^.*Failed login for .* from <HOST>.*$\nignoreregex =\n`;
  filterModalIsNew.value = true;
  filterModalPreferredLogs.value = [];
  regexTestResult.value = null;
  filterModalOpen.value = true;
}

function openNewFilterWithName(filterName: string, preferredLogPaths: string[] = []) {
  filterModalName.value = stripFilterParams(filterName);
  filterModalKind.value = 'conf';
  filterModalContent.value = `[Definition]\nfailregex = ^.*Failed login for .* from <HOST>.*$\nignoreregex =\n`;
  filterModalIsNew.value = true;
  filterModalPreferredLogs.value = preferredLogPaths;
  regexTestResult.value = null;
  filterModalOpen.value = true;
}

function openFilterFromTemplate(filterName: string, template: string, preferredLogPaths: string[] = []) {
  filterModalName.value = stripFilterParams(filterName);
  filterModalKind.value = 'conf';
  filterModalContent.value = template;
  filterModalIsNew.value = true;
  filterModalPreferredLogs.value = preferredLogPaths;
  regexTestResult.value = null;
  filterModalOpen.value = true;
}

async function openEditFilter(name: string, kind: 'conf' | 'local', preferredLogPaths: string[] = []) {
  const cleanName = stripFilterParams(name);
  try {
    const out = await exec(buildReadFilterCommand(cleanName, kind, effSudo.value));
    filterModalName.value = cleanName;
    filterModalKind.value = kind;
    filterModalContent.value = out;
    filterModalIsNew.value = false;
    filterModalPreferredLogs.value = preferredLogPaths;
    regexTestResult.value = null;
    filterModalOpen.value = true;
  } catch (err: any) {
    showFeedback(`Gagal membaca filter: ${err?.message || err}`, 'error');
  }
}

async function saveFilterFromModal(payload: { name: string; kind: 'conf' | 'local'; content: string }) {
  isActionBusy.value = true;
  try {
    const out = await exec(buildSaveFilterCommand(payload.name, payload.kind, payload.content, effSudo.value));
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Filter invalid (rollback otomatis): ${out.replace('CONFIG_TEST_FAILED', '').trim().slice(0, 240)}`, 'error');
      return;
    }
    if (!isWriteSucceeded(out)) {
      showFeedback(`Gagal menyimpan filter: ${out.trim().slice(0, 240) || 'tanpa konfirmasi CONFIG_SAVED_OK'}`, 'error');
      return;
    }
    showFeedback(`Filter ${payload.name}.${payload.kind} berhasil disimpan.`);
    filterModalIsNew.value = false;
    filterRefreshKey.value++;
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal menyimpan filter: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function deleteLocalFilter(name: string) {
  const ok = await dialogStore.confirm({
    title: `Hapus filter override "${name}.local"?`,
    description: 'File filter .conf bawaan distro tidak akan disentuh.',
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildDeleteFilterCommand(name, 'local', effSudo.value));
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Filter tidak dapat dihapus karena masih dipakai jail (rollback): ${out.replace('CONFIG_TEST_FAILED', '').trim().slice(0, 200)}`, 'error');
      return;
    }
    if (!out.includes('FILTER_DELETED_OK')) {
      throw new Error(out.trim() || 'Penghapusan filter tidak terkonfirmasi.');
    }
    showFeedback(`Filter override "${name}.local" dihapus.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal menghapus filter: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function runRegexTest(payload: { filterName: string; logSource: string }) {
  isRegexTesting.value = true;
  regexTestResult.value = null;
  try {
    const out = await exec(buildRegexTestCommand(payload.logSource, payload.filterName, effSudo.value));
    regexTestResult.value = parseRegexTestOutput(out);
  } catch (err: any) {
    showFeedback(`Gagal menguji regex: ${err?.message || err}`, 'error');
  } finally {
    isRegexTesting.value = false;
  }
}

// Raw Config
async function loadRawFile() {
  isRawLoading.value = true;
  try {
    const out = await exec(buildReadConfigFileCommand(selectedRawFile.value, effSudo.value));
    rawFileContent.value = /No such file|cannot open/i.test(out) ? '' : out;
  } catch (err: any) {
    const msg = String(err?.message || err || '');
    if (/No such file|cannot open/i.test(msg)) {
      rawFileContent.value = '';
    } else {
      showFeedback(`Gagal membaca file config: ${msg}`, 'error');
    }
  } finally {
    isRawLoading.value = false;
  }
}

async function saveRawFile() {
  isActionBusy.value = true;
  try {
    const out = await exec(buildSaveRawConfigFileCommand(selectedRawFile.value, rawFileContent.value, effSudo.value));
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Config invalid (rollback otomatis): ${out.replace('CONFIG_TEST_FAILED', '').trim().slice(0, 240)}`, 'error');
      return;
    }
    if (!isWriteSucceeded(out)) {
      showFeedback(`Gagal menyimpan file: ${out.trim().slice(0, 240) || 'tanpa konfirmasi CONFIG_SAVED_OK'}`, 'error');
      return;
    }
    showFeedback(`File ${selectedRawFile.value} berhasil disimpan & divalidasi.`);
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal menyimpan file: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

// Logs & Backups
async function loadLogs() {
  isLogLoading.value = true;
  try {
    logOutput.value = await exec(buildFail2banLogsCommand(logLineCount.value, effSudo.value));
  } catch (err: any) {
    showFeedback(`Gagal memuat log: ${err?.message || err}`, 'error');
  } finally {
    isLogLoading.value = false;
  }
}

async function loadBackups() {
  try {
    const out = await exec(buildFail2banListBackupsCommand(effSudo.value));
    backups.value = parseFail2banBackupList(out);
  } catch (err: any) {
    showFeedback(`Gagal memuat daftar backup: ${err?.message || err}`, 'error');
  }
}

async function createBackup() {
  isActionBusy.value = true;
  try {
    const out = await exec(buildFail2banCreateBackupCommand(effSudo.value));
    if (!out.includes('BACKUP_CREATED:')) {
      throw new Error(out.trim() || 'Backup tidak terkonfirmasi.');
    }
    showFeedback('Backup konfigurasi Fail2ban berhasil dibuat.');
    await loadBackups();
  } catch (err: any) {
    showFeedback(`Gagal membuat backup: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function restoreBackup(filename: string) {
  const ok = await dialogStore.confirm({
    title: 'Restore konfigurasi Fail2ban?',
    description: `Isi /etc/fail2ban akan dipulihkan dari ${filename}, lalu divalidasi dan di-reload.`,
    confirmText: 'Restore',
    cancelText: 'Batal',
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildFail2banRestoreBackupCommand(filename, effSudo.value));
    if (out.includes('ARCHIVE_INVALID')) {
      showFeedback(`Arsip backup ditolak karena tidak aman/rusak: ${out}`, 'error');
      return;
    }
    if (out.includes('CONFIG_TEST_FAILED')) {
      showFeedback(`Konfigurasi backup invalid (otomatis rollback): ${out.replace('CONFIG_TEST_FAILED', '').trim().slice(0, 220)}`, 'error');
      return;
    }
    if (!out.includes('BACKUP_RESTORED_OK')) {
      throw new Error(out.trim() || 'Restore tidak terkonfirmasi.');
    }
    showFeedback('Backup berhasil di-restore dan Fail2ban di-reload.');
    await refreshStatus(true);
  } catch (err: any) {
    showFeedback(`Gagal restore backup: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function deleteBackup(filename: string) {
  const ok = await dialogStore.confirm({
    title: 'Hapus arsip backup?',
    description: `Hapus ${filename} secara permanen dari server?`,
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildFail2banDeleteBackupCommand(filename, effSudo.value));
    if (!out.includes('BACKUP_DELETED_OK')) {
      throw new Error(out.trim() || 'Penghapusan backup tidak terkonfirmasi.');
    }
    showFeedback('Arsip backup berhasil dihapus.');
    await loadBackups();
  } catch (err: any) {
    showFeedback(`Gagal menghapus backup: ${err?.message || err}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

function setupTimer() {
  if (refreshTimer) {
    clearInterval(refreshTimer);
    refreshTimer = null;
  }
  if (autoRefreshSec.value > 0 && props.isOpen) {
    refreshTimer = setInterval(() => {
      if (!isActionBusy.value && !jailModalOpen.value && !filterModalOpen.value && activeTab.value !== 'raw') {
        refreshStatus(true);
      }
    }, autoRefreshSec.value * 1000);
  }
}

watch([autoRefreshSec, () => props.isOpen], setupTimer);

function handleKeydown(e: KeyboardEvent) {
  if (e.key !== 'Escape') return;
  if (filterModalOpen.value) {
    filterModalOpen.value = false;
  } else if (jailModalOpen.value) {
    jailModalOpen.value = false;
  } else {
    emit('close');
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
  refreshStatus();
  setupTimer();
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  if (refreshTimer) clearInterval(refreshTimer);
});
</script>
