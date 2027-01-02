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
      <header class="bg-[#141824] border-b border-[#262c3d] shrink-0">
        <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-rose-950/60 border border-rose-600/40 text-rose-300 flex items-center justify-center shrink-0">
              <Icon icon="lucide:radar" class="w-5 h-5" />
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2 flex-wrap">
                <h2 class="text-sm font-bold text-slate-100">Analisis Log &amp; Ancaman Keamanan</h2>
                <span
                  v-if="analysis && analysis.summary.unblockedHighRiskIps > 0"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-rose-950/70 text-rose-300 border border-rose-700/50"
                >
                  {{ analysis.summary.unblockedHighRiskIps }} IP Berisiko Belum Diblokir
                </span>
                <span
                  v-if="analysis?.clientIp"
                  class="px-2 py-0.5 rounded-full text-[10px] font-mono bg-emerald-950/50 text-emerald-300 border border-emerald-800/40"
                >
                  IP Anda: {{ analysis.clientIp }}
                </span>
              </div>
              <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">{{ hostTitle }}</p>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-2 shrink-0">
            <button
              @click="isGuideOpen = !isGuideOpen"
              :class="[
                'h-8 px-2.5 border rounded-lg text-xs font-medium inline-flex items-center gap-1.5 transition cursor-pointer',
                isGuideOpen
                  ? 'bg-rose-600/20 border-rose-500/60 text-rose-200'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border-[#2e374d] text-slate-300'
              ]"
            >
              <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Panduan</span>
            </button>
            <button
              @click="analyzeWithAi"
              :disabled="!analysis"
              class="h-8 px-2.5 bg-purple-950/60 hover:bg-purple-900/70 border border-purple-700/60 text-purple-200 disabled:opacity-40 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
            >
              <Icon icon="lucide:sparkles" class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Analisa AI</span>
            </button>
            <button
              @click="copyCsv"
              :disabled="!analysis"
              class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 disabled:opacity-40 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
              title="Salin Top IP ke CSV"
            >
              <Icon icon="lucide:file-spreadsheet" class="w-3.5 h-3.5" />
              <span class="hidden md:inline">CSV</span>
            </button>
            <button
              @click="copyMarkdown"
              :disabled="!analysis"
              class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 disabled:opacity-40 rounded-lg text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer"
              title="Salin Laporan Markdown"
            >
              <Icon icon="lucide:file-text" class="w-3.5 h-3.5" />
              <span class="hidden md:inline">MD</span>
            </button>
            <button
              @click="refreshStatus"
              :disabled="isLoading"
              class="h-8 px-2.5 bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-white rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 cursor-pointer"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin' : '']" />
              <span>Pindai</span>
            </button>
            <button
              @click="$emit('close')"
              class="h-8 w-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-rose-500/15 rounded-lg transition cursor-pointer"
            >
              <Icon icon="lucide:x" class="w-4 h-4" />
            </button>
          </div>
        </div>

        <!-- Controls Row -->
        <div class="px-4 py-2 border-t border-[#202738] bg-[#10141f] flex flex-wrap items-center justify-between gap-2 text-xs">
          <div class="flex flex-wrap items-center gap-2">
            <select
              v-model="timeWindow"
              @change="refreshStatus"
              class="bg-[#161c2a] border border-[#2a334a] rounded-lg px-2 py-1 text-xs text-slate-200 focus:outline-none"
            >
              <option value="1h">1 Jam Terakhir</option>
              <option value="24h">24 Jam Terakhir</option>
              <option value="7d">7 Hari Terakhir</option>
            </select>
            <select
              v-model.number="maxLines"
              @change="refreshStatus"
              class="bg-[#161c2a] border border-[#2a334a] rounded-lg px-2 py-1 text-xs text-slate-200 focus:outline-none"
            >
              <option :value="1000">1.000 baris/sumber</option>
              <option :value="2000">2.000 baris/sumber</option>
              <option :value="5000">5.000 baris/sumber</option>
            </select>
            <label class="inline-flex items-center gap-1.5 text-slate-300 cursor-pointer ml-1">
              <input type="checkbox" v-model="useSudo" class="rounded bg-[#0c1018] border-[#33405c] text-amber-500" />
              <span>sudo</span>
            </label>
            <input
              v-if="useSudo"
              v-model="sudoPass"
              type="password"
              autocomplete="off"
              placeholder="Password sudo (opsional)"
              class="w-40 bg-[#161c2a] border border-[#2a334a] rounded-lg px-2 py-1 text-[11px] font-mono text-slate-100 focus:outline-none focus:border-amber-500"
            />
          </div>

          <div class="flex items-center gap-1.5 text-[11px]">
            <span class="text-slate-400">Jail Ban F2B:</span>
            <select
              v-model="selectedJail"
              class="bg-[#161c2a] border border-[#2a334a] rounded px-2 py-0.5 text-[11px] font-mono text-slate-200"
            >
              <option v-if="activeJails.length === 0" value="sshd">sshd</option>
              <option v-for="j in activeJails" :key="j" :value="j">{{ j }}</option>
            </select>
          </div>
        </div>
      </header>

      <SecurityLogGuidePanel v-if="isGuideOpen" />

      <!-- Warnings / Errors -->
      <div v-if="errorMsg" class="px-4 py-2 bg-rose-950/50 border-b border-rose-800/60 text-xs text-rose-200 shrink-0">
        {{ errorMsg }}
      </div>
      <div v-else-if="analysis && analysis.warnings.length > 0" class="px-4 py-1.5 bg-amber-950/30 border-b border-amber-800/40 text-[11px] text-amber-200 flex flex-wrap gap-x-4 gap-y-1 shrink-0">
        <span v-for="(w, i) in analysis.warnings" :key="i">• {{ w }}</span>
      </div>

      <!-- KPI Strip -->
      <div v-if="analysis" class="px-4 py-2.5 border-b border-[#1d2435] bg-[#0d111a] grid grid-cols-2 md:grid-cols-5 gap-2 shrink-0">
        <div class="bg-[#121725] border border-[#20293e] rounded-lg px-3 py-1.5">
          <div class="text-[10px] text-slate-400 uppercase">Gagal SSH</div>
          <div class="text-base font-bold font-mono text-rose-300">{{ analysis.summary.sshFailedCount }}</div>
        </div>
        <div class="bg-[#121725] border border-[#20293e] rounded-lg px-3 py-1.5">
          <div class="text-[10px] text-slate-400 uppercase">Login SSH Sukses</div>
          <div class="text-base font-bold font-mono text-emerald-300">{{ analysis.summary.sshAcceptedCount }}</div>
        </div>
        <div class="bg-[#121725] border border-[#20293e] rounded-lg px-3 py-1.5">
          <div class="text-[10px] text-slate-400 uppercase">Web Probe / Error</div>
          <div class="text-base font-bold font-mono text-amber-300">{{ analysis.summary.probeCount }} / {{ analysis.summary.webErrorCount }}</div>
        </div>
        <div class="bg-[#121725] border border-[#20293e] rounded-lg px-3 py-1.5">
          <div class="text-[10px] text-slate-400 uppercase">Banned Fail2ban</div>
          <div class="text-base font-bold font-mono text-cyan-300">{{ analysis.totalBannedInFail2ban }}</div>
        </div>
        <div class="bg-[#121725] border border-[#20293e] rounded-lg px-3 py-1.5">
          <div class="text-[10px] text-slate-400 uppercase">Kernel OOM Kill</div>
          <div class="text-base font-bold font-mono" :class="analysis.summary.oomCount > 0 ? 'text-rose-400' : 'text-slate-300'">{{ analysis.summary.oomCount }}</div>
        </div>
      </div>

      <!-- Tabs -->
      <div class="px-4 border-b border-[#222a3d] bg-[#10141f] flex items-center justify-between gap-2 shrink-0 text-xs">
        <div class="flex items-center gap-1 pt-1">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            @click="activeTab = tab.id"
            :class="[
              'px-3 py-2 rounded-t-lg font-medium border border-b-0 transition cursor-pointer',
              activeTab === tab.id
                ? 'bg-[#0b0e15] text-rose-200 border-[#222a3d]'
                : 'bg-transparent text-slate-400 border-transparent hover:text-slate-200'
            ]"
          >
            {{ tab.label }}
          </button>
        </div>

        <button
          v-if="activeTab === 'attackers' && highRiskCandidates.length > 0"
          @click="isBulkConfirmOpen = true"
          :disabled="!analysis?.fail2banInstalled || isBulkBanning"
          class="px-2.5 py-1 rounded bg-rose-950/70 hover:bg-rose-900/80 border border-rose-700/60 text-rose-200 disabled:opacity-40 text-[11px] font-medium cursor-pointer"
        >
          {{ isBulkBanning ? `Mem-ban ${bulkBanProgress}...` : `Ban Semua Risiko Tinggi (${highRiskCandidates.length})` }}
        </button>
      </div>

      <!-- Content -->
      <div class="flex-1 overflow-y-auto p-4 bg-[#0b0e15]">
        <div v-if="isLoading && !analysis" class="h-full flex items-center justify-center text-slate-400 text-xs gap-2">
          <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin text-rose-400" />
          <span>Memindai log keamanan server...</span>
        </div>

        <div v-else-if="!analysis" class="h-full flex flex-col items-center justify-center text-slate-400 text-xs text-center space-y-2 p-6">
          <div class="font-semibold text-slate-200">Belum Ada Hasil Pemindaian Log</div>
          <p class="max-w-md text-[11px] text-slate-500 leading-relaxed">
            Pilih rentang waktu di atas lalu klik <strong class="text-rose-300">Pindai</strong> untuk menganalisis percobaan brute-force SSH, web probe (<code class="font-mono">/.env</code>, <code class="font-mono">/wp-login.php</code>), blokir UFW, dan kernel OOM. Aktifkan <strong>sudo</strong> bila akun SSH bukan root.
          </p>
        </div>

        <!-- Tab 1: Top Attackers -->
        <div v-else-if="activeTab === 'attackers'" class="space-y-2">
          <div v-if="analysis.topAttackers.length === 0" class="text-center text-slate-500 text-xs py-12">
            Tidak ditemukan aktivitas mencurigakan pada rentang waktu ini.
          </div>
          <div v-else class="overflow-x-auto border border-[#1e2638] rounded-xl">
            <table class="w-full text-xs text-left">
              <thead class="bg-[#121725] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
                <tr>
                  <th class="px-3 py-2">IP Penyerang</th>
                  <th class="px-3 py-2 text-center">Skor</th>
                  <th class="px-3 py-2">Rincian</th>
                  <th class="px-3 py-2">Username Dicoba</th>
                  <th class="px-3 py-2">Status</th>
                  <th class="px-3 py-2 text-right">Aksi Cepat</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[#181f30]">
                <tr v-for="a in analysis.topAttackers" :key="a.ip" class="hover:bg-[#121725]">
                  <td class="px-3 py-2 font-mono">
                    <div class="flex items-center gap-1.5 flex-wrap">
                      <span class="text-slate-100 select-text">{{ a.ip }}</span>
                      <span v-if="a.isCurrentClient" class="px-1.5 py-0.2 rounded text-[9px] bg-emerald-950/70 border border-emerald-700/50 text-emerald-300">IP Anda</span>
                      <span v-else-if="a.isPrivate" class="px-1.5 py-0.2 rounded text-[9px] bg-slate-800 border border-slate-700 text-slate-300">Privat</span>
                    </div>
                    <div class="text-[10px] text-slate-500">{{ a.lastSeen || '-' }}</div>
                  </td>
                  <td class="px-3 py-2 text-center font-mono font-bold">
                    <span class="px-2 py-0.5 rounded-full text-[11px]" :class="scoreBadgeClass(a.threatScore)">{{ a.threatScore }}</span>
                  </td>
                  <td class="px-3 py-2 text-[11px] text-slate-300">
                    <span v-if="a.sshFailed" class="mr-2 text-rose-300">SSH: {{ a.sshFailed }}</span>
                    <span v-if="a.webProbes" class="mr-2 text-amber-300">Probe: {{ a.webProbes }}</span>
                    <span v-if="a.web4xx5xx" class="mr-2 text-slate-400">4xx/5xx: {{ a.web4xx5xx }}</span>
                    <span v-if="a.ufwBlocks" class="text-cyan-300">UFW: {{ a.ufwBlocks }}</span>
                  </td>
                  <td class="px-3 py-2 text-[11px] font-mono text-slate-400 max-w-[160px] truncate">
                    {{ a.triedUsers.join(', ') || '-' }}
                  </td>
                  <td class="px-3 py-2">
                    <div class="flex flex-wrap gap-1">
                      <span v-if="a.f2bBannedJails.length" class="px-1.5 py-0.5 rounded text-[10px] bg-emerald-950/70 text-emerald-300 border border-emerald-700/50">
                        F2B: {{ a.f2bBannedJails.join(',') }}
                      </span>
                      <span v-if="a.ufwBlocked" class="px-1.5 py-0.5 rounded text-[10px] bg-cyan-950/70 text-cyan-300 border border-cyan-700/50">
                        UFW Deny
                      </span>
                      <span v-if="a.f2bWhitelisted" class="px-1.5 py-0.5 rounded text-[10px] bg-sky-950/70 text-sky-300 border border-sky-700/50">
                        Whitelist
                      </span>
                      <span v-if="!a.f2bBannedJails.length && !a.ufwBlocked && !a.f2bWhitelisted" class="px-1.5 py-0.5 rounded text-[10px] bg-rose-950/50 text-rose-300 border border-rose-800/40">
                        Bebas
                      </span>
                    </div>
                  </td>
                  <td class="px-3 py-2 text-right">
                    <div class="inline-flex items-center gap-1">
                      <button
                        v-if="a.f2bBannedJails.length"
                        @click="unbanIp(a.ip, a.f2bBannedJails[0]!)"
                        :disabled="busyIps.has(a.ip)"
                        class="px-2 py-1 rounded bg-amber-950/60 hover:bg-amber-900/70 border border-amber-700/50 text-amber-200 text-[10px] cursor-pointer"
                      >Unban</button>
                      <button
                        v-else
                        @click="banIpFail2ban(a.ip, a.f2bWhitelisted)"
                        :disabled="!analysis.fail2banInstalled || busyIps.has(a.ip) || isProtected(a).protected"
                        :title="isProtected(a).reason || (!analysis.fail2banInstalled ? 'Fail2ban belum terpasang' : `Ban di jail ${selectedJail}`)"
                        class="px-2 py-1 rounded bg-rose-950/70 hover:bg-rose-900/80 border border-rose-700/60 text-rose-200 disabled:opacity-35 text-[10px] cursor-pointer"
                      >Ban F2B</button>
                      <button
                        @click="denyIpUfw(a.ip, a.f2bWhitelisted)"
                        :disabled="!analysis.ufwActive || a.ufwBlocked || busyIps.has(a.ip) || isProtected(a).protected"
                        :title="isProtected(a).reason || (!analysis.ufwActive ? 'UFW belum aktif' : 'Blokir permanen di UFW')"
                        class="px-2 py-1 rounded bg-cyan-950/70 hover:bg-cyan-900/80 border border-cyan-700/60 text-cyan-200 disabled:opacity-35 text-[10px] cursor-pointer"
                      >Deny UFW</button>
                      <button
                        @click="filterTimelineByIp(a.ip)"
                        class="px-2 py-1 rounded bg-[#182135] hover:bg-[#22304c] text-slate-300 text-[10px] cursor-pointer"
                        title="Lihat timeline IP ini"
                      >Log</button>
                    </div>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <!-- Tab 2: Timeline -->
        <div v-else-if="activeTab === 'timeline'" class="space-y-3">
          <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
            <div class="flex flex-wrap items-center gap-1.5">
              <button
                v-for="src in sourceOptions"
                :key="src.id"
                @click="toggleSource(src.id)"
                :class="[
                  'px-2 py-0.5 rounded-full text-[11px] border cursor-pointer',
                  selectedSources.has(src.id)
                    ? 'bg-rose-950/60 border-rose-500/60 text-rose-200'
                    : 'bg-[#141926] border-[#252e44] text-slate-400'
                ]"
              >{{ src.label }}</button>
            </div>
            <div class="flex items-center gap-2">
              <input
                v-model="timelineQuery"
                type="text"
                placeholder="Filter IP / path / user..."
                class="bg-[#151a27] border border-[#2a3349] rounded-lg px-2.5 py-1 text-xs text-slate-100 w-52 focus:outline-none"
              />
              <select v-model="severityFilter" class="bg-[#151a27] border border-[#2a3349] rounded-lg px-2 py-1 text-xs text-slate-200">
                <option value="all">Semua Level</option>
                <option value="critical">Critical</option>
                <option value="high">High</option>
                <option value="medium">Medium</option>
                <option value="low">Low</option>
                <option value="info">Info</option>
              </select>
            </div>
          </div>

          <div class="space-y-1">
            <div
              v-for="ev in pagedEvents"
              :key="ev.id"
              @click="expandedEventId = expandedEventId === ev.id ? '' : ev.id"
              class="border border-[#1d2436] bg-[#10141f] hover:bg-[#151b2a] rounded-lg px-3 py-2 cursor-pointer transition"
            >
              <div class="flex flex-wrap items-center justify-between gap-2 text-[11px] font-mono">
                <div class="flex items-center gap-2 min-w-0">
                  <span class="px-1.5 py-0.2 rounded text-[9px] uppercase" :class="severityBadgeClass(ev.severity)">{{ ev.severity }}</span>
                  <span class="text-slate-500">{{ ev.timestamp || '-' }}</span>
                  <span class="px-1.5 py-0.2 rounded bg-[#182032] text-slate-300 text-[9px]">{{ ev.source }}</span>
                  <span class="text-slate-200 font-semibold">{{ ev.action }}</span>
                  <span v-if="ev.ip" class="text-cyan-300">{{ ev.ip }}</span>
                  <span v-if="ev.username" class="text-amber-300">user={{ ev.username }}</span>
                  <span v-if="ev.path" class="text-rose-200 truncate max-w-[260px]">{{ ev.path }}</span>
                </div>
                <span v-if="ev.statusCode" class="text-slate-400">HTTP {{ ev.statusCode }}</span>
              </div>
              <pre
                v-if="expandedEventId === ev.id"
                class="mt-2 pt-2 border-t border-[#1e2638] text-[10px] font-mono text-slate-300 whitespace-pre-wrap break-all select-text"
              >{{ ev.rawLine }}</pre>
            </div>
          </div>

          <div v-if="totalPages > 1" class="flex items-center justify-center gap-2 pt-2 text-xs font-mono">
            <button
              @click="page = Math.max(1, page - 1)"
              :disabled="page <= 1"
              class="px-2.5 py-1 rounded bg-[#161c2a] border border-[#28334a] disabled:opacity-40 cursor-pointer"
            >Prev</button>
            <span class="text-slate-400">Hal {{ page }} / {{ totalPages }} ({{ filteredEvents.length }} event)</span>
            <button
              @click="page = Math.min(totalPages, page + 1)"
              :disabled="page >= totalPages"
              class="px-2.5 py-1 rounded bg-[#161c2a] border border-[#28334a] disabled:opacity-40 cursor-pointer"
            >Next</button>
          </div>
        </div>

        <!-- Tab 3: Successful SSH Logins -->
        <div v-else-if="activeTab === 'logins'" class="overflow-x-auto border border-[#1e2638] rounded-xl">
          <table class="w-full text-xs text-left">
            <thead class="bg-[#121725] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
              <tr>
                <th class="px-3 py-2">Waktu</th>
                <th class="px-3 py-2">Username</th>
                <th class="px-3 py-2">IP Sumber</th>
                <th class="px-3 py-2">Metode</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-[#181f30]">
              <tr v-for="ev in analysis.successfulLogins" :key="ev.id">
                <td class="px-3 py-2 font-mono text-slate-400">{{ ev.timestamp || '-' }}</td>
                <td class="px-3 py-2 font-mono text-slate-100">{{ ev.username }}</td>
                <td class="px-3 py-2 font-mono text-cyan-300">{{ ev.ip }}</td>
                <td class="px-3 py-2">
                  <span
                    class="px-2 py-0.5 rounded-full text-[10px] font-mono"
                    :class="ev.method === 'password' ? 'bg-amber-950/70 text-amber-300 border border-amber-700/50' : 'bg-emerald-950/70 text-emerald-300 border border-emerald-700/50'"
                  >{{ ev.method }}</span>
                </td>
              </tr>
              <tr v-if="analysis.successfulLogins.length === 0">
                <td colspan="4" class="px-3 py-8 text-center text-slate-500">Tidak ada data login SSH sukses pada rentang waktu ini.</td>
              </tr>
            </tbody>
          </table>
        </div>

        <!-- Tab 4: Web Probes & Error -->
        <div v-else class="space-y-3">
          <div
            v-if="analysis.suggestedF2bPresets.length > 0"
            class="bg-emerald-950/30 border border-emerald-700/50 rounded-lg px-3 py-2 text-xs text-emerald-200 flex items-center justify-between gap-2"
          >
            <span>Saran: Aktifkan preset Fail2ban <strong>{{ analysis.suggestedF2bPresets.join(', ') }}</strong> untuk menahan serangan otomatis ini.</span>
            <button
              @click="$emit('open-fail2ban')"
              class="px-2.5 py-1 rounded bg-emerald-700 hover:bg-emerald-600 text-white text-[11px] font-medium cursor-pointer"
            >Buka Fail2ban</button>
          </div>
          <div class="overflow-x-auto border border-[#1e2638] rounded-xl">
            <table class="w-full text-xs text-left">
              <thead class="bg-[#121725] text-[10px] uppercase text-slate-400 border-b border-[#20293e]">
                <tr>
                  <th class="px-3 py-2">Path URL</th>
                  <th class="px-3 py-2 text-right">Hit</th>
                  <th class="px-3 py-2 text-right">IP Unik</th>
                  <th class="px-3 py-2">Status HTTP</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[#181f30]">
                <tr v-for="wp in analysis.topWebPaths" :key="wp.path">
                  <td class="px-3 py-2 font-mono text-slate-200 flex items-center gap-2">
                    <span class="truncate max-w-[420px]">{{ wp.path }}</span>
                    <span v-if="wp.isKnownProbe" class="px-1.5 py-0.2 rounded text-[9px] bg-rose-950/70 text-rose-300 border border-rose-700/50 shrink-0">Probe Dikenal</span>
                  </td>
                  <td class="px-3 py-2 text-right font-mono">{{ wp.count }}</td>
                  <td class="px-3 py-2 text-right font-mono">{{ wp.uniqueIps }}</td>
                  <td class="px-3 py-2 font-mono text-[10px] text-slate-400">
                    {{ Object.entries(wp.statusCounts).map(([c, n]) => `${c}:${n}`).join(', ') }}
                  </td>
                </tr>
                <tr v-if="analysis.topWebPaths.length === 0">
                  <td colspan="4" class="px-3 py-8 text-center text-slate-500">Tidak ada request web error/probe pada rentang waktu ini.</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>

    <!-- Bulk Ban Confirmation Sub-Modal -->
    <Teleport to="body">
      <div
        v-if="isBulkConfirmOpen"
        class="fixed inset-0 z-[70] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        @click.self="isBulkConfirmOpen = false"
      >
        <div class="bg-[#141824] border border-rose-700/60 rounded-xl max-w-md w-full p-5 space-y-3 text-slate-200 shadow-2xl">
          <h3 class="text-sm font-bold text-rose-300">Konfirmasi Ban Batch ({{ highRiskCandidates.length }} IP)</h3>
          <p class="text-xs text-slate-400">
            IP berikut (skor &ge; 40, publik, belum diblokir, bukan IP Anda/whitelist) akan diban di jail <code class="font-mono text-white">{{ selectedJail }}</code>:
          </p>
          <div class="max-h-40 overflow-y-auto bg-[#0b0e15] border border-[#232b3e] rounded p-2 text-xs font-mono text-rose-200 space-y-1">
            <div v-for="cand in highRiskCandidates" :key="cand.ip">{{ cand.ip }} (skor {{ cand.threatScore }})</div>
          </div>
          <div class="flex justify-end gap-2 pt-2">
            <button @click="isBulkConfirmOpen = false" class="px-3 py-1.5 rounded bg-[#1e2436] text-xs cursor-pointer">Batal</button>
            <button @click="executeBulkBan" class="px-3 py-1.5 rounded bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold cursor-pointer">Ban Sekarang</button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useAiAgentStore } from '../stores/aiAgentStore.js';
import SecurityLogGuidePanel from './SecurityLogGuidePanel.vue';
import {
  buildSecurityLogCollectCommand,
  analyzeSecurityLogs,
  isProtectedFromBlock,
  buildQuickBanFail2banCommand,
  buildQuickUnbanFail2banCommand,
  buildQuickUfwDenyCommand,
  exportSecurityReportCsv,
  exportSecurityReportMarkdown,
  buildAiSecurityAnalysisPrompt,
  type SecurityLogAnalysis,
  type SecurityLogSource,
  type TimeWindowPreset,
  type AttackerIpSummary,
} from '../utils/securityLogAnalyzer.js';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  hostTitle: string;
  initialUseSudo?: boolean;
}>();

const emit = defineEmits(['close', 'open-fail2ban']);
const dialogStore = useDialogStore();
const aiStore = useAiAgentStore();

const isGuideOpen = ref(false);
const isLoading = ref(false);
const errorMsg = ref('');
const useSudo = ref(Boolean(props.initialUseSudo));
const sudoPass = ref('');
const timeWindow = ref<TimeWindowPreset>('24h');
const maxLines = ref(2000);
const selectedJail = ref('sshd');
const activeTab = ref<'attackers' | 'timeline' | 'logins' | 'web'>('attackers');
const analysis = ref<SecurityLogAnalysis | null>(null);
const busyIps = ref<Set<string>>(new Set());
const isBulkConfirmOpen = ref(false);
const isBulkBanning = ref(false);
const bulkBanProgress = ref('');

const selectedSources = ref<Set<SecurityLogSource>>(
  new Set(['ssh_auth', 'web_access', 'web_error', 'fail2ban', 'ufw', 'kernel']),
);
const timelineQuery = ref('');
const severityFilter = ref('all');
const expandedEventId = ref('');
const page = ref(1);
const PAGE_SIZE = 100;

let fetchSeq = 0;

const tabs = [
  { id: 'attackers' as const, label: 'Ringkasan Ancaman' },
  { id: 'timeline' as const, label: 'Timeline Kejadian' },
  { id: 'logins' as const, label: 'Login SSH Sukses' },
  { id: 'web' as const, label: 'Web Probes & Error' },
];

const sourceOptions: Array<{ id: SecurityLogSource; label: string }> = [
  { id: 'ssh_auth', label: 'SSH Auth' },
  { id: 'web_access', label: 'Web Access' },
  { id: 'web_error', label: 'Web Error' },
  { id: 'fail2ban', label: 'Fail2ban' },
  { id: 'ufw', label: 'UFW' },
  { id: 'kernel', label: 'Kernel' },
];

const activeJails = computed(() => analysis.value?.activeJails || []);

const highRiskCandidates = computed(() => {
  if (!analysis.value) return [];
  return analysis.value.topAttackers
    .filter(
      (a) =>
        a.threatScore >= 40 &&
        !a.isPrivate &&
        !a.f2bBannedJails.length &&
        !a.ufwBlocked &&
        !isProtected(a).protected,
    )
    .slice(0, 20);
});

const filteredEvents = computed(() => {
  if (!analysis.value) return [];
  const q = timelineQuery.value.trim().toLowerCase();
  return analysis.value.events.filter((ev) => {
    if (!selectedSources.value.has(ev.source)) return false;
    if (severityFilter.value !== 'all' && ev.severity !== severityFilter.value) return false;
    if (!q) return true;
    return (
      (ev.ip || '').toLowerCase().includes(q) ||
      (ev.username || '').toLowerCase().includes(q) ||
      (ev.path || '').toLowerCase().includes(q) ||
      ev.rawLine.toLowerCase().includes(q)
    );
  });
});

const totalPages = computed(() => Math.max(1, Math.ceil(filteredEvents.value.length / PAGE_SIZE)));
const pagedEvents = computed(() => {
  const start = (page.value - 1) * PAGE_SIZE;
  return filteredEvents.value.slice(start, start + PAGE_SIZE);
});

watch([timelineQuery, severityFilter], () => {
  page.value = 1;
});

function isProtected(a: AttackerIpSummary) {
  return isProtectedFromBlock(a.ip, analysis.value?.clientIp || '', a.f2bWhitelisted);
}

function toggleSource(id: SecurityLogSource) {
  const next = new Set(selectedSources.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedSources.value = next;
  page.value = 1;
}

function filterTimelineByIp(ip: string) {
  timelineQuery.value = ip;
  activeTab.value = 'timeline';
}

function scoreBadgeClass(score: number): string {
  if (score >= 70) return 'bg-rose-950/80 text-rose-300 border border-rose-700/60';
  if (score >= 40) return 'bg-orange-950/70 text-orange-300 border border-orange-700/50';
  if (score >= 15) return 'bg-amber-950/70 text-amber-300 border border-amber-700/50';
  return 'bg-slate-800/80 text-slate-300 border border-slate-700';
}

function severityBadgeClass(sev: string): string {
  if (sev === 'critical') return 'bg-rose-950 text-rose-300 border border-rose-700/60';
  if (sev === 'high') return 'bg-orange-950 text-orange-300 border border-orange-700/50';
  if (sev === 'medium') return 'bg-amber-950 text-amber-300 border border-amber-700/50';
  if (sev === 'low') return 'bg-sky-950 text-sky-300 border border-sky-700/50';
  return 'bg-slate-800 text-slate-300 border border-slate-700';
}

async function refreshStatus() {
  if (!props.sessionId) return;
  const seq = ++fetchSeq;
  isLoading.value = true;
  errorMsg.value = '';
  try {
    const cmd = buildSecurityLogCollectCommand({
      timeWindow: timeWindow.value,
      maxLines: maxLines.value,
      useSudo: useSudo.value && !sudoPass.value,
    });
    const out = await tauriBridge.sshExecSudoCommand(
      props.sessionId,
      cmd,
      useSudo.value,
      sudoPass.value || undefined,
    );
    if (seq !== fetchSeq) return;
    const parsed = analyzeSecurityLogs(out, { timeWindow: timeWindow.value });
    analysis.value = parsed;
    if (parsed.activeJails.length > 0 && !parsed.activeJails.includes(selectedJail.value)) {
      selectedJail.value = parsed.activeJails[0]!;
    }
  } catch (err: any) {
    if (seq !== fetchSeq) return;
    errorMsg.value = `Gagal membaca log keamanan: ${err}`;
  } finally {
    if (seq === fetchSeq) isLoading.value = false;
  }
}

function setBusy(ip: string, on: boolean) {
  const next = new Set(busyIps.value);
  if (on) next.add(ip);
  else next.delete(ip);
  busyIps.value = next;
}

async function banIpFail2ban(ip: string, whitelisted: boolean) {
  const guard = isProtectedFromBlock(ip, analysis.value?.clientIp || '', whitelisted);
  if (guard.protected) {
    dialogStore.showToast(guard.reason || 'IP dilindungi dari pemblokiran.', 'warning');
    return;
  }
  const ok = await dialogStore.confirm({
    title: `Ban IP ${ip} di Fail2ban?`,
    description: `IP ${ip} akan langsung diblokir pada jail "${selectedJail.value}". Pastikan bukan IP tepercaya Anda.`,
    confirmText: 'Ban IP',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  setBusy(ip, true);
  try {
    const cmd = buildQuickBanFail2banCommand(selectedJail.value, ip, useSudo.value && !sudoPass.value);
    await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPass.value || undefined);
    dialogStore.showToast(`${ip} diban di jail ${selectedJail.value}.`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal ban ${ip}: ${err}`, 'error');
  } finally {
    setBusy(ip, false);
  }
}

async function unbanIp(ip: string, jail: string) {
  const ok = await dialogStore.confirm({
    title: `Unban IP ${ip}?`,
    description: `Blokir untuk IP ${ip} di jail "${jail}" akan dilepas sehingga IP dapat mengakses server kembali.`,
    confirmText: 'Unban',
    cancelText: 'Batal',
    isDestructive: false,
  });
  if (!ok) return;
  setBusy(ip, true);
  try {
    const cmd = buildQuickUnbanFail2banCommand(jail, ip, useSudo.value && !sudoPass.value);
    await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPass.value || undefined);
    dialogStore.showToast(`${ip} di-unban dari ${jail}.`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal unban ${ip}: ${err}`, 'error');
  } finally {
    setBusy(ip, false);
  }
}

async function denyIpUfw(ip: string, whitelisted: boolean) {
  const guard = isProtectedFromBlock(ip, analysis.value?.clientIp || '', whitelisted);
  if (guard.protected) {
    dialogStore.showToast(guard.reason || 'IP dilindungi dari pemblokiran.', 'warning');
    return;
  }
  const ok = await dialogStore.confirm({
    title: `Blokir IP ${ip} di UFW?`,
    description: `Rule permanen "ufw deny from ${ip}" akan ditambahkan ke firewall server.`,
    confirmText: 'Blokir UFW',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  setBusy(ip, true);
  try {
    const cmd = buildQuickUfwDenyCommand(ip, useSudo.value && !sudoPass.value);
    await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPass.value || undefined);
    dialogStore.showToast(`${ip} diblokir di UFW.`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal blokir UFW ${ip}: ${err}`, 'error');
  } finally {
    setBusy(ip, false);
  }
}

async function executeBulkBan() {
  if (isBulkBanning.value) return;
  isBulkConfirmOpen.value = false;
  const list = [...highRiskCandidates.value];
  if (list.length === 0) return;
  isBulkBanning.value = true;
  let ok = 0;
  let firstError = '';
  try {
    for (let i = 0; i < list.length; i++) {
      const cand = list[i]!;
      bulkBanProgress.value = `${i + 1}/${list.length}`;
      setBusy(cand.ip, true);
      try {
        const cmd = buildQuickBanFail2banCommand(selectedJail.value, cand.ip, useSudo.value && !sudoPass.value);
        await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPass.value || undefined);
        ok += 1;
      } catch (err: any) {
        if (!firstError) firstError = `${cand.ip}: ${err}`;
      } finally {
        setBusy(cand.ip, false);
      }
    }
    const failCount = list.length - ok;
    const summary = failCount > 0
      ? `Ban batch selesai: ${ok}/${list.length} IP diban (${failCount} gagal, contoh: ${firstError}).`
      : `Ban batch selesai: ${ok}/${list.length} IP diban.`;
    dialogStore.showToast(summary, failCount === 0 ? 'success' : (ok > 0 ? 'warning' : 'error'));
    await refreshStatus();
  } finally {
    isBulkBanning.value = false;
    bulkBanProgress.value = '';
  }
}

async function copyCsv() {
  if (!analysis.value) return;
  try {
    await navigator.clipboard.writeText(exportSecurityReportCsv(analysis.value));
    dialogStore.showToast('Laporan CSV disalin ke clipboard.', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin CSV.', 'error');
  }
}

async function copyMarkdown() {
  if (!analysis.value) return;
  try {
    await navigator.clipboard.writeText(exportSecurityReportMarkdown(analysis.value, props.hostTitle));
    dialogStore.showToast('Laporan Markdown disalin ke clipboard.', 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin Markdown.', 'error');
  }
}

async function analyzeWithAi() {
  if (!analysis.value) return;
  const prompt = buildAiSecurityAnalysisPrompt(analysis.value, props.hostTitle);
  aiStore.openDrawer(props.sessionId);
  await aiStore.sendMessage(prompt);
}

function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || dialogStore.isOpen) return;
  if (e.key === 'Escape') {
    e.stopPropagation();
    if (isBulkConfirmOpen.value) {
      isBulkConfirmOpen.value = false;
      return;
    }
    if (isBulkBanning.value) {
      dialogStore.showToast('Tunggu proses ban batch selesai sebelum menutup.', 'info');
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
    }
  },
  { immediate: true },
);

onMounted(() => window.addEventListener('keydown', handleKeydown));
onUnmounted(() => {
  sudoPass.value = '';
  window.removeEventListener('keydown', handleKeydown);
});
</script>
