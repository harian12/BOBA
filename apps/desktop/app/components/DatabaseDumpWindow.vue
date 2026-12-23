<template>
  <div class="h-screen w-screen bg-[#07090e] text-slate-100 font-sans flex flex-col select-none overflow-hidden box-border">
    <!-- Custom Frameless Window Titlebar -->
    <header
      data-tauri-drag-region="deep"
      class="h-9 bg-boba-950 border-b border-boba-800 flex items-center justify-between pl-3 pr-0 shrink-0 select-none cursor-default"
    >
      <div class="flex items-center space-x-2.5 truncate">
        <div class="w-5 h-5 rounded bg-sky-500/15 border border-sky-500/30 flex items-center justify-center text-sky-400 shrink-0 pointer-events-none">
          <Icon icon="lucide:database-backup" class="w-3.5 h-3.5" />
        </div>
        <span class="text-xs font-bold text-slate-100 pointer-events-none">
          BOBA Database Dump Manager
        </span>
        <span v-if="dbConfig" class="text-slate-600 pointer-events-none">|</span>
        <span
          v-if="dbConfig"
          class="px-1.5 py-0.2 rounded bg-sky-950 border border-sky-700/60 text-sky-300 text-[10px] font-mono uppercase font-bold pointer-events-none"
        >
          {{ dbConfig.engine }}
        </span>
        <span v-if="dbConfig" class="text-xs font-mono text-slate-300 truncate pointer-events-none">
          {{ dbConfig.name }} — <strong class="text-sky-300">{{ currentDbName }}</strong>
        </span>
      </div>

      <div data-tauri-drag-region="false" class="flex items-center h-full">
        <WindowControls />
      </div>
    </header>

    <!-- Loading / Missing Context Fallback -->
    <div v-if="loadingContext" class="flex-1 flex items-center justify-center text-slate-400 text-xs space-x-2">
      <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin text-sky-400" />
      <span>Memuat konfigurasi database...</span>
    </div>

    <!-- Main Two-Column Workspace -->
    <div v-else class="flex-1 min-h-0 grid grid-cols-12 gap-3 p-3 overflow-hidden">
      <!-- LEFT PANEL: Konfigurasi & Pemilihan Tabel (7 cols) -->
      <div class="col-span-7 min-h-0 bg-boba-900/90 border border-boba-800 rounded-xl p-4 flex flex-col space-y-3 overflow-hidden">
        <!-- Top Target DB Bar + Refresh Schema -->
        <div class="p-2.5 bg-boba-950/80 border border-boba-800 rounded-lg flex items-center justify-between text-xs shrink-0">
          <div class="flex items-center space-x-2 truncate">
            <Icon icon="lucide:database" class="w-4 h-4 text-sky-400 shrink-0" />
            <div class="truncate">
              <span class="font-mono font-bold text-slate-100">{{ currentDbName }}</span>
              <span class="text-slate-400 ml-2 text-[11px]">
                ({{ tables.length }} tabel • ~{{ formatNumber(selectedEstimatedRows) }} baris terpilih)
              </span>
            </div>
          </div>
          <button
            v-if="dbConfig"
            type="button"
            :disabled="refreshingSchema"
            @click="reloadTablesFromDb"
            class="px-2.5 py-1 rounded bg-boba-800 hover:bg-boba-700 text-slate-300 hover:text-white text-[11px] flex items-center space-x-1.5 transition shrink-0 disabled:opacity-50"
            title="Muat ulang daftar tabel dari database"
          >
            <Icon icon="lucide:refresh-cw" :class="['w-3 h-3 text-sky-400', refreshingSchema ? 'animate-spin' : '']" />
            <span>Refresh</span>
          </button>
        </div>

        <!-- Scrollable Settings + Table List -->
        <div class="flex-1 min-h-0 flex flex-col space-y-3 overflow-y-auto pr-1 text-xs">
          <!-- Mode Output -->
          <div class="space-y-1.5 shrink-0">
            <label class="block text-[11px] font-semibold text-slate-300">Mode Pembagian File:</label>
            <div class="grid grid-cols-2 gap-2 p-1 bg-boba-950 border border-boba-800 rounded-lg">
              <button
                type="button"
                @click="fileSplitMode = 'per_table'"
                :class="[
                  'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                  fileSplitMode === 'per_table'
                    ? 'bg-sky-600 text-white font-semibold shadow'
                    : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
                ]"
              >
                <Icon icon="lucide:zap" class="w-3.5 h-3.5" />
                <span>1 File Per Tabel (Turbo Paralel)</span>
              </button>
              <button
                type="button"
                @click="fileSplitMode = 'single'"
                :class="[
                  'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                  fileSplitMode === 'single'
                    ? 'bg-sky-600 text-white font-semibold shadow'
                    : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
                ]"
              >
                <Icon icon="lucide:file-text" class="w-3.5 h-3.5" />
                <span>1 File SQL Gabungan</span>
              </button>
            </div>
            <div class="text-[10px] text-slate-400 px-1">
              <span v-if="fileSplitMode === 'per_table'" class="text-sky-300 font-medium">
                Tiap tabel ditulis paralel ke <code class="text-sky-200 font-mono">&lt;db&gt;_&lt;tabel&gt;.sql</code><template v-if="compressGzip"> lalu dikemas jadi 1 arsip <code class="text-emerald-300 font-mono">&lt;db&gt;_dump.tar.gz</code></template>.
              </span>
              <span v-else>
                Semua tabel terpilih di-stream ke 1 file <code class="text-slate-300 font-mono">.{{ compressGzip ? 'sql.gz' : 'sql' }}</code>.
              </span>
            </div>
          </div>

          <!-- Lokasi Output + Deteksi Checkpoint Otomatis -->
          <div class="space-y-1.5 shrink-0">
            <div class="flex items-center justify-between">
              <label class="block text-[11px] font-semibold text-slate-300">
                {{ fileSplitMode === 'per_table' ? 'Folder Tujuan Penyimpanan:' : 'File Tujuan Penyimpanan:' }}
              </label>
              <button
                v-if="fileSplitMode === 'per_table'"
                type="button"
                @click="generateFreshFolder"
                class="text-[10px] text-slate-400 hover:text-sky-300 transition"
                title="Buat nama folder baru dengan timestamp sekarang"
              >
                + Folder Timestamp Baru
              </button>
            </div>
            <div class="flex items-center space-x-2">
              <input
                v-model="targetOutputPath"
                type="text"
                :placeholder="fileSplitMode === 'per_table' ? 'Pilih folder output (atau folder lama untuk resume)...' : 'Pilih lokasi file .sql / .sql.gz...'"
                class="flex-1 bg-boba-950 border border-boba-800 focus:border-sky-500 rounded-lg px-3 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none transition font-mono"
              />
              <button
                type="button"
                @click="browseOutputTarget"
                class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 hover:text-sky-300 rounded-lg text-xs font-medium transition flex items-center space-x-1.5 border border-boba-700/70 shrink-0"
              >
                <Icon icon="lucide:folder-open" class="w-3.5 h-3.5 text-sky-400" />
                <span>Pilih...</span>
              </button>
            </div>

            <!-- Banner Deteksi Checkpoint pada Path yang Dipilih -->
            <div
              v-if="detectedCheckpoint?.exists"
              class="p-2.5 bg-amber-950/50 border border-amber-500/40 rounded-lg flex items-center justify-between gap-2 text-[11px]"
            >
              <div class="space-y-0.5 min-w-0">
                <div class="font-semibold text-amber-200 flex items-center space-x-1.5">
                  <Icon icon="lucide:history" class="w-3.5 h-3.5 text-amber-400 shrink-0" />
                  <span>Checkpoint Ditemukan — Siap Melanjutkan Tanpa Ulang dari 0!</span>
                </div>
                <div class="text-[10px] text-amber-300/90 font-mono truncate">
                  {{ detectedCheckpoint.completedTables }}/{{ detectedCheckpoint.totalTables }} tabel selesai •
                  {{ formatNumber(detectedCheckpoint.savedRows) }} baris ({{ formatBytes(detectedCheckpoint.savedBytes) }}) tersimpan
                </div>
              </div>
              <label class="flex items-center space-x-1.5 text-[11px] text-amber-200 shrink-0 cursor-pointer bg-amber-900/40 px-2 py-1 rounded border border-amber-500/30">
                <input
                  v-model="resumeExistingCheckpoint"
                  type="checkbox"
                  class="rounded border-amber-600 bg-boba-900 text-amber-500 focus:ring-0"
                />
                <span>Resume</span>
              </label>
            </div>
          </div>

          <!-- Konten & Opsi Akselerasi / Ketahanan Koneksi -->
          <div class="grid grid-cols-3 gap-2 p-1 bg-boba-950 border border-boba-800 rounded-lg shrink-0">
            <button
              type="button"
              @click="dumpScope = 'both'"
              :class="[
                'py-1 px-2 rounded text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                dumpScope === 'both' ? 'bg-sky-600 text-white font-semibold' : 'text-slate-400 hover:text-slate-200'
              ]"
            >
              <Icon icon="lucide:layers" class="w-3.5 h-3.5" />
              <span>Struktur &amp; Data</span>
            </button>
            <button
              type="button"
              @click="dumpScope = 'structure'"
              :class="[
                'py-1 px-2 rounded text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                dumpScope === 'structure' ? 'bg-sky-600 text-white font-semibold' : 'text-slate-400 hover:text-slate-200'
              ]"
            >
              <Icon icon="lucide:table" class="w-3.5 h-3.5" />
              <span>Hanya Struktur</span>
            </button>
            <button
              type="button"
              @click="dumpScope = 'data'"
              :class="[
                'py-1 px-2 rounded text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
                dumpScope === 'data' ? 'bg-sky-600 text-white font-semibold' : 'text-slate-400 hover:text-slate-200'
              ]"
            >
              <Icon icon="lucide:database" class="w-3.5 h-3.5" />
              <span>Hanya Data</span>
            </button>
          </div>

          <div class="grid grid-cols-2 gap-2 text-[11px] text-slate-300 shrink-0">
            <label class="flex items-center space-x-2 bg-boba-950/60 p-2 rounded-lg border border-boba-800/80 cursor-pointer hover:bg-boba-950 transition">
              <input
                v-model="dropTableIfExists"
                type="checkbox"
                class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0"
              />
              <span>Sertakan <code class="text-sky-300">DROP TABLE</code></span>
            </label>
            <label class="flex items-center space-x-2 bg-boba-950/60 p-2 rounded-lg border border-boba-800/80 cursor-pointer hover:bg-boba-950 transition">
              <input
                v-model="disableFkChecks"
                type="checkbox"
                class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0"
              />
              <span>Matikan Foreign Key Checks</span>
            </label>
            <label class="flex items-center space-x-2 bg-boba-950/60 p-2 rounded-lg border border-boba-800/80 cursor-pointer hover:bg-boba-950 transition">
              <input
                v-model="compressGzip"
                type="checkbox"
                class="rounded border-boba-700 bg-boba-900 text-emerald-500 focus:ring-0"
              />
              <span>Kompresi Gzip (<code class="text-emerald-300">{{ fileSplitMode === 'per_table' ? '.tar.gz' : '.sql.gz' }}</code>)</span>
            </label>
            <div class="flex items-center justify-between bg-boba-950/60 px-2.5 py-1.5 rounded-lg border border-boba-800/80">
              <span class="text-slate-300 flex items-center space-x-1.5">
                <Icon icon="lucide:cpu" class="w-3.5 h-3.5 text-sky-400" />
                <span>Workers:</span>
              </span>
              <select
                v-model.number="concurrency"
                :disabled="isSqlite"
                class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] font-mono text-sky-300 focus:outline-none disabled:opacity-50"
              >
                <option :value="1">1x</option>
                <option :value="2">2x</option>
                <option :value="4">4x (Cepat)</option>
                <option :value="6">6x (Turbo)</option>
                <option :value="8">8x (Maks)</option>
                <option :value="12">12x (Ekstrem)</option>
              </select>
            </div>
            <div class="flex items-center justify-between bg-boba-950/60 px-2.5 py-1.5 rounded-lg border border-boba-800/80">
              <span class="text-slate-300 flex items-center space-x-1.5" title="Jumlah baris per satu perintah INSERT INTO ... VALUES">
                <Icon icon="lucide:list-plus" class="w-3.5 h-3.5 text-emerald-400" />
                <span>Batch Rows:</span>
              </span>
              <select
                v-model.number="batchRows"
                class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] font-mono text-emerald-300 focus:outline-none"
              >
                <option :value="1000">1.000</option>
                <option :value="2000">2.000 (Default)</option>
                <option :value="5000">5.000 (Cepat)</option>
                <option :value="10000">10.000 (Turbo)</option>
              </select>
            </div>
            <div class="flex items-center justify-between bg-boba-950/60 px-2.5 py-1.5 rounded-lg border border-boba-800/80">
              <span class="text-slate-300 flex items-center space-x-1.5" title="Batas ukuran per perintah INSERT (pastikan di bawah max_allowed_packet server tujuan)">
                <Icon icon="lucide:file-code" class="w-3.5 h-3.5 text-amber-400" />
                <span>Max INSERT:</span>
              </span>
              <select
                v-model.number="maxStatementMb"
                class="bg-boba-900 border border-boba-700 rounded px-2 py-0.5 text-[11px] font-mono text-amber-300 focus:outline-none"
              >
                <option :value="1">1 MB (Aman)</option>
                <option :value="2">2 MB (Default)</option>
                <option :value="4">4 MB (Cepat)</option>
                <option :value="8">8 MB (Turbo)</option>
              </select>
            </div>
          </div>

          <!-- Daftar Tabel (Flex-1) -->
          <div class="flex-1 min-h-[160px] flex flex-col space-y-1.5">
            <div class="flex items-center justify-between shrink-0">
              <div class="flex items-center space-x-2">
                <label class="text-[11px] font-semibold text-slate-300">Daftar Tabel:</label>
                <button
                  type="button"
                  @click="sortByLargest = !sortByLargest"
                  class="px-2 py-0.5 rounded bg-boba-950 border border-boba-800 hover:border-boba-700 text-[10px] text-slate-300 flex items-center space-x-1 transition"
                >
                  <Icon :icon="sortByLargest ? 'lucide:arrow-down-wide-narrow' : 'lucide:arrow-down-a-z'" class="w-3 h-3 text-sky-400" />
                  <span>{{ sortByLargest ? 'Terbesar Dulu' : 'Urut Nama' }}</span>
                </button>
              </div>
              <div class="flex items-center space-x-2 text-[11px]">
                <button type="button" @click="selectAllFilteredTables" class="text-sky-400 hover:text-sky-300 font-medium">
                  Pilih Semua
                </button>
                <span class="text-slate-600">•</span>
                <button type="button" @click="selectedTableNames = []" class="text-slate-400 hover:text-slate-200">
                  Batal Pilih
                </button>
                <span class="px-2 py-0.5 bg-boba-800 rounded font-mono text-[10px] text-sky-300 font-bold">
                  {{ selectedTableNames.length }}/{{ tables.length }}
                </span>
              </div>
            </div>

            <div class="relative shrink-0">
              <Icon icon="lucide:search" class="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-2 pointer-events-none" />
              <input
                v-model="tableFilter"
                type="text"
                placeholder="Filter nama tabel..."
                class="w-full bg-boba-950 border border-boba-800 focus:border-sky-500 rounded-lg pl-8 pr-3 py-1 text-xs text-slate-200 placeholder-slate-500 focus:outline-none font-mono"
              />
            </div>

            <div class="flex-1 min-h-0 overflow-y-auto bg-boba-950 border border-boba-800 rounded-lg divide-y divide-boba-850 p-1 font-mono text-xs">
              <label
                v-for="tbl in filteredTables"
                :key="tbl.name"
                class="flex items-center justify-between px-2.5 py-1.5 hover:bg-boba-900 rounded cursor-pointer transition group"
              >
                <div class="flex items-center space-x-2.5 truncate">
                  <input
                    type="checkbox"
                    :value="tbl.name"
                    v-model="selectedTableNames"
                    class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0"
                  />
                  <Icon
                    :icon="tbl.table_type === 'VIEW' ? 'lucide:eye' : 'lucide:table'"
                    class="w-3.5 h-3.5 text-slate-400 group-hover:text-sky-400 shrink-0"
                  />
                  <span class="truncate text-slate-200 group-hover:text-white font-medium">{{ tbl.name }}</span>
                </div>
                <span
                  class="text-[10px] font-sans shrink-0 ml-2"
                  :class="(tbl.row_count || 0) >= 100000 ? 'text-amber-300 font-semibold' : 'text-slate-500'"
                >
                  {{ tbl.row_count !== undefined && tbl.row_count !== null ? `~${formatNumber(tbl.row_count)} baris` : `${tbl.columns?.length || 0} kolom` }}
                </span>
              </label>
              <div v-if="filteredTables.length === 0" class="text-center py-6 text-slate-500 text-xs font-sans">
                Tidak ada tabel yang cocok.
              </div>
            </div>
          </div>
        </div>

        <!-- Bottom Launch Bar -->
        <div class="pt-2 border-t border-boba-800 flex items-center justify-between shrink-0">
          <label class="flex items-center space-x-1.5 text-[11px] text-slate-400 cursor-pointer hover:text-slate-200">
            <input
              v-model="revealWhenDone"
              type="checkbox"
              class="rounded border-boba-700 bg-boba-900 text-sky-500 focus:ring-0"
            />
            <span>Buka Explorer saat selesai</span>
          </label>

          <button
            type="button"
            :disabled="!dbConfig || selectedTableNames.length === 0"
            @click="startNewOrResumeDump"
            class="px-4 py-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-lg text-xs font-semibold transition flex items-center space-x-2 shadow-lg hover:shadow-emerald-600/25 disabled:opacity-40"
          >
            <Icon :icon="detectedCheckpoint?.exists && resumeExistingCheckpoint ? 'lucide:play' : 'lucide:zap'" class="w-3.5 h-3.5" />
            <span>
              {{
                detectedCheckpoint?.exists && resumeExistingCheckpoint
                  ? `Lanjutkan dari Checkpoint (${detectedCheckpoint.completedTables}/${detectedCheckpoint.totalTables} Tabel)`
                  : `Mulai Streaming Dump (${selectedTableNames.length} Tabel)`
              }}
            </span>
          </button>
        </div>
      </div>

      <!-- RIGHT PANEL: Monitor Antrean, Auto-Reconnect & Checkpoint Resume (5 cols) -->
      <div class="col-span-5 min-h-0 bg-boba-900/90 border border-boba-800 rounded-xl p-4 flex flex-col space-y-3 overflow-hidden">
        <div class="flex items-center justify-between border-b border-boba-800 pb-2.5 shrink-0">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:activity" class="w-4 h-4 text-sky-400" />
            <h4 class="text-xs font-bold text-slate-100">Proses &amp; Checkpoint Dump</h4>
            <span
              v-if="dumpStore.runningJobs.length > 0"
              class="px-1.5 py-0.5 rounded bg-sky-500/20 border border-sky-500/30 text-sky-300 text-[10px] font-mono font-bold"
            >
              {{ dumpStore.runningJobs.length }} berjalan
            </span>
          </div>

          <div class="flex items-center space-x-2">
            <button
              type="button"
              @click="logViewerStore.open({ initialFilter: hasProblemJob ? 'error' : 'dump', title: hasProblemJob ? 'Log Error Database Dump' : 'Log Aktivitas Database Dump' })"
              :class="[
                'px-2 py-0.5 rounded text-[11px] flex items-center space-x-1 transition border',
                hasProblemJob
                  ? 'bg-rose-950/70 border-rose-500/40 text-rose-300 hover:bg-rose-900'
                  : 'bg-boba-950 border-boba-800 text-slate-300 hover:text-sky-300 hover:bg-boba-800'
              ]"
              title="Lihat log error & diagnostik dump langsung di BOBA"
            >
              <Icon icon="lucide:scroll-text" class="w-3 h-3" />
              <span>Lihat Log</span>
            </button>
            <button
              v-if="dumpStore.finishedJobs.length > 0"
              type="button"
              @click="dumpStore.clearFinishedJobs()"
              class="text-[11px] text-slate-400 hover:text-slate-200 transition"
            >
              Bersihkan Selesai
            </button>
          </div>
        </div>

        <!-- Penjelasan Auto-Resume -->
        <div class="px-3 py-2 bg-boba-950/80 border border-boba-800 rounded-lg text-[11px] text-slate-400 leading-relaxed shrink-0">
          <div class="flex items-center space-x-1.5 text-sky-300 font-semibold mb-0.5">
            <Icon icon="lucide:shield-check" class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
            <span>Proteksi Putus Koneksi Aktif (Auto-Reconnect &amp; Checkpoint)</span>
          </div>
          Jika jaringan/SSH terputus, BOBA otomatis menyambung ulang hingga <strong>5x</strong> dan melanjutkan tepat dari Primary Key / baris terakhir tanpa mengulang dari 0.
        </div>

        <!-- Job Cards -->
        <div class="flex-1 min-h-0 overflow-y-auto space-y-2.5 pr-1">
          <div
            v-if="dumpStore.jobs.length === 0"
            class="h-full flex flex-col items-center justify-center text-center text-slate-500 px-4 py-8 space-y-2"
          >
            <Icon icon="lucide:inbox" class="w-8 h-8 text-slate-600" />
            <div class="text-xs font-medium text-slate-400">Belum ada proses dump aktif</div>
            <p class="text-[11px] text-slate-500">
              Pilih tabel di panel kiri lalu klik <strong>Mulai Streaming Dump</strong>. Anda bebas tetap bekerja di window utama BOBA selagi proses berjalan di sini.
            </p>
          </div>

          <div
            v-for="job in dumpStore.jobs"
            :key="job.id"
            class="p-3 bg-boba-950/90 border rounded-xl space-y-2.5 transition"
            :class="jobBorderClass(job.status)"
          >
            <!-- Header Row -->
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <div class="flex items-center space-x-1.5">
                  <span class="px-1.5 py-0.2 rounded bg-boba-800 text-sky-300 text-[9px] font-mono font-bold uppercase">
                    {{ job.engine }}
                  </span>
                  <span class="text-xs font-mono font-bold text-slate-100 truncate">
                    {{ job.databaseName }}
                  </span>
                </div>
                <div class="text-[10px] text-slate-500 font-mono truncate mt-0.5" :title="job.outputPath">
                  {{ job.outputPath }}
                </div>
              </div>

              <span
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold shrink-0 flex items-center space-x-1"
                :class="statusBadgeClass(job.status)"
              >
                <Icon
                  v-if="job.status === 'running' || job.status === 'reconnecting'"
                  icon="lucide:loader-2"
                  class="w-3 h-3 animate-spin"
                />
                <span>{{ statusLabel(job) }}</span>
              </span>
            </div>

            <!-- Live Status Message -->
            <div class="text-[11px] text-slate-300 break-words leading-snug">
              {{ job.message }}
            </div>

            <!-- Progress Bar -->
            <div class="space-y-1">
              <div class="w-full bg-boba-900 rounded-full h-2 overflow-hidden">
                <div
                  :class="[
                    'h-2 transition-all duration-150',
                    progressBarClass(job.status),
                    isIndeterminate(job) ? 'animate-pulse opacity-60' : ''
                  ]"
                  :style="{ width: `${job.status === 'completed' || isIndeterminate(job) ? 100 : job.percent}%` }"
                ></div>
              </div>
              <div class="flex items-center justify-between gap-2 text-[10px] font-mono text-slate-400">
                <span class="truncate">
                  <strong class="text-slate-200">{{ job.completedTables }}/{{ job.totalTables }}</strong> tabel •
                  <strong class="text-emerald-300">{{ formatNumber(job.dumpedRows) }}</strong>
                  <span v-if="job.estimatedTotalRows > 0" class="text-slate-500">
                    / ~{{ formatNumber(job.estimatedTotalRows) }}
                  </span>
                  baris
                </span>
                <span class="shrink-0">
                  <strong v-if="job.rowsPerSec > 0" class="text-amber-300">
                    {{ formatNumber(job.rowsPerSec) }}/dtk •
                  </strong>
                  <span>{{ formatBytes(job.bytesWritten) }}</span>
                  <span v-if="job.elapsedMs > 0"> • {{ formatDuration(job.elapsedMs) }}</span>
                </span>
              </div>
            </div>

            <!-- Controls: Pause / Resume / Cancel / Open Folder -->
            <div class="flex items-center justify-end gap-1.5 pt-1 border-t border-boba-800/80">
              <!-- Pause while running -->
              <button
                v-if="job.status === 'running' || job.status === 'reconnecting'"
                type="button"
                @click="dumpStore.pauseJob(job.id)"
                class="px-2.5 py-1 rounded bg-amber-600/20 hover:bg-amber-600 border border-amber-500/40 text-amber-200 hover:text-white text-[11px] font-medium transition flex items-center space-x-1"
                title="Jeda sementara & simpan checkpoint ke disk"
              >
                <Icon icon="lucide:pause" class="w-3 h-3" />
                <span>Jeda</span>
              </button>

              <!-- Resume when paused or interrupted -->
              <button
                v-if="(job.status === 'paused' || job.status === 'interrupted') && job.canResume"
                type="button"
                @click="dumpStore.resumeJob(job.id)"
                class="px-3 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-semibold transition flex items-center space-x-1 shadow"
                title="Lanjutkan proses dari checkpoint terakhir tanpa ulang dari 0"
              >
                <Icon icon="lucide:play" class="w-3 h-3" />
                <span>Lanjutkan Dump</span>
              </button>

              <!-- Cancel -->
              <button
                v-if="job.status === 'running' || job.status === 'reconnecting' || job.status === 'paused' || job.status === 'interrupted'"
                type="button"
                @click="dumpStore.cancelJob(job.id)"
                class="px-2.5 py-1 rounded bg-rose-950/70 hover:bg-rose-600 border border-rose-500/40 text-rose-300 hover:text-white text-[11px] font-medium transition flex items-center space-x-1"
                title="Batalkan dan hapus checkpoint"
              >
                <Icon icon="lucide:trash-2" class="w-3 h-3" />
                <span>Batal</span>
              </button>

              <!-- Open Folder -->
              <button
                v-if="job.outputPath && (job.status === 'completed' || job.status === 'paused' || job.status === 'interrupted')"
                type="button"
                @click="dumpStore.revealJobOutput(job.id)"
                class="px-2.5 py-1 rounded bg-boba-800 hover:bg-boba-700 text-sky-300 hover:text-white text-[11px] font-medium transition flex items-center space-x-1"
              >
                <Icon icon="lucide:folder-open" class="w-3 h-3" />
                <span>Buka Lokasi</span>
              </button>

              <!-- Dismiss finished -->
              <button
                v-if="job.status === 'completed' || job.status === 'cancelled' || job.status === 'error'"
                type="button"
                @click="dumpStore.removeJob(job.id, false)"
                class="px-2 py-1 rounded bg-boba-900 hover:bg-boba-800 text-slate-400 hover:text-slate-200 text-[11px] transition"
                title="Hapus dari riwayat"
              >
                ✕
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
    <AppErrorLogModal />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onBeforeUnmount } from 'vue';
import { Icon } from '@iconify/vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import WindowControls from './WindowControls.vue';
import AppErrorLogModal from './AppErrorLogModal.vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useDbDumpQueueStore } from '../stores/dbDumpQueueStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { formatDuration } from '../utils/formatDuration.js';
import type {
  DbConnectionConfig,
  DbTableMeta,
  DbDumpWindowContext,
  DbCheckpointInfo,
  DbDumpJobInfo,
  DbDumpJobStatus,
} from '../types/index.js';

const props = defineProps<{
  windowKey: string;
}>();

const dialogStore = useDialogStore();
const dumpStore = useDbDumpQueueStore();
const logViewerStore = useLogViewerStore();
const hasProblemJob = computed(() =>
  dumpStore.jobs.some(j => j.status === 'error' || j.status === 'interrupted')
);

const loadingContext = ref(true);
const refreshingSchema = ref(false);
const dbConfig = ref<DbConnectionConfig | null>(null);
const activeDb = ref<string>('');
const tables = ref<DbTableMeta[]>([]);

const fileSplitMode = ref<'per_table' | 'single'>('per_table');
const dumpScope = ref<'both' | 'structure' | 'data'>('both');
const dropTableIfExists = ref(true);
const disableFkChecks = ref(true);
const compressGzip = ref(false);
const concurrency = ref(4);
const batchRows = ref(2000);
const maxStatementMb = ref(2);
const revealWhenDone = ref(false);
const sortByLargest = ref(true);

const baseDownloadDir = ref('');
const targetOutputPath = ref('');
const selectedTableNames = ref<string[]>([]);
const tableFilter = ref('');

const detectedCheckpoint = ref<DbCheckpointInfo | null>(null);
const resumeExistingCheckpoint = ref(true);

let unlistenWindowCtx: UnlistenFn | null = null;
let ckptCheckTimer: ReturnType<typeof setTimeout> | null = null;

const isSqlite = computed(() => (dbConfig.value?.engine || '').toLowerCase() === 'sqlite');
const currentDbName = computed(
  () => activeDb.value || dbConfig.value?.database || 'database'
);

const filteredTables = computed(() => {
  const q = tableFilter.value.trim().toLowerCase();
  const list = q
    ? tables.value.filter(t => t.name.toLowerCase().includes(q))
    : [...tables.value];

  if (sortByLargest.value) {
    list.sort((a, b) => (b.row_count || 0) - (a.row_count || 0) || a.name.localeCompare(b.name));
  } else {
    list.sort((a, b) => a.name.localeCompare(b.name));
  }
  return list;
});

const selectedEstimatedRows = computed(() => {
  const selectedSet = new Set(selectedTableNames.value);
  let sum = 0;
  for (const t of tables.value) {
    if (selectedSet.has(t.name) && t.row_count && t.row_count > 0) {
      sum += t.row_count;
    }
  }
  return sum;
});

function formatNumber(n: number): string {
  return Number(n || 0).toLocaleString('id-ID');
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function sanitizePart(raw: string): string {
  return raw.replace(/[<>:"/\\|?*\x00-\x1F]/g, '_').trim() || 'database';
}

function buildTimestamp(): string {
  const d = new Date();
  const pad = (v: number) => String(v).padStart(2, '0');
  return `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}_${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
}

async function generateFreshFolder() {
  if (!baseDownloadDir.value) {
    baseDownloadDir.value = await tauriBridge.getDownloadDir().catch(() => '');
  }
  if (!baseDownloadDir.value) return;
  const sep = baseDownloadDir.value.includes('\\') ? '\\' : '/';
  const safeDb = sanitizePart(currentDbName.value);
  if (fileSplitMode.value === 'per_table') {
    targetOutputPath.value = `${baseDownloadDir.value}${sep}BOBA_Dumps${sep}${safeDb}_${buildTimestamp()}`;
  } else {
    const ext = compressGzip.value ? 'sql.gz' : 'sql';
    targetOutputPath.value = `${baseDownloadDir.value}${sep}BOBA_Dumps${sep}${safeDb}_dump_${buildTimestamp()}.${ext}`;
  }
}

function applyWindowContext(ctx: DbDumpWindowContext) {
  dbConfig.value = ctx.config;
  activeDb.value = ctx.activeDb || ctx.config.database || '';
  tables.value = ctx.tables || [];
  if (ctx.initialSelectedTable) {
    selectedTableNames.value = [ctx.initialSelectedTable];
  } else {
    selectedTableNames.value = (ctx.tables || []).map(t => t.name);
  }
  if ((ctx.config.engine || '').toLowerCase() === 'sqlite') {
    concurrency.value = 1;
  }
}

watch(
  () => [fileSplitMode.value, compressGzip.value],
  async () => {
    if (!targetOutputPath.value) {
      await generateFreshFolder();
      return;
    }
    if (fileSplitMode.value === 'single') {
      const ext = compressGzip.value ? '.sql.gz' : '.sql';
      if (!targetOutputPath.value.endsWith('.sql') && !targetOutputPath.value.endsWith('.sql.gz')) {
        const sep = targetOutputPath.value.includes('\\') ? '\\' : '/';
        targetOutputPath.value = `${targetOutputPath.value}${sep}${sanitizePart(currentDbName.value)}_dump${ext}`;
      } else if (compressGzip.value && targetOutputPath.value.endsWith('.sql')) {
        targetOutputPath.value = `${targetOutputPath.value}.gz`;
      } else if (!compressGzip.value && targetOutputPath.value.endsWith('.sql.gz')) {
        targetOutputPath.value = targetOutputPath.value.slice(0, -3);
      }
    } else if (targetOutputPath.value.endsWith('.sql') || targetOutputPath.value.endsWith('.sql.gz')) {
      await generateFreshFolder();
    }
  }
);

let ckptCheckSeq = 0;

watch(targetOutputPath, (newPath) => {
  if (ckptCheckTimer) clearTimeout(ckptCheckTimer);
  const seq = ++ckptCheckSeq;
  const trimmed = newPath.trim();
  if (!trimmed) {
    detectedCheckpoint.value = null;
    return;
  }
  ckptCheckTimer = setTimeout(async () => {
    try {
      const info = await tauriBridge.dbmsInspectDumpCheckpoint(trimmed);
      if (seq !== ckptCheckSeq) return;
      detectedCheckpoint.value = info.exists ? info : null;
      if (info.exists) {
        if (info.splitMode === 'single' || info.splitMode === 'per_table') {
          fileSplitMode.value = info.splitMode;
        }
        resumeExistingCheckpoint.value = true;
        compressGzip.value = info.compressGzip;
        if (info.tableNames.length > 0) {
          selectedTableNames.value = [...info.tableNames];
        }
      }
    } catch {
      if (seq !== ckptCheckSeq) return;
      detectedCheckpoint.value = null;
    }
  }, 250);
});

onMounted(async () => {
  await dumpStore.ensureListener();
  baseDownloadDir.value = await tauriBridge.getDownloadDir().catch(() => '');

  try {
    const ctx = await tauriBridge.dbmsGetDumpWindowContext(props.windowKey);
    if (ctx) {
      applyWindowContext(ctx);
      if (ctx.tables.length === 0 && ctx.config) {
        await reloadTablesFromDb();
      }
    }
  } finally {
    loadingContext.value = false;
  }

  await generateFreshFolder();

  unlistenWindowCtx = await tauriBridge.onDbmsDumpWindowContext((ctx) => {
    if (ctx.windowKey === props.windowKey) {
      applyWindowContext(ctx);
    }
  });
});

onBeforeUnmount(() => {
  if (unlistenWindowCtx) {
    unlistenWindowCtx();
    unlistenWindowCtx = null;
  }
  if (ckptCheckTimer) {
    clearTimeout(ckptCheckTimer);
  }
});

async function reloadTablesFromDb() {
  if (!dbConfig.value || refreshingSchema.value) return;
  refreshingSchema.value = true;
  try {
    const overview = await tauriBridge.dbmsGetSchemaOverview(
      dbConfig.value,
      activeDb.value || undefined
    );
    tables.value = overview.tables || [];
    if (selectedTableNames.value.length === 0) {
      selectedTableNames.value = tables.value.map(t => t.name);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal memuat ulang skema: ${err?.message || err}`, 'error', 3000);
  } finally {
    refreshingSchema.value = false;
  }
}

function selectAllFilteredTables() {
  const existing = new Set(selectedTableNames.value);
  for (const t of filteredTables.value) {
    existing.add(t.name);
  }
  selectedTableNames.value = Array.from(existing);
}

async function browseOutputTarget() {
  if (fileSplitMode.value === 'per_table') {
    const picked = await tauriBridge.fsPickFolder(
      targetOutputPath.value || baseDownloadDir.value || undefined,
      'Pilih Folder Tujuan Database Dump (Pilih folder lama jika ingin Resume)'
    );
    if (picked) {
      targetOutputPath.value = picked;
    }
  } else {
    const ext = compressGzip.value ? 'sql.gz' : 'sql';
    const defaultName = `${sanitizePart(currentDbName.value)}_dump_${buildTimestamp()}.${ext}`;
    const picked = await tauriBridge.fsPickSaveFile(
      defaultName,
      baseDownloadDir.value || undefined,
      'Simpan File Database Dump',
      compressGzip.value
    );
    if (picked) {
      targetOutputPath.value = picked;
    }
  }
}

async function startNewOrResumeDump() {
  if (!dbConfig.value || selectedTableNames.value.length === 0) return;

  let outputPath = targetOutputPath.value.trim();
  if (!outputPath) {
    await browseOutputTarget();
    outputPath = targetOutputPath.value.trim();
    if (!outputPath) return;
  }

  const metaMap = new Map<string, DbTableMeta>();
  for (const t of tables.value) {
    metaMap.set(t.name, t);
  }

  const tableHints = selectedTableNames.value.map(name => ({
    name,
    estimatedRows: metaMap.get(name)?.row_count ?? null,
  }));

  const shouldResume = Boolean(detectedCheckpoint.value?.exists && resumeExistingCheckpoint.value);
  const dumpId = `dump_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;

  await dumpStore.dispatchDump({
    config: { ...dbConfig.value },
    request: {
      dumpId,
      selectedDb: activeDb.value || dbConfig.value.database || null,
      tables: tableHints,
      splitMode: fileSplitMode.value,
      outputPath,
      includeStructure: dumpScope.value === 'both' || dumpScope.value === 'structure',
      includeData: dumpScope.value === 'both' || dumpScope.value === 'data',
      dropTableIfExists: dropTableIfExists.value,
      disableFkChecks: disableFkChecks.value,
      compressGzip: compressGzip.value,
      concurrency: isSqlite.value ? 1 : concurrency.value,
      batchRows: batchRows.value,
      maxStatementBytes: maxStatementMb.value * 1024 * 1024,
      resume: shouldResume,
      autoRetryCount: 5,
    },
    databaseName: currentDbName.value,
    revealWhenDone: revealWhenDone.value,
    openFloatingTray: true,
  });

  // Prepare next fresh folder path automatically so starting a second dump doesn't overwrite unless intended
  if (!shouldResume && fileSplitMode.value === 'per_table') {
    await generateFreshFolder();
  }
}

function isIndeterminate(job: DbDumpJobInfo): boolean {
  return (
    job.status === 'running' &&
    job.percent === 0 &&
    job.estimatedTotalRows === 0 &&
    job.completedTables === 0 &&
    job.dumpedRows > 0
  );
}

function statusLabel(job: DbDumpJobInfo): string {
  switch (job.status) {
    case 'running':
      return isIndeterminate(job) ? 'BERJALAN' : `${job.percent}%`;
    case 'reconnecting':
      return `RECONNECT ${job.retryAttempt}/${job.maxRetries}`;
    case 'paused':
      return `DIJEDA (${job.percent}%)`;
    case 'interrupted':
      return `TERPUTUS (${job.percent}%)`;
    case 'completed':
      return 'SELESAI';
    case 'cancelled':
      return 'DIBATALKAN';
    default:
      return 'GAGAL';
  }
}

function statusBadgeClass(status: DbDumpJobStatus): string {
  switch (status) {
    case 'running':
      return 'bg-sky-500/20 text-sky-300 border border-sky-500/30';
    case 'reconnecting':
      return 'bg-amber-500/20 text-amber-200 border border-amber-500/40 animate-pulse';
    case 'paused':
      return 'bg-indigo-500/20 text-indigo-200 border border-indigo-500/40';
    case 'interrupted':
      return 'bg-amber-600/25 text-amber-200 border border-amber-500/50';
    case 'completed':
      return 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30';
    case 'cancelled':
      return 'bg-slate-700/50 text-slate-300 border border-slate-600/40';
    default:
      return 'bg-rose-500/20 text-rose-300 border border-rose-500/40';
  }
}

function jobBorderClass(status: DbDumpJobStatus): string {
  switch (status) {
    case 'running':
      return 'border-sky-500/40';
    case 'reconnecting':
    case 'interrupted':
      return 'border-amber-500/50';
    case 'paused':
      return 'border-indigo-500/40';
    case 'completed':
      return 'border-emerald-500/30';
    default:
      return 'border-boba-800';
  }
}

function progressBarClass(status: DbDumpJobStatus): string {
  switch (status) {
    case 'completed':
      return 'bg-emerald-500';
    case 'reconnecting':
    case 'interrupted':
      return 'bg-amber-500';
    case 'paused':
      return 'bg-indigo-400';
    case 'error':
      return 'bg-rose-500';
    case 'cancelled':
      return 'bg-slate-600';
    default:
      return 'bg-gradient-to-r from-sky-500 to-emerald-400';
  }
}
</script>
