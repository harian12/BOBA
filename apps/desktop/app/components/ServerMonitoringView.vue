<template>
  <div class="h-screen w-screen bg-[#080a10] text-slate-100 font-sans flex flex-col select-none overflow-hidden box-border">
    <!-- Window Tab Bar -->
    <div
      data-tauri-drag-region="deep"
      class="flex items-center justify-between pl-3 pr-0 h-10 shrink-0 bg-[#0b0e16] border-b border-[#1b2333] select-none cursor-default"
    >
      <div class="flex items-center gap-1 h-full pt-1.5">
        <button
          @click="activeTab = 'metrics'"
          :class="[
            'px-3.5 h-full rounded-t-lg text-[12px] font-medium transition-colors flex items-center gap-1.5 border border-b-0',
            activeTab === 'metrics'
              ? 'bg-[#080a10] text-sky-300 border-[#1b2333]'
              : 'bg-transparent text-slate-400 hover:text-slate-200 border-transparent'
          ]"
        >
          <Icon icon="lucide:gauge" class="w-3.5 h-3.5" />
          <span>Server Metrics</span>
        </button>
        <button
          @click="activeTab = 'apps'"
          :class="[
            'px-3.5 h-full rounded-t-lg text-[12px] font-medium transition-colors flex items-center gap-1.5 border border-b-0',
            activeTab === 'apps'
              ? 'bg-[#080a10] text-sky-300 border-[#1b2333]'
              : 'bg-transparent text-slate-400 hover:text-slate-200 border-transparent'
          ]"
        >
          <Icon icon="lucide:boxes" class="w-3.5 h-3.5" />
          <span>Apps &amp; Logs</span>
        </button>
      </div>

      <div data-tauri-drag-region="false" class="h-full flex items-center">
        <WindowControls />
      </div>
    </div>

    <AlertWebhookModal
      v-if="isAlertModalOpen"
      :is-open="isAlertModalOpen"
      :session-id="currentSessionId"
      :host-title="currentHostTitle"
      @close="isAlertModalOpen = false; webhookChannelsCacheTs = 0"
    />

    <!-- Apps & Logs Tab -->
    <div v-if="activeTab === 'apps'" class="flex-1 min-h-0 flex flex-col">
      <AppLogViewer
        :session-id="currentSessionId"
        :host-title="currentHostTitle"
        class="flex-1 min-h-0"
      />
    </div>

    <!-- Server Metrics Tab -->
    <div v-else class="flex-1 min-h-0 overflow-y-auto overflow-x-hidden">
      <div class="max-w-[1680px] mx-auto flex flex-col gap-3.5 p-4">
        <!-- Header Status & Controls -->
        <header class="bg-[#0f131d] border border-[#1d2536] rounded-xl px-4 py-3 flex flex-wrap items-center justify-between gap-3">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-[#141b2b] border border-[#243047] text-sky-400 flex items-center justify-center shrink-0">
              <Icon icon="lucide:server" class="w-4 h-4" />
            </div>
            <div class="min-w-0">
              <div class="flex flex-wrap items-center gap-2">
                <h1 class="text-[14px] font-semibold text-slate-100 tracking-tight truncate">{{ currentHostTitle }}</h1>
                <span
                  class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11px] font-medium border leading-none shrink-0"
                  :class="connectionBadge.className"
                >
                  <span
                    class="w-1.5 h-1.5 rounded-full shrink-0"
                    :class="connectionBadge.dot"
                  ></span>
                  {{ connectionBadge.label }}
                </span>
              </div>
              <div class="flex flex-wrap items-center gap-x-3 gap-y-0.5 mt-1 text-[11px] font-mono tabular-nums text-slate-400">
                <span>Uptime <strong class="text-slate-200 font-normal">{{ metrics?.uptime || '—' }}</strong></span>
                <span class="text-slate-600">/</span>
                <span>Core <strong class="text-slate-200 font-normal">{{ metrics ? metrics.cpu_cores : '—' }}</strong></span>
                <span class="text-slate-600">/</span>
                <span>Load <strong class="text-slate-200 font-normal">{{ metrics?.load_avg || '—' }}</strong></span>
                <template v-if="lastLatencyMs !== null">
                  <span class="text-slate-600">/</span>
                  <span>Latensi <strong class="text-slate-200 font-normal">{{ lastLatencyMs }} ms</strong></span>
                </template>
                <template v-if="lastUpdatedAt">
                  <span class="text-slate-600">/</span>
                  <span>Update <strong class="text-slate-200 font-normal">{{ lastUpdatedAt }}</strong></span>
                </template>
              </div>
            </div>
          </div>

          <!-- Controls -->
          <div class="flex flex-wrap items-center gap-2">
            <!-- Polling interval -->
            <div
              class="inline-flex items-center bg-[#090c13] border border-[#1d2536] rounded-lg p-0.5 text-[11px] font-mono"
              role="group"
              aria-label="Interval refresh"
            >
              <button
                v-for="rate in [1000, 2000, 5000, 0]"
                :key="rate"
                @click="setRefreshRate(rate)"
                :class="[
                  'px-2.5 py-1 rounded-md transition-colors',
                  pollingInterval === rate
                    ? 'bg-sky-500/20 text-sky-300 border border-sky-500/35 font-medium'
                    : 'text-slate-400 hover:text-slate-200 border border-transparent'
                ]"
              >
                {{ rate === 0 ? 'Jeda' : `${rate / 1000}d` }}
              </button>
            </div>

            <!-- History window -->
            <div
              class="inline-flex items-center bg-[#090c13] border border-[#1d2536] rounded-lg p-0.5 text-[11px] font-mono"
              role="group"
              aria-label="Jumlah titik grafik"
            >
              <button
                v-for="size in [60, 120]"
                :key="size"
                @click="setMaxPoints(size)"
                :class="[
                  'px-2 py-1 rounded-md transition-colors',
                  maxPoints === size
                    ? 'bg-slate-700/60 text-slate-100 font-medium'
                    : 'text-slate-400 hover:text-slate-200'
                ]"
                :title="`Simpan hingga ${size} sampel di grafik`"
              >
                {{ size }}
              </button>
            </div>

            <!-- Manual refresh -->
            <button
              @click="handleRetry"
              :disabled="isReconnectingSsh"
              class="p-1.5 rounded-lg bg-[#090c13] hover:bg-[#141a28] border border-[#1d2536] text-slate-300 hover:text-sky-300 transition-colors disabled:opacity-40"
              :title="sessionLost ? 'Sambungkan ulang SSH dan ambil metrik' : 'Ambil metrik sekarang'"
              aria-label="Ambil metrik sekarang"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', (inFlight || isReconnectingSsh) ? 'animate-spin' : '']" />
            </button>

            <!-- Clear chart history -->
            <button
              @click="resetHistory"
              :disabled="!history.length"
              class="p-1.5 rounded-lg bg-[#090c13] hover:bg-[#141a28] border border-[#1d2536] text-slate-300 hover:text-amber-300 transition-colors disabled:opacity-40"
              title="Kosongkan riwayat grafik"
              aria-label="Kosongkan riwayat grafik"
            >
              <Icon icon="lucide:rotate-ccw" class="w-3.5 h-3.5" />
            </button>

            <!-- Alert & Webhook Settings -->
            <button
              @click="isAlertModalOpen = true"
              class="px-2.5 py-1.5 bg-amber-950/50 hover:bg-amber-900/60 border border-amber-700/50 text-amber-200 rounded-lg text-[12px] font-medium transition-colors flex items-center gap-1.5"
              title="Konfigurasi Alert Webhook & Watcher 24/7"
            >
              <Icon icon="lucide:bell-ring" class="w-3.5 h-3.5 text-amber-300" />
              <span class="hidden sm:inline">Alert</span>
            </button>

            <!-- AI Diagnosis -->
            <button
              @click="diagnoseWithAI"
              :disabled="!metrics || aiThinking || !aiAgentStore.activeProvider"
              class="px-3 py-1.5 bg-violet-950/60 hover:bg-violet-900/70 border border-violet-700/50 text-violet-200 rounded-lg text-[12px] font-medium transition-colors flex items-center gap-1.5 disabled:opacity-40"
              :title="!aiAgentStore.activeProvider
                ? 'AI Provider belum dipilih — atur di window utama BOBA'
                : 'Analisis kesehatan server dengan AI Copilot'"
            >
              <Icon
                :icon="aiThinking ? 'lucide:loader-2' : 'lucide:sparkles'"
                :class="['w-3.5 h-3.5', aiThinking ? 'animate-spin' : 'text-violet-300']"
              />
              <span>{{ aiThinking ? 'Menganalisa...' : 'Diagnosa AI' }}</span>
            </button>
          </div>
        </header>

        <!-- Error Banner -->
        <div
          v-if="errorMsg"
          class="bg-red-950/45 border border-red-800/60 text-red-200 text-[12px] px-3.5 py-2.5 rounded-xl flex items-center justify-between gap-3"
        >
          <div class="flex items-center gap-2 min-w-0">
            <Icon :icon="isReconnectingSsh ? 'lucide:loader-2' : 'lucide:alert-circle'" :class="['w-4 h-4 shrink-0', isReconnectingSsh ? 'text-amber-300 animate-spin' : 'text-red-400']" />
            <span class="truncate" :title="errorMsg">{{ errorMsg }}</span>
          </div>
          <button
            @click="handleRetry"
            :disabled="isReconnectingSsh"
            class="px-2.5 py-1 rounded-md bg-red-900/60 hover:bg-red-800/70 disabled:opacity-60 border border-red-700/60 text-[11px] font-medium shrink-0 transition-colors inline-flex items-center gap-1.5"
          >
            <Icon v-if="isReconnectingSsh" icon="lucide:loader-2" class="w-3 h-3 animate-spin" />
            <span>{{ isReconnectingSsh ? 'Menghubungkan...' : 'Coba Lagi' }}</span>
          </button>
        </div>

        <!-- Inline AI Diagnosis -->
        <div v-if="aiPanelOpen" class="bg-[#0c0a16] border border-violet-900/50 rounded-xl overflow-hidden">
          <AiDiagnosisPanel
            :answer="aiAnswer"
            :error="aiError"
            :thinking="aiThinking"
            thinking-note="Mengirim metrik dan daftar proses ke AI Copilot..."
            max-height-class="max-h-60"
            class="border-t-0"
            @close="aiPanelOpen = false"
          />
        </div>

        <!-- Breached Threshold Banner -->
        <div
          v-if="breached.length"
          :class="['flex flex-wrap items-center gap-x-3 gap-y-2 px-3.5 py-2.5 rounded-xl border text-[12px]', bannerClass]"
        >
          <span :class="['flex items-center gap-1.5 font-semibold', bannerText]">
            <Icon :icon="bannerIcon" class="w-4 h-4 shrink-0" />
            {{ bannerTitle }}
          </span>
          <span
            v-for="r in breached"
            :key="r.key"
            :class="['text-[11px] font-mono tabular-nums px-2 py-0.5 rounded-md', levelChip(r.level)]"
            :title="r.message"
          >
            {{ r.label }} {{ r.percent }}%
          </span>
        </div>

        <!-- Resource Overview KPI Strip -->
        <section class="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3.5" aria-label="Ringkasan sumber daya">
          <MetricKpiCard
            label="CPU Usage"
            icon="lucide:cpu"
            accent="sky"
            :level="metrics ? levelOf('cpu') : undefined"
            :value="metrics ? `${metrics.cpu_usage}%` : '--'"
            :percent="metrics?.cpu_usage ?? 0"
            :badge="metrics && levelOf('cpu') !== 'ok' ? levelWord(levelOf('cpu')) : ''"
            :sub="metrics ? `Rata ${avgCpu}% · Puncak ${maxCpu}%` : 'Menunggu sampel...'"
            :meta="metrics && (metrics.cpu_iowait ?? 0) > 0 ? `I/O ${metrics.cpu_iowait}%` : ''"
            :inactive="!metrics"
          />
          <MetricKpiCard
            label="Memori (RAM)"
            icon="lucide:memory-stick"
            accent="violet"
            :level="metrics ? levelOf('ram') : undefined"
            :value="metrics ? `${metrics.ram_percent}%` : '--'"
            :percent="metrics?.ram_percent ?? 0"
            :badge="metrics && levelOf('ram') !== 'ok' ? levelWord(levelOf('ram')) : ''"
            :sub="metrics ? `${formatMb(metrics.ram_used_mb)} / ${formatMb(metrics.ram_total_mb)}` : 'Menunggu sampel...'"
            :meta="metrics && metrics.ram_available_mb !== undefined ? `Sisa ${formatMb(metrics.ram_available_mb)}` : ''"
            :inactive="!metrics"
          />
          <MetricKpiCard
            label="Swap"
            icon="lucide:layers"
            accent="amber"
            :level="metrics && hasSwap ? levelOf('swap') : undefined"
            :value="!metrics ? '--' : hasSwap ? `${metrics.swap_percent}%` : 'Nonaktif'"
            :percent="hasSwap ? (metrics?.swap_percent ?? 0) : 0"
            :badge="metrics && hasSwap && levelOf('swap') !== 'ok' ? levelWord(levelOf('swap')) : ''"
            :sub="!metrics ? 'Menunggu sampel...' : hasSwap ? `${formatMb(metrics.swap_used_mb)} / ${formatMb(metrics.swap_total_mb)}` : 'Server tanpa partisi swap'"
            :inactive="!metrics || !hasSwap"
          />
          <MetricKpiCard
            label="Disk Root ( / )"
            icon="lucide:hard-drive"
            accent="emerald"
            :level="metrics ? levelOf('disk') : undefined"
            :value="metrics ? `${metrics.disk_percent}%` : '--'"
            :percent="metrics?.disk_percent ?? 0"
            :badge="metrics && levelOf('disk') !== 'ok' ? levelWord(levelOf('disk')) : ''"
            :sub="metrics ? `${metrics.disk_used} / ${metrics.disk_total}` : 'Menunggu sampel...'"
            :meta="metrics?.disk_avail ? `Sisa ${metrics.disk_avail}` : ''"
            :inactive="!metrics"
          />
        </section>

        <!-- Telemetry Charts Grid (2x2) -->
        <section class="grid grid-cols-1 lg:grid-cols-2 gap-3.5" aria-label="Grafik telemetri real-time">
          <!-- CPU Chart -->
          <MetricChartCard
            title="CPU Utilization"
            dot-color="#38bdf8"
            :live-badge="metrics ? { text: `${metrics.cpu_usage}%`, className: levelChip(levelOf('cpu')) } : null"
            :stats="[
              { label: 'Rata', value: `${avgCpu}%`, className: 'text-slate-200' },
              { label: 'Puncak', value: `${maxCpu}%`, className: 'text-sky-300' }
            ]"
            :series="cpuSeries"
            :timestamps="timestamps"
            :max-points="maxPoints"
            :y-min="0"
            :y-max="100"
            :y-ticks="[0, 25, 50, 75, 100]"
            :format-tick="(v) => `${v}%`"
            :reference-lines="cpuRefLines"
          />

          <!-- RAM & Swap Chart -->
          <MetricChartCard
            title="Memori (RAM &amp; Swap)"
            dot-color="#a78bfa"
            :live-badge="metrics ? { text: `${metrics.ram_percent}%`, className: levelChip(levelOf('ram')) } : null"
            :stats="[
              { label: 'Puncak RAM', value: `${maxRam}%`, className: 'text-violet-300' },
              ...(hasSwap ? [{ label: 'Swap', value: `${metrics?.swap_percent ?? 0}%`, className: 'text-amber-300' }] : [])
            ]"
            :series="ramSeries"
            :timestamps="timestamps"
            :max-points="maxPoints"
            :y-min="0"
            :y-max="100"
            :y-ticks="[0, 25, 50, 75, 100]"
            :format-tick="(v) => `${v}%`"
            :reference-lines="ramRefLines"
          />

          <!-- Load Average Chart -->
          <MetricChartCard
            title="Load Average"
            dot-color="#34d399"
            :subtitle="`${cpuCores} core`"
            :stats="[
              { label: '1m', value: latestLoad[0].toFixed(2), className: 'text-emerald-300' },
              { label: 'Puncak', value: maxLoad.toFixed(2), className: 'text-slate-200' }
            ]"
            :series="loadSeries"
            :timestamps="timestamps"
            :max-points="maxPoints"
            :y-min="0"
            :y-max="loadAxisMax"
            :y-ticks="loadYTicks"
            :format-tick="(v) => (v >= 10 ? v.toFixed(0) : v.toFixed(1))"
            :reference-lines="loadRefLines"
          >
            <template #note>
              <div
                class="text-[11px] font-medium px-2.5 py-1.5 rounded-lg flex items-center gap-2 border"
                :class="loadStatus.bg"
              >
                <Icon :icon="loadStatus.icon" class="w-3.5 h-3.5 shrink-0" />
                <span class="truncate" :title="loadStatus.text">{{ loadStatus.text }}</span>
              </div>
            </template>
          </MetricChartCard>

          <!-- Network Throughput Chart -->
          <MetricChartCard
            title="Jaringan (Throughput)"
            dot-color="#22d3ee"
            :subtitle="netHasSamples ? 'Semua interface non-loopback' : 'Mengukur delta /proc/net/dev'"
            :stats="netHasSamples ? [
              { label: 'Puncak RX', value: formatBytesPerSec(maxNetRx), className: 'text-cyan-300' },
              { label: 'Puncak TX', value: formatBytesPerSec(maxNetTx), className: 'text-rose-300' }
            ] : []"
            :series="netSeries"
            :timestamps="timestamps"
            :max-points="maxPoints"
            :y-min="0"
            :y-max="netAxisMax"
            :y-ticks="netYTicks"
            :format-tick="formatBytesPerSec"
            :empty-label="metrics ? 'Menunggu sampel kedua untuk menghitung kecepatan...' : 'Menunggu data...'"
          />
        </section>

        <!-- Collapsible Escalation History -->
        <details
          v-if="alertLog.length"
          class="bg-[#0f131d] border border-[#1d2536] rounded-xl px-4 py-2.5"
        >
          <summary class="text-[11px] font-semibold text-slate-300 cursor-pointer flex items-center gap-2 select-none">
            <Icon icon="lucide:bell-ring" class="w-3.5 h-3.5 text-amber-400" />
            <span>Riwayat Peringatan ({{ alertLog.length }})</span>
          </summary>
          <ul class="mt-2.5 space-y-1.5 max-h-36 overflow-y-auto pr-1">
            <li
              v-for="(a, i) in alertLog"
              :key="i"
              class="text-[11px] font-mono tabular-nums flex items-start gap-2"
            >
              <span class="text-slate-500 shrink-0">{{ a.at }}</span>
              <span class="px-1.5 py-0.5 rounded text-[10px] leading-none shrink-0" :class="levelChip(a.level)">
                {{ levelWord(a.level) }}
              </span>
              <span class="text-slate-300 break-words">{{ a.text }}</span>
            </li>
          </ul>
        </details>

        <!-- Top 10 Processes Table -->
        <section class="bg-[#0f131d] border border-[#1d2536] rounded-xl overflow-hidden">
          <div class="px-4 py-3 border-b border-[#1b2333] flex flex-wrap items-center justify-between gap-2.5">
            <div class="flex items-center gap-2">
              <Icon icon="lucide:list-ordered" class="w-4 h-4 text-sky-400" />
              <h2 class="text-[13px] font-semibold text-slate-100">Top 10 Proses Terberat</h2>
              <span class="text-[11px] font-mono text-slate-500">({{ filteredProcesses.length }})</span>
            </div>

            <div class="flex flex-wrap items-center gap-2">
              <div class="relative">
                <Icon icon="lucide:search" class="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-slate-500" />
                <input
                  v-model="processFilter"
                  type="text"
                  placeholder="Filter PID, user, command..."
                  class="w-48 sm:w-56 bg-[#090c13] border border-[#1d2536] rounded-lg pl-8 pr-2.5 py-1 text-[11px] text-slate-200 placeholder-slate-500 focus:outline-none focus:border-sky-500/70"
                />
              </div>

              <div class="inline-flex items-center bg-[#090c13] border border-[#1d2536] rounded-lg p-0.5 text-[11px] font-mono">
                <button
                  v-for="opt in (['cpu', 'mem'] as const)"
                  :key="opt"
                  @click="processSortBy = opt"
                  :class="[
                    'px-2.5 py-1 rounded-md transition-colors',
                    processSortBy === opt
                      ? (opt === 'cpu'
                        ? 'bg-sky-500/20 text-sky-300 border border-sky-500/35 font-medium'
                        : 'bg-violet-500/20 text-violet-300 border border-violet-500/35 font-medium')
                      : 'text-slate-400 hover:text-slate-200 border border-transparent'
                  ]"
                >
                  {{ opt === 'cpu' ? 'CPU %' : 'MEM %' }}
                </button>
              </div>
            </div>
          </div>

          <div class="overflow-x-auto">
            <table class="w-full text-left text-[12px] font-mono tabular-nums min-w-[600px]">
              <thead>
                <tr class="border-b border-[#1b2333] bg-[#0b0f18] text-slate-400 text-[11px] font-sans font-medium">
                  <th class="py-2 px-4 w-24">PID</th>
                  <th class="py-2 px-3 w-32">User</th>
                  <th class="py-2 px-3 w-28 text-right">CPU %</th>
                  <th class="py-2 px-3 w-28 text-right">MEM %</th>
                  <th class="py-2 px-4">Command</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="proc in filteredProcesses"
                  :key="`${proc.pid}-${proc.command}`"
                  class="border-b border-[#151c2a] last:border-b-0 hover:bg-[#141a28] transition-colors"
                >
                  <td class="py-2 px-4">
                    <button
                      type="button"
                      @click="copyPid(proc.pid)"
                      class="text-slate-400 hover:text-sky-300 transition-colors inline-flex items-center gap-1"
                      :title="copiedPid === proc.pid ? 'PID tersalin' : 'Klik untuk salin PID'"
                    >
                      <span>{{ proc.pid }}</span>
                      <Icon
                        v-if="copiedPid === proc.pid"
                        icon="lucide:check"
                        class="w-3 h-3 text-emerald-400"
                      />
                    </button>
                  </td>
                  <td class="py-2 px-3 text-slate-300 max-w-[140px] truncate" :title="proc.user">{{ proc.user }}</td>
                  <td class="py-2 px-3 text-right">
                    <div class="inline-flex items-center justify-end gap-2 w-full">
                      <div class="w-10 h-1.5 rounded-full bg-[#192131] overflow-hidden hidden sm:block">
                        <div
                          class="h-full rounded-full"
                          :class="proc.cpu >= 70 ? 'bg-red-400' : proc.cpu >= 40 ? 'bg-amber-400' : 'bg-sky-400'"
                          :style="{ width: `${Math.min(100, Math.max(0, proc.cpu))}%` }"
                        ></div>
                      </div>
                      <span
                        class="font-medium w-12 text-right"
                        :class="proc.cpu >= 70 ? 'text-red-300' : proc.cpu >= 40 ? 'text-amber-300' : 'text-sky-300'"
                      >
                        {{ proc.cpu.toFixed(1) }}%
                      </span>
                    </div>
                  </td>
                  <td class="py-2 px-3 text-right">
                    <div class="inline-flex items-center justify-end gap-2 w-full">
                      <div class="w-10 h-1.5 rounded-full bg-[#192131] overflow-hidden hidden sm:block">
                        <div
                          class="h-full rounded-full"
                          :class="proc.mem >= 60 ? 'bg-red-400' : 'bg-violet-400'"
                          :style="{ width: `${Math.min(100, Math.max(0, proc.mem))}%` }"
                        ></div>
                      </div>
                      <span class="font-medium text-violet-300 w-12 text-right">
                        {{ proc.mem.toFixed(1) }}%
                      </span>
                    </div>
                  </td>
                  <td class="py-2 px-4 text-slate-200 max-w-[460px] truncate select-text" :title="proc.command">
                    {{ proc.command }}
                  </td>
                </tr>
                <tr v-if="!metrics?.top_processes?.length">
                  <td colspan="5" class="py-6 text-center text-slate-500 font-sans text-[12px]">
                    {{ inFlight ? 'Memuat daftar proses...' : 'Belum ada data proses.' }}
                  </td>
                </tr>
                <tr v-else-if="!filteredProcesses.length">
                  <td colspan="5" class="py-6 text-center text-slate-500 font-sans text-[12px]">
                    Tidak ada proses yang cocok dengan filter "{{ processFilter }}".
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge';
import { useAiAgentStore } from '../stores/aiAgentStore';
import AppLogViewer from './AppLogViewer.vue';
import MetricKpiCard from './MetricKpiCard.vue';
import MetricChartCard, { type ChartSeriesInput, type ChartReferenceLine } from './MetricChartCard.vue';
import AiDiagnosisPanel from './AiDiagnosisPanel.vue';
import WindowControls from './WindowControls.vue';
import AlertWebhookModal from './AlertWebhookModal.vue';
import { formatWebhookPayload, shouldDispatchLevel, type WebhookChannelMeta } from '../utils/alertWebhooks';
import type { ServerMetricsFull } from '../utils/monitoringParser';
import {
  assessThresholds,
  breachedThresholds,
  worstLevel,
  THRESHOLD_RULES,
  LEVEL_CLASS,
  LEVEL_ICON,
  type ThresholdLevel
} from '../utils/monitoringThresholds';
import { formatBytesPerSec, formatMb, niceCeiling } from '../utils/chartMath';
import { describeAiFailure } from '../utils/aiFailure';
import { AlertTracker, type AlertEvent } from '../utils/serverAlert';
import {
  computeRetryDelayMs,
  describeMonitoringError,
  isSessionDisconnectedError,
} from '../utils/monitoringRetry';

const props = defineProps<{
  sessionId: string;
  hostTitle: string;
  configId?: string;
  windowLabel?: string;
}>();

const aiAgentStore = useAiAgentStore();

const currentSessionId = ref(props.sessionId);
const currentHostTitle = ref(props.hostTitle);
const isAlertModalOpen = ref(false);
const effectiveWindowLabel = computed(
  () => props.windowLabel || `monitoring-${props.sessionId.replace(/[^a-zA-Z0-9_-]/g, '_')}`
);

const activeTab = ref<'metrics' | 'apps'>('metrics');
const metrics = ref<ServerMetricsFull | null>(null);
const isLive = ref(false);
const errorMsg = ref<string | null>(null);
const sessionLost = ref(false);
const isReconnectingSsh = ref(false);
const consecutiveFailures = ref(0);
const pollingInterval = ref<number>(2000);
const maxPoints = ref<number>(60);
const inFlight = ref(false);
const lastLatencyMs = ref<number | null>(null);
const lastUpdatedAt = ref<string>('');

const processSortBy = ref<'cpu' | 'mem'>('cpu');
const processFilter = ref('');
const copiedPid = ref<string | null>(null);
let copiedPidTimer: ReturnType<typeof setTimeout> | null = null;

// Inline AI Diagnosis
const aiPanelOpen = ref(false);
const aiThinking = ref(false);
const aiAnswer = ref('');
const aiError = ref<string | null>(null);

interface HistoryItem {
  time: string;
  cpu: number;
  cpuIowait: number;
  ram: number;
  ramUsedMb: number;
  ramTotalMb: number;
  swap: number;
  swapUsedMb: number;
  swapTotalMb: number;
  load1: number;
  load5: number;
  load15: number;
  netRxBps: number | null;
  netTxBps: number | null;
}

const history = ref<HistoryItem[]>([]);

// Non-overlapping polling state
let timer: ReturnType<typeof setTimeout> | null = null;
let reconnectWaitTimer: ReturnType<typeof setTimeout> | null = null;
let pollSeq = 0;
let pendingImmediateRetry = false;
let isUnmounted = false;
let unlistenSessionConnected: (() => void) | null = null;
let unlistenSessionClosed: (() => void) | null = null;
let unlistenReconnectResult: (() => void) | null = null;

// ---------------------------------------------------------------
// Thresholds & alerts
// ---------------------------------------------------------------
const thresholds = computed(() => assessThresholds(metrics.value));
const breached = computed(() => breachedThresholds(thresholds.value));
const worst = computed(() => worstLevel(thresholds.value));

const levelOf = (key: string): ThresholdLevel =>
  thresholds.value.find((t) => t.key === key)?.level ?? 'ok';

const levelChip = (level: ThresholdLevel) => LEVEL_CLASS[level].chip;

const LEVEL_WORDS: Record<ThresholdLevel, string> = {
  ok: 'Normal',
  warn: 'Perhatian',
  high: 'Tinggi',
  critical: 'Kritis'
};
const levelWord = (level: ThresholdLevel) => LEVEL_WORDS[level];

const bannerClass = computed(() => {
  if (worst.value === 'critical') return 'bg-red-950/35 border-red-800/60';
  if (worst.value === 'high') return 'bg-orange-950/30 border-orange-800/50';
  return 'bg-amber-950/25 border-amber-800/50';
});
const bannerText = computed(() => LEVEL_CLASS[worst.value].text);
const bannerIcon = computed(() => LEVEL_ICON[worst.value]);
const bannerTitle = computed(() => {
  const count = breached.value.length;
  if (worst.value === 'critical') return `${count} sumber daya kritis`;
  if (worst.value === 'high') return `${count} sumber daya tinggi`;
  return `${count} sumber daya perlu perhatian`;
});

const connectionBadge = computed(() => {
  if (isReconnectingSsh.value) {
    return {
      label: 'Menyambung ulang',
      dot: 'bg-amber-400 animate-pulse',
      className: 'bg-amber-950/45 text-amber-300 border-amber-700/50'
    };
  }
  if (pollingInterval.value === 0) {
    return {
      label: 'Dijeda',
      dot: 'bg-amber-400',
      className: 'bg-amber-950/40 text-amber-300 border-amber-700/45'
    };
  }
  if (sessionLost.value && !isLive.value) {
    return {
      label: 'Terputus',
      dot: 'bg-red-500',
      className: 'bg-red-950/45 text-red-300 border-red-700/55'
    };
  }
  if (errorMsg.value && !isLive.value) {
    return {
      label: 'Gagal',
      dot: 'bg-red-500',
      className: 'bg-red-950/45 text-red-300 border-red-700/55'
    };
  }
  if (isLive.value) {
    return {
      label: 'Live',
      dot: 'bg-emerald-400',
      className: 'bg-emerald-950/45 text-emerald-300 border-emerald-700/45'
    };
  }
  return {
    label: 'Menghubungkan',
    dot: 'bg-sky-400 animate-pulse',
    className: 'bg-sky-950/45 text-sky-300 border-sky-700/45'
  };
});

// ---------------------------------------------------------------
// Escalation history & desktop notifications
// ---------------------------------------------------------------
const alertLog = ref<{ at: string; text: string; level: ThresholdLevel }[]>([]);
const alertTracker = new AlertTracker();
let notificationsReady = false;

async function ensureNotifications() {
  if (notificationsReady) return true;
  try {
    const { isPermissionGranted, requestPermission } = await import('@tauri-apps/plugin-notification');
    let granted = await isPermissionGranted();
    if (!granted) granted = (await requestPermission()) === 'granted';
    notificationsReady = granted;
  } catch {
    notificationsReady = false;
  }
  return notificationsReady;
}

function formatClock(date: Date): string {
  return `${date.getHours().toString().padStart(2, '0')}:${date.getMinutes().toString().padStart(2, '0')}:${date.getSeconds().toString().padStart(2, '0')}`;
}

let webhookChannelsCache: WebhookChannelMeta[] = [];
let webhookChannelsCacheTs = 0;
const WEBHOOK_CACHE_TTL_MS = 15_000;

async function getCachedWebhookChannels(): Promise<WebhookChannelMeta[]> {
  const now = Date.now();
  if (now - webhookChannelsCacheTs < WEBHOOK_CACHE_TTL_MS) {
    return webhookChannelsCache;
  }
  const rawChannels = await tauriBridge.localStateLoad('alert_channels.json');
  webhookChannelsCache = rawChannels ? (JSON.parse(rawChannels) as WebhookChannelMeta[]) : [];
  webhookChannelsCacheTs = now;
  return webhookChannelsCache;
}

async function pushAlertEvents(events: AlertEvent[]) {
  if (!events.length) return;
  const at = formatClock(new Date());
  for (const e of events) {
    alertLog.value.unshift({
      at,
      text: `${e.title} — ${e.body}`,
      level: e.to
    });
  }
  if (alertLog.value.length > 30) alertLog.value.length = 30;

  if (await ensureNotifications()) {
    try {
      const { sendNotification } = await import('@tauri-apps/plugin-notification');
      for (const e of events) {
        sendNotification({ title: `${currentHostTitle.value} — ${e.title}`, body: e.body });
      }
    } catch {
      /* in-window log already records it */
    }
  }

  // Relay alerts to enabled desktop webhook channels (Plan 08A)
  try {
    const channels = await getCachedWebhookChannels();
    for (const ch of channels) {
      if (!ch.enabled) continue;
      for (const e of events) {
        if (!shouldDispatchLevel(e.to, ch.minLevel, e.kind, ch.sendRecovery)) continue;
        const payloadJson = formatWebhookPayload(ch.kind, {
          hostTitle: currentHostTitle.value,
          kind: e.kind,
          level: e.to,
          title: e.title,
          body: e.body,
          timestampIso: new Date().toISOString(),
        });
        tauriBridge
          .webhookSendAlert({
            channelId: ch.id,
            kind: ch.kind,
            telegramChatId: ch.telegramChatId || null,
            payloadJson,
          })
          .catch(() => {
            /* do not interrupt monitoring UI on webhook failure */
          });
      }
    }
  } catch {
    /* ignore missing channel config */
  }
}

// ---------------------------------------------------------------
// Derived stats & series
// ---------------------------------------------------------------
const cpuCores = computed(() => Math.max(1, metrics.value?.cpu_cores ?? 1));
const hasSwap = computed(() => (metrics.value?.swap_total_mb ?? 0) > 0);
const timestamps = computed(() => history.value.map((h) => h.time));

const avgCpu = computed(() => {
  if (!history.value.length) return 0;
  const sum = history.value.reduce((acc, cur) => acc + cur.cpu, 0);
  return Math.round((sum / history.value.length) * 10) / 10;
});

const maxCpu = computed(() =>
  history.value.length ? Math.max(...history.value.map((h) => h.cpu)) : 0
);

const maxRam = computed(() =>
  history.value.length ? Math.max(...history.value.map((h) => h.ram)) : 0
);

const hasIoWait = computed(() => history.value.some((h) => h.cpuIowait > 0));

const cpuSeries = computed<ChartSeriesInput[]>(() => {
  const list: ChartSeriesInput[] = [
    {
      key: 'cpu',
      label: 'CPU',
      color: '#38bdf8',
      fill: true,
      fillOpacity: 0.24,
      width: 2,
      values: history.value.map((h) => h.cpu),
      formatValue: (v) => `${v.toFixed(1)}%`
    }
  ];
  if (hasIoWait.value) {
    list.push({
      key: 'iowait',
      label: 'I/O wait',
      color: '#f59e0b',
      width: 1.5,
      dashed: true,
      values: history.value.map((h) => h.cpuIowait),
      formatValue: (v) => `${v.toFixed(1)}%`
    });
  }
  return list;
});

const cpuRefLines: ChartReferenceLine[] = [
  { value: THRESHOLD_RULES.cpu.warn, label: `Waspada ${THRESHOLD_RULES.cpu.warn}%`, color: '#f59e0b' },
  { value: THRESHOLD_RULES.cpu.critical, label: `Kritis ${THRESHOLD_RULES.cpu.critical}%`, color: '#ef4444' }
];

const ramSeries = computed<ChartSeriesInput[]>(() => {
  const list: ChartSeriesInput[] = [
    {
      key: 'ram',
      label: 'RAM',
      color: '#a78bfa',
      fill: true,
      fillOpacity: 0.24,
      width: 2,
      values: history.value.map((h) => h.ram),
      formatValue: (v, idx) => {
        const item = history.value[idx];
        return item && item.ramTotalMb > 0 ? `${v.toFixed(1)}% (${formatMb(item.ramUsedMb)})` : `${v.toFixed(1)}%`;
      }
    }
  ];
  if (hasSwap.value || history.value.some((h) => h.swap > 0)) {
    list.push({
      key: 'swap',
      label: 'Swap',
      color: '#f59e0b',
      width: 1.75,
      dashed: true,
      values: history.value.map((h) => h.swap),
      formatValue: (v, idx) => {
        const item = history.value[idx];
        return item && item.swapTotalMb > 0 ? `${v.toFixed(1)}% (${formatMb(item.swapUsedMb)})` : `${v.toFixed(1)}%`;
      }
    });
  }
  return list;
});

const ramRefLines: ChartReferenceLine[] = [
  { value: THRESHOLD_RULES.ram.warn, label: `Waspada ${THRESHOLD_RULES.ram.warn}%`, color: '#f59e0b' }
];

function parseLoadAvg(raw: string): [number, number, number] {
  const parts = (raw || '').split(',').map((p) => parseFloat(p.trim())).filter((n) => Number.isFinite(n));
  return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0];
}

const latestLoad = computed(() => parseLoadAvg(metrics.value?.load_avg ?? ''));

const maxLoad = computed(() =>
  history.value.length
    ? Math.max(...history.value.map((h) => Math.max(h.load1, h.load5, h.load15)))
    : 0
);

const loadAxisMax = computed(() => {
  const target = Math.max(cpuCores.value * 1.15, maxLoad.value * 1.2, 1);
  return niceCeiling(target, 1);
});

const loadYTicks = computed(() => {
  const max = loadAxisMax.value;
  return [0, max * 0.25, max * 0.5, max * 0.75, max];
});

const loadRefLines = computed<ChartReferenceLine[]>(() => [
  { value: cpuCores.value, label: `Kapasitas ${cpuCores.value} core`, color: '#38bdf8' }
]);

const loadSeries = computed<ChartSeriesInput[]>(() => [
  {
    key: 'l1',
    label: '1m',
    color: '#34d399',
    fill: true,
    fillOpacity: 0.16,
    width: 2,
    values: history.value.map((h) => h.load1),
    formatValue: (v) => v.toFixed(2)
  },
  {
    key: 'l5',
    label: '5m',
    color: '#38bdf8',
    width: 1.75,
    values: history.value.map((h) => h.load5),
    formatValue: (v) => v.toFixed(2)
  },
  {
    key: 'l15',
    label: '15m',
    color: '#818cf8',
    width: 1.5,
    dashed: true,
    values: history.value.map((h) => h.load15),
    formatValue: (v) => v.toFixed(2)
  }
]);

// Unified with THRESHOLD_RULES.load so the banner and chart note always agree.
const loadStatus = computed(() => {
  if (!metrics.value) {
    return {
      text: 'Menunggu data load average...',
      bg: 'bg-[#0b0f18] text-slate-400 border-[#1b2333]',
      icon: 'lucide:loader'
    };
  }
  const cores = cpuCores.value;
  const [l1, , l15] = latestLoad.value;
  const ratio = l1 / cores;
  const trend = l1 > l15 * 1.15 ? 'cenderung naik' : l1 < l15 * 0.85 ? 'cenderung turun' : 'stabil';

  if (ratio >= THRESHOLD_RULES.load.critical) {
    return {
      text: `Kritis — ${l1.toFixed(2)} antre di ${cores} core (${trend}). Antrean dalam, respons dapat melambat.`,
      bg: 'bg-red-950/35 text-red-200 border-red-800/55',
      icon: 'lucide:octagon-alert'
    };
  }
  if (ratio >= THRESHOLD_RULES.load.high) {
    return {
      text: `Tinggi — ${l1.toFixed(2)} pada ${cores} core (${trend}). Seluruh kapasitas core sedang penuh.`,
      bg: 'bg-orange-950/30 text-orange-200 border-orange-800/50',
      icon: 'lucide:triangle-alert'
    };
  }
  if (ratio >= THRESHOLD_RULES.load.warn) {
    return {
      text: `Perlu perhatian — ${l1.toFixed(2)} pada ${cores} core (${trend}). Mendekati batas kapasitas.`,
      bg: 'bg-amber-950/25 text-amber-200 border-amber-800/45',
      icon: 'lucide:triangle-alert'
    };
  }
  return {
    text: `Normal — ${l1.toFixed(2)} pada ${cores} core (${trend}). Kapasitas core masih lega.`,
    bg: 'bg-emerald-950/25 text-emerald-200 border-emerald-800/40',
    icon: 'lucide:circle-check'
  };
});

// Network throughput
const netHasSamples = computed(() =>
  history.value.some((h) => h.netRxBps !== null || h.netTxBps !== null)
);

const maxNetRx = computed(() =>
  history.value.reduce((m, h) => (h.netRxBps !== null && h.netRxBps > m ? h.netRxBps : m), 0)
);

const maxNetTx = computed(() =>
  history.value.reduce((m, h) => (h.netTxBps !== null && h.netTxBps > m ? h.netTxBps : m), 0)
);

const netAxisMax = computed(() => {
  const peak = Math.max(maxNetRx.value, maxNetTx.value, 1024);
  const padded = peak * 1.15;
  let unit = 1024;
  while (padded / unit >= 1024) unit *= 1024;
  return niceCeiling(padded / unit, 1) * unit;
});

const netYTicks = computed(() => {
  const max = netAxisMax.value;
  return [0, max * 0.25, max * 0.5, max * 0.75, max];
});

const netSeries = computed<ChartSeriesInput[]>(() => [
  {
    key: 'rx',
    label: 'RX Masuk',
    color: '#22d3ee',
    fill: true,
    fillOpacity: 0.2,
    width: 2,
    values: history.value.map((h) => h.netRxBps),
    formatValue: (v) => formatBytesPerSec(v)
  },
  {
    key: 'tx',
    label: 'TX Keluar',
    color: '#fb7185',
    fill: true,
    fillOpacity: 0.12,
    width: 1.75,
    values: history.value.map((h) => h.netTxBps),
    formatValue: (v) => formatBytesPerSec(v)
  }
]);

// Processes
const sortedProcesses = computed(() => {
  const list = [...(metrics.value?.top_processes ?? [])];
  const key = processSortBy.value;
  return list.sort((a, b) => b[key] - a[key]);
});

const filteredProcesses = computed(() => {
  const q = processFilter.value.trim().toLowerCase();
  if (!q) return sortedProcesses.value;
  return sortedProcesses.value.filter(
    (p) =>
      p.pid.toLowerCase().includes(q) ||
      p.user.toLowerCase().includes(q) ||
      p.command.toLowerCase().includes(q)
  );
});

async function copyPid(pid: string) {
  try {
    await navigator.clipboard.writeText(pid);
    copiedPid.value = pid;
    if (copiedPidTimer) clearTimeout(copiedPidTimer);
    copiedPidTimer = setTimeout(() => {
      copiedPid.value = null;
      copiedPidTimer = null;
    }, 1500);
  } catch {
    /* ignore clipboard permission errors */
  }
}

// ---------------------------------------------------------------
// Non-overlapping polling loop
// ---------------------------------------------------------------
function clearTimer() {
  if (timer) {
    clearTimeout(timer);
    timer = null;
  }
}

function clearReconnectWaitTimer() {
  if (reconnectWaitTimer) {
    clearTimeout(reconnectWaitTimer);
    reconnectWaitTimer = null;
  }
}

function scheduleNextPoll(seq: number) {
  clearTimer();
  if (isUnmounted || seq !== pollSeq) return;
  if (pollingInterval.value <= 0 || activeTab.value !== 'metrics') return;
  const delay = computeRetryDelayMs(pollingInterval.value, consecutiveFailures.value);
  timer = setTimeout(() => {
    void pollOnce(seq);
  }, delay);
}

async function pollOnce(seq: number) {
  const sid = currentSessionId.value;
  if (!sid || isUnmounted || seq !== pollSeq) return;
  if (inFlight.value) {
    pendingImmediateRetry = true;
    return;
  }

  inFlight.value = true;
  pendingImmediateRetry = false;
  const startedAt = performance.now();
  try {
    const data = await tauriBridge.sshGetServerMetricsFull(sid);
    if (isUnmounted || seq !== pollSeq || sid !== currentSessionId.value) return;

    lastLatencyMs.value = Math.round(performance.now() - startedAt);
    metrics.value = data;
    isLive.value = true;
    sessionLost.value = false;
    isReconnectingSsh.value = false;
    clearReconnectWaitTimer();
    consecutiveFailures.value = 0;
    errorMsg.value = null;

    const timeStr = formatClock(new Date());
    lastUpdatedAt.value = timeStr;

    const [load1, load5, load15] = parseLoadAvg(data.load_avg);
    history.value.push({
      time: timeStr,
      cpu: data.cpu_usage,
      cpuIowait: data.cpu_iowait ?? 0,
      ram: data.ram_percent,
      ramUsedMb: data.ram_used_mb,
      ramTotalMb: data.ram_total_mb,
      swap: data.swap_percent,
      swapUsedMb: data.swap_used_mb,
      swapTotalMb: data.swap_total_mb,
      load1,
      load5,
      load15,
      netRxBps: data.net_ready ? (data.net_rx_bps ?? 0) : null,
      netTxBps: data.net_ready ? (data.net_tx_bps ?? 0) : null
    });

    trimHistory();
    void pushAlertEvents(alertTracker.update(thresholds.value));
  } catch (err: any) {
    if (isUnmounted || seq !== pollSeq || sid !== currentSessionId.value) return;
    isLive.value = false;
    consecutiveFailures.value += 1;
    if (isSessionDisconnectedError(err)) {
      sessionLost.value = true;
    }
    if (!isReconnectingSsh.value) {
      errorMsg.value = describeMonitoringError(err);
    }
  } finally {
    inFlight.value = false;
    if (!isUnmounted && seq === pollSeq) {
      if (pendingImmediateRetry) {
        pendingImmediateRetry = false;
        void pollOnce(seq);
      } else {
        scheduleNextPoll(seq);
      }
    }
  }
}

function trimHistory() {
  if (history.value.length <= maxPoints.value) return;
  const overflow = history.value.length - maxPoints.value;
  history.value.splice(0, overflow);
}

function restartPolling() {
  clearTimer();
  pollSeq += 1;
  if (pollingInterval.value > 0 && activeTab.value === 'metrics') {
    if (!inFlight.value) {
      void pollOnce(pollSeq);
    } else {
      pendingImmediateRetry = true;
    }
  }
}

function setRefreshRate(rate: number) {
  pollingInterval.value = rate;
  clearTimer();
  if (rate <= 0 || activeTab.value !== 'metrics') return;
  if (!inFlight.value) {
    void pollOnce(pollSeq);
  }
}

function setMaxPoints(size: number) {
  maxPoints.value = size;
  trimHistory();
}

function manualRefresh() {
  clearTimer();
  consecutiveFailures.value = 0;
  if (inFlight.value) {
    pendingImmediateRetry = true;
    return;
  }
  pollSeq += 1;
  void pollOnce(pollSeq);
}

async function handleRetry() {
  if (isReconnectingSsh.value || isUnmounted) return;
  clearTimer();
  consecutiveFailures.value = 0;

  // Fast path: check if the backend SSH session is still alive before asking main window to reconnect
  let sessionActive = false;
  try {
    sessionActive = await tauriBridge.sshIsSessionActive(currentSessionId.value);
  } catch {
    sessionActive = false;
  }
  if (isUnmounted) return;

  if (sessionActive && !sessionLost.value) {
    manualRefresh();
    return;
  }

  // Request the main window to reconnect the SSH tab (or rebind to a reopened tab for the same host)
  isReconnectingSsh.value = true;
  errorMsg.value = 'Mencoba menyambungkan ulang koneksi SSH...';
  clearReconnectWaitTimer();
  reconnectWaitTimer = setTimeout(() => {
    if (!isUnmounted && isReconnectingSsh.value) {
      isReconnectingSsh.value = false;
      errorMsg.value = 'Belum berhasil tersambung ulang ke SSH. Pastikan tab SSH aktif dan klik Coba Lagi.';
      scheduleNextPoll(pollSeq);
    }
  }, 20_000);

  try {
    await tauriBridge.emitMonitoringReconnectRequest({
      sessionId: currentSessionId.value,
      configId: props.configId,
      hostTitle: currentHostTitle.value,
      windowLabel: effectiveWindowLabel.value,
      force: !sessionActive || sessionLost.value,
    });
  } catch {
    clearReconnectWaitTimer();
    isReconnectingSsh.value = false;
    manualRefresh();
  }
}

function resetHistory() {
  history.value = [];
}

function cleanupSessionListeners() {
  if (unlistenSessionConnected) {
    unlistenSessionConnected();
    unlistenSessionConnected = null;
  }
  if (unlistenSessionClosed) {
    unlistenSessionClosed();
    unlistenSessionClosed = null;
  }
}

async function bindSessionListeners(sessionId: string) {
  cleanupSessionListeners();
  if (!sessionId || isUnmounted) return;
  try {
    const uConn = await tauriBridge.onSshConnected(sessionId, () => {
      if (isUnmounted || currentSessionId.value !== sessionId) return;
      clearReconnectWaitTimer();
      isReconnectingSsh.value = false;
      sessionLost.value = false;
      consecutiveFailures.value = 0;
      errorMsg.value = null;
      manualRefresh();
    });
    const uClose = await tauriBridge.onSshClosed(sessionId, () => {
      if (isUnmounted || currentSessionId.value !== sessionId) return;
      isLive.value = false;
      sessionLost.value = true;
      if (!isReconnectingSsh.value) {
        errorMsg.value = 'Koneksi SSH terputus. Menunggu sambung ulang otomatis atau klik Coba Lagi.';
      }
    });
    if (isUnmounted || currentSessionId.value !== sessionId) {
      uConn();
      uClose();
      return;
    }
    unlistenSessionConnected = uConn;
    unlistenSessionClosed = uClose;
  } catch {
    /* ignore listener setup failures in non-Tauri test context */
  }
}

async function bindReconnectResultListener() {
  if (unlistenReconnectResult) {
    unlistenReconnectResult();
    unlistenReconnectResult = null;
  }
  try {
    const uRes = await tauriBridge.onMonitoringReconnectResult(effectiveWindowLabel.value, (payload) => {
      if (isUnmounted || !payload) return;
      if (payload.status === 'already_connected') {
        clearReconnectWaitTimer();
        isReconnectingSsh.value = false;
        sessionLost.value = false;
        manualRefresh();
      } else if (payload.status === 'rebound' && payload.sessionId) {
        const nextId = payload.sessionId;
        if (payload.title) currentHostTitle.value = payload.title;
        if (nextId !== currentSessionId.value) {
          currentSessionId.value = nextId;
        } else {
          clearReconnectWaitTimer();
          isReconnectingSsh.value = false;
          manualRefresh();
        }
      } else if (payload.status === 'tab_not_found') {
        clearReconnectWaitTimer();
        isReconnectingSsh.value = false;
        sessionLost.value = true;
        errorMsg.value = 'Tab SSH asal sudah ditutup. Buka kembali koneksi SSH lalu buka Monitoring Server.';
      }
      // status === 'reconnecting': keep waiting for ssh-connected event (guarded by 20s timeout)
    });
    if (isUnmounted) {
      uRes();
      return;
    }
    unlistenReconnectResult = uRes;
  } catch {
    /* ignore */
  }
}

// ---------------------------------------------------------------
// AI Diagnosis
// ---------------------------------------------------------------
async function diagnoseWithAI() {
  if (!metrics.value || aiThinking.value) return;

  aiPanelOpen.value = true;
  aiThinking.value = true;
  aiError.value = null;
  aiAnswer.value = '';

  const m = metrics.value;
  const [l1, l5, l15] = latestLoad.value;
  const all = sortedProcesses.value;

  const prompt = [
    `Analisis status kesehatan server "${currentHostTitle.value}".`,
    '',
    `- CPU: ${m.cpu_usage}% (rata-rata ${avgCpu.value}%, puncak ${maxCpu.value}%, I/O wait ${m.cpu_iowait ?? 0}%)`,
    `- RAM: ${m.ram_used_mb}MB / ${m.ram_total_mb}MB (${m.ram_percent}%)`,
    `- Swap: ${m.swap_used_mb}MB / ${m.swap_total_mb}MB (${m.swap_percent}%)`,
    `- Disk ( / ): ${m.disk_used} / ${m.disk_total} (${m.disk_percent}%${m.disk_avail ? `, sisa ${m.disk_avail}` : ''})`,
    `- Uptime: ${m.uptime}`,
    `- Load Average: ${l1} / ${l5} / ${l15} pada ${cpuCores.value} core`,
    `- Status load: ${loadStatus.value.text}`,
    `- Jaringan terakhir: ${m.net_ready ? `RX ${formatBytesPerSec(m.net_rx_bps ?? 0)}, TX ${formatBytesPerSec(m.net_tx_bps ?? 0)}` : 'belum tersedia'}`,
    `- Ambang dilampaui: ${breached.value.map((t) => t.label).join(', ') || 'tidak ada'}`,
    '',
    `Proses teratas diurutkan ${processSortBy.value === 'cpu' ? 'CPU' : 'MEM'} (${all.length} proses):`,
    '```',
    all.map((p) => `PID ${p.pid} (${p.user}): CPU ${p.cpu}%, MEM ${p.mem}% -> ${p.command}`).join('\n'),
    '```',
    '',
    'Nilaikan kesehatan server ini dan bila ada masalah, jelaskan penyebab serta langkah perbaikannya.'
  ].join('\n');

  try {
    aiAnswer.value = await aiAgentStore.runEphemeralAnalysis(prompt, currentSessionId.value);
  } catch (err: any) {
    aiError.value = describeAiFailure(err);
  } finally {
    aiThinking.value = false;
  }
}

watch(activeTab, () => {
  restartPolling();
});

watch(
  () => props.sessionId,
  (nextId) => {
    currentSessionId.value = nextId;
  }
);

watch(
  () => props.hostTitle,
  (nextTitle) => {
    currentHostTitle.value = nextTitle;
  }
);

watch(currentSessionId, async (newSid, oldSid) => {
  if (newSid === oldSid) return;
  const wasRebind = isReconnectingSsh.value;
  clearReconnectWaitTimer();
  isReconnectingSsh.value = false;
  sessionLost.value = false;
  consecutiveFailures.value = 0;
  errorMsg.value = null;
  isLive.value = false;
  if (!wasRebind) {
    metrics.value = null;
    history.value = [];
    alertLog.value = [];
    alertTracker.reset();
    lastLatencyMs.value = null;
    lastUpdatedAt.value = '';
  }
  await bindSessionListeners(newSid);
  restartPolling();
});

function cleanupMonitoring() {
  isUnmounted = true;
  pollSeq += 1;
  pendingImmediateRetry = false;
  clearTimer();
  clearReconnectWaitTimer();
  cleanupSessionListeners();
  if (unlistenReconnectResult) {
    unlistenReconnectResult();
    unlistenReconnectResult = null;
  }
  if (copiedPidTimer) {
    clearTimeout(copiedPidTimer);
    copiedPidTimer = null;
  }
}

onMounted(() => {
  isUnmounted = false;
  void bindReconnectResultListener();
  void bindSessionListeners(currentSessionId.value);
  restartPolling();
  window.addEventListener('beforeunload', cleanupMonitoring);
  window.addEventListener('pagehide', cleanupMonitoring);
});

onUnmounted(() => {
  window.removeEventListener('beforeunload', cleanupMonitoring);
  window.removeEventListener('pagehide', cleanupMonitoring);
  cleanupMonitoring();
});
</script>
