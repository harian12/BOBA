<template>
  <div class="h-screen w-screen bg-[#07090e] text-slate-100 font-sans flex flex-col select-none overflow-hidden box-border">
    <!-- Custom Frameless Window Titlebar -->
    <header
      data-tauri-drag-region="deep"
      class="h-9 bg-boba-950 border-b border-boba-800 flex items-center justify-between pl-3 pr-0 shrink-0 select-none cursor-default"
    >
      <div class="flex items-center space-x-2.5 truncate">
        <div class="w-5 h-5 rounded bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400 shrink-0 pointer-events-none">
          <Icon icon="lucide:arrow-left-right" class="w-3.5 h-3.5" />
        </div>
        <span class="text-xs font-bold text-slate-100 pointer-events-none">
          BOBA Database Migration
        </span>
        <span v-if="sourceConfig" class="text-slate-600 pointer-events-none">|</span>
        <span
          v-if="sourceConfig"
          class="px-1.5 py-0.2 rounded bg-indigo-950 border border-indigo-700/60 text-indigo-300 text-[10px] font-mono uppercase font-bold pointer-events-none"
        >
          {{ sourceConfig.engine }}
        </span>
        <span v-if="sourceConfig" class="text-xs font-mono text-slate-300 truncate pointer-events-none">
          {{ sourceConfig.name }} (<strong class="text-sky-300">{{ sourceDbLabel }}</strong>)
          <span class="text-slate-500 mx-1">→</span>
          <strong :class="targetConfig ? 'text-emerald-300' : 'text-slate-500'">
            {{ targetConfig ? `${targetConfig.name} (${targetDbLabel || '?'})` : 'Pilih Target' }}
          </strong>
        </span>
      </div>

      <div data-tauri-drag-region="false" class="flex items-center h-full">
        <WindowControls />
      </div>
    </header>

    <!-- Loading Context -->
    <div v-if="loadingContext" class="flex-1 flex items-center justify-center text-slate-400 text-xs space-x-2">
      <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin text-indigo-400" />
      <span>Memuat konfigurasi migrasi...</span>
    </div>

    <!-- Missing Context -->
    <div v-else-if="!sourceConfig" class="flex-1 flex flex-col items-center justify-center text-slate-400 text-xs space-y-2 p-6 text-center">
      <Icon icon="lucide:database-zap" class="w-8 h-8 text-amber-400" />
      <p class="text-slate-200 font-semibold">Konfigurasi koneksi sumber tidak ditemukan</p>
      <p v-if="contextError" class="text-rose-300 bg-rose-950/60 border border-rose-800/50 rounded px-3 py-1.5 font-mono text-[11px] max-w-xl break-all">
        {{ contextError }}
      </p>
      <p class="text-slate-400 max-w-md">
        Tutup window ini lalu klik tombol <strong>Migrasi</strong> dari tab database yang aktif di window utama BOBA.
      </p>
    </div>

    <!-- Main Workspace -->
    <div v-else class="flex-1 min-h-0 grid grid-cols-12 gap-3 p-3 overflow-hidden">
      <!-- LEFT PANEL: Endpoint & Object Selection (7 cols) -->
      <div class="col-span-7 min-h-0 bg-boba-900/90 border border-boba-800 rounded-xl p-4 flex flex-col space-y-3 overflow-hidden">
        <!-- Source & Target Selector Cards -->
        <div class="grid grid-cols-11 gap-2 items-stretch shrink-0">
          <!-- Source A -->
          <div class="col-span-5 p-2.5 bg-boba-950/90 border border-sky-800/40 rounded-lg space-y-2">
            <div class="flex items-center justify-between">
              <span class="text-[10px] font-semibold uppercase tracking-wider text-sky-400 flex items-center space-x-1">
                <Icon icon="lucide:database" class="w-3 h-3" />
                <span>Sumber (Server A)</span>
              </span>
              <span class="text-[10px] font-mono text-slate-400 truncate max-w-[120px]">{{ sourceConfig.host || 'Local' }}</span>
            </div>
            <div class="text-xs font-semibold text-slate-100 truncate">{{ sourceConfig.name }}</div>
            <div class="flex items-center space-x-1.5">
              <input
                v-if="isSqlite"
                v-model="sourceDb"
                type="text"
                readonly
                class="flex-1 min-w-0 px-2 py-1 bg-boba-900 border border-boba-800 rounded text-[11px] font-mono text-slate-300"
              />
              <select
                v-else-if="sourceDatabases.length > 0"
                v-model="sourceDb"
                @change="loadSourceObjects"
                class="flex-1 min-w-0 px-2 py-1 bg-boba-900 border border-boba-750 rounded text-[11px] font-mono text-sky-200 focus:outline-none focus:border-sky-500"
              >
                <option v-for="db in sourceDatabases" :key="db" :value="db">{{ db }}</option>
              </select>
              <input
                v-else
                v-model="sourceDb"
                type="text"
                placeholder="Nama database sumber"
                @keyup.enter="loadSourceObjects"
                @change="loadSourceObjects"
                class="flex-1 min-w-0 px-2 py-1 bg-boba-900 border border-boba-750 rounded text-[11px] font-mono text-sky-200 focus:outline-none focus:border-sky-500"
              />
              <button
                type="button"
                :disabled="loadingObjects"
                @click="loadSourceObjects"
                class="p-1.5 rounded bg-boba-800 hover:bg-boba-700 text-sky-300 transition shrink-0 disabled:opacity-50"
                title="Muat ulang daftar objek sumber"
              >
                <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', loadingObjects ? 'animate-spin' : '']" />
              </button>
            </div>
          </div>

          <!-- Arrow -->
          <div class="col-span-1 flex items-center justify-center">
            <div class="w-7 h-7 rounded-full bg-indigo-950/70 border border-indigo-700/50 flex items-center justify-center text-indigo-300">
              <Icon icon="lucide:arrow-right" class="w-4 h-4" />
            </div>
          </div>

          <!-- Target B -->
          <div class="col-span-5 p-2.5 bg-boba-950/90 border border-emerald-800/40 rounded-lg space-y-2">
            <div class="flex items-center justify-between">
              <span class="text-[10px] font-semibold uppercase tracking-wider text-emerald-400 flex items-center space-x-1">
                <Icon icon="lucide:server" class="w-3 h-3" />
                <span>Target (Server B)</span>
              </span>
              <span v-if="targetConfig" class="text-[10px] font-mono text-slate-400 truncate max-w-[120px]">
                {{ targetConfig.host || 'Local' }}
              </span>
            </div>
            <select
              v-model="targetConnectionId"
              @change="onTargetConnectionChange"
              class="w-full px-2 py-1 bg-boba-900 border border-boba-750 rounded text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
            >
              <option value="" disabled>-- Pilih koneksi target --</option>
              <option
                v-for="conn in availableConnections"
                :key="conn.id"
                :value="conn.id"
                :disabled="!isCompatibleEngine(conn.engine)"
              >
                {{ conn.name }} [{{ conn.engine.toUpperCase() }}]{{ !isCompatibleEngine(conn.engine) ? ' (beda engine)' : '' }}{{ conn.id === sourceConfig.id ? ' (koneksi sama)' : '' }}
              </option>
            </select>
            <div class="flex items-center space-x-1.5">
              <template v-if="isSqlite">
                <input
                  v-model="targetDb"
                  type="text"
                  placeholder="Path file SQLite target (.db / .sqlite)"
                  class="flex-1 min-w-0 px-2 py-1 bg-boba-900 border border-boba-750 rounded text-[11px] font-mono text-emerald-200 focus:outline-none focus:border-emerald-500"
                />
                <button
                  type="button"
                  @click="pickTargetSqliteFile"
                  class="p-1.5 rounded bg-boba-800 hover:bg-boba-700 text-emerald-300 transition shrink-0"
                  title="Pilih file SQLite target"
                >
                  <Icon icon="lucide:folder-open" class="w-3.5 h-3.5" />
                </button>
              </template>
              <template v-else>
                <div ref="targetDbPickerRef" class="relative flex-1 min-w-0">
                  <input
                    v-model="targetDb"
                    type="text"
                    placeholder="Nama database target"
                    @focus="handleTargetDbFocus"
                    @input="handleTargetDbInput"
                    @keydown.enter="targetDbDropdownOpen = false"
                    :class="[
                      'w-full py-1 pl-2 bg-boba-900 border border-boba-750 rounded text-[11px] font-mono text-emerald-200 focus:outline-none focus:border-emerald-500',
                      targetDatabases.length > 0 ? 'pr-6' : 'pr-2'
                    ]"
                  />
                  <button
                    v-if="targetDatabases.length > 0"
                    type="button"
                    @click="toggleTargetDbDropdown"
                    class="absolute right-1 top-1/2 -translate-y-1/2 p-0.5 text-slate-400 hover:text-emerald-300 rounded transition"
                    title="Tampilkan daftar database target"
                  >
                    <Icon
                      icon="lucide:chevron-down"
                      :class="['w-3.5 h-3.5 transition-transform duration-150', targetDbDropdownOpen ? 'rotate-180 text-emerald-300' : '']"
                    />
                  </button>

                  <!-- Custom searchable dropdown (replaces native datalist which hides all options when input is pre-filled in WebView2) -->
                  <div
                    v-if="targetDbDropdownOpen && targetDatabases.length > 0"
                    class="absolute left-0 right-0 top-full mt-1 bg-[#111622] border border-emerald-700/60 rounded-lg shadow-2xl z-40 overflow-hidden"
                  >
                    <div class="px-2 py-1 bg-[#0b0f18] border-b border-boba-800 flex items-center justify-between text-[10px] text-slate-400">
                      <span>{{ filteredTargetDatabases.length }} / {{ targetDatabases.length }} database</span>
                      <button
                        v-if="targetDbFilterActive && targetDb.trim()"
                        type="button"
                        @click="targetDbFilterActive = false"
                        class="text-emerald-400 hover:text-emerald-300 hover:underline"
                      >
                        Tampilkan semua
                      </button>
                    </div>
                    <div class="max-h-48 overflow-y-auto divide-y divide-boba-850/60 font-mono text-[11px]">
                      <button
                        v-if="targetDb.trim() && !targetDbExactExists && createTargetDb"
                        type="button"
                        @click="selectTargetDb(targetDb.trim())"
                        class="w-full px-2.5 py-1.5 text-left flex items-center space-x-1.5 text-amber-200 bg-amber-950/30 hover:bg-amber-950/60 transition"
                      >
                        <Icon icon="lucide:plus-circle" class="w-3 h-3 text-amber-400 shrink-0" />
                        <span class="truncate">Buat baru: <strong>{{ targetDb.trim() }}</strong></span>
                      </button>
                      <button
                        v-for="db in filteredTargetDatabases"
                        :key="db"
                        type="button"
                        @click="selectTargetDb(db)"
                        :class="[
                          'w-full px-2.5 py-1.5 text-left flex items-center justify-between transition',
                          targetDb.trim() === db
                            ? 'bg-emerald-950/70 text-emerald-200 font-semibold'
                            : 'text-slate-200 hover:bg-boba-800/80 hover:text-white'
                        ]"
                      >
                        <span class="truncate">{{ db }}</span>
                        <Icon v-if="targetDb.trim() === db" icon="lucide:check" class="w-3 h-3 text-emerald-400 shrink-0" />
                      </button>
                      <div
                        v-if="filteredTargetDatabases.length === 0"
                        class="px-2.5 py-2 text-[10px] text-slate-500 font-sans italic text-center"
                      >
                        Tidak ada database yang cocok.
                      </div>
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  :disabled="!targetConfig || testingTarget"
                  @click="testTargetAndLoadDbs"
                  class="px-2 py-1 rounded bg-boba-800 hover:bg-boba-700 text-emerald-300 text-[10px] font-semibold flex items-center space-x-1 transition shrink-0 disabled:opacity-50"
                  title="Tes koneksi target & muat daftar database"
                >
                  <Icon :icon="testingTarget ? 'lucide:loader-2' : 'lucide:plug-zap'" :class="['w-3 h-3', testingTarget ? 'animate-spin' : '']" />
                  <span>Cek</span>
                </button>
              </template>
            </div>
          </div>
        </div>

        <!-- Inline Guard / Target Status -->
        <div
          v-if="validationError"
          class="px-2.5 py-1.5 rounded-lg bg-rose-950/60 border border-rose-700/60 text-rose-200 text-[11px] flex items-center space-x-2 shrink-0"
        >
          <Icon icon="lucide:shield-alert" class="w-3.5 h-3.5 text-rose-400 shrink-0" />
          <span>{{ validationError }}</span>
        </div>
        <div
          v-else-if="targetCheckMessage"
          class="px-2.5 py-1.5 rounded-lg bg-emerald-950/40 border border-emerald-700/50 text-emerald-200 text-[11px] flex items-center space-x-2 shrink-0"
        >
          <Icon icon="lucide:check-circle-2" class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
          <span>{{ targetCheckMessage }}</span>
        </div>

        <!-- Object Warnings (e.g. skipped partitions / virtual tables) -->
        <div
          v-if="objects?.warnings && objects.warnings.length > 0"
          class="px-2.5 py-1.5 rounded-lg bg-amber-950/40 border border-amber-700/50 text-amber-200 text-[10px] space-y-0.5 shrink-0 max-h-16 overflow-y-auto"
        >
          <div v-for="(w, wi) in objects.warnings" :key="wi" class="flex items-start space-x-1.5">
            <Icon icon="lucide:alert-triangle" class="w-3 h-3 text-amber-400 shrink-0 mt-0.5" />
            <span>{{ w }}</span>
          </div>
        </div>

        <!-- Object Category Tabs -->
        <div class="flex items-center justify-between gap-2 border-b border-boba-800 pb-2 shrink-0 flex-wrap">
          <div class="flex items-center space-x-1">
            <button
              v-for="cat in objectTabs"
              :key="cat.key"
              type="button"
              :disabled="dataMode === 'data_only' && cat.key !== 'tables'"
              @click="activeObjectTab = cat.key"
              :class="[
                'px-2.5 py-1 rounded-md text-[11px] font-medium flex items-center space-x-1.5 transition',
                activeObjectTab === cat.key
                  ? 'bg-indigo-600/25 border border-indigo-500/60 text-indigo-200'
                  : 'bg-boba-950/60 border border-transparent text-slate-400 hover:text-slate-200 hover:bg-boba-800/70',
                dataMode === 'data_only' && cat.key !== 'tables' ? 'opacity-40 cursor-not-allowed' : ''
              ]"
            >
              <Icon :icon="cat.icon" class="w-3 h-3" />
              <span>{{ cat.label }}</span>
              <span class="px-1 rounded bg-boba-950/80 text-[10px] font-mono text-slate-300">
                {{ cat.selectedCount }}/{{ cat.totalCount }}
              </span>
            </button>
          </div>
          <div class="flex items-center space-x-1.5 text-[11px]">
            <button
              type="button"
              :disabled="loadingObjects || (dataMode === 'data_only' && activeObjectTab !== 'tables')"
              @click="selectAllCurrentTab(true)"
              class="px-2 py-0.5 rounded bg-boba-800 hover:bg-boba-700 text-slate-300 transition disabled:opacity-40"
            >
              Pilih Semua
            </button>
            <button
              type="button"
              :disabled="loadingObjects || (dataMode === 'data_only' && activeObjectTab !== 'tables')"
              @click="selectAllCurrentTab(false)"
              class="px-2 py-0.5 rounded bg-boba-800 hover:bg-boba-700 text-slate-400 transition disabled:opacity-40"
            >
              Kosongkan
            </button>
          </div>
        </div>

        <!-- Search Input -->
        <div class="relative shrink-0">
          <Icon icon="lucide:search" class="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
          <input
            v-model="objectSearch"
            type="text"
            :placeholder="`Cari ${activeObjectTab}...`"
            class="w-full pl-8 pr-3 py-1.5 bg-boba-950 border border-boba-800 rounded-lg text-xs text-slate-100 focus:outline-none focus:border-indigo-500"
          />
        </div>

        <!-- Checklist Content -->
        <div class="flex-1 min-h-0 overflow-y-auto bg-boba-950/70 border border-boba-800 rounded-lg p-2 space-y-1">
          <div v-if="loadingObjects" class="h-full flex items-center justify-center text-slate-400 text-xs space-x-2">
            <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin text-indigo-400" />
            <span>Membaca tabel, view, trigger, routine, dan event dari sumber...</span>
          </div>
          <div v-else-if="inspectError" class="p-4 text-xs text-rose-300 flex flex-col items-center justify-center space-y-2 text-center">
            <Icon icon="lucide:alert-circle" class="w-6 h-6 text-rose-400" />
            <span>{{ inspectError }}</span>
            <button
              type="button"
              @click="loadSourceObjects"
              class="px-3 py-1 rounded bg-boba-800 hover:bg-boba-700 text-slate-200 text-[11px]"
            >
              Coba Lagi
            </button>
          </div>
          <div
            v-else-if="activeObjectTab === 'routines' && objects && !objects.supportsRoutines"
            class="p-6 text-center text-xs text-slate-400"
          >
            Engine <strong>{{ sourceConfig.engine.toUpperCase() }}</strong> tidak memiliki stored routines (functions/procedures).
          </div>
          <div
            v-else-if="activeObjectTab === 'events' && objects && !objects.supportsEvents"
            class="p-6 text-center text-xs text-slate-400"
          >
            Engine <strong>{{ sourceConfig.engine.toUpperCase() }}</strong> tidak memiliki scheduled events native (khusus MySQL/MariaDB).
          </div>
          <div v-else-if="filteredCurrentItems.length === 0" class="p-6 text-center text-xs text-slate-500">
            Tidak ada {{ activeObjectTab }} yang ditemukan.
          </div>
          <template v-else>
            <label
              v-for="item in filteredCurrentItems"
              :key="itemKey(activeObjectTab, item)"
              class="flex items-center justify-between px-2.5 py-1.5 rounded-md hover:bg-boba-800/70 cursor-pointer text-xs transition"
            >
              <div class="flex items-center space-x-2.5 min-w-0">
                <input
                  type="checkbox"
                  :checked="isItemSelected(activeObjectTab, item)"
                  @change="toggleItem(activeObjectTab, item)"
                  class="rounded border-boba-700 bg-boba-900 text-indigo-500 focus:ring-indigo-500/40"
                />
                <span class="font-mono text-slate-200 truncate">{{ item.name }}</span>
              </div>
              <div class="flex items-center space-x-2 shrink-0 ml-2">
                <span
                  v-if="item.extra"
                  class="px-1.5 py-0.2 rounded bg-boba-900 border border-boba-750 text-[10px] font-mono text-slate-400"
                >
                  {{ item.extra }}
                </span>
                <span
                  v-if="activeObjectTab === 'tables' && item.estimatedRows != null"
                  class="text-[10px] font-mono text-sky-400 tabular-nums"
                >
                  ~{{ Number(item.estimatedRows).toLocaleString('id-ID') }} baris
                </span>
              </div>
            </label>
          </template>
        </div>

        <!-- Bottom Selection Summary -->
        <div class="flex items-center justify-between text-[11px] text-slate-400 shrink-0">
          <span v-if="dataMode === 'data_only'">
            Dipilih: <strong class="text-slate-200">{{ selectedTables.length }}</strong> tabel
            <span class="text-slate-500">(mode Data Saja mengabaikan views/triggers/routines/events)</span>
          </span>
          <span v-else>
            Dipilih: <strong class="text-slate-200">{{ selectedTables.length }}</strong> tabel,
            <strong class="text-slate-200">{{ selectedViews.length }}</strong> view,
            <strong class="text-slate-200">{{ selectedTriggers.length }}</strong> trigger,
            <strong class="text-slate-200">{{ selectedRoutines.length }}</strong> routine,
            <strong class="text-slate-200">{{ selectedEvents.length }}</strong> event
          </span>
          <span class="font-mono text-emerald-400/90 flex items-center space-x-1">
            <Icon icon="lucide:zap" class="w-3 h-3" />
            <span>In-Memory Stream (0 B disk)</span>
          </span>
        </div>
      </div>

      <!-- RIGHT PANEL: Options & Live Progress (5 cols) -->
      <div class="col-span-5 min-h-0 flex flex-col gap-3 overflow-hidden">
        <!-- Options Card (collapsible so progress & logs get full height) -->
        <div
          :class="[
            'bg-boba-900/90 border border-boba-800 rounded-xl shrink-0 flex flex-col min-h-0 transition-colors',
            settingsCollapsed ? 'px-3.5 py-2.5' : 'p-3.5 max-h-[56%]'
          ]"
        >
          <button
            type="button"
            @click="settingsCollapsed = !settingsCollapsed"
            class="w-full flex items-center justify-between gap-2 text-left shrink-0 group"
            :title="settingsCollapsed ? 'Tampilkan pengaturan migrasi' : 'Sembunyikan pengaturan migrasi agar log lebih luas'"
          >
            <div class="flex items-center space-x-1.5 min-w-0">
              <Icon icon="lucide:sliders-horizontal" class="w-3.5 h-3.5 text-indigo-400 shrink-0" />
              <h3 class="text-xs font-bold text-slate-100 uppercase tracking-wider shrink-0">
                Pengaturan Migrasi
              </h3>
              <span
                v-if="settingsCollapsed"
                class="px-1.5 py-0.5 rounded bg-boba-950 border border-boba-800 text-[10px] font-mono text-slate-400 truncate"
              >
                {{ compactSettingsSummary }}
              </span>
            </div>
            <div class="flex items-center space-x-1.5 shrink-0 text-[10px] text-slate-400 group-hover:text-slate-200 transition">
              <span v-if="!settingsCollapsed" class="font-mono text-slate-500">Same-engine</span>
              <span>{{ settingsCollapsed ? 'Tampilkan' : 'Sembunyikan' }}</span>
              <Icon
                icon="lucide:chevron-down"
                :class="['w-3.5 h-3.5 transition-transform duration-150', settingsCollapsed ? '' : 'rotate-180']"
              />
            </div>
          </button>

          <div v-show="!settingsCollapsed" class="mt-2.5 space-y-2.5 overflow-y-auto pr-1 min-h-0">
            <!-- Data Mode -->
            <div class="space-y-1">
              <label class="text-[10px] font-semibold uppercase tracking-wider text-slate-400">Mode Migrasi</label>
              <div class="grid grid-cols-3 gap-1.5">
                <button
                  v-for="m in dataModeOptions"
                  :key="m.value"
                  type="button"
                  @click="dataMode = m.value"
                  :class="[
                    'px-2 py-1 rounded-lg text-[11px] font-medium border transition text-center',
                    dataMode === m.value
                      ? 'bg-indigo-600/25 border-indigo-500/70 text-indigo-200'
                      : 'bg-boba-950 border-boba-800 text-slate-400 hover:text-slate-200'
                  ]"
                >
                  {{ m.label }}
                </button>
              </div>
            </div>

            <!-- Conflict Policy -->
            <div class="space-y-1">
              <label class="text-[10px] font-semibold uppercase tracking-wider text-slate-400">Jika Tabel Sudah Ada di Target</label>
              <select
                v-model="conflictMode"
                class="w-full h-8 px-2.5 bg-boba-950 border border-boba-750 rounded-lg text-xs text-slate-100 focus:outline-none focus:border-indigo-500 transition"
              >
                <option value="drop_recreate" :disabled="dataMode === 'data_only'">
                  Drop &amp; Recreate (Hapus tabel lama &amp; buat ulang){{ dataMode === 'data_only' ? ' — tidak tersedia di Data Saja' : '' }}
                </option>
                <option value="truncate">Truncate (Kosongkan isi tabel lalu isi baru)</option>
                <option value="append">Append (Tambahkan baris ke tabel yang ada)</option>
                <option value="append_ignore">Append Ignore (Tambahkan &amp; lewati duplikat)</option>
                <option value="skip_existing">Skip Existing (Lewati tabel yang sudah ada)</option>
              </select>
              <p v-if="isDestructiveConflict" class="text-[10px] text-amber-300/90 flex items-center space-x-1">
                <Icon icon="lucide:alert-triangle" class="w-3 h-3 shrink-0" />
                <span>Mode ini dapat menghapus data lama di database target.</span>
              </p>
            </div>

            <!-- Checkboxes -->
            <div class="grid grid-cols-2 gap-x-3 gap-y-1 text-[11px] text-slate-300">
              <label class="flex items-center space-x-2 cursor-pointer select-none">
                <input v-model="disableFkChecks" type="checkbox" class="rounded border-boba-700 bg-boba-950 text-indigo-500 accent-indigo-500" />
                <span>Disable FK Checks</span>
              </label>
              <label v-if="isMysql" class="flex items-center space-x-2 cursor-pointer select-none">
                <input v-model="stripDefiner" type="checkbox" class="rounded border-boba-700 bg-boba-950 text-indigo-500 accent-indigo-500" />
                <span>Hapus DEFINER</span>
              </label>
              <label v-if="isPostgres" class="flex items-center space-x-2 cursor-pointer select-none">
                <input v-model="resetPgSequences" type="checkbox" class="rounded border-boba-700 bg-boba-950 text-indigo-500 accent-indigo-500" />
                <span>Reset Sequence PG</span>
              </label>
              <label class="flex items-center space-x-2 cursor-pointer select-none">
                <input v-model="createTargetDb" type="checkbox" class="rounded border-boba-700 bg-boba-950 text-indigo-500 accent-indigo-500" />
                <span>Buat DB Target</span>
              </label>
              <label class="flex items-center space-x-2 cursor-pointer select-none">
                <input v-model="continueOnError" type="checkbox" class="rounded border-boba-700 bg-boba-950 text-indigo-500 accent-indigo-500" />
                <span>Lanjut bila error</span>
              </label>
            </div>

            <!-- Tuning Controls -->
            <div class="space-y-2 pt-2 border-t border-boba-800/80">
              <div class="flex items-center justify-between gap-2">
                <span class="text-[10px] font-semibold uppercase tracking-wider text-slate-400">Tuning Performa</span>
                <div class="flex items-center space-x-2">
                  <button
                    v-if="isCustomTuning"
                    type="button"
                    @click="resetTuningDefaults"
                    class="text-[10px] text-indigo-400 hover:text-indigo-300 hover:underline transition"
                  >
                    Reset default
                  </button>
                  <button
                    type="button"
                    @click="showTuningHelp = !showTuningHelp"
                    class="px-1.5 py-0.5 rounded bg-boba-950 border border-boba-800 hover:border-boba-700 text-[10px] text-slate-400 hover:text-slate-200 flex items-center space-x-1 transition"
                    :title="showTuningHelp ? 'Sembunyikan penjelasan parameter' : 'Lihat penjelasan & dampak Paralel, Batch, dan Max Stmt'"
                  >
                    <Icon icon="lucide:help-circle" class="w-2.5 h-2.5" />
                    <span>{{ showTuningHelp ? 'Tutup info' : 'Info' }}</span>
                    <Icon
                      icon="lucide:chevron-down"
                      :class="['w-2.5 h-2.5 transition-transform duration-150', showTuningHelp ? 'rotate-180' : '']"
                    />
                  </button>
                </div>
              </div>

              <div class="grid grid-cols-12 gap-2">
                <!-- Paralel (1-8) Stepper -->
                <div class="col-span-3 space-y-1">
                  <label
                    class="text-[10px] text-slate-400 flex items-center space-x-1 cursor-help truncate"
                    title="Jumlah tabel yang dimigrasikan bersamaan (1 worker = 1 koneksi sumber + target). SQLite selalu 1."
                  >
                    <span>Paralel</span>
                    <Icon icon="lucide:info" class="w-2.5 h-2.5 text-slate-500 shrink-0" />
                  </label>
                  <div
                    :class="[
                      'h-8 flex items-center bg-boba-950 border border-boba-750 rounded-lg overflow-hidden focus-within:border-indigo-500 transition',
                      isSqlite ? 'opacity-50' : ''
                    ]"
                  >
                    <button
                      type="button"
                      :disabled="isSqlite || effectiveConcurrency <= 1"
                      @click="stepConcurrency(-1)"
                      class="w-6 h-full flex items-center justify-center text-slate-400 hover:text-white hover:bg-boba-800 disabled:opacity-30 disabled:hover:bg-transparent transition shrink-0 text-xs"
                      title="Kurangi paralel"
                    >
                      −
                    </button>
                    <input
                      v-model.number="concurrency"
                      :disabled="isSqlite"
                      @blur="clampTuningValues"
                      @keydown.enter="clampTuningValues"
                      type="text"
                      inputmode="numeric"
                      class="w-full min-w-0 h-full bg-transparent text-center text-xs font-mono text-slate-100 focus:outline-none"
                      aria-label="Paralel (1 sampai 8)"
                    />
                    <button
                      type="button"
                      :disabled="isSqlite || effectiveConcurrency >= 8"
                      @click="stepConcurrency(1)"
                      class="w-6 h-full flex items-center justify-center text-slate-400 hover:text-white hover:bg-boba-800 disabled:opacity-30 disabled:hover:bg-transparent transition shrink-0 text-xs"
                      title="Tambah paralel"
                    >
                      +
                    </button>
                  </div>
                </div>

                <!-- Batch (50-10000) -->
                <div class="col-span-4 space-y-1">
                  <label
                    class="text-[10px] text-slate-400 flex items-center space-x-1 cursor-help truncate"
                    title="Jumlah baris per perintah INSERT/batch (50–10.000). Default 1.000."
                  >
                    <span>Batch (50–10k)</span>
                    <Icon icon="lucide:info" class="w-2.5 h-2.5 text-slate-500 shrink-0" />
                  </label>
                  <div class="h-8 flex items-center bg-boba-950 border border-boba-750 rounded-lg px-2 focus-within:border-indigo-500 transition">
                    <input
                      v-model.number="batchRows"
                      @blur="clampTuningValues"
                      @keydown.enter="clampTuningValues"
                      type="text"
                      inputmode="numeric"
                      class="w-full min-w-0 bg-transparent text-xs font-mono text-slate-100 focus:outline-none"
                      placeholder="1000"
                      aria-label="Batch baris (50 sampai 10000)"
                    />
                    <span class="text-[9.5px] font-mono text-slate-500 pl-1 shrink-0 select-none">baris</span>
                  </div>
                </div>

                <!-- Max Stmt (Select) -->
                <div class="col-span-5 space-y-1">
                  <label
                    class="text-[10px] text-slate-400 flex items-center space-x-1 cursor-help truncate"
                    title="Batas ukuran per statement INSERT. Wajib tidak melebihi max_allowed_packet server MySQL/MariaDB target."
                  >
                    <span>Max Stmt</span>
                    <Icon icon="lucide:info" class="w-2.5 h-2.5 text-slate-500 shrink-0" />
                  </label>
                  <select
                    v-model.number="maxStmtKb"
                    class="w-full h-8 px-2 bg-boba-950 border border-boba-750 rounded-lg text-xs font-mono text-slate-100 focus:outline-none focus:border-indigo-500 transition"
                  >
                    <option v-for="opt in maxStmtOptions" :key="opt.value" :value="opt.value">
                      {{ opt.label }}
                    </option>
                  </select>
                </div>
              </div>

              <!-- High-Load Warning -->
              <div
                v-if="isAggressiveTuning"
                class="px-2.5 py-1.5 rounded-lg bg-amber-950/50 border border-amber-700/60 text-[10px] text-amber-200 flex items-start space-x-1.5 leading-snug"
              >
                <Icon icon="lucide:alert-triangle" class="w-3 h-3 text-amber-400 shrink-0 mt-0.5" />
                <span>
                  Nilai tinggi (Paralel {{ effectiveConcurrency }}, Batch {{ effectiveBatchRows.toLocaleString('id-ID') }}) berisiko menghabiskan RAM server &amp; masuk swap. Untuk server ≤ 4 GB RAM, disarankan Paralel 1–2 &amp; Batch 500–1000.
                </span>
              </div>

              <!-- Tuning Explanation & Impact (hidden by default) -->
              <div
                v-if="showTuningHelp"
                class="p-2 rounded-lg bg-boba-950/70 border border-boba-800/80 text-[10px] leading-snug text-slate-400 space-y-1"
              >
                <div class="flex items-start gap-1.5">
                  <span class="px-1 py-0.2 rounded bg-sky-950/80 border border-sky-800/60 text-sky-300 font-mono text-[9px] shrink-0 mt-0.5">Paralel</span>
                  <span>Tabel diproses bersamaan{{ isSqlite ? ' (SQLite: 1)' : '' }}. Makin tinggi = makin cepat, tapi CPU/RAM/I/O &amp; koneksi server naik (risiko <em>too many connections</em> / lag).</span>
                </div>
                <div class="flex items-start gap-1.5">
                  <span class="px-1 py-0.2 rounded bg-emerald-950/80 border border-emerald-800/60 text-emerald-300 font-mono text-[9px] shrink-0 mt-0.5">Batch</span>
                  <span>Baris per <code class="text-slate-300">INSERT</code>. Makin besar = round-trip lebih hemat, tapi RAM, durasi lock, &amp; beban retry/rollback ikut besar.</span>
                </div>
                <div class="flex items-start gap-1.5">
                  <span class="px-1 py-0.2 rounded bg-indigo-950/80 border border-indigo-800/60 text-indigo-300 font-mono text-[9px] shrink-0 mt-0.5">Max Stmt</span>
                  <span>Batas ukuran 1 <code class="text-slate-300">INSERT</code> (MB/KB, bukan GB). Melebihi <code class="text-slate-300">max_allowed_packet</code> target dapat membuat paket ditolak.</span>
                </div>
              </div>
            </div>

            <!-- Primary CTA -->
            <button
              type="button"
              :disabled="!canStart || starting"
              @click="confirmModalOpen = true"
              class="w-full py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 disabled:bg-boba-800 disabled:text-slate-500 text-white text-xs font-bold flex items-center justify-center space-x-2 transition shadow"
            >
              <Icon :icon="starting ? 'lucide:loader-2' : 'lucide:play'" :class="['w-4 h-4', starting ? 'animate-spin' : '']" />
              <span>{{ starting ? 'Memulai Migrasi...' : 'Mulai Migrasi ke Target' }}</span>
            </button>
          </div>
        </div>

        <!-- Live Progress & Logs Card -->
        <div class="flex-1 min-h-0 bg-boba-900/90 border border-boba-800 rounded-xl p-3.5 flex flex-col space-y-2 overflow-hidden">
          <div class="flex items-center justify-between shrink-0">
            <div class="flex items-center space-x-1.5">
              <h3 class="text-xs font-bold text-slate-100 uppercase tracking-wider flex items-center space-x-1.5">
                <Icon icon="lucide:activity" class="w-3.5 h-3.5 text-emerald-400" />
                <span>Progres &amp; Log Migrasi</span>
              </h3>
              <span
                v-if="latestJob && latestJob.objectLogs.length > 0"
                class="px-1.5 py-0.2 rounded bg-boba-950 border border-boba-800 text-[10px] font-mono text-slate-400"
              >
                {{ latestJob.objectLogs.length }} log
              </span>
            </div>
            <button
              v-if="hasFinishedJobs"
              type="button"
              :disabled="actionPending"
              @click="handleClearFinished"
              class="text-[10px] text-slate-400 hover:text-slate-200 hover:underline disabled:opacity-50"
            >
              Bersihkan Selesai
            </button>
          </div>

          <div v-if="!latestJob" class="flex-1 flex flex-col items-center justify-center text-slate-500 text-xs text-center p-4 space-y-1.5">
            <Icon icon="lucide:arrow-left-right" class="w-6 h-6 text-slate-600" />
            <span>Belum ada proses migrasi berjalan untuk database ini.</span>
          </div>

          <template v-else>
            <!-- Active Job Summary -->
            <div class="p-2.5 bg-boba-950/90 border border-boba-800 rounded-lg space-y-1.5 shrink-0">
              <div class="flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center space-x-1.5">
                    <span :class="['px-1.5 py-0.2 rounded text-[10px] font-mono uppercase font-bold', statusBadgeClass(latestJob.status)]">
                      {{ statusLabel(latestJob.status) }}
                    </span>
                    <span class="px-1.5 py-0.2 rounded bg-boba-900 border border-boba-750 text-[10px] font-mono text-indigo-300">
                      {{ phaseLabel(latestJob.phase) }}
                    </span>
                  </div>
                  <div class="text-[11px] text-slate-300 truncate mt-1" :title="latestJob.message">
                    {{ latestJob.message }}
                  </div>
                </div>
                <span class="text-sm font-mono font-bold text-sky-300 tabular-nums shrink-0">{{ latestJob.percent }}%</span>
              </div>

              <!-- Progress Bar -->
              <div class="w-full h-2 rounded-full bg-boba-800 overflow-hidden">
                <div
                  :class="['h-full transition-all duration-300', progressBarClass(latestJob.status)]"
                  :style="{ width: `${Math.max(2, latestJob.percent)}%` }"
                ></div>
              </div>

              <!-- Metrics -->
              <div class="grid grid-cols-4 gap-1.5 text-[10px] font-mono text-slate-400">
                <div>
                  <span class="block text-slate-500">Objek</span>
                  <span class="text-slate-200">{{ latestJob.completedObjects }}/{{ latestJob.totalObjects }}</span>
                </div>
                <div>
                  <span class="block text-slate-500">Baris</span>
                  <span class="text-slate-200">{{ Number(latestJob.migratedRows).toLocaleString('id-ID') }}</span>
                </div>
                <div>
                  <span class="block text-slate-500">Streamed</span>
                  <span class="text-slate-200">{{ formatBytes(latestJob.bytesStreamed) }}</span>
                </div>
                <div>
                  <span class="block text-slate-500">Waktu</span>
                  <span class="text-slate-200">{{ formatDuration(latestJob.elapsedMs) }}</span>
                </div>
              </div>

              <!-- Controls -->
              <div class="flex items-center space-x-2 pt-1">
                <button
                  v-if="latestJob.status === 'running' || latestJob.status === 'reconnecting'"
                  type="button"
                  :disabled="actionPending"
                  @click="handlePause(latestJob.id)"
                  class="px-2.5 py-1 rounded bg-amber-900/60 hover:bg-amber-800/70 disabled:opacity-50 border border-amber-700/60 text-amber-200 text-[11px] font-semibold flex items-center space-x-1 transition"
                >
                  <Icon icon="lucide:pause" class="w-3 h-3" />
                  <span>Jeda</span>
                </button>
                <button
                  v-if="(latestJob.status === 'paused' || latestJob.status === 'error') && latestJob.canResume"
                  type="button"
                  :disabled="actionPending"
                  @click="handleResume(latestJob.id)"
                  class="px-2.5 py-1 rounded bg-emerald-900/60 hover:bg-emerald-800/70 disabled:opacity-50 border border-emerald-700/60 text-emerald-200 text-[11px] font-semibold flex items-center space-x-1 transition"
                >
                  <Icon icon="lucide:play" class="w-3 h-3" />
                  <span>Lanjutkan</span>
                </button>
                <button
                  v-if="latestJob.status === 'running' || latestJob.status === 'reconnecting' || latestJob.status === 'paused'"
                  type="button"
                  :disabled="actionPending"
                  @click="handleCancel(latestJob.id)"
                  class="px-2.5 py-1 rounded bg-rose-900/60 hover:bg-rose-800/70 disabled:opacity-50 border border-rose-700/60 text-rose-200 text-[11px] font-semibold flex items-center space-x-1 transition"
                >
                  <Icon icon="lucide:square" class="w-3 h-3" />
                  <span>Batal</span>
                </button>
                <button
                  v-if="latestJob.status === 'error' || latestJob.status === 'cancelled' || latestJob.status === 'completed'"
                  type="button"
                  :disabled="actionPending"
                  @click="handleRemove(latestJob.id)"
                  class="px-2.5 py-1 rounded bg-boba-800 hover:bg-boba-700 disabled:opacity-50 border border-boba-700 text-slate-300 text-[11px] font-semibold flex items-center space-x-1 transition"
                >
                  <Icon icon="lucide:trash-2" class="w-3 h-3" />
                  <span>Tutup</span>
                </button>
                <span v-if="latestJob.rowsPerSec > 0 && latestJob.status === 'running'" class="ml-auto text-[10px] font-mono text-emerald-400">
                  {{ Number(latestJob.rowsPerSec).toLocaleString('id-ID') }} baris/dtk
                </span>
              </div>
            </div>

            <!-- Per-object Log -->
            <div
              ref="logContainerRef"
              class="flex-1 min-h-0 overflow-y-auto bg-boba-950/70 border border-boba-800 rounded-lg p-2 space-y-1 font-mono text-[10px]"
            >
              <div v-if="latestJob.objectLogs.length === 0" class="text-slate-500 text-center py-4 font-sans">
                Menunggu hasil objek...
              </div>
              <div
                v-for="(log, idx) in latestJob.objectLogs"
                :key="log.logKey ?? `${log.phase}-${log.objectType}-${log.name}-${idx}`"
                class="flex items-start space-x-2 px-1.5 py-1 rounded hover:bg-boba-900/70"
              >
                <span :class="['shrink-0 font-bold uppercase w-14', logStatusClass(log.status)]">
                  {{ log.status }}
                </span>
                <span class="shrink-0 text-slate-500">[{{ log.objectType }}]</span>
                <span
                  :class="[
                    'text-slate-200 min-w-0',
                    log.status === 'error' || log.status === 'warning'
                      ? 'break-words whitespace-normal'
                      : 'truncate'
                  ]"
                  :title="`${log.name} — ${log.message}`"
                >
                  <strong>{{ log.name }}</strong>: {{ log.message }}
                </span>
              </div>
            </div>
          </template>
        </div>
      </div>
    </div>

    <!-- Safety Confirmation Modal -->
    <div
      v-if="confirmModalOpen"
      class="fixed inset-0 z-50 bg-black/75 backdrop-blur-xs flex items-center justify-center p-4"
      @click.self="confirmModalOpen = false"
    >
      <div class="w-full max-w-lg bg-boba-900 border border-boba-700 rounded-xl shadow-2xl overflow-hidden">
        <div class="px-4 py-3 border-b border-boba-800 flex items-center space-x-2 bg-boba-950">
          <Icon
            :icon="isDestructiveConflict ? 'lucide:alert-triangle' : 'lucide:shield-check'"
            :class="['w-4 h-4', isDestructiveConflict ? 'text-rose-400' : 'text-indigo-400']"
          />
          <h3 class="text-sm font-bold text-slate-100">Konfirmasi Migrasi Database</h3>
        </div>
        <div class="p-4 space-y-3 text-xs">
          <p class="text-slate-300">
            Pastikan tujuan migrasi sudah benar sebelum memulai streaming langsung:
          </p>
          <div class="p-3 bg-boba-950 border border-boba-800 rounded-lg space-y-2 font-mono">
            <div class="flex items-center justify-between gap-2">
              <span class="text-slate-500">Sumber (A):</span>
              <span class="text-sky-300 truncate">{{ sourceConfig?.name }} ({{ sourceDbLabel }})</span>
            </div>
            <div class="flex items-center justify-between gap-2">
              <span class="text-slate-500">Target (B):</span>
              <span class="text-emerald-300 font-bold truncate">{{ targetConfig?.name }} ({{ targetDbLabel }})</span>
            </div>
            <div class="flex items-center justify-between gap-2">
              <span class="text-slate-500">Host Target:</span>
              <span class="text-slate-200 truncate">{{ targetConfig?.host || 'Local SQLite' }}</span>
            </div>
            <div class="flex items-center justify-between gap-2">
              <span class="text-slate-500">Mode / Konflik:</span>
              <span class="text-amber-300">{{ dataMode }} • {{ conflictMode }}</span>
            </div>
          </div>

          <div v-if="dataMode === 'data_only'" class="text-[11px] text-slate-300">
            Objek: <strong>{{ selectedTables.length }}</strong> tabel (Data Saja).
          </div>
          <div v-else class="text-[11px] text-slate-300">
            Objek: <strong>{{ selectedTables.length }}</strong> tabel,
            <strong>{{ selectedViews.length }}</strong> view,
            <strong>{{ selectedTriggers.length }}</strong> trigger,
            <strong>{{ selectedRoutines.length }}</strong> routine,
            <strong>{{ selectedEvents.length }}</strong> event.
          </div>

          <div
            v-if="isDestructiveConflict"
            class="p-2.5 rounded-lg bg-rose-950/60 border border-rose-700/70 text-rose-200 text-[11px]"
          >
            <strong>Peringatan:</strong> Mode <code>{{ conflictMode }}</code> akan menghapus/mengosongkan tabel terkait di database target <strong>{{ targetDbLabel }}</strong>.
          </div>
        </div>
        <div class="px-4 py-3 border-t border-boba-800 bg-boba-950 flex items-center justify-end space-x-2">
          <button
            ref="cancelConfirmBtnRef"
            type="button"
            @click="confirmModalOpen = false"
            class="px-3 py-1.5 rounded-lg bg-boba-800 hover:bg-boba-700 text-slate-200 text-xs"
          >
            Batal
          </button>
          <button
            type="button"
            @click="startMigrationConfirmed"
            :class="[
              'px-4 py-1.5 rounded-lg text-white text-xs font-bold transition',
              isDestructiveConflict ? 'bg-rose-600 hover:bg-rose-500' : 'bg-indigo-600 hover:bg-indigo-500'
            ]"
          >
            Ya, Jalankan Migrasi
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import WindowControls from './WindowControls.vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDbMigrateQueueStore } from '../stores/dbMigrateQueueStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { formatDuration } from '../utils/formatDuration.js';
import type {
  DbConnectionConfig,
  DbMigrateConflictMode,
  DbMigrateDataMode,
  DbMigrateObjectItem,
  DbMigrateObjectsSummary,
  DbMigrateRoutineRef,
  DbMigrateStatus,
} from '../types/index.js';

const props = defineProps<{ windowKey: string }>();

const migrateQueueStore = useDbMigrateQueueStore();
const dialogStore = useDialogStore();

const loadingContext = ref(true);
const contextError = ref('');
const loadingObjects = ref(false);
const inspectError = ref('');
const sourceConfig = ref<DbConnectionConfig | null>(null);
const availableConnections = ref<DbConnectionConfig[]>([]);
const sourceDatabases = ref<string[]>([]);
const targetDatabases = ref<string[]>([]);
const sourceDb = ref('');
const targetConnectionId = ref('');
const targetDb = ref('');
const targetDbPickerRef = ref<HTMLElement | null>(null);
const targetDbDropdownOpen = ref(false);
const targetDbFilterActive = ref(false);
const testingTarget = ref(false);
const targetCheckMessage = ref('');

const targetDbExactExists = computed(() => {
  const desired = targetDb.value.trim();
  if (!desired) return false;
  return targetDatabases.value.some(
    d => d === desired || (isMysql.value && d.toLowerCase() === desired.toLowerCase())
  );
});

const filteredTargetDatabases = computed(() => {
  if (!targetDbFilterActive.value) return targetDatabases.value;
  const q = targetDb.value.trim().toLowerCase();
  if (!q) return targetDatabases.value;
  return targetDatabases.value.filter(d => d.toLowerCase().includes(q));
});

const objects = ref<DbMigrateObjectsSummary | null>(null);
type ObjectTabKey = 'tables' | 'views' | 'triggers' | 'routines' | 'events';
const activeObjectTab = ref<ObjectTabKey>('tables');
const objectSearch = ref('');

const selectedTables = ref<string[]>([]);
const selectedViews = ref<string[]>([]);
const selectedTriggers = ref<string[]>([]);
const selectedRoutines = ref<string[]>([]); // key: `${kind}:${name}`
const selectedEvents = ref<string[]>([]);

const dataMode = ref<DbMigrateDataMode>('structure_and_data');
const conflictMode = ref<DbMigrateConflictMode>('drop_recreate');
const disableFkChecks = ref(true);
const stripDefiner = ref(true);
const resetPgSequences = ref(true);
const createTargetDb = ref(true);
const continueOnError = ref(false);
const concurrency = ref(2);
const batchRows = ref(1000);
const maxStmtKb = ref(2048);
const showTuningHelp = ref(false);
const settingsCollapsed = ref(false);

const confirmModalOpen = ref(false);
const starting = ref(false);
const actionPending = ref(false);
const logContainerRef = ref<HTMLElement | null>(null);
const cancelConfirmBtnRef = ref<HTMLButtonElement | null>(null);
let inspectRequestSeq = 0;
let contextDisposed = false;

watch(dataMode, (mode) => {
  if (mode === 'data_only') {
    activeObjectTab.value = 'tables';
    if (conflictMode.value === 'drop_recreate') {
      conflictMode.value = 'truncate';
    }
  }
});

watch(confirmModalOpen, async (open) => {
  if (open) {
    await nextTick();
    cancelConfirmBtnRef.value?.focus();
  }
});

const maxStmtOptions = [
  { value: 256, label: '256 KB' },
  { value: 512, label: '512 KB' },
  { value: 1024, label: '1 MB (1024 KB)' },
  { value: 2048, label: '2 MB (Default)' },
  { value: 4096, label: '4 MB (4096 KB)' },
  { value: 8192, label: '8 MB (8192 KB)' },
  { value: 16384, label: '16 MB (16384 KB)' },
];

const effectiveConcurrency = computed(() => {
  if (isSqlite.value) return 1;
  const raw = String(concurrency.value ?? '').trim();
  const n = Number(raw);
  return raw !== '' && Number.isFinite(n) ? Math.min(8, Math.max(1, Math.round(n))) : 2;
});

const effectiveBatchRows = computed(() => {
  const raw = String(batchRows.value ?? '').trim();
  const n = Number(raw);
  return raw !== '' && Number.isFinite(n) ? Math.min(10000, Math.max(50, Math.round(n))) : 1000;
});

const isCustomTuning = computed(() => {
  const defaultConcurrency = isSqlite.value ? 1 : 2;
  return concurrency.value !== defaultConcurrency || batchRows.value !== 1000 || maxStmtKb.value !== 2048;
});

const compactSettingsSummary = computed(() => {
  const modeShort =
    dataMode.value === 'structure_and_data'
      ? 'Struktur+Data'
      : dataMode.value === 'structure_only'
        ? 'Struktur'
        : 'Data';
  const stmtLabel = maxStmtKb.value >= 1024 ? `${maxStmtKb.value / 1024} MB` : `${maxStmtKb.value} KB`;
  return `${modeShort} • P${effectiveConcurrency.value} • B${effectiveBatchRows.value} • ${stmtLabel}`;
});

const isAggressiveTuning = computed(() => {
  return (!isSqlite.value && effectiveConcurrency.value >= 4) || effectiveBatchRows.value >= 5000;
});

function stepConcurrency(delta: number) {
  if (isSqlite.value) return;
  const cur = Number(concurrency.value);
  const base = Number.isFinite(cur) && cur > 0 ? Math.round(cur) : 2;
  concurrency.value = Math.min(8, Math.max(1, base + delta));
}

function resetTuningDefaults() {
  concurrency.value = isSqlite.value ? 1 : 2;
  batchRows.value = 1000;
  maxStmtKb.value = 2048;
}

function clampTuningValues() {
  if (!isSqlite.value) {
    const rawC = String(concurrency.value ?? '').trim();
    const c = Number(rawC);
    concurrency.value = rawC !== '' && Number.isFinite(c) ? Math.min(8, Math.max(1, Math.round(c))) : 2;
  } else {
    concurrency.value = 1;
  }
  const rawB = String(batchRows.value ?? '').trim();
  const b = Number(rawB);
  batchRows.value = rawB !== '' && Number.isFinite(b) ? Math.min(10000, Math.max(50, Math.round(b))) : 1000;
  const rawM = String(maxStmtKb.value ?? '').trim();
  const m = Number(rawM);
  maxStmtKb.value = rawM !== '' && Number.isFinite(m) ? Math.min(16384, Math.max(256, Math.round(m))) : 2048;
}

const dataModeOptions: { value: DbMigrateDataMode; label: string }[] = [
  { value: 'structure_and_data', label: 'Struktur + Data' },
  { value: 'structure_only', label: 'Struktur Saja' },
  { value: 'data_only', label: 'Data Saja' },
];

function canonicalEngine(engine?: string): string {
  const e = (engine || '').toLowerCase();
  if (e === 'mariadb') return 'mysql';
  if (e === 'postgresql') return 'postgres';
  return e;
}

const isMysql = computed(() => canonicalEngine(sourceConfig.value?.engine) === 'mysql');
const isPostgres = computed(() => canonicalEngine(sourceConfig.value?.engine) === 'postgres');
const isSqlite = computed(() => canonicalEngine(sourceConfig.value?.engine) === 'sqlite');

function isCompatibleEngine(engine: string): boolean {
  if (!sourceConfig.value) return false;
  const src = canonicalEngine(sourceConfig.value.engine);
  const tgt = canonicalEngine(engine);
  return src === tgt && (src === 'mysql' || src === 'postgres' || src === 'sqlite');
}

const targetConfig = computed(() =>
  availableConnections.value.find(c => c.id === targetConnectionId.value) || null
);

const sourceDbLabel = computed(() => sourceDb.value || sourceConfig.value?.database || sourceConfig.value?.sqlite_path || '');
const targetDbLabel = computed(() => targetDb.value.trim() || targetConfig.value?.database || targetConfig.value?.sqlite_path || '');

const isDestructiveConflict = computed(() =>
  conflictMode.value === 'drop_recreate' || conflictMode.value === 'truncate'
);

const totalSelectedCount = computed(() => {
  const wantStruct = dataMode.value !== 'data_only';
  return (
    selectedTables.value.length +
    (wantStruct
      ? selectedViews.value.length +
        selectedTriggers.value.length +
        selectedRoutines.value.length +
        selectedEvents.value.length
      : 0)
  );
});

function normalizeHostClient(raw?: string | null): string {
  let h = (raw || '').trim().toLowerCase();
  if (!h) return '127.0.0.1';
  if (h.startsWith('[') && h.endsWith(']')) h = h.slice(1, -1);
  while (h.endsWith('.') && h.length > 1) h = h.slice(0, -1);
  if (h === 'localhost' || h === '::1' || h === '::ffff:127.0.0.1' || h === '0:0:0:0:0:0:0:1') {
    return '127.0.0.1';
  }
  return h;
}

function normalizeSshClient(cfg: DbConnectionConfig): string {
  if (!cfg.ssh_tunnel_enabled) return '';
  return (cfg.ssh_session_id || '').trim();
}

const validationError = computed(() => {
  if (!sourceConfig.value) return '';
  if (!targetConfig.value) return '';
  if (!isCompatibleEngine(targetConfig.value.engine)) {
    return `Engine tidak cocok (${sourceConfig.value.engine} → ${targetConfig.value.engine}). Pilih engine yang sama.`;
  }
  const sDb = sourceDbLabel.value.trim();
  const tDb = targetDbLabel.value.trim();
  if (!tDb) return 'Isi nama database atau path file SQLite target.';
  if (isSqlite.value) {
    if (sDb.replace(/\\/g, '/').toLowerCase() === tDb.replace(/\\/g, '/').toLowerCase()) {
      return 'File SQLite sumber dan target sama persis.';
    }
  } else {
    const defaultPort = isPostgres.value ? 5432 : 3306;
    const sameConn = sourceConfig.value.id === targetConfig.value.id;
    const sameEndpoint =
      normalizeHostClient(sourceConfig.value.host) === normalizeHostClient(targetConfig.value.host) &&
      (sourceConfig.value.port || defaultPort) === (targetConfig.value.port || defaultPort) &&
      normalizeSshClient(sourceConfig.value) === normalizeSshClient(targetConfig.value);
    const sameDb = sDb === tDb;
    if ((sameConn || sameEndpoint) && sameDb) {
      return `Sumber dan target mengarah ke database yang sama ('${tDb}'). Ubah nama database target atau pilih server lain.`;
    }
  }
  return '';
});

const windowJobs = computed(() => migrateQueueStore.jobsForWindow(props.windowKey));
const latestJob = computed(() => windowJobs.value[0] || null);
const hasFinishedJobs = computed(() =>
  windowJobs.value.some(j => j.status === 'completed' || j.status === 'cancelled' || j.status === 'error')
);

const canStart = computed(() =>
  Boolean(
    sourceConfig.value &&
      targetConfig.value &&
      !validationError.value &&
      totalSelectedCount.value > 0 &&
      !(latestJob.value && (latestJob.value.status === 'running' || latestJob.value.status === 'reconnecting'))
  )
);

const objectTabs = computed(() => [
  {
    key: 'tables' as ObjectTabKey,
    label: 'Tabel',
    icon: 'lucide:table-2',
    selectedCount: selectedTables.value.length,
    totalCount: objects.value?.tables.length || 0,
  },
  {
    key: 'views' as ObjectTabKey,
    label: 'Views',
    icon: 'lucide:eye',
    selectedCount: selectedViews.value.length,
    totalCount: objects.value?.views.length || 0,
  },
  {
    key: 'triggers' as ObjectTabKey,
    label: 'Triggers',
    icon: 'lucide:zap',
    selectedCount: selectedTriggers.value.length,
    totalCount: objects.value?.triggers.length || 0,
  },
  {
    key: 'routines' as ObjectTabKey,
    label: 'Routines',
    icon: 'lucide:code-2',
    selectedCount: selectedRoutines.value.length,
    totalCount: objects.value?.routines.length || 0,
  },
  {
    key: 'events' as ObjectTabKey,
    label: 'Events',
    icon: 'lucide:calendar-clock',
    selectedCount: selectedEvents.value.length,
    totalCount: objects.value?.events.length || 0,
  },
]);

function listForTab(tab: ObjectTabKey): DbMigrateObjectItem[] {
  if (!objects.value) return [];
  return objects.value[tab] || [];
}

function itemKey(tab: ObjectTabKey, item: DbMigrateObjectItem): string {
  if (tab === 'routines') {
    const kind = (item.extra || item.objectType || 'FUNCTION').toUpperCase();
    return `${kind}:${item.name}`;
  }
  return item.name;
}

function selectedRefForTab(tab: ObjectTabKey) {
  switch (tab) {
    case 'tables': return selectedTables;
    case 'views': return selectedViews;
    case 'triggers': return selectedTriggers;
    case 'routines': return selectedRoutines;
    case 'events': return selectedEvents;
  }
}

const filteredCurrentItems = computed(() => {
  const q = objectSearch.value.trim().toLowerCase();
  const list = listForTab(activeObjectTab.value);
  if (!q) return list;
  return list.filter(i => i.name.toLowerCase().includes(q) || (i.extra || '').toLowerCase().includes(q));
});

function isItemSelected(tab: ObjectTabKey, item: DbMigrateObjectItem): boolean {
  return selectedRefForTab(tab).value.includes(itemKey(tab, item));
}

function toggleItem(tab: ObjectTabKey, item: DbMigrateObjectItem) {
  const target = selectedRefForTab(tab);
  const k = itemKey(tab, item);
  if (target.value.includes(k)) {
    target.value = target.value.filter(x => x !== k);
  } else {
    target.value = [...target.value, k];
  }
}

function selectAllCurrentTab(select: boolean) {
  const target = selectedRefForTab(activeObjectTab.value);
  const items = filteredCurrentItems.value.map(i => itemKey(activeObjectTab.value, i));
  if (select) {
    const merged = new Set([...target.value, ...items]);
    target.value = Array.from(merged);
  } else {
    const drop = new Set(items);
    target.value = target.value.filter(x => !drop.has(x));
  }
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  let val = bytes;
  let i = 0;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  return `${val.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function statusLabel(status: DbMigrateStatus): string {
  switch (status) {
    case 'running': return 'Berjalan';
    case 'reconnecting': return 'Reconnect';
    case 'paused': return 'Dijeda';
    case 'completed': return 'Selesai';
    case 'cancelled': return 'Dibatalkan';
    case 'error': return 'Gagal';
  }
}

function statusBadgeClass(status: DbMigrateStatus): string {
  switch (status) {
    case 'running': return 'bg-sky-950 border border-sky-700/70 text-sky-300';
    case 'reconnecting': return 'bg-amber-950 border border-amber-700/70 text-amber-300';
    case 'paused': return 'bg-amber-950 border border-amber-700/70 text-amber-200';
    case 'completed': return 'bg-emerald-950 border border-emerald-700/70 text-emerald-300';
    case 'cancelled': return 'bg-boba-900 border border-boba-700 text-slate-400';
    case 'error': return 'bg-rose-950 border border-rose-700/70 text-rose-300';
  }
}

function progressBarClass(status: DbMigrateStatus): string {
  if (status === 'completed') return 'bg-emerald-500';
  if (status === 'error') return 'bg-rose-500';
  if (status === 'paused' || status === 'reconnecting') return 'bg-amber-500';
  if (status === 'cancelled') return 'bg-slate-600';
  return 'bg-indigo-500';
}

function phaseLabel(phase: string): string {
  const map: Record<string, string> = {
    prepare: 'Persiapan',
    structure: 'Struktur Tabel',
    data: 'Streaming Data',
    routines: 'Routines',
    views: 'Views',
    triggers: 'Triggers',
    events: 'Events',
    paused: 'Dijeda',
    done: 'Selesai',
    error: 'Error',
  };
  return map[phase] || phase;
}

function logStatusClass(status: string): string {
  if (status === 'ok') return 'text-emerald-400';
  if (status === 'skipped') return 'text-slate-400';
  if (status === 'warning') return 'text-amber-400';
  return 'text-rose-400';
}

async function loadSourceObjects() {
  if (!sourceConfig.value) return;
  const reqId = ++inspectRequestSeq;
  loadingObjects.value = true;
  inspectError.value = '';
  try {
    const res = await tauriBridge.dbmsInspectMigrateObjects(
      sourceConfig.value,
      isSqlite.value ? null : sourceDb.value || sourceConfig.value.database || null
    );
    // Discard stale out-of-order responses
    if (reqId !== inspectRequestSeq) return;
    objects.value = res;
    selectedTables.value = res.tables.map(t => t.name);
    selectedViews.value = res.views.map(v => v.name);
    selectedTriggers.value = res.triggers.map(t => t.name);
    selectedRoutines.value = res.routines.map(r => itemKey('routines', r));
    selectedEvents.value = res.events.map(e => e.name);
  } catch (err: any) {
    if (reqId !== inspectRequestSeq) return;
    inspectError.value = err?.message || String(err);
  } finally {
    if (reqId === inspectRequestSeq) {
      loadingObjects.value = false;
    }
  }
}

async function loadSourceDatabaseList(): Promise<boolean> {
  if (!sourceConfig.value || isSqlite.value) return false;
  try {
    const overview = await tauriBridge.dbmsGetSchemaOverview(sourceConfig.value, sourceDb.value || undefined);
    sourceDatabases.value = overview.databases || [];
    if (!sourceDb.value && overview.current_database) {
      sourceDb.value = overview.current_database;
      return true;
    }
  } catch {
    // Non-fatal; user still has active DB
  }
  return false;
}

function onTargetConnectionChange() {
  targetDatabases.value = [];
  targetDbDropdownOpen.value = false;
  targetDbFilterActive.value = false;
  targetCheckMessage.value = '';
  const conn = targetConfig.value;
  if (!conn) return;
  if (isSqlite.value) {
    targetDb.value = conn.sqlite_path || '';
  } else {
    targetDb.value = conn.database || sourceDb.value || '';
  }
}

function handleTargetDbFocus() {
  if (targetDatabases.value.length > 0) {
    targetDbFilterActive.value = false;
    targetDbDropdownOpen.value = true;
  }
}

function handleTargetDbInput() {
  if (targetDatabases.value.length > 0) {
    targetDbFilterActive.value = true;
    targetDbDropdownOpen.value = true;
  }
}

function toggleTargetDbDropdown() {
  if (targetDatabases.value.length === 0) return;
  targetDbFilterActive.value = false;
  targetDbDropdownOpen.value = !targetDbDropdownOpen.value;
}

function selectTargetDb(db: string) {
  targetDb.value = db;
  targetDbFilterActive.value = false;
  targetDbDropdownOpen.value = false;
  const exists = targetDatabases.value.some(
    d => d === db || (isMysql.value && d.toLowerCase() === db.toLowerCase())
  );
  if (exists) {
    targetCheckMessage.value = `Database target '${db}' dipilih (${targetDatabases.value.length} database tersedia).`;
  } else if (createTargetDb.value) {
    targetCheckMessage.value = `Database '${db}' akan dibuat otomatis saat migrasi dimulai.`;
  }
}

function handleWindowMousedown(e: MouseEvent) {
  if (!targetDbDropdownOpen.value) return;
  const el = targetDbPickerRef.value;
  if (el && !el.contains(e.target as Node)) {
    targetDbDropdownOpen.value = false;
  }
}

async function testTargetAndLoadDbs() {
  if (!targetConfig.value) return;
  testingTarget.value = true;
  targetCheckMessage.value = '';
  try {
    // Connect at server level so checking a brand-new DB (createTargetDb) still succeeds
    const serverCfg: DbConnectionConfig = isSqlite.value
      ? targetConfig.value
      : { ...targetConfig.value, database: undefined };
    const overview = await tauriBridge.dbmsGetSchemaOverview(serverCfg, undefined);
    targetDatabases.value = overview.databases || [];
    if (targetDatabases.value.length > 0) {
      targetDbFilterActive.value = false;
      targetDbDropdownOpen.value = true;
    } else {
      targetDbDropdownOpen.value = false;
    }
    const desired = targetDbLabel.value.trim();
    const exists = desired
      ? targetDatabases.value.some(d => d === desired || (isMysql.value && d.toLowerCase() === desired.toLowerCase()))
      : false;
    if (desired && !exists && createTargetDb.value) {
      targetCheckMessage.value = `Koneksi OK (${targetDatabases.value.length} DB). Database '${desired}' akan dibuat otomatis.`;
    } else {
      targetCheckMessage.value = `Koneksi target OK (${targetDatabases.value.length} database ditemukan).`;
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal cek koneksi target: ${err?.message || err}`, 'error', 4500);
  } finally {
    testingTarget.value = false;
  }
}

async function pickTargetSqliteFile() {
  try {
    const picked = await tauriBridge.fsPickSaveFile(
      `${sourceDb.value ? sourceDb.value.replace(/.*[\\/]/, '').replace(/\.(db|sqlite|sqlite3)$/i, '') : 'database'}_migrated.db`,
      undefined,
      'Pilih File SQLite Target',
      false,
      true
    );
    if (picked) {
      targetDb.value = picked;
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal memilih file: ${err?.message || err}`, 'error', 4000);
  }
}

async function startMigrationConfirmed() {
  confirmModalOpen.value = false;
  if (!canStart.value || !sourceConfig.value || !targetConfig.value) return;
  clampTuningValues();
  starting.value = true;
  try {
    const rowHints: Record<string, number> = {};
    for (const t of objects.value?.tables || []) {
      if (t.estimatedRows != null && t.estimatedRows > 0) {
        rowHints[t.name] = t.estimatedRows;
      }
    }
    const wantStruct = dataMode.value !== 'data_only';
    const routines: DbMigrateRoutineRef[] = wantStruct
      ? selectedRoutines.value.map(key => {
          const sep = key.indexOf(':');
          const kind = sep > 0 ? (key.slice(0, sep) as 'FUNCTION' | 'PROCEDURE') : 'FUNCTION';
          const name = sep > 0 ? key.slice(sep + 1) : key;
          return { name, kind };
        })
      : [];

    await migrateQueueStore.startMigration(sourceConfig.value, targetConfig.value, {
      migrateId: `mig_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`,
      windowKey: props.windowKey,
      sourceDb: isSqlite.value ? sourceConfig.value.sqlite_path : sourceDb.value || null,
      targetDb: targetDbLabel.value || null,
      tables: [...selectedTables.value],
      tableRowHints: rowHints,
      views: wantStruct ? [...selectedViews.value] : [],
      triggers: wantStruct ? [...selectedTriggers.value] : [],
      routines,
      events: wantStruct ? [...selectedEvents.value] : [],
      dataMode: dataMode.value,
      conflictMode:
        !wantStruct && conflictMode.value === 'drop_recreate' ? 'truncate' : conflictMode.value,
      disableFkChecks: disableFkChecks.value,
      stripDefiner: stripDefiner.value,
      resetPgSequences: resetPgSequences.value,
      createTargetDb: createTargetDb.value,
      continueOnError: continueOnError.value,
      concurrency: isSqlite.value ? 1 : concurrency.value,
      batchRows: batchRows.value,
      maxStatementBytes: maxStmtKb.value * 1024,
      resume: false,
    });
    settingsCollapsed.value = true;
  } catch (err: any) {
    dialogStore.showToast(`Gagal memulai migrasi: ${err?.message || err}`, 'error', 5000);
  } finally {
    starting.value = false;
  }
}

async function handlePause(id: string) {
  if (actionPending.value) return;
  actionPending.value = true;
  try {
    const ok = await migrateQueueStore.pauseJob(id);
    if (!ok) {
      dialogStore.showToast('Job migrasi sudah berhenti atau tidak ditemukan.', 'warning', 3500);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal menjeda migrasi: ${err?.message || err}`, 'error', 4500);
  } finally {
    actionPending.value = false;
  }
}

async function handleResume(id: string) {
  if (actionPending.value) return;
  actionPending.value = true;
  try {
    await migrateQueueStore.resumeJob(id);
    settingsCollapsed.value = true;
  } catch (err: any) {
    dialogStore.showToast(`Gagal melanjutkan migrasi: ${err?.message || err}`, 'error', 4500);
  } finally {
    actionPending.value = false;
  }
}

async function handleCancel(id: string) {
  if (actionPending.value) return;
  actionPending.value = true;
  try {
    const ok = await migrateQueueStore.cancelJob(id);
    if (!ok) {
      dialogStore.showToast('Job migrasi sudah selesai atau tidak ditemukan.', 'warning', 3500);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membatalkan migrasi: ${err?.message || err}`, 'error', 4500);
  } finally {
    actionPending.value = false;
  }
}

async function handleRemove(id: string) {
  if (actionPending.value) return;
  actionPending.value = true;
  try {
    await migrateQueueStore.removeJob(id);
    if (windowJobs.value.length === 0) {
      settingsCollapsed.value = false;
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus log migrasi: ${err?.message || err}`, 'error', 4000);
  } finally {
    actionPending.value = false;
  }
}

async function handleClearFinished() {
  if (actionPending.value) return;
  actionPending.value = true;
  try {
    await migrateQueueStore.clearFinishedJobs();
    if (windowJobs.value.length === 0) {
      settingsCollapsed.value = false;
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membersihkan riwayat migrasi: ${err?.message || err}`, 'error', 4000);
  } finally {
    actionPending.value = false;
  }
}

watch(
  () => {
    const logs = latestJob.value?.objectLogs;
    if (!logs || logs.length === 0) return 0;
    return logs[logs.length - 1]?.logKey ?? logs.length;
  },
  async () => {
    const el = logContainerRef.value;
    if (!el) return;
    const nearBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
    if (nearBottom) {
      await nextTick();
      el.scrollTop = el.scrollHeight;
    }
  }
);

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (targetDbDropdownOpen.value) {
      targetDbDropdownOpen.value = false;
      return;
    }
    if (confirmModalOpen.value) {
      confirmModalOpen.value = false;
    }
  }
}

let unlistenCtx: (() => void) | null = null;

async function applyContext(ctx: any) {
  if (!ctx) return;
  // If this window already has the same source initialized, only refresh available connections
  // so re-clicking "Migrasi" never wipes the user's chosen target or object checklist.
  if (sourceConfig.value && sourceConfig.value.id === ctx.sourceConfig?.id) {
    availableConnections.value = ctx.availableConnections || availableConnections.value;
    return;
  }
  sourceConfig.value = ctx.sourceConfig;
  availableConnections.value = ctx.availableConnections || [];
  sourceDb.value = ctx.sourceActiveDb || ctx.sourceConfig.database || ctx.sourceConfig.sqlite_path || '';
  if (canonicalEngine(ctx.sourceConfig.engine) === 'sqlite') {
    concurrency.value = 1;
  }
  const altConn = availableConnections.value.find(
    c => c.id !== ctx.sourceConfig.id && canonicalEngine(c.engine) === canonicalEngine(ctx.sourceConfig.engine)
  );
  if (altConn) {
    targetConnectionId.value = altConn.id;
    onTargetConnectionChange();
  } else {
    targetConnectionId.value = ctx.sourceConfig.id;
    targetDb.value = '';
  }
  const [, dbChanged] = await Promise.all([loadSourceObjects(), loadSourceDatabaseList()]);
  if (dbChanged) {
    await loadSourceObjects();
  }
}

onMounted(async () => {
  window.addEventListener('keydown', handleKeydown);
  window.addEventListener('mousedown', handleWindowMousedown);
  migrateQueueStore.setToastScope(props.windowKey || null);
  await migrateQueueStore.ensureListener();

  try {
    try {
      const unlisten = await tauriBridge.onDbmsMigrateWindowContext((ctx) => {
        if (ctx.windowKey === props.windowKey) {
          void applyContext(ctx);
        }
      });
      if (contextDisposed) {
        unlisten();
        return;
      }
      unlistenCtx = unlisten;
    } catch (err: any) {
      contextError.value = `Gagal mendengarkan konteks migrasi: ${err?.message || err}`;
    }

    const ctx = await tauriBridge.dbmsGetMigrateWindowContext(props.windowKey);
    if (!contextDisposed && ctx) {
      contextError.value = '';
      await applyContext(ctx);
      if (
        latestJob.value &&
        (latestJob.value.status === 'running' ||
          latestJob.value.status === 'reconnecting' ||
          latestJob.value.status === 'paused')
      ) {
        settingsCollapsed.value = true;
      }
    } else if (!contextDisposed && !ctx && !contextError.value) {
      contextError.value = `Konteks kosong untuk key "${props.windowKey}".`;
    }
  } catch (err: any) {
    if (!contextDisposed) {
      contextError.value = `Gagal memuat konteks migrasi: ${err?.message || err}`;
    }
  } finally {
    loadingContext.value = false;
  }
});

onUnmounted(() => {
  contextDisposed = true;
  window.removeEventListener('keydown', handleKeydown);
  window.removeEventListener('mousedown', handleWindowMousedown);
  if (unlistenCtx) unlistenCtx();
});
</script>
