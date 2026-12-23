<template>
  <div class="h-screen w-screen bg-[#07090e] text-slate-100 font-sans flex flex-col select-none overflow-hidden box-border">
    <!-- Custom Frameless Window Titlebar -->
    <header
      data-tauri-drag-region="deep"
      class="h-9 bg-boba-950 border-b border-boba-800 flex items-center justify-between pl-3 pr-0 shrink-0 select-none cursor-default"
    >
      <div class="flex items-center space-x-2.5 truncate">
        <div class="w-5 h-5 rounded bg-sky-500/15 border border-sky-500/30 flex items-center justify-center text-sky-400 shrink-0 pointer-events-none">
          <Icon icon="lucide:file-up" class="w-3.5 h-3.5" />
        </div>
        <span class="text-xs font-bold text-slate-100 pointer-events-none">
          BOBA Database Import Manager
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

    <!-- Loading Context -->
    <div v-if="loadingContext" class="flex-1 flex items-center justify-center text-slate-400 text-xs space-x-2">
      <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin text-sky-400" />
      <span>Memuat konfigurasi database...</span>
    </div>

    <!-- Missing Context Fallback -->
    <div v-else-if="!dbConfig" class="flex-1 flex flex-col items-center justify-center text-slate-400 text-xs space-y-2 p-6 text-center">
      <Icon icon="lucide:database-zap" class="w-8 h-8 text-amber-400" />
      <p class="text-slate-200 font-semibold">Konfigurasi database tidak ditemukan</p>
      <p class="text-slate-400 max-w-md">
        Tutup window ini lalu buka kembali tombol <strong>Import</strong> dari tab database yang aktif di window utama BOBA.
      </p>
    </div>

    <!-- Main Two-Column Workspace -->
    <div v-else class="flex-1 min-h-0 grid grid-cols-12 gap-3 p-3 overflow-hidden">
      <!-- LEFT PANEL: Daftar File Antrian & Pengaturan (7 cols) -->
      <div class="col-span-7 min-h-0 bg-boba-900/90 border border-boba-800 rounded-xl p-4 flex flex-col space-y-3 overflow-hidden">
        <!-- Top Target DB Bar -->
        <div class="p-2.5 bg-boba-950/80 border border-boba-800 rounded-lg flex items-center justify-between text-xs shrink-0 gap-2">
          <div class="flex items-center space-x-2 truncate">
            <Icon icon="lucide:database" class="w-4 h-4 text-sky-400 shrink-0" />
            <div class="truncate">
              <span class="font-mono font-bold text-slate-100">{{ currentDbName }}</span>
              <span class="text-slate-400 ml-2 text-[11px]">
                ({{ tables.length }} tabel • {{ enabledDraftItems.length }}/{{ draftItems.length }} file • {{ formatBytes(totalDraftBytes) }})
              </span>
            </div>
          </div>
          <button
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

        <!-- Add File / Folder Actions -->
        <div class="flex items-center justify-between gap-2 shrink-0 flex-wrap">
          <div class="flex items-center space-x-2">
            <button
              type="button"
              @click="addFiles"
              class="px-3 py-1.5 bg-sky-600 hover:bg-sky-500 text-white rounded-lg text-xs font-semibold transition flex items-center space-x-1.5 shadow"
            >
              <Icon icon="lucide:file-plus-2" class="w-3.5 h-3.5" />
              <span>Tambah File</span>
            </button>
            <button
              type="button"
              @click="addFolder"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-100 rounded-lg text-xs font-medium transition flex items-center space-x-1.5 border border-boba-700"
              title="Pindai folder hasil dump dan masukkan semua file .sql/.tar.gz/.sql.gz/.csv/.csv.gz"
            >
              <Icon icon="lucide:folder-plus" class="w-3.5 h-3.5 text-sky-400" />
              <span>Pilih Folder</span>
            </button>
          </div>
          <div class="flex items-center space-x-2 text-[11px]">
            <button
              v-if="draftItems.length > 0"
              type="button"
              @click="toggleSelectAllDraft"
              class="text-slate-400 hover:text-sky-300 transition"
            >
              {{ allDraftSelected ? 'Batal Pilih Semua' : 'Pilih Semua' }}
            </button>
            <button
              v-if="draftItems.length > 0"
              type="button"
              @click="clearDraft"
              class="text-slate-400 hover:text-rose-300 transition"
            >
              Kosongkan
            </button>
          </div>
        </div>

        <!-- Scrollable Queue Draft + CSV Editor + Settings -->
        <div class="flex-1 min-h-0 flex flex-col space-y-3 overflow-y-auto pr-1 text-xs">
          <!-- File Queue List -->
          <div class="bg-boba-950/70 border border-boba-800 rounded-lg overflow-hidden shrink-0">
            <div v-if="draftItems.length === 0" class="py-8 px-4 text-center space-y-1.5 text-slate-400">
              <Icon icon="lucide:files" class="w-7 h-7 mx-auto text-slate-600" />
              <p class="text-xs font-medium text-slate-300">Belum ada file di antrian</p>
              <p class="text-[11px] text-slate-500">
                Klik <strong>Tambah File</strong> (bisa pilih banyak sekaligus) atau <strong>Pilih Folder</strong> untuk memuat seluruh file dump `.tar.gz`, `.sql`, `.sql.gz`, `.csv`, atau `.csv.gz`.
              </p>
            </div>
            <div v-else class="max-h-56 overflow-y-auto divide-y divide-boba-800/80">
              <div
                v-for="(item, idx) in draftItems"
                :key="item.uid"
                @click="selectedDraftUid = item.uid"
                :class="[
                  'px-2.5 py-2 flex items-center gap-2 transition cursor-pointer',
                  selectedDraftUid === item.uid
                    ? 'bg-sky-950/40'
                    : 'hover:bg-boba-900/60',
                  !item.selected ? 'opacity-55' : ''
                ]"
              >
                <input
                  v-model="item.selected"
                  type="checkbox"
                  @click.stop
                  class="rounded border-boba-600 bg-boba-900 text-sky-500 shrink-0"
                />
                <span class="text-[10px] font-mono text-slate-500 w-4 text-right shrink-0">{{ idx + 1 }}</span>

                <span
                  :class="[
                    'px-1.5 py-0.2 rounded text-[9px] font-mono font-bold uppercase shrink-0 border',
                    item.kind === 'sql'
                      ? 'bg-sky-950 text-sky-300 border-sky-700/60'
                      : 'bg-emerald-950 text-emerald-300 border-emerald-700/60'
                  ]"
                >
                  {{ item.kind }}
                </span>
                <span
                  v-if="item.isGzip"
                  class="px-1 py-0.2 rounded text-[9px] font-mono font-bold bg-indigo-950 text-indigo-300 border border-indigo-700/60 shrink-0"
                >
                  {{ isTarGzName(item.name) ? 'TAR.GZ' : 'GZ' }}
                </span>

                <div class="min-w-0 flex-1">
                  <div class="font-mono text-[11px] text-slate-100 truncate" :title="item.path">
                    {{ item.name }}
                  </div>
                  <div class="flex items-center space-x-2 text-[10px] text-slate-400">
                    <span>{{ formatBytes(item.size) }}</span>
                    <template v-if="item.kind === 'csv'">
                      <span>•</span>
                      <span
                        v-if="item.targetTable.trim()"
                        :class="[
                          'font-mono truncate',
                          tableExists(item.targetTable) ? 'text-emerald-300' : 'text-amber-300'
                        ]"
                        :title="tableExists(item.targetTable) ? 'Tabel ditemukan di database' : 'Tabel belum ditemukan — cek penulisan nama tabel'"
                      >
                        → {{ item.targetTable }}
                        <span v-if="!tableExists(item.targetTable)">(cek?)</span>
                      </span>
                      <span v-else class="text-amber-300 font-medium">
                        Belum ada tabel target
                      </span>
                    </template>
                  </div>
                </div>

                <!-- Reorder & Delete -->
                <div class="flex items-center space-x-0.5 shrink-0" @click.stop>
                  <button
                    type="button"
                    :disabled="idx === 0"
                    @click="moveDraftItem(idx, -1)"
                    class="w-6 h-6 rounded flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-boba-800 disabled:opacity-25 transition"
                    title="Geser ke atas"
                  >
                    <Icon icon="lucide:arrow-up" class="w-3 h-3" />
                  </button>
                  <button
                    type="button"
                    :disabled="idx === draftItems.length - 1"
                    @click="moveDraftItem(idx, 1)"
                    class="w-6 h-6 rounded flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-boba-800 disabled:opacity-25 transition"
                    title="Geser ke bawah"
                  >
                    <Icon icon="lucide:arrow-down" class="w-3 h-3" />
                  </button>
                  <button
                    type="button"
                    @click="removeDraftItem(item.uid)"
                    class="w-6 h-6 rounded flex items-center justify-center text-slate-500 hover:text-rose-300 hover:bg-rose-950/60 transition"
                    title="Hapus dari daftar"
                  >
                    <Icon icon="lucide:x" class="w-3 h-3" />
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- Per-file CSV Configuration Panel -->
          <div
            v-if="selectedDraftItem && selectedDraftItem.kind === 'csv'"
            class="p-3 bg-emerald-950/20 border border-emerald-700/40 rounded-lg space-y-2.5 shrink-0"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center space-x-1.5 min-w-0">
                <Icon icon="lucide:file-spreadsheet" class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                <span class="text-[11px] font-semibold text-emerald-200 truncate">
                  Pengaturan CSV: {{ selectedDraftItem.name }}
                </span>
              </div>
              <div class="flex items-center space-x-1.5 shrink-0">
                <button
                  v-if="csvDraftCount > 1"
                  type="button"
                  @click="applyCsvSettingsToAll(selectedDraftItem)"
                  class="px-2 py-0.5 rounded bg-boba-800 hover:bg-boba-700 text-slate-200 text-[10px] font-medium transition border border-boba-700"
                  title="Salin delimiter, header, NULL, dan baris/batch ke semua file CSV di antrian"
                >
                  Terapkan ke semua CSV ({{ csvDraftCount }})
                </button>
                <button
                  type="button"
                  :disabled="previewLoading"
                  @click="loadCsvPreview(selectedDraftItem)"
                  class="px-2 py-0.5 rounded bg-emerald-900/60 hover:bg-emerald-800 text-emerald-200 text-[10px] font-medium transition shrink-0 disabled:opacity-50"
                >
                  {{ previewLoading ? 'Memuat...' : 'Preview CSV' }}
                </button>
              </div>
            </div>

            <div class="grid grid-cols-12 gap-2">
              <div class="col-span-6 space-y-1">
                <label class="flex items-center justify-between text-[10px] text-slate-300">
                  <span>Tabel Target:</span>
                  <span
                    v-if="selectedDraftItem.targetTable.trim()"
                    :class="tableExists(selectedDraftItem.targetTable) ? 'text-emerald-400' : 'text-amber-300'"
                  >
                    {{ tableExists(selectedDraftItem.targetTable) ? 'ada' : 'tidak ada di skema' }}
                  </span>
                </label>
                <input
                  v-model="selectedDraftItem.targetTable"
                  list="boba-import-tables-list"
                  type="text"
                  placeholder="Nama tabel..."
                  class="w-full bg-boba-950 border border-boba-700 rounded px-2 py-1 text-[11px] text-slate-100 font-mono"
                />
                <datalist id="boba-import-tables-list">
                  <option v-for="t in tables" :key="t.name" :value="t.name" />
                </datalist>
              </div>
              <div class="col-span-3 space-y-1">
                <label class="block text-[10px] text-slate-300">Delimiter:</label>
                <select
                  v-model="selectedDraftItem.delimiter"
                  class="w-full bg-boba-950 border border-boba-700 rounded px-2 py-1 text-[11px] text-slate-100 font-mono"
                >
                  <option value=",">Koma (,)</option>
                  <option value=";">Titik koma (;)</option>
                  <option value="\t">Tab (\t)</option>
                  <option value="|">Pipe (|)</option>
                </select>
              </div>
              <div class="col-span-3 space-y-1">
                <label class="block text-[10px] text-slate-300">Baris/batch:</label>
                <input
                  v-model.number="selectedDraftItem.batchRows"
                  type="number"
                  min="100"
                  max="20000"
                  step="100"
                  class="w-full bg-boba-950 border border-boba-700 rounded px-2 py-1 text-[11px] text-slate-100 font-mono"
                />
              </div>
            </div>

            <div class="flex items-center space-x-4 text-[11px] text-slate-300">
              <label class="flex items-center space-x-1.5 cursor-pointer">
                <input
                  v-model="selectedDraftItem.hasHeader"
                  type="checkbox"
                  class="rounded border-boba-600 bg-boba-950 text-sky-500"
                />
                <span>Baris pertama header</span>
              </label>
              <label class="flex items-center space-x-1.5 cursor-pointer">
                <input
                  v-model="selectedDraftItem.emptyAsNull"
                  type="checkbox"
                  class="rounded border-boba-600 bg-boba-950 text-sky-500"
                />
                <span>Kolom kosong = NULL</span>
              </label>
            </div>

            <div v-if="csvPreview && csvPreviewPath === selectedDraftItem.path" class="max-h-28 overflow-auto border border-boba-800 rounded bg-boba-950">
              <table class="w-full text-[10px] font-mono border-collapse">
                <thead class="bg-boba-900 sticky top-0">
                  <tr>
                    <th
                      v-for="(h, i) in csvPreview.headers"
                      :key="i"
                      class="px-2 py-1 text-left text-sky-300 border-b border-boba-800 whitespace-nowrap"
                    >
                      {{ h || `kolom_${i + 1}` }}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="(row, rIdx) in csvPreview.sampleRows" :key="rIdx" class="border-b border-boba-900">
                    <td
                      v-for="(cell, cIdx) in row"
                      :key="cIdx"
                      class="px-2 py-0.5 text-slate-300 whitespace-nowrap max-w-[160px] truncate"
                    >
                      {{ cell }}
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>

          <!-- Global Import Settings -->
          <div class="p-3 bg-boba-950/70 border border-boba-800 rounded-lg space-y-2.5 shrink-0">
            <div class="grid grid-cols-2 gap-3">
              <div class="space-y-1">
                <label class="block text-[11px] font-semibold text-slate-300">Jika ada statement error:</label>
                <select
                  v-model="onError"
                  class="w-full bg-boba-900 border border-boba-700 rounded-lg px-2.5 py-1.5 text-[11px] text-slate-100"
                >
                  <option value="stop">Berhenti (bisa dilanjutkan)</option>
                  <option value="skip">Lewati &amp; catat ke log error</option>
                </select>
              </div>
              <div class="space-y-1">
                <label class="block text-[11px] font-semibold text-slate-300">File Bersamaan (Antrian):</label>
                <select
                  v-model.number="maxConcurrentFiles"
                  :disabled="isSqlite"
                  @change="onConcurrencyChange"
                  class="w-full bg-boba-900 border border-boba-700 rounded-lg px-2.5 py-1.5 text-[11px] text-slate-100 disabled:opacity-60"
                >
                  <option :value="1">{{ isSqlite ? '1 file berurutan (SQLite 1 writer)' : '1 file berurutan (aman untuk FK/urutan)' }}</option>
                  <option v-if="!isSqlite" :value="2">2 file paralel</option>
                  <option v-if="!isSqlite" :value="3">3 file paralel</option>
                  <option v-if="!isSqlite" :value="4">4 file paralel</option>
                </select>
              </div>
            </div>

            <label class="flex items-start space-x-2 text-[11px] text-slate-300 cursor-pointer">
              <input
                v-model="disableFkChecks"
                type="checkbox"
                class="mt-0.5 rounded border-boba-600 bg-boba-900 text-sky-500"
              />
              <span>Matikan cek foreign key/unique selama import (lebih cepat &amp; aman untuk urutan tabel paralel)</span>
            </label>

            <div class="p-2.5 bg-boba-900/70 border border-boba-800 rounded-lg space-y-2">
              <div class="flex items-start justify-between gap-2">
                <label class="flex items-start space-x-2 cursor-pointer flex-1">
                  <input
                    v-model="bulkLoad"
                    type="checkbox"
                    class="mt-0.5 rounded border-boba-600 bg-boba-950 text-sky-500"
                  />
                  <div>
                    <div class="text-[11px] font-semibold text-sky-300">
                      Mode Bulk Load (lebih cepat untuk data besar)
                    </div>
                    <p class="text-[10px] text-slate-400 leading-relaxed mt-0.5">
                      {{ bulkLoadHint }}
                    </p>
                  </div>
                </label>
              </div>

              <div v-if="bulkLoad && !isSqlite" class="flex items-center justify-between pt-1.5 border-t border-boba-800/80 gap-2">
                <span class="text-[11px] text-slate-300">Koneksi paralel per file (worker):</span>
                <select
                  v-model.number="parallelWorkers"
                  class="bg-boba-950 border border-boba-700 rounded px-2 py-1 text-[11px] text-slate-100"
                >
                  <option :value="1">1 koneksi / file</option>
                  <option :value="2">2 koneksi / file</option>
                  <option :value="3">3 koneksi / file</option>
                  <option :value="4">4 koneksi / file</option>
                </select>
              </div>

              <div
                v-if="estimatedTotalConnections > 4"
                class="px-2 py-1 rounded bg-amber-950/60 border border-amber-500/40 text-[10px] text-amber-200 flex items-center space-x-1.5"
              >
                <Icon icon="lucide:alert-triangle" class="w-3 h-3 shrink-0" />
                <span>
                  Estimasi total hingga <strong>{{ estimatedTotalConnections }} koneksi DB</strong> bersamaan ({{ maxConcurrentFiles }} file × {{ effectiveWorkers }} worker). Pastikan <code>max_connections</code> server mencukupi.
                </span>
              </div>
            </div>
          </div>
        </div>

        <!-- Footer Start Button -->
        <div class="pt-2 border-t border-boba-800 flex items-center justify-between gap-2 shrink-0">
          <div class="text-[11px] text-slate-400 truncate">
            <span v-if="missingCsvTargetCount > 0" class="text-amber-300">
              {{ missingCsvTargetCount }} file CSV belum memiliki tabel target.
            </span>
            <span v-else-if="enabledDraftItems.length > 0">
              Siap dijalankan: <strong class="text-slate-200">{{ enabledDraftItems.length }} file</strong> ({{ formatBytes(totalDraftBytes) }})
            </span>
            <span v-else>Tambahkan file untuk mulai import.</span>
          </div>
          <button
            type="button"
            :disabled="enabledDraftItems.length === 0 || starting"
            @click="startQueue"
            class="px-4 py-2 rounded-lg bg-sky-600 hover:bg-sky-500 disabled:opacity-40 disabled:cursor-not-allowed text-white text-xs font-semibold transition flex items-center space-x-2 shadow-lg shrink-0"
          >
            <Icon :icon="starting ? 'lucide:loader-2' : 'lucide:play'" :class="['w-3.5 h-3.5', starting ? 'animate-spin' : '']" />
            <span>{{ starting ? 'Mengirim ke Antrian...' : `Mulai Antrian (${enabledDraftItems.length} file)` }}</span>
          </button>
        </div>
      </div>

      <!-- RIGHT PANEL: Progress & Monitoring Job (5 cols) -->
      <div class="col-span-5 min-h-0 bg-boba-900/90 border border-boba-800 rounded-xl p-4 flex flex-col space-y-3 overflow-hidden">
        <!-- Summary Header -->
        <div class="flex items-center justify-between gap-2 shrink-0">
          <div class="min-w-0">
            <h3 class="text-xs font-bold text-slate-100 flex items-center space-x-2">
              <Icon
                :icon="windowRunningCount > 0 ? 'lucide:loader-2' : 'lucide:activity'"
                :class="['w-3.5 h-3.5', windowRunningCount > 0 ? 'text-sky-400 animate-spin' : 'text-slate-400']"
              />
              <span>Antrian &amp; Progress</span>
              <span class="px-1.5 py-0.2 rounded bg-boba-950 border border-boba-800 text-[10px] font-mono text-slate-300">
                {{ windowCompletedCount }}/{{ windowJobs.length }}
              </span>
            </h3>
            <p class="text-[10px] text-slate-400 mt-0.5 font-mono">
              Aktif: <strong class="text-sky-300">{{ windowRunningCount }}</strong>
              • Antri: <strong class="text-slate-200">{{ windowQueuedCount }}</strong>
              <template v-if="windowRowsPerSec > 0">
                • <strong class="text-amber-300">{{ formatNumber(windowRowsPerSec) }} baris/dtk</strong>
              </template>
            </p>
          </div>
          <div class="flex items-center space-x-1 shrink-0">
            <button
              type="button"
              @click="openLogs(hasProblemJob ? 'error' : 'import')"
              :class="[
                'px-2 py-1 rounded text-[10px] transition flex items-center space-x-1',
                hasProblemJob
                  ? 'text-rose-200 bg-rose-950/70 hover:bg-rose-900 border border-rose-500/40'
                  : 'text-slate-300 bg-boba-800 hover:bg-boba-700'
              ]"
              title="Lihat log error & aktivitas import"
            >
              <Icon icon="lucide:scroll-text" class="w-3 h-3" />
              <span>Log</span>
            </button>
            <button
              v-if="windowFinishedCount > 0"
              type="button"
              @click="importStore.clearFinishedJobsInWindow(windowKey)"
              class="px-2 py-1 rounded bg-boba-800 hover:bg-boba-700 text-slate-300 text-[10px] transition"
              title="Bersihkan riwayat import yang sudah selesai/dibatalkan/error pada database ini saja"
            >
              Bersihkan
            </button>
          </div>
        </div>

        <!-- Overall Progress Bar -->
        <div v-if="windowJobs.length > 0" class="space-y-1.5 p-2.5 bg-boba-950/80 border border-boba-800 rounded-lg shrink-0">
          <div class="flex items-center justify-between text-[10px] font-mono">
            <span class="text-slate-300">
              Total Data: <strong class="text-slate-100">{{ formatBytes(windowBytesRead) }}</strong> / {{ formatBytes(windowTotalBytes) }}
            </span>
            <span class="text-sky-300 font-bold">{{ windowOverallPercent }}%</span>
          </div>
          <div class="w-full bg-boba-900 rounded-full h-1.5 overflow-hidden">
            <div
              class="h-1.5 bg-gradient-to-r from-sky-500 to-emerald-400 transition-all duration-150"
              :style="{ width: `${windowOverallPercent}%` }"
            ></div>
          </div>
          <div class="flex items-center justify-between text-[10px] font-mono text-slate-400">
            <span>
              Total Baris: <strong class="text-emerald-300">{{ formatNumber(windowTotalRows) }}</strong>
            </span>
            <span title="Total waktu proses aktual (interval paralel digabung, jeda antar-batch tidak dihitung)">
              Total Waktu: <strong class="text-amber-300">{{ formatDuration(windowTotalElapsedMs) }}</strong>
            </span>
          </div>
          <div v-if="windowActiveOrQueuedCount > 0" class="flex items-center space-x-2 pt-1">
            <button
              type="button"
              @click="importStore.pauseAllInWindow(windowKey)"
              class="flex-1 py-1 rounded bg-amber-950/70 hover:bg-amber-600 border border-amber-500/40 text-amber-200 hover:text-white text-[10px] font-medium transition"
            >
              Jeda Semua
            </button>
            <button
              type="button"
              @click="importStore.cancelAllInWindow(windowKey)"
              class="flex-1 py-1 rounded bg-rose-950/70 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white text-[10px] font-medium transition"
            >
              Batalkan Semua
            </button>
          </div>
        </div>

        <!-- Tabs: Proses vs Selesai -->
        <div
          v-if="windowJobs.length > 0"
          class="grid grid-cols-2 gap-1 p-1 bg-boba-950 border border-boba-800 rounded-lg shrink-0"
          role="tablist"
          aria-label="Filter status job import"
        >
          <button
            type="button"
            role="tab"
            :aria-selected="jobFilterTab === 'active'"
            @click="jobFilterTab = 'active'"
            :class="[
              'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
              jobFilterTab === 'active'
                ? 'bg-sky-600 text-white font-semibold shadow'
                : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
            ]"
          >
            <Icon icon="lucide:loader-2" :class="['w-3 h-3', windowRunningCount > 0 ? 'animate-spin' : '']" />
            <span>Proses</span>
            <span
              :class="[
                'px-1.5 py-0.2 rounded-full text-[9px] font-mono font-bold',
                jobFilterTab === 'active'
                  ? 'bg-white/20 text-white'
                  : 'bg-boba-800 text-slate-300'
              ]"
            >
              {{ activeWindowJobs.length }}
            </span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="jobFilterTab === 'completed'"
            @click="jobFilterTab = 'completed'"
            :class="[
              'py-1.5 px-2 rounded-md text-[11px] font-medium transition flex items-center justify-center space-x-1.5',
              jobFilterTab === 'completed'
                ? 'bg-emerald-600 text-white font-semibold shadow'
                : 'text-slate-400 hover:text-slate-200 hover:bg-boba-900'
            ]"
          >
            <Icon icon="lucide:check-circle-2" class="w-3 h-3" />
            <span>Selesai</span>
            <span
              :class="[
                'px-1.5 py-0.2 rounded-full text-[9px] font-mono font-bold',
                jobFilterTab === 'completed'
                  ? 'bg-white/20 text-white'
                  : 'bg-boba-800 text-emerald-300'
              ]"
            >
              {{ completedWindowJobs.length }}
            </span>
          </button>
        </div>

        <!-- Job Cards List -->
        <div class="flex-1 min-h-0 overflow-y-auto space-y-2 pr-1">
          <div v-if="windowJobs.length === 0" class="h-full flex flex-col items-center justify-center text-slate-500 text-center p-6 space-y-1.5">
            <Icon icon="lucide:inbox" class="w-7 h-7 text-slate-600" />
            <p class="text-xs font-medium text-slate-400">Belum ada job import</p>
            <p class="text-[11px] leading-relaxed">
              Pilih file di panel kiri lalu klik <strong>Mulai Antrian</strong>. Import tetap berjalan walau window ini ditutup.
            </p>
          </div>

          <div
            v-else-if="displayedWindowJobs.length === 0 && jobFilterTab === 'active'"
            class="h-full flex flex-col items-center justify-center text-slate-400 text-center p-6 space-y-2"
          >
            <Icon icon="lucide:check-circle-2" class="w-7 h-7 text-emerald-400" />
            <p class="text-xs font-semibold text-slate-200">Semua antrian import selesai</p>
            <p class="text-[11px] text-slate-400">
              Tidak ada file yang sedang diproses atau menunggu.
            </p>
            <button
              type="button"
              @click="jobFilterTab = 'completed'"
              class="px-3 py-1 rounded-md bg-emerald-950/70 hover:bg-emerald-700 border border-emerald-500/40 text-emerald-200 hover:text-white text-[11px] font-medium transition"
            >
              Lihat {{ completedWindowJobs.length }} Selesai
            </button>
          </div>

          <div
            v-else-if="displayedWindowJobs.length === 0 && jobFilterTab === 'completed'"
            class="h-full flex flex-col items-center justify-center text-slate-500 text-center p-6 space-y-1.5"
          >
            <Icon icon="lucide:clock" class="w-7 h-7 text-slate-600" />
            <p class="text-xs font-medium text-slate-400">Belum ada import yang selesai</p>
            <p class="text-[11px] leading-relaxed">
              File yang sudah 100% berhasil diimport akan otomatis pindah ke tab ini.
            </p>
          </div>

          <div
            v-for="job in displayedWindowJobs"
            :key="job.id"
            class="p-3 bg-boba-950/80 border border-boba-800 rounded-lg space-y-2 text-xs"
          >
            <!-- Top Row -->
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0 flex-1">
                <div class="flex items-center space-x-1.5 flex-wrap gap-y-0.5">
                  <span
                    :class="[
                      'px-1.5 py-0.2 rounded text-[9px] font-mono font-bold uppercase border shrink-0',
                      statusBadgeClass(job.status)
                    ]"
                  >
                    {{ statusLabel(job.status) }}
                  </span>
                  <span class="px-1 py-0.2 rounded text-[9px] font-mono uppercase bg-boba-900 border border-boba-700 text-slate-300 shrink-0">
                    {{ job.mode }}
                  </span>
                  <span
                    v-if="job.targetTable"
                    class="text-[9px] font-mono text-emerald-300 truncate max-w-[120px]"
                    :title="`Target tabel: ${job.targetTable}`"
                  >
                    → {{ job.targetTable }}
                  </span>
                  <span
                    v-if="job.parallelWorkers > 1"
                    class="text-[9px] font-mono text-sky-300 shrink-0"
                  >
                    {{ job.parallelWorkers }}w
                  </span>
                </div>
                <div class="font-mono text-[11px] font-semibold text-slate-100 truncate mt-1" :title="job.filePath">
                  {{ job.fileName }}
                </div>
                <div class="text-[10px] text-slate-400 truncate mt-0.5" :title="job.message">
                  {{ job.message }}
                </div>
              </div>

              <!-- Per-Job Action Buttons -->
              <div class="flex items-center space-x-1 shrink-0">
                <button
                  v-if="job.status === 'running' || job.status === 'reconnecting' || job.status === 'queued'"
                  type="button"
                  @click="importStore.pauseJob(job.id)"
                  class="px-1.5 py-1 rounded bg-amber-950/80 hover:bg-amber-600 border border-amber-500/40 text-amber-200 hover:text-white text-[10px] transition"
                  title="Jeda import"
                >
                  Jeda
                </button>
                <button
                  v-if="job.status === 'paused' || job.status === 'error' || (job.status === 'cancelled' && job.canResume)"
                  type="button"
                  @click="importStore.resumeJob(job.id)"
                  class="px-1.5 py-1 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-[10px] font-semibold transition flex items-center space-x-1"
                  :title="job.canResume && job.resumeOffset > 0 ? 'Lanjutkan dari offset terakhir' : 'Ulangi import'"
                >
                  <Icon icon="lucide:play" class="w-2.5 h-2.5" />
                  <span>{{ job.canResume && job.resumeOffset > 0 ? 'Lanjut' : 'Ulang' }}</span>
                </button>
                <button
                  v-if="job.status === 'running' || job.status === 'reconnecting' || job.status === 'queued' || job.status === 'paused'"
                  type="button"
                  @click="importStore.cancelJob(job.id)"
                  class="px-1.5 py-1 rounded bg-rose-950/80 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white text-[10px] transition"
                  title="Batalkan import"
                >
                  ✕
                </button>
                <button
                  v-if="job.status === 'error' || job.statementsFailed > 0"
                  type="button"
                  @click="openLogs('error', job.errorLogPath)"
                  class="px-1.5 py-1 rounded bg-rose-950/80 hover:bg-rose-600 border border-rose-500/40 text-rose-200 hover:text-white text-[10px] transition"
                  title="Lihat detail error"
                >
                  Log
                </button>
                <button
                  v-if="job.status === 'completed' || job.status === 'cancelled' || job.status === 'error'"
                  type="button"
                  @click="importStore.removeJob(job.id)"
                  class="w-5 h-5 rounded flex items-center justify-center text-slate-500 hover:text-slate-200 hover:bg-boba-800 transition"
                  title="Hapus dari riwayat"
                >
                  <Icon icon="lucide:x" class="w-3 h-3" />
                </button>
              </div>
            </div>

            <!-- Progress Bar -->
            <div class="w-full bg-boba-900 rounded-full h-1.5 overflow-hidden">
              <div
                :class="[
                  'h-1.5 transition-all duration-150',
                  progressBarClass(job.status)
                ]"
                :style="{ width: `${job.status === 'completed' ? 100 : job.percent}%` }"
              ></div>
            </div>

            <!-- Metrics Footer -->
            <div class="grid grid-cols-2 gap-x-2 gap-y-0.5 text-[10px] font-mono text-slate-400">
              <div class="truncate">
                Baris: <strong class="text-emerald-300">{{ formatNumber(job.rowsAffected) }}</strong>
              </div>
              <div class="text-right truncate">
                <template v-if="job.status === 'running' && job.rowsPerSec > 0">
                  <strong class="text-amber-300">{{ formatNumber(job.rowsPerSec) }}</strong>/dtk
                </template>
                <template v-else>
                  {{ job.percent }}%
                </template>
              </div>
              <div class="truncate">
                Data: <strong class="text-slate-200">{{ formatBytes(job.bytesRead) }}</strong> / {{ formatBytes(job.totalBytes) }}
              </div>
              <div class="text-right truncate">
                <span v-if="job.elapsedMs > 0">{{ formatDuration(job.elapsedMs) }}</span>
                <span v-if="job.status === 'running' && estimateEta(job)">
                  • sisa {{ estimateEta(job) }}
                </span>
              </div>
              <div v-if="job.statementsFailed > 0" class="col-span-2 text-rose-300 truncate">
                {{ formatNumber(job.statementsFailed) }} {{ job.mode === 'csv' ? 'baris' : 'statement' }} dilewati (lihat log)
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <AppErrorLogModal />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import WindowControls from './WindowControls.vue';
import AppErrorLogModal from './AppErrorLogModal.vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDbImportQueueStore } from '../stores/dbImportQueueStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { formatDuration } from '../utils/formatDuration.js';
import type {
  DbConnectionConfig,
  DbTableMeta,
  DbImportRequest,
  DbImportJobInfo,
  DbImportStatus,
  ScannedImportFile,
  CsvImportPreview,
} from '../types/index.js';

interface DraftImportItem {
  uid: string;
  path: string;
  name: string;
  size: number;
  kind: 'sql' | 'csv';
  isGzip: boolean;
  selected: boolean;
  targetTable: string;
  delimiter: string;
  hasHeader: boolean;
  emptyAsNull: boolean;
  batchRows: number;
}

const props = defineProps<{
  windowKey: string;
}>();

const importStore = useDbImportQueueStore();
const dialogStore = useDialogStore();
const logViewerStore = useLogViewerStore();

const loadingContext = ref(true);
const refreshingSchema = ref(false);
const dbConfig = ref<DbConnectionConfig | null>(null);
const activeDb = ref<string | undefined>(undefined);
const tables = ref<DbTableMeta[]>([]);

const draftItems = ref<DraftImportItem[]>([]);
const selectedDraftUid = ref<string>('');

const onError = ref<'stop' | 'skip'>('stop');
const disableFkChecks = ref(true);
const bulkLoad = ref(true);
const maxConcurrentFiles = ref(1);
const parallelWorkers = ref(2);
const starting = ref(false);

const previewLoading = ref(false);
const csvPreview = ref<CsvImportPreview | null>(null);
const csvPreviewPath = ref('');

let unlistenContext: UnlistenFn | null = null;
let uidCounter = 0;

const currentDbName = computed(() => activeDb.value || dbConfig.value?.database || 'default');
const isSqlite = computed(() => dbConfig.value?.engine === 'sqlite');
const isPostgres = computed(() => dbConfig.value?.engine === 'postgres');

const effectiveWorkers = computed(() => (bulkLoad.value && !isSqlite.value ? parallelWorkers.value : 1));
const estimatedTotalConnections = computed(() => maxConcurrentFiles.value * effectiveWorkers.value);

const bulkLoadHint = computed(() => {
  if (isSqlite.value) {
    return 'SQLite: memakai transaksi besar dan PRAGMA kecepatan (synchronous/journal) sementara selama import.';
  }
  if (isPostgres.value) {
    return 'PostgreSQL: CSV memakai COPY FROM STDIN native; SQL memakai batch besar & koneksi paralel.';
  }
  return 'MySQL/MariaDB: batch dinamis mengikuti @@max_allowed_packet (hingga 16 MB), skip SAVEPOINT di mode Berhenti, dan commit per 128 MB.';
});

const enabledDraftItems = computed(() => draftItems.value.filter(i => i.selected));
const allDraftSelected = computed(
  () => draftItems.value.length > 0 && enabledDraftItems.value.length === draftItems.value.length
);
const totalDraftBytes = computed(() =>
  enabledDraftItems.value.reduce((acc, i) => acc + (i.size || 0), 0)
);
const selectedDraftItem = computed(
  () => draftItems.value.find(i => i.uid === selectedDraftUid.value) || null
);
const missingCsvTargetCount = computed(
  () => enabledDraftItems.value.filter(i => i.kind === 'csv' && !i.targetTable.trim()).length
);
const csvDraftCount = computed(() => draftItems.value.filter(i => i.kind === 'csv').length);
const tableNameSet = computed(() => new Set(tables.value.map(t => t.name.toLowerCase())));

function tableExists(name: string): boolean {
  const n = name.trim().toLowerCase();
  return n.length > 0 && tableNameSet.value.has(n);
}

const jobFilterTab = ref<'active' | 'completed'>('active');

function jobSortRank(status: DbImportJobInfo['status']): number {
  switch (status) {
    case 'running':
      return 0;
    case 'reconnecting':
      return 1;
    case 'paused':
      return 2;
    case 'error':
      return 3;
    case 'queued':
      return 4;
    case 'cancelled':
      return 5;
    case 'completed':
      return 6;
    default:
      return 7;
  }
}

const windowJobs = computed(() => importStore.jobsForWindow(props.windowKey));
const activeWindowJobs = computed(() =>
  windowJobs.value
    .filter(j => j.status !== 'completed')
    .sort((a, b) => jobSortRank(a.status) - jobSortRank(b.status))
);
const completedWindowJobs = computed(() =>
  windowJobs.value.filter(j => j.status === 'completed')
);
const displayedWindowJobs = computed(() =>
  jobFilterTab.value === 'active' ? activeWindowJobs.value : completedWindowJobs.value
);
const windowRunningCount = computed(
  () => windowJobs.value.filter(j => j.status === 'running' || j.status === 'reconnecting').length
);
const windowQueuedCount = computed(() => windowJobs.value.filter(j => j.status === 'queued').length);
const windowCompletedCount = computed(
  () => windowJobs.value.filter(j => j.status === 'completed').length
);
const windowActiveOrQueuedCount = computed(
  () =>
    windowJobs.value.filter(
      j => j.status === 'queued' || j.status === 'running' || j.status === 'reconnecting'
    ).length
);
const windowFinishedCount = computed(
  () =>
    windowJobs.value.filter(
      j => j.status === 'completed' || j.status === 'cancelled' || j.status === 'error'
    ).length
);
const windowRowsPerSec = computed(() =>
  windowJobs.value
    .filter(j => j.status === 'running')
    .reduce((acc, j) => acc + (j.rowsPerSec || 0), 0)
);
const windowBytesRead = computed(() =>
  windowJobs.value.reduce((acc, j) => acc + Math.min(j.totalBytes || 0, j.bytesRead || 0), 0)
);
const windowTotalBytes = computed(() =>
  windowJobs.value.reduce((acc, j) => acc + (j.totalBytes || 0), 0)
);
const windowTotalRows = computed(() =>
  windowJobs.value.reduce((acc, j) => acc + (j.rowsAffected || 0), 0)
);
const windowTotalElapsedMs = computed(() => {
  const intervals: Array<[number, number]> = [];
  let fallbackSum = 0;
  for (const j of windowJobs.value) {
    const dur = j.elapsedMs || 0;
    if (dur <= 0) continue;
    if (j.startedAtMs && j.startedAtMs > 0) {
      intervals.push([j.startedAtMs, j.startedAtMs + dur]);
    } else {
      fallbackSum += dur;
    }
  }
  if (intervals.length === 0) return fallbackSum;
  intervals.sort((a, b) => a[0] - b[0]);
  let mergedTotal = 0;
  let [curStart, curEnd] = intervals[0]!;
  for (let i = 1; i < intervals.length; i++) {
    const [s, e] = intervals[i]!;
    if (s <= curEnd) {
      if (e > curEnd) curEnd = e;
    } else {
      mergedTotal += curEnd - curStart;
      curStart = s;
      curEnd = e;
    }
  }
  mergedTotal += curEnd - curStart;
  return mergedTotal + fallbackSum;
});
const windowOverallPercent = computed(() => {
  if (windowJobs.value.length === 0) return 0;
  if (windowTotalBytes.value > 0) {
    return Math.min(100, Math.round((windowBytesRead.value / windowTotalBytes.value) * 100));
  }
  const sum = windowJobs.value.reduce((acc, j) => acc + (j.percent || 0), 0);
  return Math.round(sum / windowJobs.value.length);
});
const hasProblemJob = computed(() =>
  windowJobs.value.some(j => j.status === 'error' || j.statementsFailed > 0)
);

function matchTableName(inferred: string): string {
  if (!inferred) return '';
  const exact = tables.value.find(t => t.name.toLowerCase() === inferred.toLowerCase());
  return exact ? exact.name : inferred;
}

function appendScannedFiles(files: ScannedImportFile[]) {
  const existing = new Set(draftItems.value.map(d => d.path.toLowerCase()));
  let added = 0;
  let skipped = 0;
  for (const f of files) {
    if (existing.has(f.path.toLowerCase())) {
      skipped += 1;
      continue;
    }
    existing.add(f.path.toLowerCase());
    uidCounter += 1;
    const item: DraftImportItem = {
      uid: `draft_${Date.now()}_${uidCounter}`,
      path: f.path,
      name: f.name,
      size: f.size,
      kind: f.kind,
      isGzip: f.isGzip,
      selected: true,
      targetTable: f.kind === 'csv' ? matchTableName(f.inferredTable) : '',
      delimiter: ',',
      hasHeader: true,
      emptyAsNull: true,
      batchRows: 2000,
    };
    draftItems.value.push(item);
    if (!selectedDraftUid.value) {
      selectedDraftUid.value = item.uid;
    }
    added += 1;
  }
  if (added === 0 && skipped > 0) {
    dialogStore.showToast('Semua file yang dipilih sudah ada di daftar antrian.', 'info', 2500);
  } else if (added > 0) {
    const extra = skipped > 0 ? ` (${skipped} duplikat dilewati)` : '';
    dialogStore.showToast(`${added} file ditambahkan ke antrian${extra}.`, 'success', 2500);
  }
}

function isTarGzName(name: string): boolean {
  const lower = name.toLowerCase();
  return lower.endsWith('.tar.gz') || lower.endsWith('.tgz');
}

async function addFiles() {
  try {
    const paths = await tauriBridge.fsPickFiles(
      undefined,
      'Pilih File Dump SQL (.tar.gz / .sql / .sql.gz) atau CSV',
      [
        { name: 'SQL, Arsip & CSV Dump', extensions: ['sql', 'gz', 'tgz', 'csv'] },
        { name: 'SQL & Arsip Tar Gzip', extensions: ['sql', 'gz', 'tgz'] },
        { name: 'CSV Data', extensions: ['csv', 'gz'] },
      ],
      true
    );
    if (!paths || paths.length === 0) return;
    const scanned = await tauriBridge.dbmsImportInspectFiles(paths);
    if (scanned.length === 0) {
      dialogStore.showToast(
        'Tidak ada file .tar.gz, .tgz, .sql, .sql.gz, .csv, atau .csv.gz valid yang dipilih.',
        'warning',
        3500
      );
      return;
    }
    appendScannedFiles(scanned);
  } catch (err: any) {
    dialogStore.showToast(`Gagal memilih file: ${err?.message || err}`, 'error', 3500);
  }
}

async function addFolder() {
  try {
    const folder = await tauriBridge.fsPickFolder(
      undefined,
      'Pilih Folder Berisi File Dump (.tar.gz / .sql / .sql.gz / .csv / .csv.gz)'
    );
    if (!folder) return;
    const scanned = await tauriBridge.dbmsImportScanFolder(folder);
    if (scanned.length === 0) {
      dialogStore.showToast(
        'Folder ini tidak berisi file .tar.gz, .tgz, .sql, .sql.gz, .csv, atau .csv.gz.',
        'warning',
        3500
      );
      return;
    }
    appendScannedFiles(scanned);
  } catch (err: any) {
    dialogStore.showToast(`Gagal memindai folder: ${err?.message || err}`, 'error', 3500);
  }
}

function toggleSelectAllDraft() {
  const next = !allDraftSelected.value;
  for (const item of draftItems.value) {
    item.selected = next;
  }
}

function clearDraft() {
  draftItems.value = [];
  selectedDraftUid.value = '';
  csvPreview.value = null;
}

function removeDraftItem(uid: string) {
  draftItems.value = draftItems.value.filter(i => i.uid !== uid);
  if (selectedDraftUid.value === uid) {
    selectedDraftUid.value = draftItems.value[0]?.uid || '';
  }
}

function moveDraftItem(idx: number, delta: number) {
  const target = idx + delta;
  if (target < 0 || target >= draftItems.value.length) return;
  const copy = [...draftItems.value];
  const [moved] = copy.splice(idx, 1);
  if (!moved) return;
  copy.splice(target, 0, moved);
  draftItems.value = copy;
}

let csvPreviewSeq = 0;

async function loadCsvPreview(item: DraftImportItem) {
  const seq = ++csvPreviewSeq;
  previewLoading.value = true;
  try {
    const delim = item.delimiter === '\\t' ? '\t' : item.delimiter;
    const preview = await tauriBridge.dbmsImportPreviewCsv(item.path, delim);
    if (seq !== csvPreviewSeq) return;
    csvPreview.value = preview;
    csvPreviewPath.value = item.path;
  } catch (err: any) {
    if (seq !== csvPreviewSeq) return;
    dialogStore.showToast(`Gagal membaca preview CSV: ${err?.message || err}`, 'error', 3500);
  } finally {
    if (seq === csvPreviewSeq) {
      previewLoading.value = false;
    }
  }
}

function applyCsvSettingsToAll(source: DraftImportItem) {
  let updated = 0;
  for (const item of draftItems.value) {
    if (item.kind === 'csv' && item.uid !== source.uid) {
      item.delimiter = source.delimiter;
      item.hasHeader = source.hasHeader;
      item.emptyAsNull = source.emptyAsNull;
      item.batchRows = source.batchRows;
      updated += 1;
    }
  }
  if (updated > 0) {
    dialogStore.showToast(`Pengaturan CSV diterapkan ke ${updated} file CSV lainnya.`, 'success', 2500);
  }
}

async function onConcurrencyChange() {
  if (isSqlite.value) {
    maxConcurrentFiles.value = 1;
  } else if (maxConcurrentFiles.value >= 2 && parallelWorkers.value > 1) {
    parallelWorkers.value = 1;
    dialogStore.showToast(
      'Koneksi paralel per file disesuaikan ke 1 agar total koneksi tetap aman (bisa diubah manual).',
      'info',
      3200
    );
  }
  try {
    await importStore.setConcurrency(props.windowKey, maxConcurrentFiles.value);
  } catch (err: any) {
    dialogStore.showToast(`Gagal mengubah batas paralel: ${err?.message || err}`, 'error', 3000);
  }
}

async function reloadTablesFromDb() {
  if (!dbConfig.value) return;
  refreshingSchema.value = true;
  try {
    const overview = await tauriBridge.dbmsGetSchemaOverview(dbConfig.value, activeDb.value);
    tables.value = overview.tables || [];
  } catch (err: any) {
    dialogStore.showToast(`Gagal memuat ulang skema: ${err?.message || err}`, 'error', 3000);
  } finally {
    refreshingSchema.value = false;
  }
}

async function startQueue() {
  if (!dbConfig.value || enabledDraftItems.value.length === 0) return;

  if (missingCsvTargetCount.value > 0) {
    const firstMissing = enabledDraftItems.value.find(
      i => i.kind === 'csv' && !i.targetTable.trim()
    );
    if (firstMissing) {
      selectedDraftUid.value = firstMissing.uid;
    }
    dialogStore.showToast(
      `Lengkapi nama tabel target untuk ${missingCsvTargetCount.value} file CSV terlebih dahulu.`,
      'warning',
      3500
    );
    return;
  }

  starting.value = true;
  try {
    const now = Date.now();
    const requests: DbImportRequest[] = enabledDraftItems.value.map((item, idx) => {
      const base: DbImportRequest = {
        importId: `imp_${now}_${idx}_${Math.random().toString(36).slice(2, 7)}`,
        selectedDb: activeDb.value || dbConfig.value?.database || undefined,
        filePath: item.path,
        disableFkChecks: disableFkChecks.value,
        onError: onError.value,
        mode: item.kind,
        bulkLoad: bulkLoad.value,
        parallelWorkers: effectiveWorkers.value,
      };
      if (item.kind === 'csv') {
        base.targetTable = item.targetTable.trim();
        base.csvDelimiter = item.delimiter === '\\t' ? '\t' : item.delimiter;
        base.csvHasHeader = item.hasHeader;
        base.csvEmptyAsNull = item.emptyAsNull;
        base.csvBatchRows = Math.max(100, Math.min(20000, Number(item.batchRows) || 2000));
      }
      return base;
    });

    const enqueued = await importStore.enqueueBatch({
      windowKey: props.windowKey,
      config: dbConfig.value,
      requests,
      maxConcurrentFiles: isSqlite.value ? 1 : maxConcurrentFiles.value,
    });

    const dispatchedPaths = new Set(enqueued.map(j => j.filePath.toLowerCase()));
    const skippedCount = requests.length - enqueued.length;
    draftItems.value = draftItems.value.filter(i => !dispatchedPaths.has(i.path.toLowerCase()));
    selectedDraftUid.value = draftItems.value[0]?.uid || '';
    const extra = skippedCount > 0 ? ` (${skippedCount} dilewati karena sedang antri/berjalan)` : '';
    dialogStore.showToast(`${enqueued.length} file dimasukkan ke antrian import${extra}.`, 'success', 3000);
  } catch (err: any) {
    dialogStore.showToast(`Gagal memulai antrian import: ${err?.message || err}`, 'error', 4500);
  } finally {
    starting.value = false;
  }
}

function openLogs(initialFilter: 'error' | 'import' | 'all', filePath?: string) {
  logViewerStore.open({
    initialFilter,
    filePath: filePath || undefined,
    title: initialFilter === 'error' ? 'Log Error Database Import' : 'Log Aktivitas Database Import',
  });
}

function statusLabel(status: DbImportStatus): string {
  switch (status) {
    case 'queued': return 'Antri';
    case 'running': return 'Berjalan';
    case 'reconnecting': return 'Reconnect';
    case 'paused': return 'Jeda';
    case 'completed': return 'Selesai';
    case 'cancelled': return 'Batal';
    case 'error': return 'Error';
    default: return status;
  }
}

function statusBadgeClass(status: DbImportStatus): string {
  switch (status) {
    case 'queued': return 'bg-slate-800/80 text-slate-300 border-slate-600/60';
    case 'running': return 'bg-sky-950 text-sky-300 border-sky-600/60';
    case 'reconnecting': return 'bg-amber-950 text-amber-300 border-amber-500/60';
    case 'paused': return 'bg-indigo-950 text-indigo-300 border-indigo-500/60';
    case 'completed': return 'bg-emerald-950 text-emerald-300 border-emerald-600/60';
    case 'cancelled': return 'bg-slate-900 text-slate-400 border-slate-700';
    case 'error': return 'bg-rose-950 text-rose-300 border-rose-500/60';
    default: return 'bg-boba-900 text-slate-300 border-boba-700';
  }
}

function progressBarClass(status: DbImportStatus): string {
  switch (status) {
    case 'completed': return 'bg-emerald-500';
    case 'reconnecting': return 'bg-amber-500';
    case 'paused': return 'bg-indigo-400';
    case 'error': return 'bg-rose-500';
    case 'cancelled': return 'bg-slate-600';
    case 'queued': return 'bg-slate-700';
    default: return 'bg-gradient-to-r from-sky-500 to-emerald-400';
  }
}

function estimateEta(job: DbImportJobInfo): string {
  if (!job.totalBytes || !job.bytesRead || job.bytesRead >= job.totalBytes) return '';
  const startBytes = job.runStartBytes || 0;
  const startMs = job.runStartElapsedMs || 0;
  const deltaBytes = job.bytesRead - startBytes;
  const deltaMs = job.elapsedMs - startMs;
  if (deltaBytes <= 0 || deltaMs < 2000) return '';
  const bytesPerMs = deltaBytes / deltaMs;
  if (bytesPerMs <= 0) return '';
  const remainingMs = (job.totalBytes - job.bytesRead) / bytesPerMs;
  if (!Number.isFinite(remainingMs) || remainingMs <= 0) return '';
  return formatDuration(remainingMs);
}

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

onMounted(async () => {
  importStore.setToastScope(props.windowKey);
  await importStore.ensureListener();
  try {
    const ctx = await tauriBridge.dbmsGetImportWindowContext(props.windowKey);
    if (ctx) {
      dbConfig.value = ctx.config;
      activeDb.value = ctx.activeDb || ctx.config.database || undefined;
      tables.value = ctx.tables || [];
      if (ctx.config.engine === 'sqlite') {
        maxConcurrentFiles.value = 1;
        parallelWorkers.value = 1;
      } else if (ctx.maxConcurrentFiles >= 1) {
        maxConcurrentFiles.value = Math.min(4, ctx.maxConcurrentFiles);
        if (maxConcurrentFiles.value >= 2) {
          parallelWorkers.value = 1;
        }
      }
    }
  } catch (err) {
    console.warn('Gagal memuat context import window:', err);
  } finally {
    loadingContext.value = false;
  }

  try {
    unlistenContext = await tauriBridge.onDbmsImportWindowContext((ctx) => {
      if (ctx.windowKey === props.windowKey) {
        dbConfig.value = ctx.config;
        activeDb.value = ctx.activeDb || ctx.config.database || undefined;
        tables.value = ctx.tables || [];
        if (ctx.config.engine === 'sqlite') {
          maxConcurrentFiles.value = 1;
          parallelWorkers.value = 1;
        } else if (ctx.maxConcurrentFiles >= 1) {
          maxConcurrentFiles.value = Math.min(4, ctx.maxConcurrentFiles);
        }
      }
    });
  } catch {
    // Ignore outside Tauri
  }
});

onUnmounted(() => {
  if (unlistenContext) {
    unlistenContext();
    unlistenContext = null;
  }
});
</script>
