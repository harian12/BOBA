<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4 animate-fade-in"
    @click.self="requestClose()"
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
            <div class="w-9 h-9 rounded-lg bg-cyan-950/60 border border-cyan-600/40 text-cyan-400 flex items-center justify-center shrink-0">
              <Icon icon="lucide:globe-lock" class="w-5 h-5" />
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2 flex-wrap">
                <h2 class="text-sm font-bold text-slate-100 whitespace-nowrap leading-tight">Reverse Proxy &amp; SSL Manager</h2>
                <span
                  v-if="hasLoadedOnce && status.primaryEngine === 'none'"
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
                  v-else-if="status.nginxInstalled"
                  :class="[
                    'px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 border inline-flex items-center gap-1.5',
                    status.nginxActive
                      ? 'bg-emerald-950/70 text-emerald-300 border-emerald-700/50'
                      : 'bg-amber-950/70 text-amber-300 border-amber-700/50'
                  ]"
                >
                  <span :class="['w-1.5 h-1.5 rounded-full', status.nginxActive ? 'bg-emerald-400 animate-pulse' : 'bg-amber-400']"></span>
                  <span>Nginx {{ status.nginxActive ? 'Aktif' : 'Berhenti' }}</span>
                </span>
                <span
                  v-if="status.caddyInstalled"
                  :class="[
                    'px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 border inline-flex items-center gap-1.5',
                    status.caddyActive
                      ? 'bg-emerald-950/70 text-emerald-300 border-emerald-700/50'
                      : 'bg-amber-950/70 text-amber-300 border-amber-700/50'
                  ]"
                >
                  <span :class="['w-1.5 h-1.5 rounded-full', status.caddyActive ? 'bg-emerald-400 animate-pulse' : 'bg-amber-400']"></span>
                  <span>Caddy {{ status.caddyActive ? 'Aktif' : 'Berhenti' }}</span>
                </span>
                <span
                  v-if="status.apacheActive"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-amber-950/70 text-amber-300 border border-amber-700/50"
                  title="Apache terdeteksi aktif; hati-hati bentrok port 80/443"
                >
                  Apache Aktif (Cek Port 80/443)
                </span>
              </div>
              <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle }}</p>
            </div>
          </div>

          <div class="flex items-center gap-2 shrink-0">
            <button
              @click="isGuideOpen = !isGuideOpen"
              :class="[
                'h-8 px-2.5 border rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer',
                isGuideOpen
                  ? 'bg-cyan-600/20 border-cyan-500/60 text-cyan-300'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border-[#2e374d] text-slate-300'
              ]"
            >
              <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Panduan</span>
            </button>
            <button
              @click="refreshStatus()"
              :disabled="isLoading"
              class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap disabled:opacity-50 cursor-pointer"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin text-cyan-400' : '']" />
              <span class="hidden sm:inline">Refresh</span>
            </button>
            <button
              @click="requestClose()"
              class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg transition cursor-pointer"
              title="Tutup (Esc)"
            >
              <Icon icon="lucide:x" class="w-4 h-4" />
            </button>
          </div>
        </div>

        <!-- Header Row 2: Sudo & Auto-Refresh -->
        <div class="flex items-center justify-between gap-3 px-4 sm:px-5 py-2 bg-[#10131d] border-t border-[#202636] flex-wrap">
          <div class="flex items-center gap-2">
            <label class="inline-flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                v-model="useSudo"
                @change="(!useSudo || sudoPass) ? refreshStatus() : undefined"
                class="rounded bg-[#181d2c] border-slate-600 text-cyan-500 focus:ring-0 cursor-pointer"
              />
              <span class="font-mono text-[11px] font-semibold text-cyan-400">sudo</span>
            </label>
            <input
              v-if="useSudo"
              v-model="sudoPass"
              type="password"
              placeholder="Password sudo (opsional)"
              class="h-7 w-44 px-2.5 rounded-md bg-[#161a26] border border-[#2b3246] text-[11px] text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
              @keydown.enter="refreshStatus()"
            />
          </div>

          <div class="flex items-center gap-3 flex-wrap">
            <!-- Quick Service Actions -->
            <div v-if="status.primaryEngine !== 'none'" class="flex items-center gap-1">
              <button
                @click="runServiceAction(activeServiceEngine, 'test')"
                :disabled="isActionBusy"
                class="h-6 px-2 rounded bg-[#1a2030] hover:bg-[#242c42] border border-[#2d364d] text-[10px] font-medium text-cyan-300 cursor-pointer disabled:opacity-50"
              >
                Uji Config
              </button>
              <button
                @click="runServiceAction(activeServiceEngine, 'reload')"
                :disabled="isActionBusy"
                class="h-6 px-2 rounded bg-[#1a2030] hover:bg-[#242c42] border border-[#2d364d] text-[10px] font-medium text-emerald-300 cursor-pointer disabled:opacity-50"
              >
                Reload
              </button>
              <button
                @click="runServiceAction(activeServiceEngine, 'restart')"
                :disabled="isActionBusy"
                class="h-6 px-2 rounded bg-[#1a2030] hover:bg-[#242c42] border border-[#2d364d] text-[10px] font-medium text-amber-300 cursor-pointer disabled:opacity-50"
              >
                Restart
              </button>
            </div>

            <div class="flex items-center gap-2 text-[11px] text-slate-400">
              <span class="inline-flex items-center gap-1.5">
                <span :class="['w-1.5 h-1.5 rounded-full', autoRefreshSec > 0 ? 'bg-cyan-400 animate-pulse' : 'bg-slate-600']"></span>
                <span>Auto:</span>
              </span>
              <select
                v-model.number="autoRefreshSec"
                class="h-7 px-2 rounded-md bg-[#161a26] border border-[#2b3246] text-[11px] text-slate-200 focus:outline-none focus:border-cyan-500 cursor-pointer"
              >
                <option :value="0">Off</option>
                <option :value="5">5d</option>
                <option :value="10">10d</option>
              </select>
            </div>
          </div>
        </div>
      </header>

      <!-- Beginner Guide -->
      <ReverseProxyGuidePanel v-if="isGuideOpen" @close="isGuideOpen = false" />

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
        <span class="break-words">{{ feedbackMsg }}</span>
        <button @click="feedbackMsg = ''" class="text-slate-400 hover:text-white cursor-pointer shrink-0">
          <Icon icon="lucide:x" class="w-3.5 h-3.5" />
        </button>
      </div>

      <!-- Permission Denied / Sudo Required Warning -->
      <div
        v-if="hasLoadedOnce && (status.sudoRequired || status.configAccessDenied)"
        class="px-4 py-2.5 bg-amber-950/40 border-b border-amber-800/50 text-amber-200 text-xs flex items-center gap-2 shrink-0"
      >
        <Icon icon="lucide:lock" class="w-4 h-4 text-amber-400 shrink-0" />
        <span v-if="status.sudoRequired">Sudo membutuhkan password. Masukkan password sudo di kolom atas lalu tekan Enter atau klik Refresh.</span>
        <span v-else>Akses baca ke direktori config ditolak. Aktifkan <strong>sudo</strong> dan masukkan password jika diperlukan lalu klik Refresh.</span>
      </div>
      <div
        v-if="hasLoadedOnce && status.sitesTruncated"
        class="px-4 py-1.5 bg-amber-950/30 border-b border-amber-800/40 text-amber-200 text-[11px] flex items-center gap-2 shrink-0"
      >
        <Icon icon="lucide:info" class="w-3.5 h-3.5 text-amber-400 shrink-0" />
        <span>Lebih dari 50 file config Nginx ditemukan; hanya 50 pertama yang ditampilkan. Gunakan tab Raw Config untuk memeriksa file lainnya.</span>
      </div>

      <!-- Validation Error Banner -->
      <div
        v-if="hasLoadedOnce && status.nginxInstalled && !status.nginxConfigOk && status.nginxConfigError"
        class="px-4 py-2 bg-rose-950/40 border-b border-rose-800/50 text-rose-200 text-[11px] font-mono shrink-0 max-h-24 overflow-y-auto whitespace-pre-wrap"
      >
        <strong>Error nginx -t:</strong> {{ status.nginxConfigError }}
      </div>
      <div
        v-if="hasLoadedOnce && status.caddyInstalled && !status.caddyConfigOk && status.caddyConfigError"
        class="px-4 py-2 bg-rose-950/40 border-b border-rose-800/50 text-rose-200 text-[11px] font-mono shrink-0 max-h-24 overflow-y-auto whitespace-pre-wrap"
      >
        <strong>Error caddy validate:</strong> {{ status.caddyConfigError }}
      </div>

      <!-- Main Body -->
      <div v-if="!hasLoadedOnce && isLoading" class="flex-1 flex flex-col items-center justify-center text-slate-400 gap-2">
        <Icon icon="lucide:loader-2" class="w-7 h-7 animate-spin text-cyan-400" />
        <span class="text-xs">Memindai Nginx, Caddy, vhost, dan sertifikat SSL...</span>
      </div>

      <!-- Onboarding when neither Nginx nor Caddy installed -->
      <div v-else-if="hasLoadedOnce && status.primaryEngine === 'none' && !status.configAccessDenied" class="flex-1 flex flex-col items-center justify-center p-6 text-center space-y-4">
        <div class="w-14 h-14 rounded-2xl bg-cyan-950/50 border border-cyan-700/40 flex items-center justify-center text-cyan-400">
          <Icon icon="lucide:globe-lock" class="w-7 h-7" />
        </div>
        <div class="max-w-md space-y-1">
          <h3 class="text-base font-bold text-slate-100">Reverse Proxy Belum Terpasang</h3>
          <p class="text-xs text-slate-400">
            Pilih Nginx (paling populer + plugin Certbot) atau Caddy (HTTPS otomatis lebih ringkas) untuk dipasang di server ini.
          </p>
        </div>
        <label class="inline-flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
          <input type="checkbox" v-model="installWithCertbot" class="rounded bg-[#181d2c] border-slate-600 text-cyan-500 focus:ring-0" />
          <span>Sekalian pasang Certbot (Let's Encrypt)</span>
        </label>
        <div class="flex items-center gap-3 flex-wrap justify-center">
          <button
            @click="installEngine('nginx')"
            :disabled="isActionBusy"
            class="h-9 px-4 rounded-lg bg-cyan-600 hover:bg-cyan-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-2 cursor-pointer"
          >
            <Icon :icon="isActionBusy ? 'lucide:loader-2' : 'lucide:download'" :class="['w-4 h-4', isActionBusy ? 'animate-spin' : '']" />
            <span>Pasang Nginx</span>
          </button>
          <button
            @click="installEngine('caddy')"
            :disabled="isActionBusy"
            class="h-9 px-4 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-2 cursor-pointer"
          >
            <Icon :icon="isActionBusy ? 'lucide:loader-2' : 'lucide:download'" :class="['w-4 h-4', isActionBusy ? 'animate-spin' : '']" />
            <span>Pasang Caddy</span>
          </button>
        </div>
        <pre v-if="installOutput" class="w-full max-w-2xl max-h-48 overflow-auto text-left text-[10px] font-mono bg-[#0a0d14] border border-[#252b3d] rounded-lg p-3 text-slate-300 whitespace-pre-wrap">{{ installOutput }}</pre>
      </div>

      <!-- Tabs UI -->
      <template v-else>
        <nav class="flex items-center gap-1 px-4 sm:px-5 pt-2.5 bg-[#12151e] border-b border-[#22283a] overflow-x-auto no-scrollbar shrink-0">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            @click="switchTab(tab.id)"
            :class="[
              'px-3 py-2 text-xs font-medium rounded-t-lg border-b-2 transition inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer',
              activeTab === tab.id
                ? 'border-cyan-400 text-cyan-300 bg-[#171b27]'
                : 'border-transparent text-slate-400 hover:text-slate-200 hover:bg-[#161a25]'
            ]"
          >
            <Icon :icon="tab.icon" class="w-3.5 h-3.5" />
            <span>{{ tab.label }}</span>
            <span v-if="tab.count !== undefined" class="px-1.5 py-0.2 rounded-full text-[10px] bg-[#1e2436] text-slate-300">
              {{ tab.count }}
            </span>
          </button>
        </nav>

        <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-4">
          <!-- TAB 1: SITES -->
          <div v-if="activeTab === 'sites'" class="space-y-3">
            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
              <div class="flex items-center gap-1.5 flex-wrap">
                <button
                  v-for="flt in siteFilters"
                  :key="flt.id"
                  @click="siteFilter = flt.id"
                  :class="[
                    'h-7 px-2.5 rounded-lg text-[11px] font-medium border transition cursor-pointer',
                    siteFilter === flt.id
                      ? 'bg-cyan-600/20 border-cyan-500/60 text-cyan-200'
                      : 'bg-[#171b27] border-[#262d42] text-slate-400 hover:text-slate-200'
                  ]"
                >
                  {{ flt.label }}
                </button>
              </div>
              <div class="flex items-center gap-2">
                <input
                  v-model="siteSearch"
                  type="text"
                  placeholder="Cari domain atau upstream..."
                  class="h-8 w-48 sm:w-56 px-2.5 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
                />
                <button
                  @click="openCreateSiteModal"
                  class="h-8 px-3 rounded-lg bg-cyan-600 hover:bg-cyan-500 text-white text-xs font-semibold inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer"
                >
                  <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
                  <span>Tambah Site</span>
                </button>
              </div>
            </div>

            <div v-if="filteredSites.length === 0" class="rounded-xl border border-dashed border-[#2b3246] bg-[#141824]/50 p-10 text-center space-y-2">
              <Icon icon="lucide:globe" class="w-8 h-8 text-slate-600 mx-auto" />
              <div class="text-xs font-semibold text-slate-300">Belum ada site yang cocok</div>
              <p class="text-[11px] text-slate-500">Klik <strong>Tambah Site</strong> untuk membuat reverse proxy, static site, PHP-FPM, atau redirect baru.</p>
            </div>

            <div v-else class="space-y-2">
              <div
                v-for="site in filteredSites"
                :key="`${site.engine}:${site.configPath}:${site.id}`"
                class="rounded-xl bg-[#161a26] border border-[#262d42] hover:border-[#34405e] p-3.5 transition flex flex-col sm:flex-row sm:items-center justify-between gap-3"
              >
                <div class="min-w-0 space-y-1.5">
                  <div class="flex items-center gap-2 flex-wrap">
                    <span
                      :class="[
                        'w-2 h-2 rounded-full shrink-0',
                        site.enabled ? 'bg-emerald-400' : 'bg-slate-600'
                      ]"
                    ></span>
                    <span class="font-mono text-xs font-semibold text-slate-100 break-all">
                      {{ site.domains.length > 0 ? site.domains.join(', ') : site.filename }}
                    </span>
                    <span class="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-[#1f2638] text-cyan-300 border border-[#2d3852] uppercase">
                      {{ site.engine }}
                    </span>
                    <span
                      :class="[
                        'px-1.5 py-0.5 rounded text-[10px] font-semibold border',
                        site.sslEnabled
                          ? 'bg-emerald-950/60 text-emerald-300 border-emerald-700/50'
                          : 'bg-slate-800/70 text-slate-400 border-slate-700/60'
                      ]"
                    >
                      {{ site.sslEnabled ? 'HTTPS' : 'HTTP' }}
                    </span>
                    <span v-if="!site.enabled" class="px-1.5 py-0.5 rounded text-[10px] font-semibold bg-amber-950/60 text-amber-300 border border-amber-700/50">
                      Nonaktif
                    </span>
                    <span v-if="site.isManagedByBoba" class="px-1.5 py-0.5 rounded text-[10px] bg-sky-950/60 text-sky-300 border border-sky-700/50">
                      BOBA
                    </span>
                  </div>
                  <div class="flex items-center gap-3 flex-wrap text-[11px] text-slate-400 font-mono">
                    <span v-if="site.mode === 'proxy'">Proxy -&gt; {{ site.upstreamUrl }}</span>
                    <span v-else-if="site.mode === 'php'">PHP -&gt; {{ site.rootPath }} ({{ site.phpSocket }})</span>
                    <span v-else-if="site.mode === 'redirect'">Redirect {{ site.redirectCode }} -&gt; {{ site.redirectTarget }}</span>
                    <span v-else>Static -&gt; {{ site.rootPath || '-' }}</span>
                    <span class="text-slate-600">|</span>
                    <span class="text-slate-500">{{ site.configPath }}</span>
                  </div>
                </div>

                <div class="flex items-center gap-1.5 shrink-0 flex-wrap">
                  <button
                    v-if="site.engine === 'nginx' && !site.sslEnabled && site.domains.length > 0"
                    @click="prefillCertbotFromSite(site)"
                    :disabled="isActionBusy"
                    class="h-7 px-2 rounded-lg bg-emerald-950/60 hover:bg-emerald-900/70 border border-emerald-700/50 text-emerald-300 text-[11px] inline-flex items-center gap-1 cursor-pointer"
                    title="Terbitkan sertifikat SSL Let's Encrypt"
                  >
                    <Icon icon="lucide:lock" class="w-3 h-3" />
                    <span>SSL</span>
                  </button>
                  <button
                    v-if="site.engine === 'nginx'"
                    @click="toggleNginxSite(site)"
                    :disabled="isActionBusy"
                    class="h-7 px-2 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-300 text-[11px] cursor-pointer disabled:opacity-50"
                  >
                    {{ site.enabled ? 'Nonaktifkan' : 'Aktifkan' }}
                  </button>
                  <button
                    @click="openEditSiteModal(site)"
                    :disabled="isActionBusy || (site.engine === 'caddy' && !site.isManagedByBoba)"
                    class="h-7 w-7 flex items-center justify-center rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-300 hover:text-cyan-300 cursor-pointer disabled:opacity-40"
                    :title="site.engine === 'caddy' && !site.isManagedByBoba ? 'Site Caddy manual hanya bisa diedit lewat Raw Config' : 'Edit dengan Form'"
                  >
                    <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
                  </button>
                  <button
                    @click="openSiteInRawEditor(site)"
                    class="h-7 w-7 flex items-center justify-center rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-300 hover:text-amber-300 cursor-pointer"
                    title="Buka di Raw Config"
                  >
                    <Icon icon="lucide:file-code-2" class="w-3.5 h-3.5" />
                  </button>
                  <button
                    @click="deleteSite(site)"
                    :disabled="isActionBusy || (site.engine === 'caddy' && !site.isManagedByBoba)"
                    class="h-7 w-7 flex items-center justify-center rounded-lg bg-[#1d2335] hover:bg-rose-950/70 border border-[#2f3954] hover:border-rose-700/60 text-slate-400 hover:text-rose-300 cursor-pointer disabled:opacity-40"
                    :title="site.engine === 'caddy' && !site.isManagedByBoba ? 'Site Caddy manual hanya bisa dihapus lewat Raw Config' : 'Hapus Site'"
                  >
                    <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- TAB 2: SSL & CERTBOT -->
          <div v-else-if="activeTab === 'ssl'" class="space-y-4">
            <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5 text-xs">
              <div class="rounded-lg bg-[#161a26] border border-[#262d42] p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-500">Status Certbot</div>
                <div class="font-semibold mt-1" :class="status.certbotInstalled ? 'text-emerald-300' : 'text-amber-300'">
                  {{ status.certbotInstalled ? (status.certbotVersion || 'Terpasang') : 'Belum terpasang' }}
                </div>
              </div>
              <div class="rounded-lg bg-[#161a26] border border-[#262d42] p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-500">Plugin Nginx</div>
                <div class="font-semibold mt-1" :class="status.certbotNginxPlugin ? 'text-emerald-300' : 'text-slate-400'">
                  {{ status.certbotNginxPlugin ? 'Tersedia (--nginx)' : 'Tidak terdeteksi (pakai webroot)' }}
                </div>
              </div>
              <div class="rounded-lg bg-[#161a26] border border-[#262d42] p-3">
                <div class="text-[10px] uppercase tracking-wider text-slate-500">Auto-Renewal Timer</div>
                <div class="font-semibold mt-1" :class="status.renewalTimerActive ? 'text-emerald-300' : 'text-amber-300'">
                  {{ status.renewalTimerActive ? 'Aktif' : 'Tidak terdeteksi' }}
                </div>
              </div>
            </div>

            <!-- Issue Form -->
            <div class="rounded-xl bg-[#161a26] border border-[#262d42] p-4 space-y-3">
              <div class="flex items-center justify-between">
                <h3 class="text-xs font-bold text-slate-100 flex items-center gap-1.5">
                  <Icon icon="lucide:shield-plus" class="w-4 h-4 text-emerald-400" />
                  <span>Terbitkan Sertifikat Let's Encrypt</span>
                </h3>
                <button
                  v-if="!status.certbotInstalled"
                  @click="installCertbotOnly()"
                  :disabled="isActionBusy"
                  class="h-7 px-2.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-medium cursor-pointer disabled:opacity-50"
                >
                  Pasang Certbot
                </button>
              </div>
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
                <div class="space-y-1">
                  <label class="text-[11px] text-slate-400">Domain (pisahkan spasi/koma)</label>
                  <input
                    v-model="certbotForm.domainsInput"
                    type="text"
                    placeholder="app.example.com www.app.example.com"
                    class="w-full h-8 px-2.5 rounded-lg bg-[#111520] border border-[#2b3246] text-xs font-mono text-slate-100 focus:outline-none focus:border-emerald-500 select-text"
                  />
                </div>
                <div class="space-y-1">
                  <label class="text-[11px] text-slate-400">Email Notifikasi Let's Encrypt</label>
                  <input
                    v-model="certbotForm.email"
                    type="email"
                    placeholder="admin@example.com"
                    class="w-full h-8 px-2.5 rounded-lg bg-[#111520] border border-[#2b3246] text-xs text-slate-100 focus:outline-none focus:border-emerald-500 select-text"
                  />
                </div>
              </div>
              <div class="flex items-center flex-wrap gap-4 text-[11px]">
                <select
                  v-model="certbotForm.method"
                  class="h-8 px-2.5 rounded-lg bg-[#111520] border border-[#2b3246] text-xs text-slate-200 focus:outline-none focus:border-emerald-500 cursor-pointer"
                >
                  <option value="nginx">Metode: Plugin Nginx (--nginx)</option>
                  <option value="webroot">Metode: Webroot (certonly)</option>
                </select>
                <input
                  v-if="certbotForm.method === 'webroot'"
                  v-model="certbotForm.webrootPath"
                  type="text"
                  placeholder="/var/www/html"
                  class="h-8 w-48 px-2.5 rounded-lg bg-[#111520] border border-[#2b3246] text-xs font-mono text-slate-100 focus:outline-none focus:border-emerald-500 select-text"
                />
                <label v-if="certbotForm.method === 'nginx'" class="inline-flex items-center gap-1.5 text-slate-300 cursor-pointer">
                  <input type="checkbox" v-model="certbotForm.redirectHttps" class="rounded bg-[#181d2c] border-slate-600 text-emerald-500 focus:ring-0" />
                  <span>Redirect HTTP ke HTTPS</span>
                </label>
                <label class="inline-flex items-center gap-1.5 text-amber-300 cursor-pointer">
                  <input type="checkbox" v-model="certbotForm.staging" class="rounded bg-[#181d2c] border-slate-600 text-amber-500 focus:ring-0" />
                  <span>Mode Staging (Uji Coba)</span>
                </label>
              </div>
              <div class="flex items-center gap-2 flex-wrap">
                <button
                  @click="issueCertbot"
                  :disabled="isActionBusy || !status.certbotInstalled"
                  class="h-8 px-3.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:lock" class="w-3.5 h-3.5" />
                  <span>Terbitkan SSL</span>
                </button>
                <button
                  @click="renewCertbot(true)"
                  :disabled="isActionBusy || !status.certbotInstalled"
                  class="h-8 px-3 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-200 text-xs cursor-pointer disabled:opacity-50"
                >
                  Dry-Run Renew Semua
                </button>
                <button
                  @click="renewCertbot(false)"
                  :disabled="isActionBusy || !status.certbotInstalled"
                  class="h-8 px-3 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-cyan-300 text-xs cursor-pointer disabled:opacity-50"
                >
                  Renew Semua
                </button>
              </div>
              <pre v-if="certbotOutput" class="max-h-48 overflow-auto rounded-lg bg-[#0a0d14] border border-[#252b3d] p-3 text-[10px] font-mono text-slate-300 whitespace-pre-wrap select-text">{{ certbotOutput }}</pre>
            </div>

            <!-- Certificates List -->
            <div class="space-y-2">
              <h3 class="text-xs font-bold text-slate-200">Sertifikat Terdaftar ({{ status.certificates.length }})</h3>
              <div v-if="status.certbotError" class="rounded-lg bg-amber-950/40 border border-amber-700/50 p-2.5 text-[11px] text-amber-200 font-mono whitespace-pre-wrap">
                {{ status.certbotError }}
              </div>
              <div v-if="status.certificates.length === 0 && !status.certbotError" class="rounded-xl border border-dashed border-[#2b3246] p-6 text-center text-xs text-slate-500">
                Belum ada sertifikat Certbot ditemukan di server.
              </div>
              <div
                v-for="cert in status.certificates"
                :key="cert.name"
                class="rounded-xl bg-[#161a26] border border-[#262d42] p-3 flex flex-col sm:flex-row sm:items-center justify-between gap-2"
              >
                <div class="min-w-0 space-y-1">
                  <div class="flex items-center gap-2 flex-wrap">
                    <span class="font-mono text-xs font-semibold text-slate-100">{{ cert.name }}</span>
                    <span
                      :class="[
                        'px-2 py-0.5 rounded-full text-[10px] font-semibold border',
                        cert.status === 'valid'
                          ? 'bg-emerald-950/60 text-emerald-300 border-emerald-700/50'
                          : cert.status === 'expiring'
                            ? 'bg-amber-950/60 text-amber-300 border-amber-700/50'
                            : 'bg-rose-950/60 text-rose-300 border-rose-700/50'
                      ]"
                    >
                      {{
                        cert.status === 'invalid'
                          ? 'INVALID / TEST_CERT'
                          : cert.status === 'expired'
                            ? 'Expired'
                            : cert.daysLeft !== null
                              ? `${cert.daysLeft} hari lagi`
                              : cert.status.toUpperCase()
                      }}
                    </span>
                    <span v-if="cert.keyType" class="text-[10px] font-mono text-slate-400">{{ cert.keyType }}</span>
                  </div>
                  <div class="text-[11px] font-mono text-slate-400 break-all">{{ cert.domains.join(', ') }}</div>
                  <div class="text-[10px] text-slate-500">Berakhir: {{ cert.expiryDate || '-' }}</div>
                </div>
                <div class="flex items-center gap-1.5 shrink-0">
                  <button
                    @click="renewCertbot(false, cert.name)"
                    :disabled="isActionBusy"
                    class="h-7 px-2.5 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-cyan-300 text-[11px] cursor-pointer"
                  >
                    Renew
                  </button>
                  <button
                    @click="deleteCert(cert.name)"
                    :disabled="isActionBusy"
                    class="h-7 px-2 rounded-lg bg-[#1d2335] hover:bg-rose-950/70 border border-[#2f3954] text-slate-400 hover:text-rose-300 cursor-pointer"
                    title="Hapus Sertifikat"
                  >
                    <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- TAB 3: RAW CONFIG -->
          <div v-else-if="activeTab === 'raw'" class="flex flex-col h-full min-h-[380px] space-y-2.5">
            <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
              <div class="flex items-center gap-2 flex-1 min-w-0">
                <select
                  :value="selectedRawPath"
                  @change="handleRawFileSelect($event)"
                  class="h-8 px-2.5 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs font-mono text-slate-100 flex-1 max-w-md focus:outline-none focus:border-cyan-500 cursor-pointer"
                >
                  <option value="" disabled>Pilih file konfigurasi...</option>
                  <option v-for="p in status.rawConfigFiles" :key="p" :value="p">{{ p }}</option>
                </select>
                <span v-if="isRawDirty" class="px-2 py-0.5 rounded text-[10px] font-semibold bg-amber-950/60 text-amber-300 border border-amber-700/50 shrink-0">
                  Belum Disimpan
                </span>
              </div>
              <div class="flex items-center gap-2 shrink-0">
                <button
                  @click="loadRawFile(selectedRawPath)"
                  :disabled="!selectedRawPath || isRawLoading"
                  class="h-8 px-2.5 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-200 text-xs cursor-pointer disabled:opacity-50"
                >
                  Muat Ulang
                </button>
                <button
                  @click="saveRawFile"
                  :disabled="!selectedRawPath || isActionBusy || isRawLoading"
                  class="h-8 px-3.5 rounded-lg bg-cyan-600 hover:bg-cyan-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:save" class="w-3.5 h-3.5" />
                  <span>Validasi &amp; Simpan</span>
                </button>
              </div>
            </div>
            <textarea
              v-model="rawContent"
              :disabled="!selectedRawPath || isRawLoading"
              spellcheck="false"
              class="flex-1 min-h-[300px] w-full rounded-xl bg-[#0a0d14] border border-[#262d42] p-3 text-xs font-mono text-slate-100 focus:outline-none focus:border-cyan-500 select-text leading-relaxed"
              placeholder="Pilih file konfigurasi dari dropdown di atas..."
            ></textarea>
          </div>

          <!-- TAB 4: LOGS -->
          <div v-else-if="activeTab === 'logs'" class="flex flex-col h-full min-h-[380px] space-y-2.5">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div class="flex items-center gap-2 flex-wrap">
                <select
                  v-model="logSource"
                  @change="fetchLogs"
                  class="h-8 px-2.5 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs text-slate-100 focus:outline-none focus:border-cyan-500 cursor-pointer"
                >
                  <option value="nginx_error">Nginx Error Log</option>
                  <option value="nginx_access">Nginx Access Log</option>
                  <option value="nginx_journal">Nginx Journalctl</option>
                  <option value="caddy_journal">Caddy Journalctl</option>
                  <option value="caddy_log">Caddy Access Log</option>
                </select>
                <select
                  v-model.number="logLines"
                  @change="fetchLogs"
                  class="h-8 px-2 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs text-slate-200 focus:outline-none focus:border-cyan-500 cursor-pointer"
                >
                  <option :value="100">100 baris</option>
                  <option :value="200">200 baris</option>
                  <option :value="500">500 baris</option>
                </select>
                <input
                  v-model="logSearch"
                  type="text"
                  placeholder="Filter teks..."
                  class="h-8 w-44 px-2.5 rounded-lg bg-[#161a26] border border-[#2b3246] text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500 select-text"
                />
              </div>
              <div class="flex items-center gap-2">
                <button
                  @click="copyLog"
                  class="h-8 px-2.5 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-300 text-xs inline-flex items-center gap-1 cursor-pointer"
                >
                  <Icon icon="lucide:copy" class="w-3.5 h-3.5" />
                  <span>Salin</span>
                </button>
                <button
                  @click="analyzeLogWithAi"
                  :disabled="!filteredLogText"
                  class="h-8 px-2.5 rounded-lg bg-violet-950/70 hover:bg-violet-900/70 border border-violet-700/50 text-violet-200 text-xs inline-flex items-center gap-1 cursor-pointer disabled:opacity-50"
                >
                  <Icon icon="lucide:sparkles" class="w-3.5 h-3.5" />
                  <span>Analisa AI</span>
                </button>
                <button
                  @click="fetchLogs"
                  :disabled="isLogLoading"
                  class="h-8 px-2.5 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-cyan-300 text-xs cursor-pointer"
                >
                  Muat
                </button>
              </div>
            </div>
            <pre class="flex-1 min-h-[300px] overflow-auto rounded-xl bg-[#0a0d14] border border-[#262d42] p-3 text-[11px] font-mono text-slate-300 whitespace-pre-wrap select-text leading-relaxed">{{ filteredLogText || (isLogLoading ? 'Memuat log...' : 'Tidak ada log ditampilkan.') }}</pre>
          </div>

          <!-- TAB 5: BACKUPS -->
          <div v-else-if="activeTab === 'backups'" class="space-y-3">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div class="text-xs text-slate-400">
                Snapshot <code>/etc/nginx</code> dan <code>/etc/caddy</code> (tidak termasuk <code>/etc/letsencrypt</code>) disimpan di <code class="text-slate-200">{{ PROXY_BACKUP_DIR }}</code>. Restore otomatis memvalidasi arsip &amp; symlink serta rollback bila uji config gagal.
              </div>
              <div class="flex items-center gap-2">
                <button
                  @click="fetchBackups"
                  :disabled="isActionBusy"
                  class="h-8 px-2.5 rounded-lg bg-[#1d2335] hover:bg-[#272f47] border border-[#2f3954] text-slate-200 text-xs cursor-pointer"
                >
                  Segarkan
                </button>
                <button
                  @click="createBackup"
                  :disabled="isActionBusy"
                  class="h-8 px-3.5 rounded-lg bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon icon="lucide:archive" class="w-3.5 h-3.5" />
                  <span>Buat Backup</span>
                </button>
              </div>
            </div>

            <div v-if="backups.length === 0" class="rounded-xl border border-dashed border-[#2b3246] p-8 text-center text-xs text-slate-500">
              Belum ada backup reverse proxy.
            </div>
            <div v-else class="space-y-2">
              <div
                v-for="item in backups"
                :key="item.filename"
                class="rounded-xl bg-[#161a26] border border-[#262d42] p-3 flex items-center justify-between gap-3"
              >
                <div class="min-w-0">
                  <div class="font-mono text-xs font-semibold text-slate-100 truncate">{{ item.filename }}</div>
                  <div class="text-[11px] text-slate-400 mt-0.5">{{ item.size }} - {{ item.createdAt }}</div>
                </div>
                <div class="flex items-center gap-1.5 shrink-0">
                  <button
                    @click="restoreBackup(item.filename)"
                    :disabled="isActionBusy"
                    class="h-7 px-2.5 rounded-lg bg-amber-950/60 hover:bg-amber-900/70 border border-amber-700/50 text-amber-300 text-[11px] cursor-pointer"
                  >
                    Restore
                  </button>
                  <button
                    @click="deleteBackup(item.filename)"
                    :disabled="isActionBusy"
                    class="h-7 w-7 flex items-center justify-center rounded-lg bg-[#1d2335] hover:bg-rose-950/70 border border-[#2f3954] text-slate-400 hover:text-rose-300 cursor-pointer"
                    title="Hapus Backup"
                  >
                    <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </template>

      <!-- Site Add / Edit Form Sub-Modal -->
      <ReverseProxySiteFormModal
        v-if="isSiteFormOpen"
        :default-engine="status.primaryEngine === 'caddy' ? 'caddy' : 'nginx'"
        :both-engines-available="status.nginxInstalled && status.caddyInstalled"
        :nginx-layout="status.nginxLayout"
        :editing-site="editingSite"
        :upstream-hints="status.upstreamHints"
        :php-fpm-sockets="status.phpFpmSockets"
        :is-saving="isActionBusy"
        :save-error="siteSaveError"
        @close="isSiteFormOpen = false; siteSaveError = ''"
        @save="handleSaveSite"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useAiAgentStore } from '../stores/aiAgentStore.js';
import ReverseProxyGuidePanel from './ReverseProxyGuidePanel.vue';
import ReverseProxySiteFormModal from './ReverseProxySiteFormModal.vue';
import {
  PROXY_BACKUP_DIR,
  buildCertbotDeleteCommand,
  buildCertbotIssueCommand,
  buildCertbotRenewCommand,
  buildChunkedSaveRawConfigCommands,
  buildDeleteCaddySiteCommand,
  buildDeleteNginxSiteCommand,
  buildInstallCertbotOnlyCommand,
  buildInstallProxyCommand,
  buildProxyCreateBackupCommand,
  buildProxyDeleteBackupCommand,
  buildProxyListBackupsCommand,
  buildProxyLogCommand,
  buildProxyRestoreBackupCommand,
  buildProxyServiceCommand,
  buildProxyStatusCommand,
  buildReadProxyFileCommand,
  buildToggleNginxSiteCommand,
  buildUpsertCaddySiteCommand,
  buildUpsertNginxSiteCommand,
  createEmptyReverseProxyStatus,
  parseProxyBackupsList,
  parseProxyStatus,
  type ProxyLogSource,
  type ProxyServiceAction,
  type ReverseProxyBackupItem,
  type ReverseProxySite,
  type ReverseProxySiteDraft,
  type ReverseProxyStatus,
} from '../utils/reverseProxyManager.js';
import { sanitizeLogsForAi } from '../utils/logSanitizer.js';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  hostTitle: string;
  initialUseSudo?: boolean;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
}>();

const dialogStore = useDialogStore();
const aiAgentStore = useAiAgentStore();

type ModalTab = 'sites' | 'ssl' | 'raw' | 'logs' | 'backups';

const activeTab = ref<ModalTab>('sites');
const isGuideOpen = ref(false);
const useSudo = ref(props.initialUseSudo ?? false);
const sudoPass = ref('');
const autoRefreshSec = ref(0);

const hasLoadedOnce = ref(false);
const isLoading = ref(false);
const isActionBusy = ref(false);
const status = ref<ReverseProxyStatus>(createEmptyReverseProxyStatus());

const feedbackMsg = ref('');
const feedbackType = ref<'success' | 'error'>('success');

const siteFilter = ref<'all' | 'enabled' | 'disabled' | 'ssl' | 'boba'>('all');
const siteSearch = ref('');
const isSiteFormOpen = ref(false);
const editingSite = ref<ReverseProxySite | null>(null);
const siteSaveError = ref('');

const installWithCertbot = ref(true);
const installOutput = ref('');

const certbotForm = reactive({
  domainsInput: '',
  email: '',
  method: 'nginx' as 'nginx' | 'webroot',
  webrootPath: '/var/www/html',
  redirectHttps: true,
  staging: false,
});
const certbotOutput = ref('');

const selectedRawPath = ref('');
const rawContent = ref('');
const rawOriginal = ref('');
const isRawLoading = ref(false);
const isRawDirty = computed(() => rawContent.value !== rawOriginal.value);

const logSource = ref<ProxyLogSource>('nginx_error');
const logLines = ref(200);
const logSearch = ref('');
const logText = ref('');
const isLogLoading = ref(false);

const backups = ref<ReverseProxyBackupItem[]>([]);

let refreshTimer: ReturnType<typeof setInterval> | null = null;
let statusRequestSeq = 0;
let rawRequestSeq = 0;
let logRequestSeq = 0;
let isSilentRefreshing = false;

const activeServiceEngine = computed<'nginx' | 'caddy'>(() =>
  status.value.primaryEngine === 'caddy' ? 'caddy' : 'nginx',
);

const tabs = computed(() => [
  { id: 'sites' as ModalTab, label: 'Sites / Vhost', icon: 'lucide:globe', count: status.value.sites.length },
  { id: 'ssl' as ModalTab, label: 'SSL & Certbot', icon: 'lucide:lock', count: status.value.certificates.length },
  { id: 'raw' as ModalTab, label: 'Raw Config', icon: 'lucide:file-code-2' },
  { id: 'logs' as ModalTab, label: 'Logs', icon: 'lucide:scroll-text' },
  { id: 'backups' as ModalTab, label: 'Backup', icon: 'lucide:archive', count: backups.value.length || undefined },
]);

const siteFilters = [
  { id: 'all' as const, label: 'Semua' },
  { id: 'enabled' as const, label: 'Aktif' },
  { id: 'disabled' as const, label: 'Nonaktif' },
  { id: 'ssl' as const, label: 'HTTPS' },
  { id: 'boba' as const, label: 'BOBA' },
];

const filteredSites = computed(() => {
  const q = siteSearch.value.trim().toLowerCase();
  return status.value.sites.filter((s) => {
    if (siteFilter.value === 'enabled' && !s.enabled) return false;
    if (siteFilter.value === 'disabled' && s.enabled) return false;
    if (siteFilter.value === 'ssl' && !s.sslEnabled) return false;
    if (siteFilter.value === 'boba' && !s.isManagedByBoba) return false;
    if (!q) return true;
    return (
      s.domains.some((d) => d.toLowerCase().includes(q)) ||
      (s.upstreamUrl || '').toLowerCase().includes(q) ||
      (s.rootPath || '').toLowerCase().includes(q) ||
      s.filename.toLowerCase().includes(q)
    );
  });
});

const filteredLogText = computed(() => {
  if (!logText.value) return '';
  const q = logSearch.value.trim().toLowerCase();
  if (!q) return logText.value;
  return logText.value
    .split(/\r?\n/)
    .filter((line) => line.toLowerCase().includes(q))
    .join('\n');
});

function showFeedback(msg: string, type: 'success' | 'error' = 'success') {
  feedbackMsg.value = msg;
  feedbackType.value = type;
}

async function exec(cmd: string): Promise<string> {
  return await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPass.value);
}

const effSudo = computed(() => useSudo.value && !sudoPass.value);

async function refreshStatus(silent = false) {
  if (silent && (isLoading.value || isSilentRefreshing || isActionBusy.value || isSiteFormOpen.value || isRawDirty.value)) return;
  if (silent && typeof document !== 'undefined' && document.hidden) return;
  const seq = ++statusRequestSeq;
  if (silent) isSilentRefreshing = true;
  else isLoading.value = true;

  try {
    const out = await exec(buildProxyStatusCommand(effSudo.value, { includeCertbot: !silent }));
    if (seq !== statusRequestSeq) return;
    const prev = status.value;
    const parsed = parseProxyStatus(out);
    if (parsed.certbotSkipped) {
      parsed.certificates = prev.certificates;
      parsed.certbotNginxPlugin = prev.certbotNginxPlugin;
      parsed.certbotError = prev.certbotError;
    }
    status.value = parsed;
    hasLoadedOnce.value = true;
    if (parsed.primaryEngine === 'caddy' && logSource.value === 'nginx_error' && !parsed.nginxInstalled) {
      logSource.value = 'caddy_journal';
    }
    if (!selectedRawPath.value && parsed.rawConfigFiles.length > 0) {
      selectedRawPath.value = parsed.rawConfigFiles[0]!;
    }
  } catch (e: any) {
    if (seq !== statusRequestSeq) return;
    if (!silent) {
      showFeedback(`Gagal memuat status reverse proxy: ${e?.message || e}`, 'error');
    }
  } finally {
    if (silent) {
      if (seq === statusRequestSeq) isSilentRefreshing = false;
    } else if (seq === statusRequestSeq) {
      isLoading.value = false;
    }
  }
}

async function requestClose() {
  if (isRawDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Abaikan perubahan belum disimpan?',
      description: `Perubahan pada ${selectedRawPath.value} belum disimpan.`,
      confirmText: 'Tutup & Abaikan',
      cancelText: 'Kembali',
      isDestructive: true,
    });
    if (!ok) return;
  }
  emit('close');
}

function openCreateSiteModal() {
  editingSite.value = null;
  siteSaveError.value = '';
  isSiteFormOpen.value = true;
}

function openEditSiteModal(site: ReverseProxySite) {
  editingSite.value = site;
  siteSaveError.value = '';
  isSiteFormOpen.value = true;
}

async function handleSaveSite(payload: { draft: ReverseProxySiteDraft; siteId?: string }) {
  isActionBusy.value = true;
  siteSaveError.value = '';
  try {
    const cmd = payload.draft.engine === 'nginx'
      ? buildUpsertNginxSiteCommand(payload.draft, status.value.nginxLayout, effSudo.value, {
          ipv6Enabled: status.value.ipv6Available,
        })
      : buildUpsertCaddySiteCommand(status.value.caddyfileRaw, payload.draft, payload.siteId, effSudo.value);
    const out = await exec(cmd);
    if (out.includes('PROXY_SAVED_OK') && !out.includes('PROXY_TEST_FAILED') && !out.includes('PROXY_WRITE_FAILED')) {
      isSiteFormOpen.value = false;
      siteSaveError.value = '';
      showFeedback(`Site ${payload.draft.domains.join(', ')} berhasil disimpan dan aktif.`, 'success');
      await refreshStatus();
    } else if (out.includes('PROXY_RELOAD_FAILED')) {
      isSiteFormOpen.value = false;
      showFeedback(`Config valid & tersimpan, tetapi reload service gagal: ${out.slice(0, 500)}`, 'error');
      await refreshStatus();
    } else {
      siteSaveError.value = out.slice(0, 600);
      showFeedback(`Gagal menyimpan (auto-rollback dijalankan): ${out.slice(0, 600)}`, 'error');
    }
  } catch (e: any) {
    siteSaveError.value = `${e?.message || e}`;
    showFeedback(`Gagal menyimpan site: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function toggleNginxSite(site: ReverseProxySite) {
  const nextEnabled = !site.enabled;
  if (!nextEnabled) {
    const label = site.domains.length > 0 ? site.domains.join(', ') : site.filename;
    const ok = await dialogStore.confirm({
      title: `Nonaktifkan site ${label}?`,
      description: `Site "${site.filename}" akan dimatikan dan Nginx akan di-reload. Website tidak dapat diakses sampai diaktifkan kembali.`,
      confirmText: 'Nonaktifkan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  isActionBusy.value = true;
  try {
    const out = await exec(buildToggleNginxSiteCommand(site, status.value.nginxLayout, nextEnabled, effSudo.value));
    if (out.includes('PROXY_SAVED_OK') && !out.includes('PROXY_TEST_FAILED')) {
      showFeedback(`Site ${site.filename} ${nextEnabled ? 'diaktifkan' : 'dinonaktifkan'}.`, 'success');
      await refreshStatus();
    } else if (out.includes('PROXY_RELOAD_FAILED')) {
      showFeedback(`Status file berubah, tetapi reload Nginx gagal: ${out.slice(0, 500)}`, 'error');
      await refreshStatus();
    } else {
      showFeedback(`Gagal mengubah status site (rollback otomatis): ${out.slice(0, 500)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal mengubah status site: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function deleteSite(site: ReverseProxySite) {
  const label = site.domains.length > 0 ? site.domains.join(', ') : site.filename;
  const ok = await dialogStore.confirm({
    title: `Hapus site ${label}?`,
    description: site.isManagedByBoba
      ? 'Cadangan config akan disimpan di /var/backups/boba-proxy sebelum file dihapus dan diuji ulang.'
      : 'PERINGATAN: Site ini tidak dibuat oleh BOBA. Pastikan Anda benar-benar ingin menghapusnya.',
    confirmText: 'Hapus Site',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;

  isActionBusy.value = true;
  try {
    const cmd = site.engine === 'nginx'
      ? buildDeleteNginxSiteCommand(site, status.value.nginxLayout, effSudo.value)
      : buildDeleteCaddySiteCommand(status.value.caddyfileRaw, site.id, effSudo.value);
    const out = await exec(cmd);
    if ((out.includes('PROXY_DELETED_OK') || out.includes('PROXY_SAVED_OK')) && !out.includes('PROXY_TEST_FAILED')) {
      showFeedback(`Site ${label} berhasil dihapus.`, 'success');
      await refreshStatus();
    } else if (out.includes('PROXY_RELOAD_FAILED')) {
      showFeedback(`Site ${label} dihapus, tetapi reload service gagal: ${out.slice(0, 500)}`, 'error');
      await refreshStatus();
    } else {
      showFeedback(`Gagal menghapus site (rollback otomatis): ${out.slice(0, 500)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal menghapus site: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function openSiteInRawEditor(site: ReverseProxySite) {
  if (isRawDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Abaikan perubahan belum disimpan?',
      description: `Perubahan pada ${selectedRawPath.value} belum disimpan.`,
      confirmText: 'Abaikan & Buka',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  activeTab.value = 'raw';
  selectedRawPath.value = site.configPath;
  await loadRawFile(site.configPath);
}

async function switchTab(tab: ModalTab) {
  activeTab.value = tab;
  if (tab === 'raw' && selectedRawPath.value && !rawOriginal.value && !isRawDirty.value) {
    await loadRawFile(selectedRawPath.value);
  } else if (tab === 'logs' && !logText.value) {
    await fetchLogs();
  } else if (tab === 'backups') {
    await fetchBackups();
  }
}

async function handleRawFileSelect(event: Event) {
  const el = event.target as HTMLSelectElement;
  const nextPath = el.value;
  if (!nextPath || nextPath === selectedRawPath.value) return;
  if (isRawDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Abaikan perubahan belum disimpan?',
      description: `Perubahan pada ${selectedRawPath.value} akan hilang.`,
      confirmText: 'Abaikan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) {
      el.value = selectedRawPath.value;
      return;
    }
  }
  selectedRawPath.value = nextPath;
  await loadRawFile(nextPath);
}

async function loadRawFile(path: string) {
  if (!path) return;
  const seq = ++rawRequestSeq;
  isRawLoading.value = true;
  try {
    const out = await exec(buildReadProxyFileCommand(path, effSudo.value));
    if (seq !== rawRequestSeq) return;
    rawContent.value = out;
    rawOriginal.value = out;
  } catch (e: any) {
    if (seq !== rawRequestSeq) return;
    rawContent.value = '';
    rawOriginal.value = '';
    showFeedback(`Gagal membaca ${path}: ${e?.message || e}`, 'error');
  } finally {
    if (seq === rawRequestSeq) isRawLoading.value = false;
  }
}

async function saveRawFile() {
  if (!selectedRawPath.value) return;
  const engine: 'nginx' | 'caddy' = selectedRawPath.value.startsWith('/etc/caddy/') ? 'caddy' : 'nginx';
  isActionBusy.value = true;
  try {
    const cmds = buildChunkedSaveRawConfigCommands(selectedRawPath.value, rawContent.value, engine, effSudo.value);
    let out = '';
    for (let i = 0; i < cmds.length; i++) {
      out = await exec(cmds[i]!);
      if (i < cmds.length - 1 && !out.includes('STAGE_OK')) {
        throw new Error(`Staging chunk ${i + 1} gagal: ${out.slice(0, 400)}`);
      }
    }
    if (out.includes('PROXY_SAVED_OK') && !out.includes('PROXY_TEST_FAILED') && !out.includes('PROXY_WRITE_FAILED')) {
      rawOriginal.value = rawContent.value;
      showFeedback(`File ${selectedRawPath.value} valid, tersimpan, dan service telah di-reload.`, 'success');
      await refreshStatus();
    } else if (out.includes('PROXY_RELOAD_FAILED')) {
      rawOriginal.value = rawContent.value;
      showFeedback(`File ${selectedRawPath.value} valid & tersimpan, tetapi reload service gagal: ${out.slice(0, 500)}`, 'error');
      await refreshStatus();
    } else {
      showFeedback(`Validasi gagal (auto-rollback dijalankan): ${out.slice(0, 600)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal menyimpan file: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function runServiceAction(engine: 'nginx' | 'caddy', action: ProxyServiceAction) {
  if (action === 'stop') {
    const ok = await dialogStore.confirm({
      title: `Hentikan ${engine}?`,
      description: 'Selama service berhenti, semua website di belakang reverse proxy tidak dapat diakses.',
      confirmText: 'Hentikan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  } else if (action === 'restart') {
    const ok = await dialogStore.confirm({
      title: `Restart ${engine}?`,
      description: 'Koneksi aktif ke website di belakang reverse proxy akan terputus sesaat saat restart.',
      confirmText: 'Restart',
      cancelText: 'Batal',
      isDestructive: false,
    });
    if (!ok) return;
  }
  isActionBusy.value = true;
  try {
    const out = await exec(buildProxyServiceCommand(engine, action, effSudo.value));
    if (action === 'test') {
      if (out.includes('PROXY_TEST_OK')) {
        showFeedback(`Konfigurasi ${engine} valid.`, 'success');
      } else {
        showFeedback(`Konfigurasi ${engine} bermasalah: ${out.slice(0, 600)}`, 'error');
      }
    } else if (out.includes('PROXY_SERVICE_OK')) {
      showFeedback(`${engine} berhasil menjalankan aksi ${action}.`, 'success');
      await refreshStatus();
    } else {
      showFeedback(`Aksi ${action} gagal: ${out.slice(0, 500)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal menjalankan aksi ${action}: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function installEngine(engine: 'nginx' | 'caddy') {
  isActionBusy.value = true;
  installOutput.value = `Memasang ${engine}${installWithCertbot.value ? ' + certbot' : ''}...\n`;
  try {
    const out = await exec(buildInstallProxyCommand(engine, installWithCertbot.value, effSudo.value));
    installOutput.value = out;
    if (out.includes('PROXY_INSTALL_OK')) {
      showFeedback(`${engine} berhasil dipasang.`, 'success');
      await refreshStatus();
    } else {
      showFeedback(`Instalasi gagal. Cek log di bawah.`, 'error');
    }
  } catch (e: any) {
    installOutput.value += `\nERROR: ${e?.message || e}`;
    showFeedback(`Instalasi gagal: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function installCertbotOnly() {
  isActionBusy.value = true;
  certbotOutput.value = 'Memasang Certbot...\n';
  try {
    const out = await exec(buildInstallCertbotOnlyCommand(status.value.primaryEngine, effSudo.value));
    certbotOutput.value = out;
    if (out.includes('PROXY_INSTALL_OK')) {
      showFeedback('Certbot berhasil dipasang.', 'success');
      await refreshStatus();
    } else {
      showFeedback('Instalasi Certbot gagal. Cek output log di bawah.', 'error');
    }
  } catch (e: any) {
    certbotOutput.value += `\nERROR: ${e?.message || e}`;
    showFeedback(`Instalasi Certbot gagal: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

function prefillCertbotFromSite(site: ReverseProxySite) {
  certbotForm.domainsInput = site.domains.filter((d) => d !== 'localhost' && !d.startsWith('*.')).join(' ');
  certbotForm.method = status.value.certbotNginxPlugin ? 'nginx' : 'webroot';
  if (site.rootPath) certbotForm.webrootPath = site.rootPath;
  activeTab.value = 'ssl';
}

async function issueCertbot() {
  const domains = certbotForm.domainsInput
    .split(/[\s,]+/)
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
  isActionBusy.value = true;
  certbotOutput.value = 'Menjalankan Certbot...\n';
  try {
    const cmd = buildCertbotIssueCommand(
      {
        domains,
        email: certbotForm.email.trim(),
        method: certbotForm.method,
        webrootPath: certbotForm.method === 'webroot' ? certbotForm.webrootPath.trim() : undefined,
        redirectHttps: certbotForm.redirectHttps,
        staging: certbotForm.staging,
      },
      effSudo.value,
    );
    const out = await exec(cmd);
    certbotOutput.value = out;
    if (out.includes('CERTBOT_OK')) {
      showFeedback(`Sertifikat SSL berhasil diterbitkan untuk ${domains.join(', ')}.`, 'success');
      await refreshStatus();
    } else {
      showFeedback('Certbot gagal menerbitkan sertifikat. Cek output log di bawah.', 'error');
    }
  } catch (e: any) {
    certbotOutput.value = `ERROR: ${e?.message || e}`;
    showFeedback(`Gagal menjalankan Certbot: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function renewCertbot(dryRun: boolean, certName?: string) {
  isActionBusy.value = true;
  certbotOutput.value = dryRun ? 'Menjalankan dry-run renew...\n' : 'Memperbarui sertifikat...\n';
  try {
    const out = await exec(buildCertbotRenewCommand(dryRun, certName, effSudo.value));
    certbotOutput.value = out;
    if (out.includes('CERTBOT_OK')) {
      showFeedback(dryRun ? 'Simulasi renew SSL berhasil.' : 'Pembaruan SSL berhasil.', 'success');
      if (!dryRun) await refreshStatus();
    } else {
      showFeedback('Proses renew SSL gagal. Cek output log di bawah.', 'error');
    }
  } catch (e: any) {
    certbotOutput.value = `ERROR: ${e?.message || e}`;
    showFeedback(`Gagal renew SSL: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function deleteCert(certName: string) {
  const ok = await dialogStore.confirm({
    title: `Hapus sertifikat ${certName}?`,
    description: 'Pastikan tidak ada vhost Nginx yang masih mengarah ke sertifikat ini agar reload tidak gagal.',
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildCertbotDeleteCommand(certName, effSudo.value));
    if (out.includes('CERTBOT_DELETED_OK')) {
      showFeedback(`Sertifikat ${certName} dihapus.`, 'success');
      await refreshStatus();
    } else {
      showFeedback(`Gagal menghapus sertifikat: ${out.slice(0, 500)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal menghapus sertifikat: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function fetchLogs() {
  const seq = ++logRequestSeq;
  isLogLoading.value = true;
  try {
    const out = await exec(buildProxyLogCommand(logSource.value, logLines.value, effSudo.value));
    if (seq !== logRequestSeq) return;
    logText.value = out;
  } catch (e: any) {
    if (seq !== logRequestSeq) return;
    logText.value = `ERROR: ${e?.message || e}`;
  } finally {
    if (seq === logRequestSeq) isLogLoading.value = false;
  }
}

async function copyLog() {
  try {
    await navigator.clipboard.writeText(filteredLogText.value || '');
    dialogStore.showToast('Log berhasil disalin.', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin log.', 'error');
  }
}

async function analyzeLogWithAi() {
  if (isRawDirty.value) {
    const ok = await dialogStore.confirm({
      title: 'Abaikan perubahan Raw Config belum disimpan?',
      description: `Membuka Copilot AI akan menutup modal ini dan membuang perubahan pada ${selectedRawPath.value}.`,
      confirmText: 'Lanjutkan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  const snippet = sanitizeLogsForAi(filteredLogText.value.split(/\r?\n/).slice(-80).join('\n'));
  const prompt = `Analisa log reverse proxy (${logSource.value}) berikut dari server ${props.hostTitle}. Jelaskan penyebab error utama dan saran perbaikannya:\n\n\`\`\`\n${snippet}\n\`\`\``;
  aiAgentStore.sendPromptWithContext(prompt, props.sessionId);
  emit('close');
}

async function fetchBackups() {
  try {
    const out = await exec(buildProxyListBackupsCommand(effSudo.value));
    backups.value = parseProxyBackupsList(out);
  } catch (e: any) {
    showFeedback(`Gagal memuat daftar backup: ${e?.message || e}`, 'error');
  }
}

async function createBackup() {
  isActionBusy.value = true;
  try {
    const out = await exec(buildProxyCreateBackupCommand(effSudo.value));
    if (out.includes('BACKUP_CREATED:')) {
      showFeedback('Snapshot backup reverse proxy berhasil dibuat.', 'success');
      await fetchBackups();
    } else {
      showFeedback(`Gagal membuat backup: ${out.slice(0, 400)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal membuat backup: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function restoreBackup(filename: string) {
  const ok = await dialogStore.confirm({
    title: `Restore ${filename}?`,
    description: 'Snapshot pengaman otomatis dibuat sebelum restore. Jika validasi config gagal, kondisi sebelumnya langsung dipulihkan.',
    confirmText: 'Restore',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildProxyRestoreBackupCommand(filename, status.value.primaryEngine, effSudo.value));
    if (out.includes('BACKUP_RESTORED_OK')) {
      showFeedback(`Backup ${filename} berhasil di-restore.`, 'success');
      await refreshStatus();
    } else if (out.includes('PROXY_RELOAD_FAILED')) {
      showFeedback(`Backup ${filename} dipulihkan, tetapi reload service gagal: ${out.slice(0, 500)}`, 'error');
      await refreshStatus();
    } else {
      showFeedback(`Restore gagal (auto-rollback dijalankan): ${out.slice(0, 600)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Restore gagal: ${e?.message || e}`, 'error');
  } finally {
    isActionBusy.value = false;
  }
}

async function deleteBackup(filename: string) {
  const ok = await dialogStore.confirm({
    title: `Hapus backup ${filename}?`,
    description: 'File arsip backup ini akan dihapus permanen dari server.',
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  isActionBusy.value = true;
  try {
    const out = await exec(buildProxyDeleteBackupCommand(filename, effSudo.value));
    if (out.includes('BACKUP_DELETED_OK')) {
      showFeedback(`Backup ${filename} dihapus.`, 'success');
      await fetchBackups();
    } else {
      showFeedback(`Gagal menghapus backup: ${out.slice(0, 400)}`, 'error');
    }
  } catch (e: any) {
    showFeedback(`Gagal menghapus backup: ${e?.message || e}`, 'error');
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
      void refreshStatus(true);
    }, autoRefreshSec.value * 1000);
  }
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape' && props.isOpen && !isSiteFormOpen.value && !dialogStore.isOpen) {
    void requestClose();
  }
}

watch(autoRefreshSec, setupTimer);
watch(() => props.isOpen, (open) => {
  if (open) {
    void refreshStatus();
    setupTimer();
  } else if (refreshTimer) {
    clearInterval(refreshTimer);
    refreshTimer = null;
  }
});

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
  if (props.isOpen) {
    void refreshStatus();
    setupTimer();
  }
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  if (refreshTimer) {
    clearInterval(refreshTimer);
    refreshTimer = null;
  }
});
</script>
