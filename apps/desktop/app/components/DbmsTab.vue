<template>
  <div
    class="h-full w-full flex bg-[#0d1117] text-slate-100 font-sans overflow-hidden select-none"
    @click="closeAllContextMenus"
  >
    <!-- Left Pane: Schema & Object Explorer -->
    <div
      v-show="!isSidebarCollapsed"
      :style="{ width: `${sidebarWidth}px` }"
      class="bg-[#111622] flex flex-col shrink-0 h-full min-w-0"
    >
      <!-- Database Header & Selector -->
      <div class="p-2.5 border-b border-boba-800 space-y-2.5">
        <!-- DB Connection Name & Refresh -->
        <div class="flex items-center justify-between">
          <div class="flex items-center space-x-2 truncate">
            <span class="px-1.5 py-0.5 rounded bg-sky-950/80 border border-sky-600/50 text-[10px] font-mono font-bold text-sky-300 shrink-0">
              {{ getEngineBadge(tab.dbConnection?.engine) }}
            </span>
            <div class="truncate">
              <div class="text-xs font-bold text-slate-100 truncate">{{ tab.dbConnection?.name }}</div>
              <div class="text-[10px] text-slate-400 font-mono truncate">
                {{ tab.dbConnection?.engine.toUpperCase() }} • {{ tab.dbConnection?.host || 'Local' }}
              </div>
            </div>
          </div>
          <button
            @click="loadSchemaOverview"
            :disabled="loadingSchema"
            title="Refresh Database Schema"
            class="p-1 hover:bg-boba-800 rounded text-slate-400 hover:text-white transition text-xs shrink-0"
          >
            <span :class="[loadingSchema ? 'animate-spin inline-block' : '']">⟳</span>
          </button>
        </div>

        <!-- Quick Action Buttons Grid (Arranged under Database Name) -->
        <div class="grid grid-cols-4 gap-1 pt-1.5 border-t border-boba-800/80">
          <button
            @click="openTableDesigner()"
            title="Visual Table Designer (Buat Tabel Baru)"
            class="min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-indigo-500/60 rounded text-slate-300 hover:text-indigo-300 transition"
          >
            <Icon icon="lucide:table-properties" class="w-3.5 h-3.5 text-indigo-400 shrink-0" />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">Tabel</span>
          </button>
          <button
            @click="openDatabaseImportWindow"
            title="Import Data & Script Multi-File (.tar.gz / .sql / .sql.gz / .csv / .csv.gz) di Window Baru"
            class="relative min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-emerald-500/60 rounded text-slate-300 hover:text-emerald-300 transition"
          >
            <Icon
              :icon="importQueueStore.hasRunningJobs ? 'lucide:loader-2' : 'lucide:file-up'"
              :class="['w-3.5 h-3.5 text-emerald-400 shrink-0', importQueueStore.hasRunningJobs ? 'animate-spin' : '']"
            />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">
              {{ importQueueStore.hasRunningJobs ? `${importQueueStore.overallPercent}%` : 'Import' }}
            </span>
            <span
              v-if="importQueueStore.hasRunningJobs"
              class="absolute -top-1 -right-1 w-2 h-2 rounded-full bg-emerald-400 animate-ping"
            ></span>
          </button>
          <button
            @click="openDatabaseDumpModal()"
            title="Dump Database ke File .sql (Berjalan di Background)"
            class="relative min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-sky-500/60 rounded text-slate-300 hover:text-sky-300 transition"
          >
            <Icon
              :icon="dumpQueueStore.hasRunningJobs ? 'lucide:loader-2' : 'lucide:database-backup'"
              :class="['w-3.5 h-3.5 text-sky-400 shrink-0', dumpQueueStore.hasRunningJobs ? 'animate-spin' : '']"
            />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">
              {{ dumpQueueStore.hasRunningJobs ? `${dumpQueueStore.overallPercent}%` : 'Dump' }}
            </span>
            <span
              v-if="dumpQueueStore.hasRunningJobs"
              class="absolute -top-1 -right-1 w-2 h-2 rounded-full bg-sky-400 animate-ping"
            ></span>
          </button>
          <button
            @click="openDatabaseMigrateWindow"
            title="Migrasi Database Langsung (Server A → Server B) tanpa Export/Import"
            class="relative min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-indigo-500/60 rounded text-slate-300 hover:text-indigo-300 transition"
          >
            <Icon
              :icon="migrateQueueStore.hasRunningJobs ? 'lucide:loader-2' : 'lucide:arrow-left-right'"
              :class="['w-3.5 h-3.5 text-indigo-400 shrink-0', migrateQueueStore.hasRunningJobs ? 'animate-spin' : '']"
            />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">
              {{ migrateQueueStore.hasRunningJobs ? `${migrateQueueStore.overallPercent}%` : 'Migrasi' }}
            </span>
            <span
              v-if="migrateQueueStore.hasRunningJobs"
              class="absolute -top-1 -right-1 w-2 h-2 rounded-full bg-indigo-400 animate-ping"
            ></span>
          </button>
          <button
            @click="isProcesslistOpen = true"
            title="Live Processlist & Query Killer"
            class="min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-rose-500/60 rounded text-slate-300 hover:text-rose-300 transition"
          >
            <Icon icon="lucide:activity" class="w-3.5 h-3.5 text-rose-400 shrink-0" />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">Process</span>
          </button>
          <button
            @click="isUserManagerOpen = true"
            title="Database User & Privileges Manager"
            class="min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-amber-500/60 rounded text-slate-300 hover:text-amber-300 transition"
          >
            <Icon icon="lucide:users" class="w-3.5 h-3.5 text-amber-400 shrink-0" />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">Users</span>
          </button>
          <button
            @click="openHealthMonitor"
            title="Server Health & Performance Metrics"
            class="min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-sky-500/60 rounded text-slate-300 hover:text-sky-300 transition"
          >
            <Icon icon="lucide:heart-pulse" class="w-3.5 h-3.5 text-sky-400 shrink-0" />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">Health</span>
          </button>
          <button
            @click="openErdTab"
            :disabled="!schemaOverview?.tables || schemaOverview.tables.length === 0"
            title="Interactive ERD Diagram (Relasi Antar Tabel Database)"
            class="min-w-0 py-1 px-0.5 flex flex-col items-center justify-center bg-boba-950 hover:bg-boba-800 border border-boba-800 hover:border-cyan-500/60 disabled:opacity-40 disabled:cursor-not-allowed rounded text-slate-300 hover:text-cyan-300 transition"
          >
            <Icon icon="lucide:network" class="w-3.5 h-3.5 text-cyan-400 shrink-0" />
            <span class="text-[9px] text-slate-400 font-sans mt-0.5 truncate max-w-full">ERD</span>
          </button>
        </div>

        <!-- Database/Schema Selector Dropdown & Create Database -->
        <div class="space-y-1">
          <div class="flex flex-wrap items-center justify-between gap-x-2 gap-y-1">
            <label class="text-[10px] font-semibold text-slate-400 uppercase tracking-wider shrink-0">Database:</label>
            <div class="flex flex-wrap items-center gap-x-2 gap-y-0.5">
              <button
                v-if="dumpQueueStore.jobs.length > 0"
                @click="dumpQueueStore.showTray(true)"
                class="text-[10px] text-sky-400 hover:text-sky-300 flex items-center space-x-0.5 font-sans font-medium hover:underline transition shrink-0"
                title="Lihat Panel Background Database Dump"
              >
                <Icon
                  :icon="dumpQueueStore.hasRunningJobs ? 'lucide:loader-2' : 'lucide:history'"
                  :class="['w-3 h-3', dumpQueueStore.hasRunningJobs ? 'animate-spin' : '']"
                />
                <span>{{ dumpQueueStore.hasRunningJobs ? `${dumpQueueStore.overallPercent}%` : 'Riwayat' }}</span>
              </button>
              <button
                @click="logViewerStore.open({ initialFilter: 'error', title: 'Log Error & Dump BOBA' })"
                class="text-[10px] text-slate-400 hover:text-rose-300 flex items-center space-x-0.5 font-sans font-medium hover:underline transition shrink-0"
                title="Lihat Log Error & Diagnostik Dump/Import di dalam BOBA"
              >
                <Icon icon="lucide:scroll-text" class="w-3 h-3" />
                <span>Log</span>
              </button>
              <button
                v-if="engine !== 'sqlite' && engine !== 'redis' && engine !== 'mongodb'"
                @click="openCreateDbModal"
                class="text-[10px] text-emerald-400 hover:text-emerald-300 flex items-center space-x-0.5 font-sans font-medium hover:underline transition shrink-0"
                title="Buat Database Baru"
              >
                <Icon icon="lucide:plus-circle" class="w-3 h-3" />
                <span>Baru</span>
              </button>
              <button
                v-if="engine !== 'sqlite' && engine !== 'redis' && engine !== 'mongodb' && activeDatabase"
                @click="confirmDropDatabase"
                class="text-[10px] text-rose-400 hover:text-rose-300 flex items-center space-x-0.5 font-sans font-medium hover:underline transition shrink-0"
                title="Hapus Database Aktif (DROP DATABASE)"
              >
                <Icon icon="lucide:trash-2" class="w-3 h-3" />
                <span>Hapus</span>
              </button>
            </div>
          </div>
          <DbmsSearchSelect
            v-if="schemaOverview?.databases && schemaOverview.databases.length > 1"
            :model-value="activeDatabase"
            :options="schemaOverview.databases"
            placeholder="Pilih database..."
            search-placeholder="Cari database..."
            empty-text="Database tidak ditemukan."
            full-width
            icon="lucide:database"
            @change="handleDatabaseChange"
          />
          <div v-else class="text-xs font-mono text-slate-300 px-2 py-1 bg-boba-950/60 border border-boba-800/80 rounded truncate">
            {{ activeDatabase || tab.dbConnection?.database || 'Default Database' }}
          </div>
        </div>

        <!-- Filter Tables Input & Create Table Button -->
        <div class="flex items-center space-x-1.5 min-w-0">
          <div class="relative flex-1 min-w-0 flex items-center">
            <Icon icon="lucide:search" class="w-3 h-3 absolute left-2 text-slate-500 pointer-events-none" />
            <input
              v-model="tableFilter"
              @keydown.esc="tableFilter = ''"
              type="text"
              placeholder="Filter tabel / kolom..."
              title="Cari berdasarkan nama tabel atau nama kolom (Esc untuk bersihkan)"
              class="w-full min-w-0 bg-boba-950 border border-boba-800 focus:border-boba-accent rounded pl-6 pr-5 py-1 text-xs text-slate-200 placeholder-slate-500 focus:outline-none"
            />
            <button
              v-if="tableFilter"
              type="button"
              @click="tableFilter = ''"
              class="absolute right-1.5 text-slate-400 hover:text-white text-[10px]"
              title="Bersihkan filter"
            >
              ✕
            </button>
          </div>
          <button
            @click="openTableDesigner()"
            class="px-2 py-1 bg-indigo-700 hover:bg-indigo-600 text-white rounded text-xs transition flex items-center space-x-1 shrink-0 whitespace-nowrap shadow"
            title="Buat Tabel Baru"
          >
            <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            <span class="text-[11px] font-medium font-sans">Tabel</span>
          </button>
        </div>
      </div>

      <!-- Objects Tree List (Tables, Views, Collections, Keys) -->
      <div class="flex-1 overflow-y-auto p-1.5 space-y-0.5 font-mono text-xs">
        <div v-if="loadingSchema" class="py-6 text-center text-slate-500 text-xs">
          Memuat struktur skema...
        </div>

        <div v-else-if="filteredTables.length === 0" class="py-6 text-center text-slate-500 text-xs">
          Tidak ada tabel / objek ditemukan.
        </div>

        <template v-else>
          <div
            v-for="tbl in filteredTables"
            :key="tbl.name"
            @click="handleSelectTable(tbl)"
            @contextmenu.prevent.stop="openTableContextMenu($event, tbl)"
            :title="tbl.name"
            :data-tip="tbl.name"
            :class="[
              'flex items-center justify-between px-2.5 py-1.5 rounded cursor-pointer transition select-none group',
              activeTable?.name === tbl.name
                ? 'bg-sky-950/80 text-sky-200 border border-sky-500/40'
                : 'text-slate-300 hover:bg-boba-800/80 hover:text-white'
            ]"
          >
            <div class="flex items-center space-x-1.5 truncate mr-1.5 min-w-0">
              <button
                type="button"
                @click.stop="togglePinTable(tbl.name)"
                :title="isTablePinned(tbl.name) ? 'Lepas pin tabel' : 'Pin tabel ke paling atas'"
                :class="[
                  'shrink-0 transition p-0.5 rounded hover:bg-boba-800',
                  isTablePinned(tbl.name)
                    ? 'text-amber-400 opacity-100'
                    : 'text-slate-600 opacity-0 group-hover:opacity-100 hover:text-amber-300'
                ]"
              >
                <Icon icon="lucide:star" :class="['w-3 h-3', isTablePinned(tbl.name) ? 'fill-amber-400' : '']" />
              </button>
              <svg v-if="tbl.table_type === 'VIEW'" class="w-3.5 h-3.5 text-purple-400 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" />
                <path stroke-linecap="round" stroke-linejoin="round" d="M2.458 12C3.732 7.943 7.523 5 12 5c4.478 0 8.268 2.943 9.542 7-1.274 4.057-5.064 7-9.542 7-4.477 0-8.268-2.943-9.542-7z" />
              </svg>
              <svg v-else class="w-3.5 h-3.5 text-sky-400 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="M3 10h18M3 14h18M9 3v18M3 4a1 1 0 011-1h16a1 1 0 011 1v16a1 1 0 01-1 1H4a1 1 0 01-1-1V4z" />
              </svg>
              <span class="truncate text-[11px]">{{ tbl.name }}</span>
              <span
                v-if="getTableColumnMatchHint(tbl)"
                class="text-[9px] px-1 rounded bg-sky-950/90 border border-sky-700/60 text-sky-300 font-mono shrink-0"
                :title="`Cocok dengan kolom: ${getTableColumnMatchHint(tbl)}`"
              >
                kol:{{ getTableColumnMatchHint(tbl) }}
              </span>
            </div>

            <div class="flex items-center space-x-1 shrink-0">
              <span v-if="tbl.row_count !== undefined && tbl.row_count !== null" class="text-[9px] text-slate-500 font-sans group-hover:text-slate-400">
                {{ tbl.row_count.toLocaleString() }}r
              </span>
              <span class="text-[9px] px-1 py-0.2 bg-boba-950/80 text-slate-500 rounded group-hover:text-slate-400 font-sans">
                {{ tbl.table_type }}
              </span>
            </div>
          </div>
        </template>
      </div>

    </div>

    <!-- Dedicated Resize Divider (Right Edge — in-flow so it never overlaps the sidebar scrollbar) -->
    <div
      v-show="!isSidebarCollapsed"
      @mousedown="startResizeSidebar"
      @dblclick="resetSidebarWidth"
      class="w-1.5 shrink-0 h-full bg-[#111622] border-r border-boba-800 cursor-col-resize hover:bg-sky-500/40 active:bg-sky-500/70 transition-colors group flex items-center justify-center select-none"
      title="Tarik untuk melebarkan sidebar (klik ganda untuk reset)"
    >
      <div class="h-8 w-0.5 rounded-full bg-slate-600/40 group-hover:bg-sky-400 group-active:bg-sky-300 transition-colors"></div>
    </div>

    <!-- Right Pane: Split into Multi-Tab Query Editor + Data Grid -->
    <div class="flex-1 flex flex-col overflow-hidden bg-[#0a0d14]">
      <!-- Multi-Tab Query Editor Sub-Tabs Bar (Fitur 6 - Auto Open on Table Click) -->
      <div class="h-8 bg-[#0b0e17] border-b border-boba-800 flex items-center px-1 shrink-0 select-none overflow-x-auto justify-between">
        <div ref="subTabBarRef" class="flex items-center overflow-x-auto no-scrollbar">
          <!-- Collapse/Expand DB Object Tree Sidebar Button -->
          <button
            @click="isSidebarCollapsed = !isSidebarCollapsed"
            :title="isSidebarCollapsed ? 'Tampilkan Objek & Tabel Database' : 'Sembunyikan Objek & Tabel (Layar Penuh)'"
            class="p-1 hover:bg-boba-800 text-slate-400 hover:text-sky-300 rounded transition mr-1.5 shrink-0"
          >
            <Icon :icon="isSidebarCollapsed ? 'lucide:panel-left-open' : 'lucide:panel-left-close'" class="w-3.5 h-3.5" />
          </button>

          <div
            v-for="qTab in queryTabs"
            :key="qTab.id"
            :data-query-tab-id="qTab.id"
            :draggable="editingTabId !== qTab.id && queryTabs.length > 1"
            @dragstart="onQueryTabDragStart(qTab.id, $event)"
            @dragover.prevent="onQueryTabDragOver(qTab.id, $event)"
            @dragleave="onQueryTabDragLeave(qTab.id)"
            @drop.prevent="onQueryTabDrop(qTab.id)"
            @dragend="onQueryTabDragEnd"
            @click="selectQueryTab(qTab)"
            @dblclick="startRenameTab(qTab)"
            @contextmenu.prevent.stop="openQueryTabContextMenu($event, qTab)"
            @mousedown.middle.prevent="closeQueryTab(qTab.id)"
            :class="[
              'group flex items-center space-x-1.5 px-3 py-1 text-xs font-mono rounded-t-md cursor-pointer border-t-2 transition mr-1 max-w-[190px]',
              activeQueryTabId === qTab.id
                ? 'bg-[#121724] text-sky-300 border-t-sky-500 font-bold'
                : 'text-slate-400 hover:bg-boba-850 hover:text-slate-200 border-t-transparent',
              draggedQueryTabId === qTab.id ? 'opacity-45' : '',
              dragOverQueryTabId === qTab.id && draggedQueryTabId !== qTab.id
                ? (dragOverQueryTabSide === 'left' ? 'border-l-2 border-l-sky-400' : 'border-r-2 border-r-sky-400')
                : ''
            ]"
            :title="qTab.isErd ? `Interactive ERD Diagram • ${activeDatabase || 'Database'}` : `${qTab.tableName || `${qTab.title} • Klik ganda untuk ubah nama`}${isTabExecuting(qTab.id) ? ' • Menjalankan query...' : ''}`"
            :data-tip="qTab.isErd ? `Interactive ERD Diagram • ${activeDatabase || 'Database'}` : `${qTab.tableName || `${qTab.title} • Klik ganda untuk ubah nama`}${isTabExecuting(qTab.id) ? ' • Menjalankan query...' : ''}`"
          >
            <Icon
              v-if="qTab.isErd"
              icon="lucide:network"
              class="w-3 h-3 text-cyan-400 shrink-0"
            />
            <Icon
              v-else-if="isTabExecuting(qTab.id)"
              icon="lucide:loader-2"
              :class="[
                'w-3 h-3 animate-spin shrink-0',
                activeQueryTabId === qTab.id ? 'text-sky-400' : 'text-amber-400/80'
              ]"
            />
            <svg v-else-if="qTab.tableName" class="w-3 h-3 text-sky-400 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M3 10h18M3 14h18M9 3v18M3 4a1 1 0 011-1h16a1 1 0 011 1v16a1 1 0 01-1 1H4a1 1 0 01-1-1V4z" />
            </svg>
            <svg v-else class="w-3 h-3 text-emerald-400 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z" />
            </svg>

            <!-- Inline Tab Rename Input -->
            <input
              v-if="editingTabId === qTab.id"
              v-model="editingTabTitle"
              @blur="saveRenameTab(qTab)"
              @keydown.enter="saveRenameTab(qTab)"
              @keydown.esc="editingTabId = null"
              @click.stop
              v-focus
              class="bg-boba-950 border border-sky-500 rounded px-1 py-0.2 text-[11px] text-sky-200 focus:outline-none w-24 font-mono"
            />
            <span v-else class="truncate text-[11px]">{{ qTab.title }}</span>

            <button
              @click.stop="closeQueryTab(qTab.id)"
              :title="qTab.isErd ? 'Tutup tab ERD ini (Ctrl+W)' : 'Tutup tab ini (Ctrl+W)'"
              class="text-[10px] text-slate-500 hover:text-rose-400 rounded transition ml-1 shrink-0 opacity-0 group-hover:opacity-100 hover:bg-boba-800 p-0.5"
            >
              ✕
            </button>
          </div>

          <button
            @click="addNewQueryTab()"
            title="Tambah Tab Query Kosong"
            class="px-2 py-0.5 text-slate-400 hover:text-white hover:bg-boba-800 rounded text-xs transition"
          >
            +
          </button>
        </div>

        <!-- Toggle SQL Query Editor Button -->
        <div v-if="!isActiveErdTab" class="flex items-center space-x-1 ml-2 shrink-0 pr-1">
          <button
            @click="showQueryEditor = !showQueryEditor"
            :class="[
              'px-2 py-0.5 rounded text-[11px] font-mono transition border flex items-center space-x-1',
              showQueryEditor
                ? 'bg-sky-950/80 border-sky-600/60 text-sky-300 shadow-sm'
                : 'bg-boba-950 border-boba-700 text-slate-400 hover:text-slate-200 hover:bg-boba-850'
            ]"
            title="Tampilkan / Sembunyikan Editor Query SQL di Atas"
          >
            <span>{{ showQueryEditor ? '▲ Sembunyikan Query' : '▼ Tampilkan Query' }}</span>
          </button>
        </div>
      </div>

      <!-- Dedicated Full-Pane Database ERD Diagram Tab -->
      <div v-if="isActiveErdTab" class="flex-1 min-h-0 flex overflow-hidden">
        <ErdDiagramView
          :db-config="tab.dbConnection"
          :active-db="activeDatabase"
          :tables="schemaOverview?.tables || []"
        />
      </div>

      <template v-else>
      <!-- Top Section: SQL Query Editor & AI Copilot Bar (Toggled per Tab) -->
      <div v-if="showQueryEditor" class="border-b border-boba-800 flex flex-col shrink-0 bg-[#0e121d] animate-in fade-in duration-100">
        <!-- Query Control Toolbar -->
        <div class="px-3 py-1.5 border-b border-boba-800 flex items-center justify-between text-xs bg-[#121724]">
          <div class="flex items-center space-x-2">
            <button
              @click="executeQuery()"
              :disabled="isActiveTabExecuting"
              class="px-3 py-1 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded font-medium text-xs shadow transition flex items-center space-x-1.5"
            >
              <span v-if="isActiveTabExecuting" class="w-3 h-3 border border-white border-t-transparent rounded-full animate-spin"></span>
              <svg v-else class="w-3 h-3 fill-current" viewBox="0 0 24 24">
                <path d="M8 5v14l11-7z"/>
              </svg>
              <span>{{ isActiveTabExecuting ? 'Menjalankan...' : 'Jalankan (Ctrl+Enter)' }}</span>
            </button>

            <button
              v-if="isActiveTabExecuting && activeTabQueryId"
              @click="cancelActiveTabQuery"
              :disabled="cancellingTabId === activeQueryTabId"
              class="px-2.5 py-1 bg-rose-700 hover:bg-rose-600 disabled:opacity-50 text-white rounded font-medium text-xs shadow transition flex items-center space-x-1"
              title="Hentikan query yang sedang berjalan di tab ini dan di server database"
            >
              <Icon icon="lucide:square" class="w-3 h-3 fill-current" />
              <span>{{ cancellingTabId === activeQueryTabId ? 'Membatalkan...' : 'Batalkan' }}</span>
            </button>

            <!-- Fitur 4: Visual EXPLAIN Button -->
            <button
              @click="handleExplainQuery"
              :disabled="isActiveTabExecuting || !currentQueryText.trim()"
              class="px-2.5 py-1 bg-sky-950/80 hover:bg-sky-800 text-sky-300 hover:text-white rounded border border-sky-700/50 text-xs font-medium transition flex items-center space-x-1.5"
              title="Analisis Rencana Eksekusi Query (EXPLAIN / Bottleneck Detector)"
            >
              <svg class="w-3 h-3 text-sky-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="M13 10V3L4 14h7v7l9-11h-7z" />
              </svg>
              <span>EXPLAIN</span>
            </button>

            <!-- Save Query Button (Ctrl+S) -->
            <button
              @click="saveCurrentQuery"
              :disabled="!currentQueryText.trim() || isSavingQuery"
              class="px-2.5 py-1 bg-emerald-950/60 hover:bg-emerald-800 disabled:opacity-50 text-emerald-300 hover:text-white rounded border border-emerald-700/50 text-xs font-medium transition flex items-center space-x-1.5"
              title="Simpan query ke Snippets (Ctrl+S)"
            >
              <Icon icon="lucide:save" class="w-3 h-3 text-emerald-400" />
              <span>{{ isSavingQuery ? 'Menyimpan...' : 'Simpan' }}</span>
            </button>

            <!-- Fitur 3: Saved Queries / Snippets Button -->
            <button
              @click="isSnippetsDrawerOpen = true"
              class="px-2.5 py-1 bg-amber-950/60 hover:bg-amber-800 text-amber-300 hover:text-white rounded border border-amber-700/50 text-xs font-medium transition flex items-center space-x-1.5"
              title="Buka Snippets / Saved Queries (E2EE)"
            >
              <svg class="w-3 h-3 text-amber-400" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="M5 5a2 2 0 012-2h10a2 2 0 012 2v16l-7-3.5L5 21V5z" />
              </svg>
              <span>Snippets</span>
            </button>

            <button
              @click="currentQueryText = ''"
              class="px-2 py-1 text-slate-400 hover:text-slate-200 hover:bg-boba-800 rounded transition"
            >
              Clear
            </button>

            <button
              @click="formatQuickSql"
              class="px-2 py-1 text-slate-400 hover:text-slate-200 hover:bg-boba-800 rounded transition"
            >
              Format
            </button>
          </div>

          <!-- Execution Stats Badge & History Toggle -->
          <div class="flex items-center space-x-3 text-[11px] font-mono">
            <span v-if="lastExecutionTime !== null" class="text-slate-400">
              Waktu: <strong class="text-slate-200">{{ lastExecutionTime }}ms</strong>
            </span>
            <span v-if="queryResult" class="text-slate-400">
              Baris: <strong class="text-emerald-400">{{ queryResult.rows?.length ?? 0 }}</strong>
              <span v-if="queryResult.affected_rows > 0"> (Affected: {{ queryResult.affected_rows }})</span>
            </span>
            <button
              @click="showHistory = !showHistory"
              :class="['px-2 py-0.5 rounded transition text-[11px] flex items-center space-x-1', showHistory ? 'bg-sky-600 text-white' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="Lihat Riwayat Query"
            >
              <svg class="w-3 h-3" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <circle cx="12" cy="12" r="10" />
                <path d="M12 6v6l4 2" />
              </svg>
              <span>Riwayat</span>
            </button>
          </div>
        </div>

        <!-- Query History Dropdown -->
        <div v-if="showHistory" class="bg-boba-950 border-b border-boba-800 flex flex-col max-h-52 font-mono text-[11px]">
          <div class="px-2 py-1.5 border-b border-boba-800/80 flex items-center gap-2 shrink-0 bg-[#0b0f18]">
            <div class="relative flex-1 flex items-center">
              <Icon icon="lucide:search" class="w-3 h-3 absolute left-2 text-slate-500 pointer-events-none" />
              <input
                v-model="queryHistorySearch"
                @keydown.esc="queryHistorySearch = ''"
                type="text"
                placeholder="Cari riwayat query..."
                class="w-full bg-boba-950 border border-boba-700 focus:border-sky-500 rounded pl-6 pr-6 py-0.5 text-[11px] text-slate-200 placeholder-slate-500 focus:outline-none"
              />
              <button
                v-if="queryHistorySearch"
                type="button"
                @click="queryHistorySearch = ''"
                class="absolute right-1.5 text-slate-400 hover:text-white text-[10px]"
              >
                ✕
              </button>
            </div>
            <span class="text-[10px] text-slate-500 font-sans shrink-0">
              {{ filteredQueryHistory.length }} / {{ queryHistory.length }}
            </span>
            <button
              v-if="queryHistory.length > 0"
              type="button"
              @click="clearQueryHistory"
              class="px-1.5 py-0.5 rounded text-[10px] font-sans text-rose-400 hover:bg-rose-950/70 hover:text-rose-300 transition shrink-0"
              title="Hapus semua riwayat query"
            >
              Hapus Semua
            </button>
          </div>
          <div class="p-2 overflow-y-auto space-y-1">
            <div v-if="queryHistory.length === 0" class="text-slate-500 text-center py-2 text-xs font-sans">
              Belum ada riwayat query.
            </div>
            <div v-else-if="filteredQueryHistory.length === 0" class="text-slate-500 text-center py-2 text-xs font-sans italic">
              Tidak ada riwayat yang cocok.
            </div>
            <div
              v-for="(h, idx) in filteredQueryHistory"
              :key="idx"
              @click="loadHistoryQuery(h)"
              :title="h"
              class="px-2.5 py-1 rounded bg-[#111622] hover:bg-sky-950/70 text-slate-300 hover:text-sky-200 cursor-pointer truncate flex items-center justify-between transition"
            >
              <span class="truncate mr-2">{{ h }}</span>
              <span class="text-[10px] text-slate-500 shrink-0 font-sans">Gunakan ↵</span>
            </div>
          </div>
        </div>

        <!-- SQL Editor Textarea with Line Numbers, Syntax Highlighting & IntelliSense Autocomplete -->
        <div class="p-2 relative">
          <div
            class="relative flex w-full rounded-lg border border-boba-800 bg-[#07090e] focus-within:border-sky-500/80 overflow-hidden"
            :style="{ height: `${queryEditorHeight}px` }"
          >
            <!-- Line Number Gutter -->
            <div
              ref="sqlEditorGutterRef"
              aria-hidden="true"
              class="relative shrink-0 overflow-hidden bg-[#0b0f18] border-r border-boba-800/80 border-y border-y-transparent py-3 px-2 text-right font-mono text-xs leading-[20px] text-slate-500/80 select-none"
              :style="{ width: `${editorGutterWidthPx}px` }"
            >
              <div
                class="pointer-events-none absolute left-0 right-0 bg-sky-500/10 border-r-2 border-sky-400/70"
                :style="{ top: `${12 + (activeEditorLine - 1) * 20}px`, height: '20px' }"
              ></div>
              <pre class="relative m-0 p-0 pb-8 font-mono text-xs leading-[20px] text-slate-500/90 whitespace-pre">{{ editorLineNumbersText }}</pre>
            </div>

            <!-- Code Area: Highlight Backdrop + Interactive Textarea -->
            <div class="relative flex-1 min-w-0 h-full overflow-hidden">
              <!-- Syntax Highlighting Backdrop -->
              <pre
                ref="sqlEditorHighlightRef"
                aria-hidden="true"
                class="pointer-events-none absolute inset-0 overflow-hidden p-3 pb-8 pr-8 font-mono text-xs leading-[20px] whitespace-pre select-none m-0 border border-transparent text-slate-200"
                v-html="highlightedQueryHtml"
              ></pre>

              <!-- Interactive Textarea -->
              <textarea
                ref="sqlEditorTextareaRef"
                v-model="currentQueryText"
                @input="handleEditorInput"
                @keydown="handleEditorKeyDown"
                @keyup="updateActiveEditorLine"
                @click="updateActiveEditorLine"
                @focus="updateActiveEditorLine"
                @select="updateActiveEditorLine"
                @blur="handleEditorBlur"
                @scroll="syncEditorScroll"
                spellcheck="false"
                autocomplete="off"
                autocorrect="off"
                autocapitalize="off"
                wrap="off"
                placeholder="Ketik query SQL di sini (Ctrl+Space saran, Tab/Enter pilih, Ctrl+Enter eksekusi)..."
                class="relative w-full h-full bg-transparent p-3 text-xs font-mono text-transparent caret-sky-400 placeholder-slate-600 focus:outline-none resize-none leading-[20px] whitespace-pre overflow-auto selection:bg-sky-500/30 selection:text-transparent block border border-transparent"
              ></textarea>
            </div>
          </div>

          <!-- Floating IntelliSense Suggestions Box (Positioned Below Cursor / Word) -->
          <div
            ref="suggestionsBoxRef"
            v-if="showSuggestions && filteredSuggestions.length > 0"
            class="absolute z-50 bg-[#121724] border border-sky-500/70 rounded-lg shadow-2xl overflow-hidden font-mono text-xs w-80 max-h-56 overflow-y-auto pointer-events-auto"
            :style="{ top: `${suggestionPos.top}px`, left: `${suggestionPos.left}px` }"
          >
            <div class="sticky top-0 z-10 px-2 py-1 bg-[#0b0e17] border-b border-boba-800 text-[10px] text-slate-400 font-sans flex items-center justify-between">
              <span>Saran IntelliSense (Tab / Enter)</span>
              <span class="text-[9px] text-slate-500">Ctrl+Space · Esc</span>
            </div>
            <div
              v-for="(sug, sIdx) in filteredSuggestions"
              :key="sug.value + ':' + sug.type"
              :data-suggestion-idx="sIdx"
              @mousedown.prevent="insertSuggestion(sug)"
              :class="[
                'px-2.5 py-1.5 flex items-center justify-between cursor-pointer select-none transition border-b border-boba-850 last:border-b-0',
                activeSuggestionIndex === sIdx ? 'bg-sky-600 text-white font-bold' : 'text-slate-300 hover:bg-boba-800'
              ]"
            >
              <div class="flex items-center space-x-2 truncate mr-2">
                <Icon
                  :icon="sug.type === 'table' ? 'lucide:table' : (sug.type === 'column' ? 'lucide:columns' : (sug.type === 'function' ? 'lucide:sigma' : 'lucide:zap'))"
                  :class="['w-3.5 h-3.5 shrink-0', activeSuggestionIndex === sIdx ? 'text-white' : (sug.type === 'table' ? 'text-sky-400' : (sug.type === 'column' ? 'text-amber-400' : (sug.type === 'function' ? 'text-emerald-400' : 'text-purple-400')))]"
                />
                <span class="truncate">{{ sug.value }}</span>
              </div>
              <span
                :class="[
                  'text-[9px] px-1.5 py-0.2 rounded font-mono uppercase shrink-0',
                  activeSuggestionIndex === sIdx ? 'bg-sky-800 text-sky-100' : 'bg-boba-950 text-slate-400 border border-boba-800'
                ]"
              >
                {{ sug.type }}
              </span>
            </div>
          </div>
        </div>

        <!-- Horizontal Resizer Bar for Query Editor (Drag row to adjust height) -->
        <div
          @mousedown="startResizeQueryEditor"
          @dblclick="resetQueryEditorHeight"
          class="h-2 w-full shrink-0 cursor-row-resize hover:bg-sky-500/40 active:bg-sky-500/70 transition-colors group flex items-center justify-center select-none border-t border-boba-800/80 relative z-10"
          title="Tarik untuk mengubah tinggi editor SQL (klik ganda untuk reset)"
        >
          <div class="w-10 h-0.5 rounded-full bg-slate-600/50 group-hover:bg-sky-400 group-active:bg-sky-300 transition-colors"></div>
        </div>
      </div>

      <!-- Bottom Section: View Mode Switcher, Visual Quick Filter Bar & Content -->
      <div class="flex-1 flex flex-col overflow-hidden">
        <!-- View Mode Navigation Tabs -->
        <div class="px-3 py-1.5 border-b border-boba-800 flex items-center justify-between text-xs bg-[#111622] shrink-0">
          <div class="flex items-center space-x-1">
            <button
              @click="activeViewTab = 'data'"
              :class="['px-2.5 py-1 rounded text-xs font-medium transition flex items-center space-x-1.5', activeViewTab === 'data' ? 'bg-sky-950 border border-sky-600/60 text-sky-200' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
            >
              <Icon icon="lucide:table" class="w-3.5 h-3.5" />
              <span>Data</span>
            </button>
            <button
              v-if="activeTable?.columns && activeTable.columns.length > 0"
              @click="activeViewTab = 'structure'"
              :class="['px-2.5 py-1 rounded text-xs font-medium transition flex items-center space-x-1.5', activeViewTab === 'structure' ? 'bg-sky-950 border border-sky-600/60 text-sky-200' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
            >
              <Icon icon="lucide:columns" class="w-3.5 h-3.5" />
              <span>Struktur ({{ activeTable.columns.length }} Kolom)</span>
            </button>
            <button
              v-if="activeTable?.columns && activeTable.columns.length > 0"
              @click="activeViewTab = 'ddl'"
              :class="['px-2.5 py-1 rounded text-xs font-medium transition flex items-center space-x-1.5', activeViewTab === 'ddl' ? 'bg-sky-950 border border-sky-600/60 text-sky-200' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
            >
              <Icon icon="lucide:file-code" class="w-3.5 h-3.5" />
              <span>DDL Script</span>
            </button>
            <button
              v-if="activeQueryTab?.tableName"
              @click="activeViewTab = 'erd'"
              :class="['px-2.5 py-1 rounded text-xs font-medium transition flex items-center space-x-1.5', activeViewTab === 'erd' ? 'bg-sky-950 border border-sky-600/60 text-sky-200' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="Tampilkan diagram relasi foreign key untuk tabel ini saja"
            >
              <Icon icon="lucide:network" class="w-3.5 h-3.5" />
              <span>ERD Relasi</span>
            </button>

            <!-- Instant Live Data Filter Search Box -->
            <div v-if="activeViewTab === 'data' && queryResult?.rows && queryResult.rows.length > 0" class="flex items-center space-x-1.5 ml-2">
              <div class="relative flex items-center">
                <Icon icon="lucide:search" class="w-3 h-3 text-slate-500 absolute left-2 pointer-events-none" />
                <input
                  v-model="gridSearchQuery"
                  type="text"
                  placeholder="Filter instan di tabel..."
                  class="bg-boba-950 border border-boba-700 focus:border-sky-500 rounded pl-6 pr-2 py-0.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none w-44 font-mono transition"
                />
              </div>
              <span v-if="gridSearchQuery.trim()" class="text-[10px] text-sky-400 font-mono">
                ({{ displayRows.length }}/{{ queryResult.rows.length }})
              </span>
            </div>
          </div>

          <!-- Actions: Refresh, Insert Row & Export Tools -->
          <div class="flex items-center space-x-1.5">
            <button
              v-if="activeViewTab === 'data' && isActiveTabExecuting && activeTabQueryId"
              @click="cancelActiveTabQuery"
              :disabled="cancellingTabId === activeQueryTabId"
              class="px-2.5 py-1 bg-rose-700 hover:bg-rose-600 disabled:opacity-50 text-white rounded text-[11px] font-medium transition flex items-center space-x-1 shadow-sm"
              title="Hentikan query yang sedang berjalan di tab ini dan di server database"
            >
              <Icon icon="lucide:square" class="w-3 h-3 fill-current" />
              <span>{{ cancellingTabId === activeQueryTabId ? 'Membatalkan...' : 'Batalkan' }}</span>
            </button>

            <button
              v-if="activeViewTab === 'data'"
              @click="refreshData()"
              :disabled="isActiveTabExecuting"
              class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 hover:text-white rounded text-[11px] font-medium transition flex items-center space-x-1 border border-boba-700/60 shadow-sm disabled:opacity-50"
              title="Muat ulang data (Ctrl+R)"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3 h-3 text-sky-400', isActiveTabExecuting ? 'animate-spin' : '']" />
              <span>Refresh</span>
            </button>

            <button
              v-if="activeTable?.columns && activeTable.columns.length > 0 && activeViewTab === 'data'"
              @click="insertDraftRow()"
              class="px-2.5 py-1 bg-emerald-900/60 hover:bg-emerald-700 text-emerald-200 rounded text-[11px] font-medium border border-emerald-700/50 transition flex items-center space-x-1"
              title="Tambah baris baru langsung di tabel (Draft inline)"
            >
              <Icon icon="lucide:plus" class="w-3 h-3" />
              <span>Tambah Baris</span>
            </button>

            <!-- Export & Copy Dropdown -->
            <div
              v-if="queryResult?.columns && queryResult.columns.length > 0 && activeViewTab === 'data'"
              ref="exportDropdownRef"
              class="relative"
            >
              <button
                @click="isExportDropdownOpen = !isExportDropdownOpen"
                class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 hover:text-white rounded text-[11px] font-medium transition flex items-center space-x-1.5 border border-boba-700/60 shadow-sm"
                title="Opsi Ekspor & Salin Data"
              >
                <Icon icon="lucide:download" class="w-3 h-3 text-sky-400" />
                <span>Ekspor</span>
                <Icon
                  icon="lucide:chevron-down"
                  class="w-3 h-3 text-slate-400 transition-transform duration-200"
                  :class="{ 'rotate-180': isExportDropdownOpen }"
                />
              </button>

              <div
                v-if="isExportDropdownOpen"
                class="absolute right-0 top-full mt-1 w-52 bg-[#0d131f] border border-boba-700 rounded-lg shadow-2xl py-1 z-50 text-xs font-sans divide-y divide-boba-800/80 animate-in fade-in zoom-in-95 duration-100"
              >
                <!-- Kelompok Download -->
                <div class="py-1">
                  <div class="px-3 py-1 text-[10px] font-semibold text-slate-400 uppercase tracking-wider">
                    Download File
                  </div>
                  <button
                    @click="exportData('excel')"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-emerald-300 flex items-center space-x-2 transition"
                  >
                    <Icon icon="lucide:file-spreadsheet" class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                    <span class="flex-1">Excel (.xls)</span>
                  </button>
                  <button
                    @click="exportData('csv')"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-sky-300 flex items-center space-x-2 transition"
                  >
                    <Icon icon="lucide:file-text" class="w-3.5 h-3.5 text-sky-400 shrink-0" />
                    <span class="flex-1">CSV (.csv)</span>
                  </button>
                  <button
                    @click="exportData('json')"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-amber-300 flex items-center space-x-2 transition"
                  >
                    <Icon icon="lucide:file-json" class="w-3.5 h-3.5 text-amber-400 shrink-0" />
                    <span class="flex-1">JSON (.json)</span>
                  </button>
                  <button
                    @click="exportData('sql')"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-purple-300 flex items-center space-x-2 transition"
                  >
                    <Icon icon="lucide:database" class="w-3.5 h-3.5 text-purple-400 shrink-0" />
                    <span class="flex-1">SQL Dump Tabel Aktif (.sql)</span>
                  </button>
                  <button
                    @click="isExportDropdownOpen = false; openDatabaseDumpModal(activeTable?.name)"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-sky-300 flex items-center space-x-2 transition border-t border-boba-800/60 mt-0.5 pt-1.5"
                  >
                    <Icon icon="lucide:database-backup" class="w-3.5 h-3.5 text-sky-400 shrink-0" />
                    <span class="flex-1 font-medium">Dump Database (Pilih Tabel)...</span>
                  </button>
                </div>

                <!-- Kelompok Copy to Clipboard -->
                <div class="py-1">
                  <div class="px-3 py-1 text-[10px] font-semibold text-slate-400 uppercase tracking-wider">
                    Salin ke Clipboard
                  </div>
                  <button
                    @click="copyDataToClipboard('excel')"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-emerald-300 flex items-center space-x-2 transition"
                  >
                    <Icon icon="lucide:clipboard-copy" class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                    <span class="flex-1">Salin untuk Excel (TSV)</span>
                  </button>
                  <button
                    @click="copyDataToClipboard('json')"
                    class="w-full text-left px-3 py-1.5 hover:bg-boba-800 text-slate-200 hover:text-amber-300 flex items-center space-x-2 transition"
                  >
                    <Icon icon="lucide:clipboard-copy" class="w-3.5 h-3.5 text-amber-400 shrink-0" />
                    <span class="flex-1">Salin sebagai JSON</span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- Multi-Query Result Set Switcher Bar -->
        <div
          v-if="hasTabularResults && queryResults.length > 1 && activeViewTab === 'data'"
          class="px-3 py-1.5 bg-[#141a29] border-b border-boba-800 flex items-center space-x-2.5 text-xs font-mono select-none shrink-0 shadow-inner"
        >
          <label for="query-result-select" class="text-[11px] text-slate-400 font-sans font-bold shrink-0">Hasil Query ({{ queryResults.length }} Query):</label>
          <div class="relative inline-flex items-center">
            <select
              id="query-result-select"
              v-model.number="activeResultIndex"
              class="bg-boba-950 text-sky-300 font-mono text-xs border border-boba-700 hover:border-slate-500 rounded px-2.5 py-1 pr-7 focus:outline-none focus:border-sky-500 cursor-pointer shadow-sm appearance-none"
            >
              <option
                v-for="(res, rIdx) in queryResults"
                :key="rIdx"
                :value="rIdx"
              >
                Result {{ rIdx + 1 }} {{ (res?.rows && res.rows.length > 0) ? `(${res.rows.length} baris)` : (res && res.affected_rows > 0 ? `(${res.affected_rows} affected)` : '') }}
              </option>
            </select>
            <div class="pointer-events-none absolute right-2 flex items-center text-slate-400">
              <svg class="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7" />
              </svg>
            </div>
          </div>
          <span class="text-[10px] text-slate-500 font-sans">
            Menampilkan Result {{ activeResultIndex + 1 }} dari {{ queryResults.length }}
          </span>
        </div>

        <!-- Fitur 1: Visual Multi-Filter Bar with Per-Condition AND / OR -->
        <div
          v-if="activeTable?.columns && activeTable.columns.length > 0 && activeViewTab === 'data'"
          class="bg-[#0e131f] border-b border-boba-800 flex flex-col px-3 py-2 space-y-2 text-xs font-mono shrink-0"
        >
          <!-- Multi-Filter Header Controls -->
          <div class="flex items-center justify-between gap-2 flex-wrap">
            <div class="flex items-center space-x-2">
              <button
                type="button"
                @click="isFilterRulesExpanded = !isFilterRulesExpanded"
                class="text-slate-300 hover:text-white text-[11px] font-sans font-bold flex items-center space-x-1.5 px-1.5 py-0.5 rounded hover:bg-boba-800/70 transition"
                :title="isFilterRulesExpanded ? 'Sembunyikan panel aturan WHERE' : 'Tampilkan panel aturan WHERE'"
              >
                <Icon
                  :icon="isFilterRulesExpanded ? 'lucide:chevron-down' : 'lucide:chevron-right'"
                  class="w-3.5 h-3.5 text-slate-400"
                />
                <Icon icon="lucide:filter" class="w-3.5 h-3.5 text-sky-400" />
                <span>Multi-Filter Query</span>
                <span
                  v-if="filterState?.active"
                  class="px-1.5 py-0.2 bg-emerald-950 border border-emerald-600/70 text-emerald-300 rounded text-[9px] font-mono"
                >
                  Aktif ({{ filterState.rules?.length ?? 0 }} Aturan)
                </span>
              </button>
            </div>

            <div class="flex items-center space-x-1.5 flex-wrap gap-y-1">
              <!-- Bulk Actions if Rows Selected -->
              <button
                v-if="selectedRowIndices.length > 0 && activeTable"
                @click="openBulkEditModal"
                class="px-2.5 py-1 bg-sky-700 hover:bg-sky-600 text-white rounded text-[11px] font-medium transition flex items-center space-x-1 shadow"
                :title="`Edit atau Find & Replace ${selectedRowIndices.length} baris yang dipilih`"
              >
                <Icon icon="lucide:edit-3" class="w-3.5 h-3.5" />
                <span>Edit Terpilih ({{ selectedRowIndices.length }})</span>
              </button>
              <button
                v-if="selectedRowIndices.length > 0"
                @click="confirmBulkDeleteRows"
                class="px-2.5 py-1 bg-rose-700 hover:bg-rose-600 text-white rounded text-[11px] font-medium transition flex items-center space-x-1 shadow animate-pulse"
                :title="`Hapus ${selectedRowIndices.length} baris yang dipilih`"
              >
                <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                <span>Hapus Terpilih ({{ selectedRowIndices.length }})</span>
              </button>

              <!-- Jump to Column in Data Grid -->
              <DbmsSearchSelect
                v-if="queryResult?.columns && queryResult.columns.length > 0"
                model-value=""
                :options="gridJumpColumnOptions"
                placeholder="Loncat kolom..."
                search-placeholder="Cari kolom untuk scroll..."
                empty-text="Kolom tidak ditemukan."
                icon="lucide:move-horizontal"
                trigger-class="!py-0.5 !text-[11px] !min-w-[130px] max-w-[155px]"
                @change="jumpToGridColumn"
              />

              <!-- Quick Search in Table Data -->
              <div class="relative flex items-center">
                <Icon icon="lucide:search" class="w-3.5 h-3.5 absolute left-2 text-slate-400 pointer-events-none" />
                <input
                  v-model="gridSearchQuery"
                  @keydown.esc="gridSearchQuery = ''"
                  type="text"
                  placeholder="Cari cepat data..."
                  title="Cari cepat di halaman data ini (Esc untuk bersihkan)"
                  class="bg-boba-950 border border-boba-700 focus:border-sky-500 rounded pl-7 pr-6 py-0.5 text-[11px] text-slate-200 placeholder-slate-500 focus:outline-none w-44 transition font-mono"
                />
                <button
                  v-if="gridSearchQuery"
                  @click="gridSearchQuery = ''"
                  class="absolute right-1.5 text-slate-400 hover:text-white text-xs"
                  title="Bersihkan pencarian"
                >
                  ✕
                </button>
              </div>

              <button
                @click="addFilterRule"
                class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded text-[11px] transition flex items-center space-x-1 border border-boba-700"
              >
                <Icon icon="lucide:plus" class="w-3 h-3" />
                <span>Kondisi</span>
              </button>
              <button
                @click="applyMultiFilter"
                class="px-3.5 py-1 bg-sky-600 hover:bg-sky-500 text-white rounded text-[11px] font-semibold shadow transition"
              >
                Terapkan Filter
              </button>
              <button
                v-if="filterState?.active"
                @click="resetMultiFilter"
                class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-[11px] transition"
              >
                Reset
              </button>
            </div>
          </div>

          <!-- Dynamic Filter Conditions Rows (Per-Filter Conjunction) -->
          <div v-if="isFilterRulesExpanded && filterState?.rules && filterState.rules.length > 0" class="space-y-1.5 max-h-44 overflow-y-auto pr-1">
            <div
              v-for="(rule, rIdx) in filterState.rules"
              :key="rule.id"
              class="flex items-center space-x-2 bg-[#121826]/60 p-1 rounded-md border border-boba-800/80"
            >
              <!-- First row shows WHERE, subsequent rows show individual AND / OR selector -->
              <div class="w-18 shrink-0 flex justify-center">
                <span
                  v-if="rIdx === 0"
                  class="px-2 py-1 bg-boba-900 border border-boba-700 text-slate-400 rounded text-[10px] font-bold font-mono"
                >
                  WHERE
                </span>
                <select
                  v-else
                  v-model="rule.conjunction"
                  class="bg-sky-950 border border-sky-600/60 rounded px-1.5 py-0.5 text-xs text-sky-300 font-bold focus:outline-none cursor-pointer"
                >
                  <option value="AND">AND</option>
                  <option value="OR">OR</option>
                </select>
              </div>

              <!-- Column Selector (Searchable) -->
              <DbmsColumnSearchSelect
                v-model="rule.column"
                :columns="activeTable?.columns ?? []"
                placeholder="-- Pilih Kolom --"
                @change="onFilterRuleColumnChange(rule)"
              />

              <!-- Operator Selector -->
              <select
                v-model="rule.operator"
                class="bg-boba-950 border border-boba-700 rounded px-2 py-1 text-xs text-slate-200 focus:outline-none min-w-[125px]"
              >
                <option value="=">= (Sama)</option>
                <option value="!=">!= (Tidak sama)</option>
                <option value="LIKE">LIKE (Mengandung)</option>
                <option value="STARTS WITH">STARTS WITH (Awalan)</option>
                <option value="ENDS WITH">ENDS WITH (Akhiran)</option>
                <option value=">">&gt; Lebih besar</option>
                <option value=">=">&gt;= Lebih besar sama</option>
                <option value="<">&lt; Lebih kecil</option>
                <option value="<=">&lt;= Lebih kecil sama</option>
                <option value="IS NULL">IS NULL (Kosong)</option>
                <option value="IS NOT NULL">IS NOT NULL (Ada isi)</option>
              </select>

              <!-- Value Field -->
              <input
                v-if="!['IS NULL', 'IS NOT NULL'].includes(rule.operator)"
                v-model="rule.value"
                :data-filter-value-id="rule.id"
                @keydown.enter="applyMultiFilter"
                type="text"
                placeholder="Nilai filter..."
                class="flex-1 min-w-[120px] bg-boba-950 border border-boba-700 focus:border-boba-accent rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none font-mono"
              />
              <div v-else class="flex-1"></div>

              <!-- Remove Rule Button -->
              <button
                v-if="filterState.rules.length > 1"
                @click="removeFilterRule(rule.id)"
                title="Hapus kondisi ini"
                class="w-6 h-6 flex items-center justify-center rounded hover:bg-rose-950/80 text-slate-500 hover:text-rose-300 text-xs transition shrink-0"
              >
                ✕
              </button>
            </div>
          </div>
        </div>

        <!-- Unsaved Pending Edits & Draft Rows Banner (Commit / Preview / Rollback Controls) -->
        <div
          v-if="(pendingEditsCount > 0 || (pendingNewRows && pendingNewRows.length > 0)) && activeViewTab === 'data'"
          class="px-3.5 py-2 bg-[#1c1409] border-b border-amber-600/70 flex items-center justify-between text-xs font-sans shadow-md animate-in fade-in shrink-0 select-none gap-2"
        >
          <div class="flex items-center space-x-2.5 text-amber-200 min-w-0">
            <span class="w-2 h-2 rounded-full bg-amber-400 shrink-0"></span>
            <span class="font-bold truncate">
              <span v-if="pendingEditsCount > 0">{{ pendingEditsCount }} sel diedit</span>
              <span v-if="pendingEditsCount > 0 && pendingNewRows?.length > 0"> & </span>
              <span v-if="pendingNewRows?.length > 0">{{ pendingNewRows.length }} baris draft baru</span>
              (belum di-commit ke database).
            </span>
            <span
              v-if="pendingValidationErrorCount > 0"
              class="px-1.5 py-0.5 rounded bg-rose-950 border border-rose-500/70 text-rose-200 text-[10px] font-semibold shrink-0"
              title="Ada sel yang tidak sesuai tipe/aturan kolom"
            >
              {{ pendingValidationErrorCount }} error validasi
            </span>
          </div>

          <div class="flex items-center space-x-2 shrink-0">
            <button
              v-if="canUndoPendingEdit"
              @click="undoLastPendingEdit"
              title="Urungkan edit sel terakhir (Ctrl+Z)"
              class="px-2.5 py-1 bg-boba-900 hover:bg-boba-800 text-slate-300 hover:text-white rounded border border-boba-700 text-xs font-medium transition flex items-center space-x-1"
            >
              <Icon icon="lucide:undo-2" class="w-3.5 h-3.5 text-amber-300" />
              <span>Undo</span>
            </button>
            <button
              @click="openCommitPreviewModal"
              :disabled="committingEdits"
              title="Tinjau SQL UPDATE/INSERT sebelum commit"
              class="px-2.5 py-1 bg-boba-900 hover:bg-boba-800 text-sky-300 hover:text-sky-200 rounded border border-sky-700/70 text-xs font-medium transition flex items-center space-x-1"
            >
              <Icon icon="lucide:file-code" class="w-3.5 h-3.5" />
              <span>Lihat SQL</span>
            </button>
            <button
              @click="rollbackPendingEdits"
              class="px-3 py-1 bg-boba-900 hover:bg-boba-800 text-slate-300 hover:text-white rounded border border-boba-700 text-xs font-medium transition flex items-center space-x-1.5"
            >
              <Icon icon="lucide:rotate-ccw" class="w-3.5 h-3.5 text-slate-400" />
              <span>Batalkan</span>
            </button>
            <button
              @click="commitPendingEdits"
              :disabled="committingEdits"
              title="Simpan semua perubahan ke database (Ctrl+S)"
              class="px-4 py-1 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded font-bold text-xs shadow-lg transition flex items-center space-x-1.5"
            >
              <span v-if="committingEdits" class="w-3 h-3 border border-white border-t-transparent rounded-full animate-spin"></span>
              <Icon v-else icon="lucide:check" class="w-3.5 h-3.5" />
              <span>{{ committingEdits ? 'Menyimpan...' : 'Simpan Perubahan (Commit)' }}</span>
            </button>
          </div>
        </div>

        <!-- Schema Load Error Banner (independent of per-tab query errors) -->
        <div v-if="schemaError" class="p-3 bg-amber-950/60 border-b border-amber-800 text-amber-200 text-xs font-mono select-text flex items-start space-x-2">
          <span class="text-xs text-amber-400 font-bold shrink-0">[SCHEMA]</span>
          <div class="flex-1 break-all">{{ schemaError }}</div>
          <button
            @click="schemaError = null"
            title="Tutup pesan error skema"
            class="text-amber-300/80 hover:text-amber-100 px-1 rounded shrink-0"
          >
            ✕
          </button>
        </div>

        <!-- Query Error Banner (per-tab) -->
        <div v-if="errorMessage" class="p-3 bg-rose-950/60 border-b border-rose-800 text-rose-300 text-xs font-mono select-text flex items-start space-x-2">
          <span class="text-xs text-rose-400 font-bold shrink-0">[ERR]</span>
          <div class="flex-1 break-all">{{ errorMessage }}</div>
          <button
            @click="errorMessage = null"
            title="Tutup pesan error tab ini"
            class="text-rose-300/80 hover:text-rose-100 px-1 rounded shrink-0"
          >
            ✕
          </button>
        </div>

        <!-- VIEW 1: Interactive Data Table Grid -->
        <div v-if="activeViewTab === 'data'" class="flex-1 flex flex-col overflow-hidden bg-[#07090e] relative font-mono text-xs select-text">
          <div ref="gridScrollRef" tabindex="0" @scroll.passive="onGridScroll" @keydown="handleGridKeyDown" class="flex-1 overflow-auto outline-none">
            <table v-if="queryResult?.columns && queryResult.columns.length > 0" class="w-full text-left border-collapse">
              <thead class="bg-[#141a29] sticky top-0 z-10 border-b border-boba-800 shadow-sm text-slate-300">
                <tr>
                  <th class="px-2 py-1.5 border-r border-boba-800 w-8 text-center select-none">
                    <input
                      type="checkbox"
                      :checked="isAllSelected"
                      :indeterminate.prop="isIndeterminateSelected"
                      @change="toggleSelectAllRows"
                      class="rounded border-slate-700 bg-boba-950 text-sky-500 focus:ring-0 cursor-pointer"
                      title="Pilih semua baris"
                    />
                  </th>
                  <th class="px-2 py-1.5 text-[10px] text-slate-500 font-mono border-r border-boba-800 w-10 text-center">#</th>
                  <th
                    v-for="(col, cIdx) in queryResult.columns"
                    :key="col"
                    :data-grid-col="col"
                    @click="toggleSortColumn(cIdx)"
                    :style="columnWidths[col] ? { width: `${columnWidths[col]}px`, minWidth: `${columnWidths[col]}px` } : {}"
                    :class="[
                      'px-3 py-1.5 border-r border-boba-800 font-semibold tracking-wide text-sky-300 select-none whitespace-nowrap cursor-pointer hover:bg-sky-950/60 transition group relative',
                      highlightedGridCol === col ? 'bg-sky-900/70 ring-2 ring-inset ring-sky-400 text-white' : ''
                    ]"
                    :title="`Klik untuk mengurutkan (Sort ${isColSorted(cIdx, col) ? (sortState.direction === 'asc' ? 'Descending' : 'Default') : 'Ascending'})`"
                  >
                    <div class="flex items-center space-x-1.5 justify-between pr-2">
                      <span class="truncate">{{ col }}</span>
                      <div class="flex items-center text-[10px] shrink-0">
                        <span v-if="isColSorted(cIdx, col)" class="text-amber-400 font-bold">
                          {{ sortState.direction === 'asc' ? '▲' : '▼' }}
                        </span>
                        <span v-else class="text-slate-600 opacity-0 group-hover:opacity-100 transition">
                          ⇅
                        </span>
                      </div>
                    </div>

                    <!-- Column Resizer Handle -->
                    <div
                      @click.stop
                      @mousedown.stop="startResizeGridColumn($event, col)"
                      @dblclick.stop="resetGridColumnWidth(col)"
                      class="absolute right-0 top-0 bottom-0 w-2 cursor-col-resize hover:bg-sky-400/80 active:bg-sky-400 transition z-20 group/resizer flex items-center justify-center"
                      title="Tarik untuk ubah lebar kolom (klik ganda untuk reset)"
                    >
                      <div class="h-full w-px bg-boba-800 group-hover/resizer:bg-sky-400"></div>
                    </div>
                  </th>
                  <th class="px-3 py-1.5 text-slate-400 select-none w-24 text-center">
                    Aksi
                  </th>
                </tr>
              </thead>
              <tbody class="divide-y divide-boba-850">
                <!-- Virtual Scroll Top Spacer -->
                <tr v-if="virtualRange.topPad > 0" aria-hidden="true">
                  <td :colspan="gridTotalColSpan" :style="{ height: `${virtualRange.topPad}px`, padding: '0', border: '0' }"></td>
                </tr>

                <!-- Existing Saved Rows (windowed virtual rendering for large result sets) -->
                <tr
                  v-for="({ row, origIdx: rIdx }, localIdx) in visibleRowEntries"
                  :key="rIdx"
                  :class="[
                    'h-[29px] hover:bg-boba-800/40 group',
                    selectedRowSet.has(rIdx) ? 'bg-sky-950/50' : ''
                  ]"
                >
                  <td class="px-2 py-1 border-r border-boba-850 text-center select-none">
                    <input
                      type="checkbox"
                      :checked="selectedRowSet.has(rIdx)"
                      @change="toggleSelectRow(rIdx)"
                      class="rounded border-slate-700 bg-boba-950 text-sky-500 focus:ring-0 cursor-pointer"
                    />
                  </td>
                  <td class="px-2 py-1 text-[10px] text-slate-600 border-r border-boba-850 text-center select-none">
                    {{ (currentPage - 1) * pageSize + virtualRange.start + localIdx + 1 }}
                  </td>
                  <td
                    v-for="(val, cIdx) in row"
                    :key="cIdx"
                    :data-grid-cell="`${rIdx}_${cIdx}`"
                    @click="selectGridCell(rIdx, cIdx)"
                    @dblclick="selectGridCell(rIdx, cIdx); startInlineCellEdit(rIdx, cIdx, val)"
                    @contextmenu.prevent.stop="openCellContextMenu($event, rIdx, cIdx, row, val)"
                    :style="queryResult.columns[cIdx] && columnWidths[queryResult.columns[cIdx]] ? { maxWidth: `${columnWidths[queryResult.columns[cIdx]]}px`, width: `${columnWidths[queryResult.columns[cIdx]]}px` } : {}"
                    :class="[
                      'border-r border-boba-850 text-slate-300 whitespace-nowrap max-w-xs cursor-pointer relative',
                      editingCell?.rIdx === rIdx && editingCell?.cIdx === cIdx
                        ? 'p-0.5 bg-sky-950 ring-1 ring-sky-400 z-10'
                        : 'px-3 py-1 truncate ' + (
                            pendingEditErrors[`${rIdx}_${cIdx}`]
                              ? (selectedGridCell?.rIdx === rIdx && selectedGridCell?.cIdx === cIdx
                                  ? 'bg-rose-950/80 text-rose-200 font-semibold ring-2 ring-inset ring-rose-400'
                                  : 'bg-rose-950/70 text-rose-200 font-semibold ring-1 ring-inset ring-rose-500')
                              : selectedGridCell?.rIdx === rIdx && selectedGridCell?.cIdx === cIdx
                                ? (isCellPending(rIdx, cIdx) ? 'bg-amber-950/80 text-amber-200 border-amber-600/70 font-semibold ring-2 ring-inset ring-sky-400' : 'bg-sky-950/60 text-sky-100 ring-1 ring-inset ring-sky-400')
                                : (isCellPending(rIdx, cIdx) ? 'bg-amber-950/80 text-amber-200 border-amber-600/70 font-semibold ring-1 ring-amber-500/50' : 'hover:bg-sky-950/40')
                          )
                    ]"
                    :title="getCellTooltip(rIdx, cIdx, val)"
                  >
                    <!-- Active Inline Cell Editor (Typed + Explicit NULL/Now Controls) -->
                    <div
                      v-if="editingCell?.rIdx === rIdx && editingCell?.cIdx === cIdx"
                      class="flex items-center gap-0.5 min-w-[120px]"
                    >
                      <select
                        v-if="editingCell.kind === 'boolean'"
                        ref="inlineInputRef"
                        v-model="editingCell.tempValue"
                        @change="editingCell.isNull = editingCell.tempValue === '__NULL__'"
                        @keydown.enter.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, moveRowDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.tab.prevent="saveInlineCellEdit(rIdx, cIdx, { moveColDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.esc.prevent="cancelInlineCellEdit(true)"
                        @blur="handleInlineBlur(rIdx, cIdx)"
                        class="flex-1 min-w-0 bg-[#070a12] border border-sky-400 text-sky-200 px-1 py-0.5 rounded text-xs font-mono outline-none"
                      >
                        <option value="1">TRUE (1)</option>
                        <option value="0">FALSE (0)</option>
                        <option value="__NULL__">NULL</option>
                      </select>

                      <select
                        v-else-if="editingCell.kind === 'enum' && editingCell.options.length > 0"
                        ref="inlineInputRef"
                        v-model="editingCell.tempValue"
                        @change="editingCell.isNull = editingCell.tempValue === '__NULL__'"
                        @keydown.enter.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, moveRowDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.tab.prevent="saveInlineCellEdit(rIdx, cIdx, { moveColDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.esc.prevent="cancelInlineCellEdit(true)"
                        @blur="handleInlineBlur(rIdx, cIdx)"
                        class="flex-1 min-w-0 bg-[#070a12] border border-sky-400 text-sky-200 px-1 py-0.5 rounded text-xs font-mono outline-none"
                      >
                        <option value="__NULL__">NULL</option>
                        <option v-for="opt in editingCell.options" :key="opt" :value="opt">{{ opt }}</option>
                      </select>

                      <input
                        v-else-if="editingCell.kind === 'date' || editingCell.kind === 'datetime' || editingCell.kind === 'time'"
                        ref="inlineInputRef"
                        v-model="editingCell.tempValue"
                        :type="editingCell.kind === 'datetime' ? 'datetime-local' : editingCell.kind"
                        :step="editingCell.kind === 'date' ? undefined : '1'"
                        @input="editingCell.isNull = false"
                        @keydown.enter.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, moveRowDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.tab.prevent="saveInlineCellEdit(rIdx, cIdx, { moveColDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.esc.prevent="cancelInlineCellEdit(true)"
                        @blur="handleInlineBlur(rIdx, cIdx)"
                        class="flex-1 min-w-0 bg-[#070a12] border border-sky-400 text-sky-200 px-1 py-0.5 rounded text-xs font-mono outline-none"
                      />

                      <input
                        v-else
                        ref="inlineInputRef"
                        v-model="editingCell.tempValue"
                        :placeholder="editingCell.isNull ? 'NULL' : (editingCell.kind === 'text' ? '(kosong)' : '')"
                        @input="editingCell.isNull = false"
                        @keydown.enter.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, moveRowDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.tab.prevent="saveInlineCellEdit(rIdx, cIdx, { moveColDelta: $event.shiftKey ? -1 : 1 })"
                        @keydown.esc.prevent="cancelInlineCellEdit(true)"
                        @keydown.ctrl.delete.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, forceNull: true })"
                        @keydown.ctrl.backspace.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, forceNull: true })"
                        @blur="handleInlineBlur(rIdx, cIdx)"
                        class="flex-1 min-w-0 bg-[#070a12] border border-sky-400 text-sky-200 px-1.5 py-0.5 rounded text-xs font-mono outline-none shadow-inner"
                      />

                      <button
                        v-if="editingCell.kind === 'date' || editingCell.kind === 'datetime' || editingCell.kind === 'time'"
                        type="button"
                        @mousedown.prevent="setInlineEditorNow"
                        title="Isi tanggal/waktu sekarang"
                        class="px-1 py-0.5 bg-sky-900/80 hover:bg-sky-700 text-sky-200 rounded text-[9px] font-sans shrink-0"
                      >
                        Now
                      </button>

                      <button
                        v-if="editingCell.kind !== 'boolean' && editingCell.kind !== 'enum'"
                        type="button"
                        @mousedown.prevent="saveInlineCellEdit(rIdx, cIdx, { returnFocus: true, forceNull: true })"
                        title="Set nilai sel ke SQL NULL (Ctrl+Delete)"
                        class="px-1 py-0.5 bg-slate-800 hover:bg-amber-900/80 text-slate-300 hover:text-amber-200 rounded text-[9px] font-mono shrink-0"
                      >
                        NULL
                      </button>
                    </div>

                    <!-- Render Cell Value -->
                    <template v-else>
                      <span
                        v-if="pendingEditErrors[`${rIdx}_${cIdx}`]"
                        class="inline-block w-1.5 h-1.5 rounded-full bg-rose-400 mr-1"
                        :title="pendingEditErrors[`${rIdx}_${cIdx}`]"
                      ></span>
                      <span
                        v-else-if="isCellPending(rIdx, cIdx)"
                        class="inline-block w-1.5 h-1.5 rounded-full bg-amber-400 mr-1 animate-pulse"
                        title="Perubahan belum di-commit"
                      ></span>
                      <span v-if="val === null" class="text-slate-600 italic">NULL</span>
                      <span v-else-if="val === ''" class="text-slate-600 italic text-[10px]">(kosong)</span>
                      <span v-else-if="typeof val === 'boolean'" :class="val ? 'text-emerald-400' : 'text-rose-400'">
                        {{ val ? 'TRUE' : 'FALSE' }}
                      </span>
                      <span v-else-if="typeof val === 'object'" class="text-purple-400">
                        {{ JSON.stringify(val) }}
                      </span>
                      <span v-else>{{ val }}</span>
                    </template>
                  </td>
                  <td class="px-2 py-1 text-center select-none whitespace-nowrap">
                    <div class="opacity-0 group-hover:opacity-100 flex items-center justify-center space-x-1.5">
                      <button
                        @click="copyRowAsJson(row)"
                        title="Salin 1 Baris Lengkap ke Clipboard (JSON)"
                        class="p-1 hover:bg-sky-900/60 rounded text-slate-400 hover:text-sky-300 text-[11px]"
                      >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5L14.5 2z"/><polyline points="14 2 14 8 20 8"/><path d="M10 12a1 1 0 0 0-1 1v1a1 1 0 0 1-1 1 1 1 0 0 1 1 1v1a1 1 0 0 0 1 1"/><path d="M14 18a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1 1 1 0 0 1-1-1v-1a1 1 0 0 0-1-1"/></svg>
                      </button>
                      <button
                        @click="cloneRow(row)"
                        title="Clone / Duplikat Baris ke Baris Baru"
                        class="p-1 hover:bg-sky-900/60 rounded text-sky-400 hover:text-sky-200 text-xs"
                      >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>
                      </button>
                      <button
                        @click="openEditRowModal(row)"
                        title="Edit baris data (Modal)"
                        class="p-1 hover:bg-amber-900/60 rounded text-amber-400 hover:text-amber-200 text-xs"
                      >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>
                      </button>
                      <button
                        @click="handleDeleteRow(row)"
                        title="Hapus baris data"
                        class="p-1 hover:bg-rose-900/60 rounded text-rose-400 hover:text-rose-200 text-xs"
                      >
                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/></svg>
                      </button>
                    </div>
                  </td>
                </tr>

                <!-- Virtual Scroll Bottom Spacer -->
                <tr v-if="virtualRange.bottomPad > 0" aria-hidden="true">
                  <td :colspan="gridTotalColSpan" :style="{ height: `${virtualRange.bottomPad}px`, padding: '0', border: '0' }"></td>
                </tr>

                <!-- Draft Pending Insert / Cloned Rows -->
                <tr
                  v-for="nRow in (pendingNewRows ?? [])"
                  :key="nRow.tempId"
                  class="bg-emerald-950/30 hover:bg-emerald-950/50 transition border-b border-emerald-800/60 ring-1 ring-emerald-500/40"
                >
                  <td colspan="2" class="px-2 py-1 text-[9px] text-emerald-300 border-r border-emerald-800/60 text-center select-none font-bold font-sans">
                    + BARU
                  </td>
                  <td
                    v-for="col in (queryResult?.columns ?? [])"
                    :key="col"
                    class="px-2 py-0.5 border-r border-emerald-800/60 text-emerald-200 whitespace-nowrap"
                  >
                    <input
                      v-model="nRow.values[col]"
                      :placeholder="activeTable?.columns.find(c => c.name === col)?.default_value ? `Default: ${activeTable?.columns.find(c => c.name === col)?.default_value}` : 'NULL'"
                      class="w-full bg-[#070f0c] border border-emerald-600/70 focus:border-emerald-400 text-emerald-200 px-1.5 py-0.5 rounded text-xs font-mono outline-none shadow-inner"
                    />
                  </td>
                  <td class="px-2 py-1 text-center select-none whitespace-nowrap">
                    <button
                      @click="removeDraftRow(nRow.tempId)"
                      title="Batalkan baris draft baru ini"
                      class="px-2 py-0.5 hover:bg-rose-950 rounded text-slate-400 hover:text-rose-300 transition text-[11px] font-bold"
                    >
                      ✕ Hapus
                    </button>
                  </td>
                </tr>
              </tbody>
            </table>

            <!-- Loading State while current tab query is running -->
            <div
              v-else-if="isActiveTabExecuting"
              class="h-full flex flex-col items-center justify-center p-8 text-center space-y-2.5 select-none"
            >
              <Icon icon="lucide:loader-2" class="w-6 h-6 text-sky-400 animate-spin" />
              <div class="text-xs text-slate-300 font-medium">Menjalankan query...</div>
              <button
                v-if="activeTabQueryId"
                @click="cancelActiveTabQuery"
                :disabled="cancellingTabId === activeQueryTabId"
                class="mt-1 px-3 py-1 bg-rose-700 hover:bg-rose-600 disabled:opacity-50 text-white rounded text-xs font-medium transition flex items-center space-x-1.5 shadow"
              >
                <Icon icon="lucide:square" class="w-3 h-3 fill-current" />
                <span>{{ cancellingTabId === activeQueryTabId ? 'Membatalkan...' : 'Batalkan Query' }}</span>
              </button>
            </div>

            <!-- Empty State / DDL Execution Success State Grid -->
            <div
              v-else-if="!isActiveTabExecuting && !errorMessage"
              class="h-full flex flex-col items-center justify-center p-8 text-center space-y-2 select-none"
            >
              <template v-if="queryResults && queryResults.length > 0">
                <div class="w-10 h-10 rounded-full bg-emerald-950/80 border border-emerald-600/50 flex items-center justify-center text-emerald-400">
                  <Icon icon="lucide:check-circle-2" class="w-5 h-5" />
                </div>
                <div class="text-xs text-slate-200 font-medium">
                  {{ queryResults.length > 1 ? `${queryResults.length} statement berhasil dieksekusi.` : 'Query berhasil dieksekusi.' }}
                </div>
                <div class="text-[11px] text-slate-400 font-mono max-w-md bg-boba-950/80 border border-boba-800 rounded-lg p-2 text-left space-y-1">
                  <div class="text-slate-500 text-[10px] font-sans">Ringkasan Eksekusi:</div>
                  <div v-for="(r, idx) in queryResults" :key="idx" class="flex items-center justify-between text-[10px]">
                    <span class="truncate mr-2 text-slate-300">Statement {{ idx + 1 }}</span>
                    <span class="text-emerald-400 shrink-0 font-sans">
                      {{ r.affected_rows > 0 ? `${r.affected_rows} baris terpengaruh` : 'OK (0 baris)' }}
                      <span class="text-slate-500 ml-1">({{ r.execution_time_ms || 0 }}ms)</span>
                    </span>
                  </div>
                </div>
              </template>
              <template v-else>
                <div class="text-xs text-slate-400 font-medium">Belum ada data ditampilkan</div>
                <div class="text-[11px] text-slate-600">Pilih tabel di navigasi kiri atau jalankan query SQL.</div>
              </template>
            </div>
          </div>

          <!-- Data Grid Pagination Footer with Total Records Counter -->
          <div
            v-if="activeViewTab === 'data' && ((queryResult?.columns && queryResult.columns.length > 0) || Boolean(activeTable))"
            class="px-3 py-1.5 bg-[#121724] border-t border-boba-800 flex items-center justify-between text-xs shrink-0 select-none font-mono"
          >
            <div class="flex items-center space-x-3 text-slate-300">
              <div class="flex items-center space-x-1.5">
                <span class="text-slate-400 text-[11px] font-sans">Halaman:</span>
                <input
                  v-model="pageInput"
                  type="number"
                  min="1"
                  :max="totalPages ?? undefined"
                  inputmode="numeric"
                  title="Ketik nomor halaman lalu tekan Enter untuk melompat"
                  @keydown.enter.prevent="jumpToPage"
                  @blur="jumpToPage"
                  class="w-16 bg-boba-950 border border-boba-700 focus:border-sky-500 rounded px-1.5 py-0.5 text-center text-xs font-bold text-sky-400 focus:outline-none [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
                />
                <span v-if="totalPages !== null" class="text-slate-400 text-[11px]">
                  / {{ totalPages.toLocaleString('id-ID') }}
                </span>
              </div>
              <span class="text-slate-600">|</span>
              <div class="flex items-center space-x-1.5">
                <span class="text-slate-400 text-[11px] font-sans">Limit:</span>
                <select
                  v-model.number="pageSize"
                  @change="handlePageChange(1)"
                  class="bg-boba-950 border border-boba-700 rounded px-1.5 py-0.5 text-xs text-slate-200 focus:outline-none"
                >
                  <option :value="50">50</option>
                  <option :value="100">100</option>
                  <option :value="250">250</option>
                  <option :value="500">500</option>
                </select>
              </div>
              <span class="text-slate-600">|</span>
              <!-- Total Records Counter Display -->
              <div class="flex items-center space-x-1.5 text-slate-300 text-[11px]">
                <span class="text-slate-400 font-sans">Total Data:</span>
                <span class="font-bold text-emerald-400">
                  {{ typeof totalTableRows === 'number' ? totalTableRows.toLocaleString() : ((queryResult?.rows?.length ?? 0).toLocaleString()) }}
                </span>
                <span class="text-slate-500 font-sans text-[10px]">
                  <template v-if="(queryResult?.rows?.length ?? 0) > 0">
                    (Menampilkan {{ ((currentPage - 1) * pageSize + 1).toLocaleString('id-ID') }} - {{ ((currentPage - 1) * pageSize + (queryResult?.rows?.length ?? 0)).toLocaleString('id-ID') }})
                  </template>
                  <template v-else>(0 baris)</template>
                </span>
              </div>
            </div>

            <div class="flex items-center space-x-1.5">
              <button
                @click="handlePageChange(1)"
                :disabled="currentPage <= 1"
                title="Halaman pertama"
                class="px-2 py-1 bg-boba-800 hover:bg-boba-700 disabled:opacity-40 rounded text-[11px] text-slate-200 transition"
              >
                «
              </button>
              <button
                @click="handlePageChange(currentPage - 1)"
                :disabled="currentPage <= 1"
                class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 disabled:opacity-40 rounded text-[11px] text-slate-200 transition"
              >
                ◀ Prev
              </button>
              <button
                @click="handlePageChange(currentPage + 1)"
                :disabled="!queryResult?.rows || queryResult.rows.length < pageSize || (totalPages !== null && currentPage >= totalPages)"
                class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 disabled:opacity-40 rounded text-[11px] text-slate-200 transition"
              >
                Next ▶
              </button>
              <button
                v-if="totalPages !== null"
                @click="handlePageChange(totalPages)"
                :disabled="currentPage >= totalPages"
                title="Halaman terakhir"
                class="px-2 py-1 bg-boba-800 hover:bg-boba-700 disabled:opacity-40 rounded text-[11px] text-slate-200 transition"
              >
                »
              </button>
            </div>
          </div>
        </div>

        <!-- VIEW 2: Table Structure / Column Meta -->
        <div v-else-if="activeViewTab === 'structure'" class="flex-1 flex flex-col overflow-hidden bg-[#07090e] font-mono text-xs select-text">
          <!-- Structure Toolbar -->
          <div class="px-3 py-2 bg-[#0f1420] border-b border-boba-800 flex items-center justify-between shrink-0 select-none">
            <div class="flex items-center space-x-3 text-slate-300">
              <div class="flex items-center space-x-2">
                <Icon icon="lucide:columns" class="w-4 h-4 text-sky-400" />
                <span class="font-bold text-slate-100">{{ activeTable?.name }}</span>
                <span class="text-slate-500 text-[11px]">({{ activeTable?.columns.length }} Kolom)</span>
              </div>

              <!-- Sub-tab Selector: Columns vs Indexes -->
              <div class="flex items-center space-x-1 bg-boba-950 p-0.5 rounded border border-boba-800">
                <button
                  @click="structSubTab = 'columns'"
                  :class="structSubTab === 'columns' ? 'bg-sky-600 text-white font-semibold' : 'text-slate-400 hover:text-slate-200'"
                  class="px-2 py-0.5 rounded text-[11px] transition flex items-center space-x-1"
                >
                  <Icon icon="lucide:list" class="w-3 h-3" />
                  <span>Kolom</span>
                </button>
                <button
                  @click="structSubTab = 'indexes'; loadTableIndexes()"
                  :class="structSubTab === 'indexes' ? 'bg-sky-600 text-white font-semibold' : 'text-slate-400 hover:text-slate-200'"
                  class="px-2 py-0.5 rounded text-[11px] transition flex items-center space-x-1"
                >
                  <Icon icon="lucide:key" class="w-3 h-3" />
                  <span>Indexes & Keys</span>
                </button>
              </div>
            </div>
            <div class="flex items-center space-x-2">
              <!-- Search Filter in Structure View -->
              <div class="relative flex items-center">
                <Icon icon="lucide:search" class="w-3.5 h-3.5 absolute left-2 text-slate-400 pointer-events-none" />
                <input
                  v-model="structSearchQuery"
                  @keydown.esc="structSearchQuery = ''"
                  type="text"
                  :placeholder="structSubTab === 'columns' ? 'Cari kolom...' : 'Cari indeks...'"
                  title="Cari kolom atau indeks (Esc untuk bersihkan)"
                  class="bg-boba-950 border border-boba-700 focus:border-sky-500 rounded pl-7 pr-6 py-1 text-[11px] text-slate-200 placeholder-slate-500 focus:outline-none w-48 transition font-mono"
                />
                <button
                  v-if="structSearchQuery"
                  type="button"
                  @click="structSearchQuery = ''"
                  class="absolute right-1.5 text-slate-400 hover:text-white text-xs"
                  title="Bersihkan pencarian"
                >
                  ✕
                </button>
              </div>
              <span
                v-if="structSearchQuery.trim()"
                class="text-[10px] text-sky-400 font-mono whitespace-nowrap"
              >
                {{ structSubTab === 'columns' ? `${filteredStructColumns.length} / ${activeTable?.columns.length ?? 0}` : `${filteredStructIndexes.length} / ${tableIndexes.length}` }}
              </span>

              <button
                v-if="isSqlEngine(engine) && activeTable"
                @click="openRenameTableModal(activeTable)"
                class="px-2 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded text-[11px] font-medium transition flex items-center space-x-1 border border-boba-700"
                title="Ubah Nama Tabel (RENAME TABLE)"
              >
                <Icon icon="lucide:pencil" class="w-3 h-3 text-sky-400" />
                <span>Ubah Nama Tabel</span>
              </button>
              <button
                v-if="isSqlEngine(engine) && activeTable"
                @click="confirmTruncateTable(activeTable)"
                class="px-2 py-1 bg-amber-950/60 hover:bg-amber-900/80 text-amber-300 rounded text-[11px] font-medium transition flex items-center space-x-1 border border-amber-800/50"
                :title="supportsTruncate(engine) ? 'Kosongkan Semua Data Tabel (TRUNCATE)' : 'Kosongkan Semua Data Tabel (DELETE)'"
              >
                <Icon icon="lucide:eraser" class="w-3 h-3 text-amber-400" />
                <span>Kosongkan Tabel</span>
              </button>
              <button
                v-if="structSubTab === 'columns'"
                @click="openAddColumnModal"
                class="px-2.5 py-1 bg-emerald-700 hover:bg-emerald-600 text-white rounded text-[11px] font-medium transition flex items-center space-x-1.5 shadow"
                title="Tambah Kolom Baru ke Tabel Ini"
              >
                <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
                <span>Tambah Kolom</span>
              </button>
              <button
                v-else-if="structSubTab === 'indexes'"
                @click="openAddIndexModal"
                :disabled="engine === 'redis' || engine === 'mongodb'"
                class="px-2.5 py-1 bg-indigo-700 hover:bg-indigo-600 text-white rounded text-[11px] font-medium transition flex items-center space-x-1.5 shadow"
                title="Buat Index Baru pada Tabel Ini"
              >
                <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
                <span>Buat Index</span>
              </button>
            </div>
          </div>

          <!-- SUB-VIEW 1: Kolom -->
          <div ref="structColumnsScrollRef" v-if="structSubTab === 'columns'" @scroll.passive="onAuxViewScroll('structureColumns', $event)" class="flex-1 overflow-auto p-3">
            <table v-if="activeTable?.columns && activeTable.columns.length > 0" class="w-full text-left border-collapse border border-boba-800">
              <thead class="bg-[#141a29] border-b border-boba-800 text-slate-300 select-none">
                <tr>
                  <th class="px-2 py-2 border-r border-boba-800 w-8 text-center" title="Urutan / Drag Handle">#</th>
                  <th class="px-3 py-2 border-r border-boba-800 w-24 text-center">Aksi</th>
                  <th class="px-3 py-2 border-r border-boba-800">Nama Kolom</th>
                  <th class="px-3 py-2 border-r border-boba-800">Tipe Data</th>
                  <th class="px-3 py-2 border-r border-boba-800">Primary Key</th>
                  <th class="px-3 py-2 border-r border-boba-800">Nullable</th>
                  <th class="px-3 py-2">Default Value</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-boba-850">
                <tr
                  v-for="{ col, origIdx: sIdx } in filteredStructColumns"
                  :key="col.name"
                  :draggable="(engine === 'mysql' || engine === 'mariadb') && !structSearchQuery.trim()"
                  @dragstart="onStructDragStart(sIdx, $event)"
                  @dragover.prevent="onStructDragOver(sIdx)"
                  @drop="onStructDrop(sIdx)"
                  @dragend="onStructDragEnd"
                  :class="[
                    'hover:bg-boba-800/40 transition-colors',
                    draggedStructIdx === sIdx ? 'opacity-40 bg-sky-950/60' : '',
                    dragOverStructIdx === sIdx && draggedStructIdx !== sIdx ? 'border-t-2 border-sky-400 bg-sky-950/30' : ''
                  ]"
                >
                  <td
                    class="p-1 border-r border-boba-850 text-center select-none"
                    :class="(engine === 'mysql' || engine === 'mariadb') && !structSearchQuery.trim() ? 'cursor-grab active:cursor-grabbing text-slate-500 hover:text-sky-300' : 'text-slate-600'"
                    :title="structSearchQuery.trim() ? 'Hapus filter pencarian untuk mengubah urutan kolom' : ((engine === 'mysql' || engine === 'mariadb') ? 'Tarik untuk memindahkan urutan kolom' : 'Reorder kolom hanya didukung di MySQL / MariaDB')"
                  >
                    <div class="flex items-center justify-center space-x-0.5">
                      <Icon v-if="(engine === 'mysql' || engine === 'mariadb') && !structSearchQuery.trim()" icon="lucide:grip-vertical" class="w-3.5 h-3.5" />
                      <span class="text-[10px] font-mono">{{ sIdx + 1 }}</span>
                    </div>
                  </td>
                  <td class="px-2 py-1.5 border-r border-boba-850 text-center">
                    <div class="flex items-center justify-center space-x-1">
                      <!-- Buat Relasi FK -->
                      <button
                        @click="openAddFkModal(col.name)"
                        :disabled="engine === 'sqlite' || engine === 'redis' || engine === 'mongodb'"
                        :title="engine === 'sqlite' ? 'SQLite tidak dukung ALTER TABLE ADD CONSTRAINT FOREIGN KEY' : (engine === 'redis' || engine === 'mongodb' ? 'NoSQL tidak mendukung Foreign Key relasional' : 'Buat Relasi Foreign Key (FK)')"
                        class="w-6 h-6 inline-flex items-center justify-center rounded transition"
                        :class="(engine === 'sqlite' || engine === 'redis' || engine === 'mongodb') ? 'text-slate-600 cursor-not-allowed opacity-50' : 'text-sky-400 hover:bg-sky-950 hover:text-sky-300'"
                      >
                        <Icon icon="lucide:link" class="w-3.5 h-3.5" />
                      </button>

                      <!-- Edit Kolom -->
                      <button
                        @click="openEditColumnModal(col)"
                        :disabled="engine === 'redis' || engine === 'mongodb'"
                        class="w-6 h-6 inline-flex items-center justify-center rounded text-amber-400 hover:bg-amber-950 hover:text-amber-300 transition"
                        title="Modifikasi Kolom Ini (Rename, Tipe Data, Default)"
                      >
                        <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
                      </button>

                      <!-- Drop Kolom -->
                      <button
                        @click="confirmDropColumn(col.name)"
                        :disabled="engine === 'redis' || engine === 'mongodb'"
                        class="w-6 h-6 inline-flex items-center justify-center rounded text-rose-400 hover:bg-rose-950 hover:text-rose-300 transition"
                        title="Hapus Kolom Ini (DROP COLUMN)"
                      >
                        <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </td>
                  <td class="px-3 py-1.5 font-bold text-sky-300 border-r border-boba-850">
                    <div class="flex items-center justify-between gap-2 group/colrow">
                      <div class="flex items-center space-x-1.5 flex-wrap gap-y-1 min-w-0">
                        <span>{{ col.name }}</span>

                        <!-- Outgoing Foreign Key Badge (Kolom ini merujuk ke tabel lain) -->
                      <span
                        v-for="fk in getColumnOutgoingFks(activeTable.name, col.name)"
                        :key="'out_' + (fk.constraint_name || fk.to_table + '_' + fk.to_column)"
                        :title="`📤 Relasi Foreign Key (${fk.constraint_name || 'FK'}): Merujuk ke ${fk.to_table}.${fk.to_column}`"
                        class="group inline-flex items-center space-x-1 pl-1.5 pr-1 py-0.5 rounded bg-sky-950 border border-sky-600/70 text-[10px] text-sky-300 font-sans font-normal"
                      >
                        <Icon icon="lucide:arrow-right-to-line" class="w-3 h-3 text-sky-400 shrink-0" />
                        <span class="truncate max-w-[130px] font-mono">{{ fk.to_table }}.{{ fk.to_column }}</span>
                        <button
                          v-if="fk.constraint_name"
                          type="button"
                          @click.stop="confirmDropForeignKey(fk)"
                          class="opacity-0 group-hover:opacity-100 p-0.5 hover:bg-red-900/80 hover:text-red-300 rounded text-slate-400 transition"
                          title="Hapus Constraint Foreign Key Ini"
                        >
                          <Icon icon="lucide:x" class="w-2.5 h-2.5" />
                        </button>
                      </span>

                      <!-- Incoming Foreign Key Badge (Kolom ini dirujuk oleh tabel lain) -->
                      <span
                        v-for="fk in getColumnIncomingFks(activeTable.name, col.name)"
                        :key="'in_' + fk.from_table + '_' + fk.from_column"
                        :title="`📥 Direferensikan oleh: ${fk.from_table}.${fk.from_column}`"
                        class="inline-flex items-center space-x-1 px-1.5 py-0.2 rounded bg-emerald-950 border border-emerald-600/70 text-[10px] text-emerald-300 font-sans font-normal"
                      >
                        <Icon icon="lucide:arrow-left-to-line" class="w-3 h-3 text-emerald-400 shrink-0" />
                        <span class="truncate max-w-[130px] font-mono">{{ fk.from_table }}.{{ fk.from_column }}</span>
                      </span>
                      </div>

                      <!-- Quick Actions: Copy & Filter in Data Tab -->
                      <div class="flex items-center space-x-0.5 shrink-0 opacity-0 group-hover/colrow:opacity-100 focus-within:opacity-100 transition">
                        <button
                          type="button"
                          @click.stop="copyColumnName(col.name)"
                          class="p-1 rounded hover:bg-boba-800 text-slate-400 hover:text-sky-300 transition"
                          :title="copiedColumnName === col.name ? 'Tersalin!' : 'Salin nama kolom'"
                        >
                          <Icon
                            :icon="copiedColumnName === col.name ? 'lucide:check' : 'lucide:copy'"
                            :class="['w-3 h-3', copiedColumnName === col.name ? 'text-emerald-400' : '']"
                          />
                        </button>
                        <button
                          v-if="isSqlEngine(engine)"
                          type="button"
                          @click.stop="quickFilterByColumn(col.name)"
                          class="p-1 rounded hover:bg-sky-950 text-slate-400 hover:text-sky-300 transition"
                          title="Filter data berdasarkan kolom ini di tab Data"
                        >
                          <Icon icon="lucide:filter" class="w-3 h-3" />
                        </button>
                      </div>
                    </div>
                  </td>
                  <td class="px-3 py-1.5 text-amber-300 border-r border-boba-850">{{ col.data_type }}</td>
                  <td class="px-3 py-1.5 border-r border-boba-850">
                    <span v-if="col.is_primary_key" class="px-1.5 py-0.5 bg-amber-950 border border-amber-800 text-amber-300 rounded text-[10px] font-bold">PRIMARY KEY</span>
                    <span v-else class="text-slate-600">-</span>
                  </td>
                  <td class="px-3 py-1.5 border-r border-boba-850">
                    <span :class="col.is_nullable ? 'text-emerald-400' : 'text-rose-400'">
                      {{ col.is_nullable ? 'YES' : 'NO' }}
                    </span>
                  </td>
                  <td class="px-3 py-1.5 text-slate-400">{{ col.default_value ?? 'NULL' }}</td>
                </tr>
                <tr v-if="filteredStructColumns.length === 0">
                  <td colspan="7" class="px-3 py-8 text-center text-slate-500 text-xs font-sans italic">
                    Tidak ada kolom yang cocok dengan pencarian "{{ structSearchQuery }}".
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <!-- SUB-VIEW 2: Indexes & Keys -->
          <div ref="structIndexesScrollRef" v-else-if="structSubTab === 'indexes'" @scroll.passive="onAuxViewScroll('structureIndexes', $event)" class="flex-1 overflow-auto p-3">
            <div v-if="loadingIndexes" class="py-12 text-center text-slate-500 text-xs font-mono">
              Memuat data indeks tabel...
            </div>
            <div v-else-if="tableIndexes.length === 0" class="py-12 text-center text-slate-500 text-xs font-mono">
              Tidak ada indeks tambahan yang terdaftar pada tabel ini.
            </div>
            <table v-else class="w-full text-left border-collapse border border-boba-800">
              <thead class="bg-[#141a29] border-b border-boba-800 text-slate-300 select-none">
                <tr>
                  <th class="px-3 py-2 border-r border-boba-800 w-12 text-center">Aksi</th>
                  <th class="px-3 py-2 border-r border-boba-800">Nama Indeks</th>
                  <th class="px-3 py-2 border-r border-boba-800">Tipe / Sifat</th>
                  <th class="px-3 py-2 border-r border-boba-800">Kolom Indeks</th>
                  <th class="px-3 py-2">Struktur Algoritma</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-boba-850">
                <tr v-for="idx in filteredStructIndexes" :key="idx.name" class="hover:bg-boba-800/40">
                  <td class="px-2 py-1.5 border-r border-boba-850 text-center">
                    <button
                      @click="confirmDropIndex(idx.name)"
                      :disabled="idx.name.toUpperCase() === 'PRIMARY'"
                      :title="idx.name.toUpperCase() === 'PRIMARY' ? 'Primary key index tidak dapat dihapus lewat menu ini' : 'Hapus Index (DROP INDEX)'"
                      class="w-6 h-6 inline-flex items-center justify-center rounded transition"
                      :class="idx.name.toUpperCase() === 'PRIMARY' ? 'text-slate-600 cursor-not-allowed opacity-40' : 'text-rose-400 hover:bg-rose-950 hover:text-rose-300'"
                    >
                      <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                    </button>
                  </td>
                  <td class="px-3 py-1.5 font-bold font-mono text-sky-300 border-r border-boba-850">
                    {{ idx.name }}
                  </td>
                  <td class="px-3 py-1.5 border-r border-boba-850">
                    <span v-if="idx.name.toUpperCase() === 'PRIMARY'" class="px-1.5 py-0.5 bg-amber-950 border border-amber-800 text-amber-300 rounded text-[10px] font-bold">
                      PRIMARY KEY
                    </span>
                    <span v-else-if="idx.is_unique" class="px-1.5 py-0.5 bg-purple-950 border border-purple-800 text-purple-300 rounded text-[10px] font-bold">
                      UNIQUE
                    </span>
                    <span v-else class="px-1.5 py-0.5 bg-slate-900 border border-slate-700 text-slate-300 rounded text-[10px]">
                      INDEX
                    </span>
                  </td>
                  <td class="px-3 py-1.5 font-mono text-emerald-300 border-r border-boba-850">
                    {{ idx.columns.join(', ') }}
                  </td>
                  <td class="px-3 py-1.5 text-slate-400 font-mono text-[11px]">
                    {{ idx.index_type || 'BTREE' }}
                  </td>
                </tr>
                <tr v-if="filteredStructIndexes.length === 0">
                  <td colspan="5" class="px-3 py-8 text-center text-slate-500 text-xs font-sans italic">
                    Tidak ada indeks yang cocok dengan pencarian "{{ structSearchQuery }}".
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <!-- VIEW 3: Table DDL Script -->
        <div ref="ddlScrollRef" v-else-if="activeViewTab === 'ddl'" @scroll.passive="onAuxViewScroll('ddl', $event)" class="flex-1 overflow-auto bg-[#07090e] p-3 font-mono text-xs select-text">
          <div class="flex items-center justify-between mb-2">
            <span class="text-slate-400 font-sans text-xs font-semibold">Skrip DDL (Data Definition Language)</span>
            <button
              @click="copyTableDdl"
              class="px-2.5 py-1 bg-boba-800 hover:bg-boba-700 text-slate-200 hover:text-white rounded text-[11px] font-sans flex items-center space-x-1.5 transition border border-boba-700/60 shadow-sm"
              title="Salin skrip DDL ke clipboard"
            >
              <Icon icon="lucide:clipboard" class="w-3.5 h-3.5 text-sky-400" />
              <span>Salin DDL</span>
            </button>
          </div>
          <div class="p-3 bg-boba-950 rounded-lg border border-boba-800 whitespace-pre text-emerald-300 leading-relaxed">
{{ generateTableDdl() }}
          </div>
        </div>

        <!-- VIEW 4: Scoped Entity Relationship Diagram (Only for table tabs) -->
        <div v-else-if="activeViewTab === 'erd' && activeQueryTab?.tableName" class="flex-1 min-h-0 flex overflow-hidden">
          <ErdDiagramView
            :db-config="tab.dbConnection"
            :active-db="activeDatabase"
            :tables="schemaOverview?.tables || []"
            :focus-table-name="activeQueryTab.tableName"
          />
        </div>
      </div>
      </template>
    </div>

    <!-- Fitur 4: EXPLAIN & Optimizer Modal -->
    <div
      v-if="explainResult"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-2xl w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div class="flex items-center space-x-2">
            <h3 class="text-base font-bold text-slate-100">Analisis Rencana Eksekusi (EXPLAIN)</h3>
          </div>
          <button @click="explainResult = null" class="text-slate-400 hover:text-white text-sm">✕</button>
        </div>

        <!-- Full Table Scan Alert -->
        <div
          v-if="explainResult.has_full_table_scan"
          class="p-3.5 bg-amber-950/70 border border-amber-600/70 rounded-xl flex items-start space-x-3 text-amber-200 text-xs"
        >
          <span class="text-xs font-bold text-amber-400 shrink-0">[WARN]</span>
          <div>
            <strong class="font-bold">Full Table Scan Terdeteksi</strong>
            <p class="text-[11px] text-amber-300/90 mt-0.5">
              Query ini memindai seluruh baris tabel tanpa menggunakan indeks yang sesuai. Hal ini dapat menyebabkan beban CPU & I/O tinggi pada dataset besar.
            </p>
          </div>
        </div>

        <!-- Optimizer Suggestions -->
        <div v-if="explainResult.suggestions && explainResult.suggestions.length > 0" class="space-y-1.5">
          <div class="text-[11px] font-semibold text-emerald-400 uppercase tracking-wider">Saran Optimasi Indeks:</div>
          <ul class="space-y-1 bg-emerald-950/30 border border-emerald-900/50 p-3 rounded-lg text-xs text-emerald-200 list-disc list-inside">
            <li v-for="(sug, idx) in explainResult.suggestions" :key="idx">{{ sug }}</li>
          </ul>
        </div>

        <!-- Raw EXPLAIN Output -->
        <div class="space-y-1.5">
          <div class="text-[11px] font-semibold text-slate-400 uppercase tracking-wider">Raw Plan Output:</div>
          <pre class="p-3 bg-black/60 border border-boba-800 rounded-lg text-xs font-mono text-slate-300 overflow-auto whitespace-pre-wrap max-h-56 leading-relaxed">{{ explainResult.raw_output }}</pre>
        </div>

        <div class="flex justify-end pt-2 border-t border-boba-800">
          <button
            @click="explainResult = null"
            class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded-lg text-xs"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>

    <!-- Add Column Modal -->
    <div
      v-if="isAddColumnModalOpen && activeTable"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-lg w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div>
            <h3 class="text-base font-bold text-slate-100 flex items-center space-x-2">
              <Icon icon="lucide:plus" class="w-4 h-4 text-emerald-400" />
              <span>Tambah Kolom Baru</span>
            </h3>
            <p class="text-[11px] text-slate-400 mt-1">
              Menambahkan kolom baru ke tabel <code class="text-sky-300 font-mono">{{ activeTable.name }}</code>
            </p>
          </div>
          <button @click="closeAddColumnModal" class="text-slate-400 hover:text-white p-1 rounded-md hover:bg-boba-800 transition">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>

        <form @submit.prevent="executeAddColumn" class="space-y-4">
          <!-- Column Name -->
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Nama Kolom</label>
            <input
              v-model="addColumnForm.name"
              type="text"
              required
              placeholder="misal: status, created_by, phone_number"
              class="w-full bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none transition"
            />
          </div>

          <!-- Data Type -->
          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <label class="block text-xs font-semibold text-slate-300">Tipe Data</label>
              <span class="text-[10px] text-slate-500">Pilih dari dropdown atau ketik custom (misal: VARCHAR(500), UUID, ENUM)</span>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <select
                :value="addColumnForm.dataType.toUpperCase()"
                @change="handleDataTypeSelect(($event.target as HTMLSelectElement).value)"
                class="bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-2.5 py-2 text-xs text-slate-200 font-mono focus:outline-none transition"
              >
                <optgroup v-for="grp in engineDataTypes" :key="grp.category" :label="grp.category">
                  <option v-for="t in grp.options" :key="t" :value="t.toUpperCase()">{{ t }}</option>
                </optgroup>
              </select>

              <input
                v-model="addColumnForm.dataType"
                type="text"
                required
                placeholder="Ketik tipe data custom..."
                class="bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none transition"
              />
            </div>
          </div>

          <!-- ENUM / SET Value Builder -->
          <div v-if="isEnumType" class="p-3 bg-boba-950/80 border border-emerald-900/40 rounded-lg space-y-2.5 animate-in fade-in duration-200">
            <div class="flex items-center justify-between">
              <span class="text-xs font-semibold text-emerald-400 flex items-center space-x-1.5">
                <Icon icon="lucide:list-plus" class="w-3.5 h-3.5" />
                <span>Opsi Nilai ENUM / SET</span>
              </span>
              <button
                type="button"
                @click="addEnumValue"
                class="px-2 py-0.5 bg-emerald-700 hover:bg-emerald-600 text-white rounded text-[10px] font-medium transition flex items-center space-x-1"
              >
                <Icon icon="lucide:plus" class="w-3 h-3" />
                <span>Tambah Opsi</span>
              </button>
            </div>
            
            <div class="space-y-1.5 max-h-36 overflow-y-auto pr-1">
              <div v-for="(_, idx) in enumValues" :key="idx" class="flex items-center space-x-1.5">
                <span class="text-[10px] text-slate-500 font-mono w-4 text-right">{{ idx + 1 }}.</span>
                <input
                  v-model="enumValues[idx]"
                  @input="syncEnumToDataType"
                  type="text"
                  placeholder="Nilai opsi (misal: active)"
                  class="flex-1 bg-boba-900 border border-boba-700 focus:border-emerald-500 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none transition"
                />
                <button
                  type="button"
                  @click="setDefaultEnumValue(enumValues[idx] || '')"
                  :disabled="!(enumValues[idx] && enumValues[idx]?.trim())"
                  :class="addColumnForm.defaultValue === enumValues[idx] && enumValues[idx]?.trim() ? 'bg-emerald-600 text-white border-emerald-500' : 'bg-boba-900 text-slate-400 hover:text-emerald-300 border-boba-700 hover:border-emerald-600/60'"
                  class="px-2 py-0.5 border rounded text-[10px] font-sans transition shrink-0 flex items-center space-x-1 disabled:opacity-30 disabled:pointer-events-none"
                  title="Jadikan nilai ini sebagai Default Value"
                >
                  <Icon icon="lucide:check-circle-2" class="w-3 h-3" />
                  <span>{{ addColumnForm.defaultValue === enumValues[idx] && enumValues[idx]?.trim() ? 'Default' : 'Set Default' }}</span>
                </button>
                <button
                  type="button"
                  @click="removeEnumValue(idx)"
                  :disabled="enumValues.length <= 1"
                  class="p-1 text-slate-500 hover:text-red-400 disabled:opacity-30 disabled:hover:text-slate-500 transition rounded"
                  title="Hapus opsi"
                >
                  <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          </div>

          <!-- Nullable Checkbox & Default Value -->
          <div class="grid grid-cols-2 gap-4 pt-1">
            <div class="space-y-1.5 flex flex-col justify-center">
              <label class="flex items-center space-x-2 cursor-pointer mt-3">
                <input
                  v-model="addColumnForm.isNullable"
                  type="checkbox"
                  class="rounded bg-boba-950 border-boba-700 text-emerald-500 focus:ring-0 w-4 h-4"
                />
                <span class="text-xs text-slate-200">Izinkan NULL (Nullable)</span>
              </label>
            </div>
            <div class="space-y-1.5">
              <label class="block text-xs font-semibold text-slate-300">Nilai Default (Opsional)</label>
              <input
                v-model="addColumnForm.defaultValue"
                type="text"
                placeholder="misal: 0, 'active', NULL"
                class="w-full bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none transition"
              />
            </div>
          </div>

          <!-- Opsional: Langsung Buat Foreign Key Relasi -->
          <div v-if="engine !== 'sqlite' && engine !== 'redis' && engine !== 'mongodb'" class="p-3 bg-boba-950/70 border border-sky-900/40 rounded-lg space-y-3">
            <label class="flex items-center space-x-2 cursor-pointer">
              <input
                v-model="addColumnForm.addForeignKey"
                type="checkbox"
                class="rounded bg-boba-900 border-boba-700 text-sky-500 focus:ring-0 w-4 h-4"
              />
              <span class="text-xs font-semibold text-sky-300 flex items-center space-x-1.5">
                <Icon icon="lucide:link" class="w-3.5 h-3.5" />
                <span>Hubungkan Relasi Foreign Key (FK) Sekaligus</span>
              </span>
            </label>

            <div v-if="addColumnForm.addForeignKey" class="space-y-3 pt-1 border-t border-boba-800/80 animate-in fade-in duration-200">
              <div class="grid grid-cols-2 gap-3">
                <!-- Target Table -->
                <div class="space-y-1">
                  <label class="block text-[11px] font-medium text-slate-300">Merujuk ke Tabel</label>
                  <select
                    v-model="addColumnForm.fkTargetTable"
                    @change="onAddColumnFkTargetTableChange"
                    required
                    class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none transition"
                  >
                    <option value="" disabled>-- Pilih Tabel Target --</option>
                    <option v-for="tbl in (schemaOverview?.tables || [])" :key="tbl.name" :value="tbl.name">
                      {{ tbl.name }}
                    </option>
                  </select>
                </div>

                <!-- Target Column -->
                <div class="space-y-1">
                  <label class="block text-[11px] font-medium text-slate-300">Kolom Target</label>
                  <select
                    v-model="addColumnForm.fkTargetColumn"
                    :disabled="!addColumnForm.fkTargetTable"
                    required
                    class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none transition disabled:opacity-50"
                  >
                    <option value="" disabled>-- Pilih Kolom --</option>
                    <option v-for="c in addColumnFkTargetColumns" :key="c.name" :value="c.name">{{ c.name }}</option>
                  </select>
                </div>
              </div>

              <div class="grid grid-cols-2 gap-3">
                <div class="space-y-1">
                  <label class="block text-[10px] text-slate-400">ON DELETE</label>
                  <select
                    v-model="addColumnForm.fkOnDelete"
                    class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2 py-1 text-xs text-slate-200 focus:outline-none transition"
                  >
                    <option value="CASCADE">CASCADE</option>
                    <option value="RESTRICT">RESTRICT</option>
                    <option value="SET NULL">SET NULL</option>
                    <option value="NO ACTION">NO ACTION</option>
                  </select>
                </div>
                <div class="space-y-1">
                  <label class="block text-[10px] text-slate-400">ON UPDATE</label>
                  <select
                    v-model="addColumnForm.fkOnUpdate"
                    class="w-full bg-boba-900 border border-boba-700 focus:border-sky-500 rounded px-2 py-1 text-xs text-slate-200 focus:outline-none transition"
                  >
                    <option value="CASCADE">CASCADE</option>
                    <option value="RESTRICT">RESTRICT</option>
                    <option value="SET NULL">SET NULL</option>
                    <option value="NO ACTION">NO ACTION</option>
                  </select>
                </div>
              </div>
            </div>
          </div>

          <!-- Generated SQL Preview -->
          <div v-if="addColumnSqlPreview" class="pt-2">
            <div class="text-[10px] text-slate-500 mb-1">Preview SQL Query:</div>
            <pre class="bg-black/60 border border-boba-800 p-2 rounded text-[9px] text-emerald-300 font-mono whitespace-pre-wrap">{{ addColumnSqlPreview }}</pre>
          </div>

          <div class="flex justify-end space-x-2 pt-4 border-t border-boba-800 mt-4">
            <button
              type="button"
              @click="closeAddColumnModal"
              class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs transition"
            >
              Batal
            </button>
            <button
              type="submit"
              :disabled="!addColumnForm.name.trim() || !addColumnForm.dataType.trim()"
              class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded text-xs font-semibold shadow disabled:opacity-50 disabled:cursor-not-allowed flex items-center space-x-1.5 transition"
            >
              <Icon icon="lucide:play" class="w-3.5 h-3.5" />
              <span>Simpan Kolom</span>
            </button>
          </div>
        </form>
      </div>
    </div>

    <!-- Edit Column Modal -->
    <div
      v-if="isEditColumnModalOpen && activeTable"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-lg w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div>
            <h3 class="text-base font-bold text-slate-100 flex items-center space-x-2">
              <Icon icon="lucide:pencil" class="w-4 h-4 text-amber-400" />
              <span>Modifikasi Kolom: <code class="text-amber-300 font-mono">{{ editColumnForm.originalName }}</code></span>
            </h3>
            <p class="text-[11px] text-slate-400 mt-1">
              Ubah definisi kolom pada tabel <code class="text-sky-300 font-mono">{{ activeTable.name }}</code>
            </p>
          </div>
          <button @click="isEditColumnModalOpen = false" class="text-slate-400 hover:text-white p-1 rounded-md hover:bg-boba-800 transition">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>

        <form @submit.prevent="executeEditColumn" class="space-y-4">
          <!-- Column Name -->
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Nama Kolom</label>
            <input
              v-model="editColumnForm.name"
              type="text"
              required
              placeholder="misal: status, created_by, phone_number"
              class="w-full bg-boba-950 border border-boba-700 focus:border-amber-500 rounded px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none transition"
            />
          </div>

          <!-- Data Type -->
          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <label class="block text-xs font-semibold text-slate-300">Tipe Data</label>
              <span class="text-[10px] text-slate-500">Pilih dari dropdown atau ketik custom</span>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <select
                :value="editColumnForm.dataType.toUpperCase()"
                @change="handleEditDataTypeSelect(($event.target as HTMLSelectElement).value)"
                class="bg-boba-950 border border-boba-700 focus:border-amber-500 rounded px-2.5 py-2 text-xs text-slate-200 font-mono focus:outline-none transition"
              >
                <optgroup v-for="grp in engineDataTypes" :key="grp.category" :label="grp.category">
                  <option v-for="t in grp.options" :key="t" :value="t.toUpperCase()">{{ t }}</option>
                </optgroup>
              </select>

              <input
                v-model="editColumnForm.dataType"
                type="text"
                required
                placeholder="Ketik tipe data custom..."
                class="bg-boba-950 border border-boba-700 focus:border-amber-500 rounded px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none transition"
              />
            </div>
          </div>

          <!-- ENUM / SET Value Builder for Edit -->
          <div v-if="isEditEnumType" class="p-3 bg-boba-950/80 border border-amber-900/40 rounded-lg space-y-2.5 animate-in fade-in duration-200">
            <div class="flex items-center justify-between">
              <span class="text-xs font-semibold text-amber-400 flex items-center space-x-1.5">
                <Icon icon="lucide:list-plus" class="w-3.5 h-3.5" />
                <span>Opsi Nilai ENUM / SET</span>
              </span>
              <button
                type="button"
                @click="addEditEnumValue"
                class="px-2 py-0.5 bg-amber-700 hover:bg-amber-600 text-white rounded text-[10px] font-medium transition flex items-center space-x-1"
              >
                <Icon icon="lucide:plus" class="w-3 h-3" />
                <span>Tambah Opsi</span>
              </button>
            </div>
            
            <div class="space-y-1.5 max-h-36 overflow-y-auto pr-1">
              <div v-for="(_, idx) in editEnumValues" :key="idx" class="flex items-center space-x-1.5">
                <span class="text-[10px] text-slate-500 font-mono w-4 text-right">{{ idx + 1 }}.</span>
                <input
                  v-model="editEnumValues[idx]"
                  @input="syncEditEnumToDataType"
                  type="text"
                  placeholder="Nilai opsi (misal: active)"
                  class="flex-1 bg-boba-900 border border-boba-700 focus:border-amber-500 rounded px-2.5 py-1 text-xs text-slate-100 font-mono focus:outline-none transition"
                />
                <button
                  type="button"
                  @click="setEditDefaultEnumValue(editEnumValues[idx] || '')"
                  :disabled="!(editEnumValues[idx] && editEnumValues[idx]?.trim())"
                  :class="editColumnForm.defaultValue === editEnumValues[idx] && editEnumValues[idx]?.trim() ? 'bg-amber-600 text-white border-amber-500' : 'bg-boba-900 text-slate-400 hover:text-amber-300 border-boba-700 hover:border-amber-600/60'"
                  class="px-2 py-0.5 border rounded text-[10px] font-sans transition shrink-0 flex items-center space-x-1 disabled:opacity-30 disabled:pointer-events-none"
                  title="Jadikan nilai ini sebagai Default Value"
                >
                  <Icon icon="lucide:check-circle-2" class="w-3 h-3" />
                  <span>{{ editColumnForm.defaultValue === editEnumValues[idx] && editEnumValues[idx]?.trim() ? 'Default' : 'Set Default' }}</span>
                </button>
                <button
                  type="button"
                  @click="removeEditEnumValue(idx)"
                  :disabled="editEnumValues.length <= 1"
                  class="p-1 text-slate-500 hover:text-red-400 disabled:opacity-30 disabled:hover:text-slate-500 transition rounded"
                  title="Hapus opsi"
                >
                  <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          </div>

          <!-- Nullable Checkbox & Default Value -->
          <div class="grid grid-cols-2 gap-4 pt-1">
            <div class="space-y-1.5 flex flex-col justify-center">
              <label class="flex items-center space-x-2 cursor-pointer mt-3">
                <input
                  v-model="editColumnForm.isNullable"
                  type="checkbox"
                  class="rounded bg-boba-950 border-boba-700 text-amber-500 focus:ring-0 w-4 h-4"
                />
                <span class="text-xs text-slate-200">Izinkan NULL (Nullable)</span>
              </label>
            </div>
            <div class="space-y-1.5">
              <label class="block text-xs font-semibold text-slate-300">Nilai Default (Opsional)</label>
              <input
                v-model="editColumnForm.defaultValue"
                type="text"
                placeholder="misal: 0, 'active', NULL"
                class="w-full bg-boba-950 border border-boba-700 focus:border-amber-500 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none transition"
              />
            </div>
          </div>

          <!-- Generated SQL Preview -->
          <div v-if="editColumnSqlPreview" class="pt-2">
            <div class="text-[10px] text-slate-500 mb-1">Preview SQL Query:</div>
            <pre class="bg-black/60 border border-boba-800 p-2 rounded text-[9px] text-amber-300 font-mono whitespace-pre-wrap">{{ editColumnSqlPreview }}</pre>
          </div>

          <div class="flex justify-end space-x-2 pt-4 border-t border-boba-800 mt-4">
            <button
              type="button"
              @click="isEditColumnModalOpen = false"
              class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs transition"
            >
              Batal
            </button>
            <button
              type="submit"
              :disabled="!editColumnForm.name.trim() || !editColumnForm.dataType.trim()"
              class="px-4 py-1.5 bg-amber-600 hover:bg-amber-500 text-white rounded text-xs font-semibold shadow disabled:opacity-50 disabled:cursor-not-allowed flex items-center space-x-1.5 transition"
            >
              <Icon icon="lucide:play" class="w-3.5 h-3.5" />
              <span>Simpan Perubahan</span>
            </button>
          </div>
        </form>
      </div>
    </div>

    <!-- Add Index Modal -->
    <div
      v-if="isAddIndexModalOpen && activeTable"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-lg w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div>
            <h3 class="text-base font-bold text-slate-100 flex items-center space-x-2">
              <Icon icon="lucide:key" class="w-4 h-4 text-indigo-400" />
              <span>Buat Indeks Baru</span>
            </h3>
            <p class="text-[11px] text-slate-400 mt-1">
              Tambahkan indeks pencarian untuk tabel <code class="text-sky-300 font-mono">{{ activeTable.name }}</code>
            </p>
          </div>
          <button @click="isAddIndexModalOpen = false" class="text-slate-400 hover:text-white p-1 rounded-md hover:bg-boba-800 transition">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>

        <form @submit.prevent="executeAddIndex" class="space-y-4">
          <!-- Index Name -->
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Nama Indeks</label>
            <input
              v-model="addIndexForm.name"
              type="text"
              required
              placeholder="misal: idx_users_email, idx_orders_status"
              class="w-full bg-boba-950 border border-boba-700 focus:border-indigo-500 rounded px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none transition"
            />
          </div>

          <!-- Index Type -->
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Tipe / Sifat Indeks</label>
            <select
              v-model="addIndexForm.type"
              class="w-full bg-boba-950 border border-boba-700 focus:border-indigo-500 rounded px-2.5 py-1.5 text-xs text-slate-200 font-mono focus:outline-none transition"
            >
              <option value="INDEX">INDEX (Biasa / Non-Unique)</option>
              <option value="UNIQUE">UNIQUE INDEX (Nilai Harus Unik)</option>
              <option v-if="engine === 'mysql' || engine === 'mariadb'" value="FULLTEXT">FULLTEXT INDEX (Pencarian Teks Penuh)</option>
            </select>
          </div>

          <!-- Select Columns for Index -->
          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <label class="block text-xs font-semibold text-slate-300">Pilih Kolom Indeks</label>
              <span class="text-[10px] text-slate-500">Pilih 1 atau lebih kolom (Composite Index)</span>
            </div>
            <div class="grid grid-cols-2 gap-2 max-h-40 overflow-y-auto p-2 bg-boba-950 border border-boba-800 rounded-lg">
              <label
                v-for="c in activeTable.columns"
                :key="c.name"
                class="flex items-center space-x-2 p-1.5 hover:bg-boba-900 rounded cursor-pointer transition text-xs"
              >
                <input
                  type="checkbox"
                  :value="c.name"
                  v-model="addIndexForm.columns"
                  class="rounded bg-boba-900 border-boba-700 text-indigo-500 focus:ring-0 w-3.5 h-3.5"
                />
                <span class="font-mono text-slate-200 truncate">{{ c.name }}</span>
                <span class="text-[10px] text-slate-500 font-mono">({{ c.data_type }})</span>
              </label>
            </div>
          </div>

          <!-- Generated SQL Preview -->
          <div v-if="addIndexSqlPreview" class="pt-2">
            <div class="text-[10px] text-slate-500 mb-1">Preview SQL Query:</div>
            <pre class="bg-black/60 border border-boba-800 p-2 rounded text-[9px] text-indigo-300 font-mono whitespace-pre-wrap">{{ addIndexSqlPreview }}</pre>
          </div>

          <div class="flex justify-end space-x-2 pt-4 border-t border-boba-800 mt-4">
            <button
              type="button"
              @click="isAddIndexModalOpen = false"
              class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs transition"
            >
              Batal
            </button>
            <button
              type="submit"
              :disabled="!addIndexForm.name.trim() || addIndexForm.columns.length === 0"
              class="px-4 py-1.5 bg-indigo-600 hover:bg-indigo-500 text-white rounded text-xs font-semibold shadow disabled:opacity-50 disabled:cursor-not-allowed flex items-center space-x-1.5 transition"
            >
              <Icon icon="lucide:play" class="w-3.5 h-3.5" />
              <span>Simpan Indeks</span>
            </button>
          </div>
        </form>
      </div>
    </div>

    <!-- Create Database Modal -->
    <div
      v-if="isCreateDbModalOpen"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-md w-full p-6 shadow-2xl space-y-4 font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:database" class="w-4 h-4 text-emerald-400" />
            <h3 class="text-base font-bold text-slate-100">Buat Database Baru</h3>
          </div>
          <button @click="isCreateDbModalOpen = false" class="text-slate-400 hover:text-white p-1 rounded-md hover:bg-boba-800 transition">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>

        <form @submit.prevent="executeCreateDatabase" class="space-y-4">
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Nama Database</label>
            <input
              v-model="newDbForm.name"
              type="text"
              required
              placeholder="misal: db_ecommerce, inventory_system"
              class="w-full bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-3 py-2 text-xs text-slate-100 font-mono focus:outline-none transition"
            />
          </div>

          <div v-if="engine === 'mysql' || engine === 'mariadb'" class="grid grid-cols-2 gap-3">
            <div class="space-y-1.5">
              <label class="block text-xs font-semibold text-slate-300">Charset (Opsional)</label>
              <select
                v-model="newDbForm.charset"
                class="w-full bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none font-mono transition"
              >
                <option value="utf8mb4">utf8mb4 (Recommended)</option>
                <option value="utf8">utf8</option>
                <option value="latin1">latin1</option>
              </select>
            </div>
            <div class="space-y-1.5">
              <label class="block text-xs font-semibold text-slate-300">Collation (Opsional)</label>
              <select
                v-model="newDbForm.collation"
                class="w-full bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none font-mono transition"
              >
                <option value="utf8mb4_unicode_ci">utf8mb4_unicode_ci</option>
                <option value="utf8mb4_general_ci">utf8mb4_general_ci</option>
                <option value="utf8_general_ci">utf8_general_ci</option>
              </select>
            </div>
          </div>

          <!-- Generated SQL Preview -->
          <div v-if="createDbSqlPreview" class="pt-1">
            <div class="text-[10px] text-slate-500 mb-1">Preview SQL Query:</div>
            <pre class="bg-black/60 border border-boba-800 p-2 rounded text-[9px] text-emerald-300 font-mono whitespace-pre-wrap">{{ createDbSqlPreview }}</pre>
          </div>

          <div class="flex justify-end space-x-2 pt-3 border-t border-boba-800 mt-4">
            <button
              type="button"
              @click="isCreateDbModalOpen = false"
              class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs transition"
            >
              Batal
            </button>
            <button
              type="submit"
              :disabled="!newDbForm.name.trim()"
              class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded text-xs font-semibold shadow disabled:opacity-50 disabled:cursor-not-allowed flex items-center space-x-1.5 transition"
            >
              <Icon icon="lucide:play" class="w-3.5 h-3.5" />
              <span>Buat Database</span>
            </button>
          </div>
        </form>
      </div>
    </div>

    <!-- Add Foreign Key Modal -->
    <div
      v-if="isAddFkModalOpen && addFkForm.sourceTable"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-lg w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div>
            <h3 class="text-base font-bold text-slate-100 flex items-center space-x-2">
              <Icon icon="lucide:link" class="w-4 h-4 text-sky-400" />
              <span>Buat Relasi Foreign Key (FK)</span>
            </h3>
            <p class="text-[11px] text-slate-400 mt-1">
              Tambahkan konstrain FK untuk <code class="text-sky-300 font-mono">{{ addFkForm.sourceTable }}</code>.<code class="text-sky-300 font-mono">{{ addFkForm.sourceColumn }}</code>
            </p>
          </div>
          <button @click="closeAddFkModal" class="text-slate-400 hover:text-white p-1 rounded-md hover:bg-boba-800 transition">
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>

        <form @submit.prevent="executeAddFk" class="space-y-4">
          <!-- Target Table -->
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Tabel Tujuan (Referensi)</label>
            <DbmsSearchSelect
              v-model="addFkForm.targetTable"
              :options="fkTargetTableOptions"
              placeholder="-- Pilih Tabel --"
              search-placeholder="Cari tabel tujuan..."
              empty-text="Tabel tidak ditemukan."
              full-width
              trigger-class="!px-3 !py-2"
              @change="onTargetTableChange"
            />
          </div>

          <!-- Target Column -->
          <div class="space-y-1.5">
            <label class="block text-xs font-semibold text-slate-300">Kolom Tujuan (Referensi)</label>
            <DbmsColumnSearchSelect
              v-model="addFkForm.targetColumn"
              :columns="targetTableColumns"
              :disabled="!addFkForm.targetTable"
              :allow-clear="false"
              full-width
              placeholder="-- Pilih Kolom --"
              trigger-class="!px-3 !py-2"
            />
            <p v-if="addFkForm.targetTable && targetTableColumns.length === 0" class="text-[10px] text-rose-400">Tabel ini tidak memiliki kolom.</p>
          </div>

          <!-- Actions: ON DELETE & ON UPDATE -->
          <div class="grid grid-cols-2 gap-4 pt-2">
            <div class="space-y-1.5">
              <label class="block text-xs font-semibold text-slate-300">ON DELETE</label>
              <select
                v-model="addFkForm.onDelete"
                class="w-full bg-boba-950 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none transition"
              >
                <option value="CASCADE">CASCADE</option>
                <option value="RESTRICT">RESTRICT</option>
                <option value="SET NULL">SET NULL</option>
                <option value="NO ACTION">NO ACTION</option>
              </select>
            </div>
            <div class="space-y-1.5">
              <label class="block text-xs font-semibold text-slate-300">ON UPDATE</label>
              <select
                v-model="addFkForm.onUpdate"
                class="w-full bg-boba-950 border border-boba-700 focus:border-sky-500 rounded px-2.5 py-1.5 text-xs text-slate-200 focus:outline-none transition"
              >
                <option value="CASCADE">CASCADE</option>
                <option value="RESTRICT">RESTRICT</option>
                <option value="SET NULL">SET NULL</option>
                <option value="NO ACTION">NO ACTION</option>
              </select>
            </div>
          </div>

          <!-- Helper Text -->
          <div class="bg-boba-950/50 border border-boba-800 rounded-lg p-3 space-y-1.5 mt-2">
            <div class="text-[10px] text-slate-400 font-semibold mb-1">Panduan Aksi Relasi:</div>
            <div class="text-[10px] text-slate-400"><strong class="text-sky-300 font-mono">CASCADE:</strong> Jika data induk dihapus/diubah, data anak ini akan otomatis ikut terhapus/berubah.</div>
            <div class="text-[10px] text-slate-400"><strong class="text-sky-300 font-mono">SET NULL:</strong> Jika data induk dihapus/diubah, kolom pada data anak ini diset menjadi NULL.</div>
            <div class="text-[10px] text-slate-400"><strong class="text-sky-300 font-mono">RESTRICT / NO ACTION:</strong> Database akan menolak (error) penghapusan/perubahan data induk jika masih ada data anak yang terkait.</div>
          </div>

          <!-- Generated SQL Preview -->
          <div v-if="addFkSqlPreview" class="pt-2">
            <div class="text-[10px] text-slate-500 mb-1">Preview SQL Query:</div>
            <pre class="bg-black/60 border border-boba-800 p-2 rounded text-[9px] text-emerald-300 font-mono whitespace-pre-wrap">{{ addFkSqlPreview }}</pre>
          </div>

          <div class="flex justify-end space-x-2 pt-4 border-t border-boba-800 mt-4">
            <button
              type="button"
              @click="closeAddFkModal"
              class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs transition"
            >
              Batal
            </button>
            <button
              type="submit"
              :disabled="!addFkForm.targetTable || !addFkForm.targetColumn"
              class="px-4 py-1.5 bg-sky-600 hover:bg-sky-500 text-white rounded text-xs font-semibold shadow disabled:opacity-50 disabled:cursor-not-allowed flex items-center space-x-1.5 transition"
            >
              <Icon icon="lucide:play" class="w-3.5 h-3.5" />
              <span>Eksekusi</span>
            </button>
          </div>
        </form>
      </div>
    </div>

    <!-- Fitur 5: Server Health Monitor Modal -->
    <div
      v-if="isHealthModalOpen"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-xl w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <div>
            <h3 class="text-base font-bold text-slate-100">Database Server Health Monitor</h3>
            <p class="text-[11px] text-slate-400">{{ tab.dbConnection?.name }} ({{ tab.dbConnection?.engine.toUpperCase() }})</p>
          </div>
          <button @click="isHealthModalOpen = false" class="text-slate-400 hover:text-white text-sm">✕</button>
        </div>

        <div v-if="loadingHealth" class="py-10 text-center text-slate-400 text-xs">
          Mengambil metrik server database...
        </div>

        <div v-else-if="serverMetrics" class="space-y-4">
          <!-- Metrics KPI Cards -->
          <div class="grid grid-cols-3 gap-2.5">
            <div class="bg-boba-950 border border-boba-800 p-3 rounded-xl text-center">
              <div class="text-[10px] text-slate-400 uppercase font-semibold">Active Connections</div>
              <div class="text-xl font-black text-sky-400 font-mono mt-1">
                {{ serverMetrics.active_connections }} <span class="text-xs text-slate-500 font-normal">/ {{ serverMetrics.max_connections }}</span>
              </div>
            </div>

            <div class="bg-boba-950 border border-boba-800 p-3 rounded-xl text-center">
              <div class="text-[10px] text-slate-400 uppercase font-semibold">Buffer/Cache Hit Rate</div>
              <div class="text-xl font-black text-emerald-400 font-mono mt-1">
                {{ serverMetrics.cache_hit_rate_pct !== null && serverMetrics.cache_hit_rate_pct !== undefined ? serverMetrics.cache_hit_rate_pct.toFixed(1) + '%' : '100%' }}
              </div>
            </div>

            <div class="bg-boba-950 border border-boba-800 p-3 rounded-xl text-center">
              <div class="text-[10px] text-slate-400 uppercase font-semibold">Uptime</div>
              <div class="text-sm font-bold text-purple-400 font-mono mt-2">
                {{ formatUptime(serverMetrics.uptime_seconds) }}
              </div>
            </div>
          </div>

          <!-- Server Details Table -->
          <div class="bg-boba-950 border border-boba-800 rounded-xl p-3 space-y-2 text-xs font-mono">
            <div class="flex justify-between border-b border-boba-850 pb-1.5">
              <span class="text-slate-400">Server Version:</span>
              <span class="text-slate-200 truncate max-w-xs">{{ serverMetrics.version }}</span>
            </div>
            <div class="flex justify-between border-b border-boba-850 pb-1.5" v-if="serverMetrics.queries_count > 0">
              <span class="text-slate-400">Total Queries/Commands:</span>
              <span class="text-slate-200">{{ serverMetrics.queries_count?.toLocaleString?.() ?? serverMetrics.queries_count }}</span>
            </div>
            <div class="flex justify-between border-b border-boba-850 pb-1.5" v-if="serverMetrics.memory_used_bytes">
              <span class="text-slate-400">Memory Usage:</span>
              <span class="text-slate-200">{{ formatBytes(serverMetrics.memory_used_bytes) }}</span>
            </div>
            <div v-for="(val, k) in serverMetrics.extra_info" :key="k" class="flex justify-between border-b border-boba-850 pb-1.5">
              <span class="text-slate-400">{{ k }}:</span>
              <span class="text-slate-200">{{ val }}</span>
            </div>
          </div>
        </div>

        <div class="flex justify-between items-center pt-2 border-t border-boba-800">
          <button
            @click="openHealthMonitor"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded-lg text-xs"
          >
            Refresh
          </button>
          <button
            @click="isHealthModalOpen = false"
            class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded-lg text-xs"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>

    <!-- Fitur 3: Saved Queries / Snippets Drawer Modal -->
    <div
      v-if="isSnippetsDrawerOpen"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-in fade-in"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-xl w-full p-6 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-3">
          <h3 class="text-base font-bold text-slate-100">SQL Snippets & Saved Queries</h3>
          <button @click="isSnippetsDrawerOpen = false" class="text-slate-400 hover:text-white text-sm">✕</button>
        </div>

        <!-- Quick Save Current Query Section -->
        <div v-if="currentQueryText.trim()" class="p-3 bg-boba-950 rounded-xl border border-boba-800 space-y-2">
          <div class="text-xs font-semibold text-sky-400">Simpan Query Aktif ke Proteksi Data:</div>
          <div class="flex space-x-2">
            <input
              v-model="newSnippetTitle"
              type="text"
              placeholder="Judul Snippet (misal: Laporan Penjualan)..."
              class="flex-1 bg-boba-900 border border-boba-700 rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none"
            />
            <button
              @click="handleSaveSnippet"
              :disabled="!newSnippetTitle.trim()"
              class="px-3 py-1 bg-amber-600 hover:bg-amber-500 disabled:opacity-50 text-white rounded text-xs font-medium transition"
            >
              + Simpan
            </button>
          </div>
        </div>

        <!-- Scope Filter Tabs -->
        <div class="flex items-center space-x-2 border-b border-boba-800 pb-2 text-xs">
          <button
            @click="snippetScope = 'connection'"
            :class="[
              'px-2.5 py-1 rounded font-medium transition',
              snippetScope === 'connection'
                ? 'bg-amber-600 text-white shadow-sm'
                : 'bg-boba-950 text-slate-400 hover:text-slate-200'
            ]"
          >
            Koneksi Ini: {{ tab.dbConnection?.name }} ({{ currentConnectionSnippetsCount }})
          </button>
          <button
            @click="snippetScope = 'all'"
            :class="[
              'px-2.5 py-1 rounded font-medium transition',
              snippetScope === 'all'
                ? 'bg-amber-600 text-white shadow-sm'
                : 'bg-boba-950 text-slate-400 hover:text-slate-200'
            ]"
          >
            Semua Snippet ({{ dbmsStore.savedQueries.length }})
          </button>
        </div>

        <!-- Saved Queries List -->
        <div class="space-y-1.5 max-h-64 overflow-y-auto">
          <div v-if="filteredSnippets.length === 0" class="py-6 text-center text-slate-500 text-xs">
            Belum ada query tersimpan untuk {{ snippetScope === 'connection' ? 'koneksi ini' : 'proteksi data' }}.
          </div>
          <div
            v-for="snip in filteredSnippets"
            :key="snip.id"
            class="px-3 py-2 bg-boba-950/70 border border-boba-800 rounded-xl hover:border-amber-500/50 transition group flex items-center justify-between"
          >
            <div class="flex items-center space-x-2 truncate mr-2 min-w-0">
              <span class="text-amber-400 shrink-0">
                <Icon icon="lucide:code-2" class="w-4 h-4" />
              </span>
              <span class="font-bold text-xs text-slate-200 truncate">{{ snip.title }}</span>
              <span v-if="snip.db_name" class="text-[9px] px-1.5 py-0.2 rounded bg-sky-950 text-sky-300 border border-sky-800/60 font-mono shrink-0">
                {{ snip.db_name }}
              </span>
              <span v-else class="text-[9px] px-1.5 py-0.2 rounded bg-boba-800 text-slate-400 font-mono shrink-0">
                Global
              </span>
            </div>
            <div class="flex items-center space-x-1 shrink-0">
              <button
                @click="useSnippet(snip)"
                title="Salin query ke editor"
                class="px-2.5 py-1 bg-sky-600 hover:bg-sky-500 text-white rounded-md text-[11px] font-medium flex items-center space-x-1 transition"
              >
                <Icon icon="lucide:copy" class="w-3 h-3" />
                <span>Gunakan</span>
              </button>
              <button
                @click="confirmDeleteSnippet(snip)"
                title="Hapus snippet"
                class="w-6 h-6 flex items-center justify-center text-slate-500 hover:text-rose-400 hover:bg-rose-950/40 rounded transition text-xs"
              >
                ✕
              </button>
            </div>
          </div>
        </div>

        <div class="flex justify-end pt-2 border-t border-boba-800">
          <button
            @click="isSnippetsDrawerOpen = false"
            class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-200 rounded-lg text-xs"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>

    <!-- Table Context Menu Floating Overlay -->
    <div
      v-if="tableContextMenu.visible && tableContextMenu.table"
      :style="{ top: `${tableContextMenu.y}px`, left: `${tableContextMenu.x}px` }"
      class="fixed z-[99999] bg-[#161a26] border border-[#2b354b] shadow-2xl rounded py-1 w-56 text-[11px] text-slate-200 select-none font-sans"
      @click.stop
    >
      <div class="px-2.5 py-1 text-[10px] text-slate-400 font-semibold truncate border-b border-[#232b3d] mb-0.5 font-mono">
        {{ tableContextMenu.table.name }}
      </div>
      <button
        @click="handleContextAction('select')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:table" class="w-3.5 h-3.5 text-sky-400" />
        <span>Lihat Data (100 Baris)</span>
      </button>
      <button
        @click="handleContextAction('structure')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:columns" class="w-3.5 h-3.5 text-sky-400" />
        <span>Lihat Struktur Kolom</span>
      </button>
      <button
        @click="handleContextAction('alter')"
        class="w-full text-left px-2.5 py-1 hover:bg-indigo-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:table-properties" class="w-3.5 h-3.5 text-indigo-400" />
        <span>Modifikasi Desain Tabel</span>
      </button>
      <button
        @click="handleContextAction('clone_table')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-sky-400" />
        <span>Duplikat Tabel (Clone)</span>
      </button>
      <button
        @click="handleContextAction('copy_name')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:clipboard" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Nama Tabel</span>
      </button>
      <button
        @click="handleContextAction('dump_table')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:database-backup" class="w-3.5 h-3.5 text-sky-400" />
        <span>Dump Tabel Ini (.sql)</span>
      </button>
      <button
        @click="handleContextAction('ddl')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition border-b border-[#232b3d]/60 pb-1.5 mb-1"
      >
        <Icon icon="lucide:file-code" class="w-3.5 h-3.5 text-slate-400" />
        <span>Lihat Syntax DDL</span>
      </button>
      <button
        v-if="isSqlEngine(engine)"
        @click="handleContextAction('truncate')"
        class="w-full text-left px-2.5 py-1 hover:bg-amber-950/80 hover:text-amber-300 text-amber-400 flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:eraser" class="w-3.5 h-3.5 text-amber-400" />
        <span>{{ supportsTruncate(engine) ? 'Kosongkan Tabel (TRUNCATE)' : 'Kosongkan Tabel (DELETE)' }}</span>
      </button>
      <button
        v-if="isSqlEngine(engine)"
        @click="handleContextAction('drop')"
        class="w-full text-left px-2.5 py-1 hover:bg-rose-950/80 hover:text-rose-300 text-rose-400 flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:trash-2" class="w-3.5 h-3.5 text-rose-400" />
        <span>Hapus Tabel (DROP)</span>
      </button>
    </div>

    <!-- Cell & Row Context Menu Floating Overlay -->
    <div
      v-if="cellContextMenu.visible"
      :style="{ top: `${cellContextMenu.y}px`, left: `${cellContextMenu.x}px` }"
      class="fixed z-[99999] bg-[#161a26] border border-[#2b354b] shadow-2xl rounded py-1 w-56 text-[11px] text-slate-200 select-none font-sans"
      @click.stop
    >
      <div class="px-2.5 py-1 text-[10px] text-slate-400 font-semibold truncate border-b border-[#232b3d] mb-0.5 font-mono">
        Kolom: {{ cellContextMenu.column }}
      </div>
      <button
        @click="handleCellContextAction('edit_inline')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:edit-2" class="w-3.5 h-3.5 text-sky-400" />
        <span>Edit Nilai Sel (Inline)</span>
      </button>
      <button
        v-if="activeTable"
        @click="handleCellContextAction('set_null')"
        class="w-full text-left px-2.5 py-1 hover:bg-amber-700 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:ban" class="w-3.5 h-3.5 text-amber-400" />
        <span>Set Nilai ke NULL</span>
      </button>
      <button
        v-if="isCellPending(cellContextMenu.rIdx, cellContextMenu.cIdx)"
        @click="handleCellContextAction('revert_cell')"
        class="w-full text-left px-2.5 py-1 hover:bg-amber-700 hover:text-white flex items-center space-x-2 transition text-amber-300"
      >
        <Icon icon="lucide:undo-2" class="w-3.5 h-3.5 text-amber-400" />
        <span>Kembalikan Nilai Awal</span>
      </button>
      <button
        @click="handleCellContextAction('edit_row')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:edit-3" class="w-3.5 h-3.5 text-sky-400" />
        <span>Edit Baris (Modal)</span>
      </button>
      <button
        @click="handleCellContextAction('clone')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-sky-400" />
        <span>Duplikat Baris Ini</span>
      </button>
      <div class="h-px bg-[#232b3d] my-0.5"></div>
      <template v-if="isSqlEngine(engine) && activeTable">
        <button
          @click="handleCellContextAction('filter_eq')"
          class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
        >
          <Icon icon="lucide:filter" class="w-3.5 h-3.5 text-emerald-400" />
          <span class="truncate">
            Filter: {{ cellContextMenu.value === null ? 'IS NULL' : `= ${String(cellContextMenu.value).slice(0, 20)}` }}
          </span>
        </button>
        <button
          @click="handleCellContextAction('filter_neq')"
          class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
        >
          <Icon icon="lucide:filter-x" class="w-3.5 h-3.5 text-amber-400" />
          <span class="truncate">
            Filter: {{ cellContextMenu.value === null ? 'IS NOT NULL' : `!= ${String(cellContextMenu.value).slice(0, 20)}` }}
          </span>
        </button>
        <button
          v-for="fk in cellContextOutgoingFks"
          :key="'jump_' + (fk.constraint_name || fk.to_table + '_' + fk.to_column)"
          :disabled="cellContextMenu.value === null"
          @click="handleCellFkJump(fk)"
          class="w-full text-left px-2.5 py-1 hover:bg-indigo-600 hover:text-white disabled:opacity-40 disabled:cursor-not-allowed flex items-center space-x-2 transition text-sky-300"
          :title="`Buka ${fk.to_table} dengan filter ${fk.to_column} = ${String(cellContextMenu.value)}`"
        >
          <Icon icon="lucide:arrow-up-right" class="w-3.5 h-3.5 text-sky-400 shrink-0" />
          <span class="truncate">Lompat ke {{ fk.to_table }}.{{ fk.to_column }}</span>
        </button>
        <div class="h-px bg-[#232b3d] my-0.5"></div>
      </template>
      <button
        @click="handleCellContextAction('copy_cell')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:clipboard" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Nilai Sel</span>
      </button>
      <button
        @click="handleCellContextAction('copy_row_markdown')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:table" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Baris (Markdown)</span>
      </button>
      <button
        @click="handleCellContextAction('copy_row_csv')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:file-text" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Baris (CSV)</span>
      </button>
      <button
        @click="handleCellContextAction('copy_row_json')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:file-json" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Baris (JSON)</span>
      </button>
      <button
        @click="handleCellContextAction('copy_row_sql')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:database" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Baris (SQL INSERT)</span>
      </button>
      <button
        @click="handleCellContextAction('detail')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition border-b border-[#232b3d]/60 pb-1 mb-0.5"
      >
        <Icon icon="lucide:maximize-2" class="w-3.5 h-3.5 text-slate-400" />
        <span>Lihat Detail Lengkap</span>
      </button>
      <button
        @click="handleCellContextAction('delete')"
        class="w-full text-left px-2.5 py-1 hover:bg-rose-950/80 hover:text-rose-300 text-rose-400 flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:trash-2" class="w-3.5 h-3.5 text-rose-400" />
        <span>Hapus Baris Ini</span>
      </button>
    </div>

    <!-- Query Sub-Tab Right-Click Context Menu -->
    <div
      v-if="queryTabContextMenu.visible && queryTabContextMenu.tab"
      :style="{ top: `${queryTabContextMenu.y}px`, left: `${queryTabContextMenu.x}px` }"
      class="fixed z-[99999] bg-[#161a26] border border-[#2b354b] shadow-2xl rounded py-1 w-52 text-[11px] text-slate-200 select-none font-sans"
      @click.stop
    >
      <div class="px-2.5 py-1 text-[10px] text-slate-400 font-semibold truncate border-b border-[#232b3d] mb-0.5 font-mono">
        {{ queryTabContextMenu.tab.title }}
      </div>
      <button
        @click="handleQueryTabContextAction('rename')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:pencil" class="w-3.5 h-3.5 text-sky-400" />
        <span>Ubah Nama Tab</span>
      </button>
      <button
        v-if="!queryTabContextMenu.tab.isErd"
        @click="handleQueryTabContextAction('duplicate')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:copy-plus" class="w-3.5 h-3.5 text-emerald-400" />
        <span>Duplikat Tab</span>
      </button>
      <button
        v-if="queryTabContextMenu.tab.tableName"
        @click="handleQueryTabContextAction('copy_table')"
        class="w-full text-left px-2.5 py-1 hover:bg-sky-600 hover:text-white flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-slate-400" />
        <span>Salin Nama Tabel</span>
      </button>
      <div class="h-px bg-[#232b3d] my-0.5"></div>
      <button
        @click="handleQueryTabContextAction('close')"
        class="w-full text-left px-2.5 py-1 hover:bg-rose-950/80 hover:text-rose-300 flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:x" class="w-3.5 h-3.5 text-rose-400" />
        <span>Tutup Tab Ini</span>
      </button>
      <button
        :disabled="queryTabs.length <= 1"
        @click="handleQueryTabContextAction('close_others')"
        class="w-full text-left px-2.5 py-1 hover:bg-rose-950/80 hover:text-rose-300 disabled:opacity-40 disabled:cursor-not-allowed flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:x-circle" class="w-3.5 h-3.5 text-amber-400" />
        <span>Tutup Tab Lainnya</span>
      </button>
      <button
        :disabled="!canCloseTabsRight(queryTabContextMenu.tab.id)"
        @click="handleQueryTabContextAction('close_right')"
        class="w-full text-left px-2.5 py-1 hover:bg-rose-950/80 hover:text-rose-300 disabled:opacity-40 disabled:cursor-not-allowed flex items-center space-x-2 transition"
      >
        <Icon icon="lucide:panel-right-close" class="w-3.5 h-3.5 text-amber-400" />
        <span>Tutup Tab di Kanan</span>
      </button>
    </div>

    <!-- Insert / Edit Row Modal -->
    <div
      v-if="(isInsertModalOpen || isEditModalOpen) && activeTable"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-lg w-full p-5 shadow-2xl space-y-4 max-h-[85vh] overflow-y-auto font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-2">
          <div class="font-bold text-sm text-slate-100">
            {{ isEditModalOpen ? `Edit Baris ${activeTable.name}` : `Tambah Baris Baru ke ${activeTable.name}` }}
          </div>
          <button @click="closeRowModals" class="text-slate-400 hover:text-white text-xs">✕</button>
        </div>

        <div class="space-y-2.5">
          <div v-for="col in activeTable.columns" :key="col.name" class="space-y-1">
            <div class="flex items-center justify-between text-xs gap-2">
              <div class="flex items-center space-x-1.5 min-w-0">
                <span class="font-semibold text-slate-200 font-mono truncate">{{ col.name }}</span>
                <span v-if="col.is_primary_key" class="text-[9px] px-1 bg-amber-950 text-amber-300 rounded font-mono shrink-0">PK</span>
                <span v-if="!col.is_nullable" class="text-[9px] px-1 bg-rose-950/70 text-rose-300 rounded font-mono shrink-0">NOT NULL</span>
              </div>
              <div class="flex items-center space-x-1.5 shrink-0">
                <span class="text-[10px] text-slate-500 font-mono">({{ col.data_type }})</span>
                <button
                  v-if="detectColumnInputKind(col.data_type) === 'date' || detectColumnInputKind(col.data_type) === 'datetime' || detectColumnInputKind(col.data_type) === 'time'"
                  type="button"
                  @click="setRowFormNow(col)"
                  class="px-1.5 py-0.5 bg-sky-950 hover:bg-sky-800 border border-sky-700/70 text-sky-300 rounded text-[9px] font-sans"
                >
                  Sekarang
                </button>
                <button
                  v-if="detectColumnInputKind(col.data_type) === 'json'"
                  type="button"
                  @click="formatRowFormJson(col.name)"
                  class="px-1.5 py-0.5 bg-purple-950 hover:bg-purple-800 border border-purple-700/70 text-purple-300 rounded text-[9px] font-sans"
                >
                  Format JSON
                </button>
                <button
                  type="button"
                  @click="toggleRowFormNull(col.name)"
                  :class="[
                    'px-1.5 py-0.5 rounded text-[9px] font-mono border transition',
                    rowFormNulls[col.name]
                      ? 'bg-amber-900/80 border-amber-500 text-amber-200 font-bold'
                      : 'bg-boba-950 border-boba-700 text-slate-400 hover:text-amber-200'
                  ]"
                >
                  NULL
                </button>
              </div>
            </div>

            <select
              v-if="detectColumnInputKind(col.data_type) === 'boolean'"
              v-model="rowFormValues[col.name]"
              @change="rowFormNulls[col.name] = rowFormValues[col.name] === '__NULL__'"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none"
            >
              <option value="__NULL__">NULL</option>
              <option value="1">TRUE (1)</option>
              <option value="0">FALSE (0)</option>
            </select>

            <select
              v-else-if="detectColumnInputKind(col.data_type) === 'enum' && parseEnumSetOptions(col.data_type).length > 0"
              v-model="rowFormValues[col.name]"
              @change="rowFormNulls[col.name] = rowFormValues[col.name] === '__NULL__'"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none"
            >
              <option value="__NULL__">NULL</option>
              <option v-for="opt in parseEnumSetOptions(col.data_type)" :key="opt" :value="opt">{{ opt }}</option>
            </select>

            <input
              v-else-if="detectColumnInputKind(col.data_type) === 'date' || detectColumnInputKind(col.data_type) === 'datetime' || detectColumnInputKind(col.data_type) === 'time'"
              v-model="rowFormValues[col.name]"
              :type="detectColumnInputKind(col.data_type) === 'datetime' ? 'datetime-local' : detectColumnInputKind(col.data_type)"
              :step="detectColumnInputKind(col.data_type) === 'date' ? undefined : '1'"
              :disabled="Boolean(rowFormNulls[col.name])"
              @input="rowFormNulls[col.name] = false"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent disabled:opacity-40 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none"
            />

            <textarea
              v-else-if="detectColumnInputKind(col.data_type) === 'json'"
              v-model="rowFormValues[col.name]"
              rows="3"
              :disabled="Boolean(rowFormNulls[col.name])"
              :placeholder="rowFormNulls[col.name] ? 'NULL' : '{...}'"
              @input="rowFormNulls[col.name] = false"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent disabled:opacity-40 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none"
            ></textarea>

            <input
              v-else
              v-model="rowFormValues[col.name]"
              type="text"
              :disabled="Boolean(rowFormNulls[col.name])"
              :placeholder="rowFormNulls[col.name] ? 'NULL (klik NULL untuk ubah)' : (col.default_value ? `Default: ${col.default_value}` : (col.is_nullable ? 'String kosong (\'\')' : 'Wajib diisi'))"
              @input="rowFormNulls[col.name] = false"
              class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent disabled:opacity-40 rounded px-2.5 py-1.5 text-xs text-slate-100 font-mono focus:outline-none"
            />
          </div>
        </div>

        <div class="flex justify-end space-x-2 pt-2 border-t border-boba-800">
          <button
            @click="closeRowModals"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs"
          >
            Batal
          </button>
          <button
            @click="isEditModalOpen ? handleCommitEdit() : handleCommitInsert()"
            class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded text-xs font-semibold shadow"
          >
            {{ isEditModalOpen ? 'Simpan Perubahan (UPDATE)' : 'Simpan Baris (INSERT)' }}
          </button>
        </div>
      </div>
    </div>

    <!-- Cell Detail Editor Modal (Editable + JSON Formatter + Explicit NULL) -->
    <div
      v-if="selectedCell"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-2xl w-full p-5 shadow-2xl space-y-3 font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-2 gap-2">
          <div class="flex items-center space-x-2 min-w-0">
            <div class="font-bold text-xs text-sky-400 font-mono truncate">Field: {{ selectedCell.column }}</div>
            <span v-if="selectedCell.colMeta?.data_type" class="text-[10px] px-1.5 py-0.5 rounded bg-boba-950 border border-boba-800 text-slate-400 font-mono shrink-0">
              {{ selectedCell.colMeta.data_type }}
            </span>
            <span v-if="selectedCell.isNull" class="text-[10px] px-1.5 py-0.5 rounded bg-amber-950 border border-amber-600/70 text-amber-300 font-mono shrink-0">
              NULL
            </span>
          </div>
          <button @click="closeCellDetailModal" class="text-slate-400 hover:text-white text-xs shrink-0">✕</button>
        </div>

        <div v-if="selectedCell.editable" class="flex items-center justify-between gap-2 text-[11px]">
          <div class="flex items-center space-x-1.5">
            <button
              type="button"
              @click="formatCellDetailJson"
              class="px-2 py-1 bg-purple-950/80 hover:bg-purple-800 border border-purple-700/70 text-purple-200 rounded transition flex items-center space-x-1"
            >
              <Icon icon="lucide:braces" class="w-3 h-3" />
              <span>Format & Validasi JSON</span>
            </button>
            <button
              v-if="selectedCell.kind === 'date' || selectedCell.kind === 'datetime' || selectedCell.kind === 'time'"
              type="button"
              @click="selectedCell.draftText = formatCurrentTimestampForKind(selectedCell.kind); selectedCell.isNull = false; selectedCell.jsonError = null"
              class="px-2 py-1 bg-sky-950/80 hover:bg-sky-800 border border-sky-700/70 text-sky-200 rounded transition"
            >
              Sekarang
            </button>
            <button
              type="button"
              @click="selectedCell.isNull = !selectedCell.isNull; selectedCell.jsonError = null"
              :class="[
                'px-2 py-1 rounded border font-mono transition',
                selectedCell.isNull
                  ? 'bg-amber-900/80 border-amber-500 text-amber-100 font-bold'
                  : 'bg-boba-950 border-boba-700 text-slate-300 hover:text-amber-200'
              ]"
            >
              {{ selectedCell.isNull ? 'NULL Aktif' : 'Set NULL' }}
            </button>
          </div>
          <span class="text-[10px] text-slate-500">Kosong = <code class="text-slate-300">''</code> (bukan NULL)</span>
        </div>

        <textarea
          v-model="selectedCell.draftText"
          :readonly="!selectedCell.editable"
          :disabled="selectedCell.editable && selectedCell.isNull"
          :placeholder="selectedCell.isNull ? 'Nilai akan disimpan sebagai SQL NULL' : 'Ketik nilai sel...'"
          @input="selectedCell.isNull = false; selectedCell.jsonError = null"
          rows="12"
          class="w-full bg-boba-950 border border-boba-800 focus:border-sky-500 disabled:opacity-40 rounded-lg p-3 text-xs font-mono text-slate-200 focus:outline-none"
        ></textarea>

        <div v-if="selectedCell.jsonError" class="text-[11px] text-rose-300 bg-rose-950/60 border border-rose-800 rounded px-2.5 py-1.5 font-mono">
          {{ selectedCell.jsonError }}
        </div>

        <div class="flex items-center justify-end space-x-2">
          <button
            @click="closeCellDetailModal"
            class="px-4 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs"
          >
            {{ selectedCell.editable ? 'Batal' : 'Tutup' }}
          </button>
          <button
            v-if="selectedCell.editable"
            @click="saveCellDetailModal"
            class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded text-xs font-semibold shadow"
          >
            Simpan ke Draft
          </button>
        </div>
      </div>
    </div>

    <!-- Preview SQL Commit Modal -->
    <div
      v-if="isCommitPreviewOpen"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-2xl w-full p-5 shadow-2xl space-y-3 font-sans max-h-[85vh] flex flex-col">
        <div class="flex items-center justify-between border-b border-boba-800 pb-2">
          <div>
            <div class="font-bold text-sm text-slate-100">Preview SQL Sebelum Commit</div>
            <div class="text-[11px] text-slate-400">
              {{ commitPreviewResult.updateStatements.length }} UPDATE &bull; {{ commitPreviewResult.insertStatements.length }} INSERT
            </div>
          </div>
          <button @click="isCommitPreviewOpen = false" class="text-slate-400 hover:text-white text-xs">✕</button>
        </div>

        <div
          v-if="commitPreviewResult.blockedError"
          class="p-2.5 bg-rose-950/70 border border-rose-700 rounded text-xs text-rose-200"
        >
          {{ commitPreviewResult.blockedError }}
        </div>

        <div
          v-if="commitPreviewResult.validationErrors.length > 0"
          class="p-2.5 bg-amber-950/70 border border-amber-600/70 rounded text-[11px] text-amber-200 space-y-1 max-h-28 overflow-y-auto"
        >
          <div class="font-bold">Peringatan Validasi ({{ commitPreviewResult.validationErrors.length }}):</div>
          <div v-for="(err, idx) in commitPreviewResult.validationErrors" :key="idx" class="font-mono">{{ err }}</div>
        </div>

        <pre class="flex-1 min-h-[160px] overflow-auto bg-boba-950 border border-boba-800 rounded-lg p-3 text-xs font-mono text-sky-200 whitespace-pre-wrap break-all">{{ commitPreviewResult.sqlText || '-- Tidak ada statement SQL yang dihasilkan' }}</pre>

        <div class="flex items-center justify-between pt-2 border-t border-boba-800 gap-2">
          <label class="flex items-center space-x-2 text-xs text-slate-300 cursor-pointer select-none">
            <input
              v-model="commitUseTransaction"
              type="checkbox"
              class="rounded border-slate-700 bg-boba-950 text-sky-500 focus:ring-0"
            />
            <span>Gunakan Transaksi (rollback otomatis bila ada error)</span>
          </label>
          <div class="flex items-center space-x-2">
            <button
              type="button"
              @click="copyCommitPreviewSql"
              :disabled="!commitPreviewResult.sqlText"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 disabled:opacity-50 text-slate-200 rounded text-xs"
            >
              Salin SQL
            </button>
            <button
              type="button"
              @click="isCommitPreviewOpen = false"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs"
            >
              Tutup
            </button>
            <button
              type="button"
              @click="isCommitPreviewOpen = false; commitPendingEdits()"
              :disabled="committingEdits || Boolean(commitPreviewResult.blockedError) || commitPreviewResult.allStatements.length === 0"
              class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white rounded text-xs font-semibold shadow"
            >
              Commit Sekarang
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Bulk Edit / Find & Replace Selected Rows Modal -->
    <div
      v-if="isBulkEditModalOpen && activeTable"
      class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-50 flex items-center justify-center p-4"
    >
      <div class="bg-boba-900 border border-boba-700 rounded-xl max-w-md w-full p-5 shadow-2xl space-y-4 font-sans">
        <div class="flex items-center justify-between border-b border-boba-800 pb-2">
          <div>
            <div class="font-bold text-sm text-slate-100">Edit Massal ({{ selectedRowIndices.length }} baris terpilih)</div>
            <div class="text-[11px] text-slate-400">Perubahan masuk ke draft sebelum di-commit ke database.</div>
          </div>
          <button @click="isBulkEditModalOpen = false" class="text-slate-400 hover:text-white text-xs">✕</button>
        </div>

        <div class="space-y-3 text-xs">
          <div class="space-y-1">
            <label class="text-slate-300 font-medium">Kolom Target</label>
            <DbmsColumnSearchSelect
              v-model="bulkEditForm.column"
              :columns="bulkEditColumnOptions"
              :allow-clear="false"
              full-width
              placeholder="-- Pilih Kolom --"
              trigger-class="!px-2.5 !py-1.5"
            />
          </div>

          <div class="flex rounded-lg overflow-hidden border border-boba-700">
            <button
              type="button"
              @click="bulkEditForm.mode = 'set'"
              :class="['flex-1 py-1.5 text-xs font-medium transition', bulkEditForm.mode === 'set' ? 'bg-sky-700 text-white' : 'bg-boba-950 text-slate-400 hover:text-slate-200']"
            >
              Set Nilai Sama
            </button>
            <button
              type="button"
              @click="bulkEditForm.mode = 'replace'"
              :class="['flex-1 py-1.5 text-xs font-medium transition', bulkEditForm.mode === 'replace' ? 'bg-sky-700 text-white' : 'bg-boba-950 text-slate-400 hover:text-slate-200']"
            >
              Find &amp; Replace
            </button>
          </div>

          <template v-if="bulkEditForm.mode === 'set'">
            <div class="space-y-1">
              <div class="flex items-center justify-between">
                <label class="text-slate-300 font-medium">Nilai Baru</label>
                <div class="flex items-center space-x-1">
                  <button
                    v-if="bulkEditColKind === 'date' || bulkEditColKind === 'datetime' || bulkEditColKind === 'time'"
                    type="button"
                    @click="bulkEditForm.value = formatCurrentTimestampForKind(bulkEditColKind); bulkEditForm.isNull = false"
                    class="px-1.5 py-0.5 bg-sky-950 hover:bg-sky-800 border border-sky-700/70 text-sky-300 rounded text-[10px]"
                  >
                    Sekarang
                  </button>
                  <button
                    type="button"
                    @click="bulkEditForm.isNull = !bulkEditForm.isNull"
                    :class="[
                      'px-1.5 py-0.5 rounded text-[10px] font-mono border',
                      bulkEditForm.isNull
                        ? 'bg-amber-900/80 border-amber-500 text-amber-100 font-bold'
                        : 'bg-boba-950 border-boba-700 text-slate-400 hover:text-amber-200'
                    ]"
                  >
                    NULL
                  </button>
                </div>
              </div>

              <select
                v-if="bulkEditColKind === 'boolean'"
                v-model="bulkEditForm.value"
                :disabled="bulkEditForm.isNull"
                class="w-full bg-boba-950 border border-boba-700 disabled:opacity-40 rounded px-2.5 py-1.5 text-slate-100 font-mono focus:outline-none"
              >
                <option value="1">TRUE (1)</option>
                <option value="0">FALSE (0)</option>
              </select>

              <select
                v-else-if="bulkEditColKind === 'enum' && bulkEditColOptions.length > 0"
                v-model="bulkEditForm.value"
                :disabled="bulkEditForm.isNull"
                class="w-full bg-boba-950 border border-boba-700 disabled:opacity-40 rounded px-2.5 py-1.5 text-slate-100 font-mono focus:outline-none"
              >
                <option v-for="opt in bulkEditColOptions" :key="opt" :value="opt">{{ opt }}</option>
              </select>

              <input
                v-else-if="bulkEditColKind === 'date' || bulkEditColKind === 'datetime' || bulkEditColKind === 'time'"
                v-model="bulkEditForm.value"
                :type="bulkEditColKind === 'datetime' ? 'datetime-local' : bulkEditColKind"
                :step="bulkEditColKind === 'date' ? undefined : '1'"
                :disabled="bulkEditForm.isNull"
                class="w-full bg-boba-950 border border-boba-700 disabled:opacity-40 rounded px-2.5 py-1.5 text-slate-100 font-mono focus:outline-none"
              />

              <input
                v-else
                v-model="bulkEditForm.value"
                type="text"
                :disabled="bulkEditForm.isNull"
                :placeholder="bulkEditForm.isNull ? 'SQL NULL' : 'Ketik nilai baru (kosong = string kosong)'"
                class="w-full bg-boba-950 border border-boba-700 disabled:opacity-40 rounded px-2.5 py-1.5 text-slate-100 font-mono focus:outline-none"
              />
            </div>
          </template>

          <template v-else>
            <div class="space-y-2">
              <div class="space-y-1">
                <label class="text-slate-300 font-medium">Cari Teks</label>
                <input
                  v-model="bulkEditForm.find"
                  type="text"
                  placeholder="Teks yang akan diganti..."
                  class="w-full bg-boba-950 border border-boba-700 rounded px-2.5 py-1.5 text-slate-100 font-mono focus:outline-none"
                />
              </div>
              <div class="space-y-1">
                <label class="text-slate-300 font-medium">Ganti Menjadi</label>
                <input
                  v-model="bulkEditForm.replace"
                  type="text"
                  placeholder="Teks pengganti..."
                  class="w-full bg-boba-950 border border-boba-700 rounded px-2.5 py-1.5 text-slate-100 font-mono focus:outline-none"
                />
              </div>
              <label class="flex items-center space-x-2 text-slate-300 cursor-pointer select-none">
                <input
                  v-model="bulkEditForm.caseSensitive"
                  type="checkbox"
                  class="rounded border-slate-700 bg-boba-950 text-sky-500 focus:ring-0"
                />
                <span>Peka huruf besar/kecil (case-sensitive)</span>
              </label>
            </div>
          </template>
        </div>

        <div class="flex justify-end space-x-2 pt-2 border-t border-boba-800">
          <button
            type="button"
            @click="isBulkEditModalOpen = false"
            class="px-3 py-1.5 bg-boba-800 hover:bg-boba-700 text-slate-300 rounded text-xs"
          >
            Batal
          </button>
          <button
            type="button"
            @click="applyBulkEdit"
            class="px-4 py-1.5 bg-sky-600 hover:bg-sky-500 text-white rounded text-xs font-semibold shadow"
          >
            Terapkan ke Draft
          </button>
        </div>
      </div>
    </div>
    <!-- Data Importer Modal -->
    <DataImporterModal
      :is-open="isImporterOpen"
      :db-config="tab.dbConnection"
      :active-db="activeDatabase"
      :tables="schemaOverview?.tables || []"
      :default-table="activeTable?.name"
      @close="isImporterOpen = false"
      @imported="handleDataImported"
    />

    <!-- Database Dump Modal -->
    <DatabaseDumpModal
      :is-open="isDumpModalOpen"
      :db-config="tab.dbConnection"
      :active-db="activeDatabase"
      :tables="schemaOverview?.tables || []"
      :initial-selected-table="dumpInitialTable"
      @close="isDumpModalOpen = false"
    />

    <!-- Processlist Modal -->
    <ProcesslistModal
      :is-open="isProcesslistOpen"
      :db-config="tab.dbConnection"
      @close="isProcesslistOpen = false"
    />

    <!-- Table Designer Modal -->
    <TableDesignerModal
      :is-open="isTableDesignerOpen"
      :db-config="tab.dbConnection"
      :active-db="activeDatabase"
      :table-to-edit="tableDesigning"
      @close="closeTableDesigner"
      @saved="loadSchemaOverview"
    />

    <!-- Database User Manager Modal -->
    <UserManagerModal
      :is-open="isUserManagerOpen"
      :db-config="tab.dbConnection"
      @close="isUserManagerOpen = false"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useDbmsStore } from '../stores/dbmsStore.js';
import { useDbDumpQueueStore } from '../stores/dbDumpQueueStore.js';
import { useDbImportQueueStore } from '../stores/dbImportQueueStore.js';
import { useDbMigrateQueueStore } from '../stores/dbMigrateQueueStore.js';
import { useVaultStore } from '../stores/vaultStore.js';
import { useLogViewerStore } from '../stores/logViewerStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { quoteIdent, sqlLiteral, isStrictNumericLiteral, formatCellValue, escapeHtml, supportsTruncate, isSqlEngine, highlightSql, formatSql, splitSqlStatements, detectWriteDmlStatements, buildSelectTableQuery, getSqlSuggestions, type SqlSuggestionItem } from '../utils/dbmsSql.js';
import {
  buildPendingCommitStatements,
  cellValuesEqual,
  detectColumnInputKind,
  formatCurrentTimestampForKind,
  fromHtmlInputValue,
  parseCellValuePreservingEmpty,
  parseClipboardGridText,
  parseEnumSetOptions,
  prettyFormatJson,
  toHtmlInputValue,
  validateCellValueForColumn,
  type ColumnInputKind,
} from '../utils/dbmsGridEdit.js';
import {
  buildPersistedDbmsWorkspace,
  cancelPendingDbmsWorkspaceSave,
  loadDbmsWorkspace,
  saveDbmsWorkspaceNow,
  scheduleDbmsWorkspaceSave,
  type PersistedDbmsWorkspace,
} from '../utils/dbmsWorkspace.js';
import DataImporterModal from './DataImporterModal.vue';
import DatabaseDumpModal from './DatabaseDumpModal.vue';
import DbmsColumnSearchSelect from './DbmsColumnSearchSelect.vue';
import DbmsSearchSelect from './DbmsSearchSelect.vue';
import ProcesslistModal from './ProcesslistModal.vue';
import TableDesignerModal from './TableDesignerModal.vue';
import UserManagerModal from './UserManagerModal.vue';
import ErdDiagramView from './ErdDiagramView.vue';
import type { ActiveTab, DbTableMeta, DbColumnMeta, DbSchemaOverview, DbQueryResult, DbServerMetrics, DbExplainResult, DbForeignKeyRelation } from '../types/index.js';

const props = defineProps<{
  tab: ActiveTab;
}>();

const dialogStore = useDialogStore();
const dbmsStore = useDbmsStore();
const sessionStore = useSessionStore();

// Export dropdown state
const isExportDropdownOpen = ref(false);
const exportDropdownRef = ref<HTMLElement | null>(null);

function handleExportDropdownOutside(e: MouseEvent) {
  if (exportDropdownRef.value && !exportDropdownRef.value.contains(e.target as Node)) {
    isExportDropdownOpen.value = false;
  }
}

// Foreign Keys cache for Structure View and Badges
const foreignKeysList = ref<DbForeignKeyRelation[]>([]);

function getColumnOutgoingFks(tableName: string, colName: string) {
  return foreignKeysList.value.filter(fk => fk.from_table.toLowerCase() === tableName.toLowerCase() && fk.from_column.toLowerCase() === colName.toLowerCase());
}

function getColumnIncomingFks(tableName: string, colName: string) {
  return foreignKeysList.value.filter(fk => fk.to_table.toLowerCase() === tableName.toLowerCase() && fk.to_column.toLowerCase() === colName.toLowerCase());
}

// --- Add Column State ---
const isAddColumnModalOpen = ref(false);
const addColumnForm = ref<{
  name: string;
  dataType: string;
  isNullable: boolean;
  defaultValue: string;
  addForeignKey: boolean;
  fkTargetTable: string;
  fkTargetColumn: string;
  fkOnDelete: 'CASCADE' | 'RESTRICT' | 'SET NULL' | 'NO ACTION';
  fkOnUpdate: 'CASCADE' | 'RESTRICT' | 'SET NULL' | 'NO ACTION';
}>({
  name: '',
  dataType: 'VARCHAR(255)',
  isNullable: true,
  defaultValue: '',
  addForeignKey: false,
  fkTargetTable: '',
  fkTargetColumn: '',
  fkOnDelete: 'RESTRICT',
  fkOnUpdate: 'RESTRICT',
});

const enumValues = ref<string[]>(['active', 'inactive']);

const isEnumType = computed(() => {
  const dt = addColumnForm.value.dataType.trim().toUpperCase();
  return dt.startsWith('ENUM') || dt.startsWith('SET');
});

const addColumnFkTargetColumns = computed(() => {
  if (!addColumnForm.value.fkTargetTable || !schemaOverview.value?.tables) return [];
  const target = schemaOverview.value.tables.find(t => t.name === addColumnForm.value.fkTargetTable);
  return target ? target.columns : [];
});

function onAddColumnFkTargetTableChange() {
  addColumnForm.value.fkTargetColumn = '';
  const cols = addColumnFkTargetColumns.value;
  if (cols && cols.length > 0) {
    const pk = cols.find(c => c.is_primary_key);
    if (pk) {
      addColumnForm.value.fkTargetColumn = pk.name;
    } else if (cols[0]) {
      addColumnForm.value.fkTargetColumn = cols[0].name;
    }
  }
}

function addEnumValue() {
  enumValues.value.push('');
}

function setDefaultEnumValue(val: string) {
  if (!val || !val.trim()) return;
  addColumnForm.value.defaultValue = val.trim();
}

function removeEnumValue(index: number) {
  const removedVal = enumValues.value[index];
  if (enumValues.value.length > 1) {
    enumValues.value.splice(index, 1);
    if (addColumnForm.value.defaultValue === removedVal) {
      addColumnForm.value.defaultValue = '';
    }
    syncEnumToDataType();
  }
}

function syncEnumToDataType() {
  const isSet = addColumnForm.value.dataType.trim().toUpperCase().startsWith('SET');
  const tag = isSet ? 'SET' : 'ENUM';
  const formatted = enumValues.value
    .map(v => v.trim())
    .filter(v => v.length > 0)
    .map(v => `'${v.replace(/'/g, "\\'")}'`)
    .join(', ');
  addColumnForm.value.dataType = `${tag}(${formatted || "''"})`;
}

function handleDataTypeSelect(val: string) {
  addColumnForm.value.dataType = val;
  const upper = val.trim().toUpperCase();
  if (upper.startsWith('ENUM') || upper.startsWith('SET')) {
    // Extract inner values
    const match = val.match(/\((.*)\)/);
    if (match && match[1]) {
      const items = match[1]
        .split(',')
        .map(s => s.trim().replace(/^['"]|['"]$/g, ''))
        .filter(s => s.length > 0);
      enumValues.value = items.length > 0 ? items : [''];
    } else {
      enumValues.value = ['active', 'inactive'];
    }
  }
}

const engineDataTypes = computed(() => {
  const eng = engine.value;
  if (eng === 'postgres' || eng === 'postgresql') {
    return [
      {
        category: 'Teks & Karakter',
        options: [
          'VARCHAR(255)', 'VARCHAR(100)', 'VARCHAR(50)', 'TEXT', 'CHAR(1)', 'CHAR(36)', 'CITEXT'
        ]
      },
      {
        category: 'Numerik & Angka',
        options: [
          'INTEGER', 'BIGINT', 'SMALLINT', 'SERIAL', 'BIGSERIAL', 'NUMERIC(10,2)', 'DECIMAL(10,2)', 'REAL', 'DOUBLE PRECISION', 'BOOLEAN'
        ]
      },
      {
        category: 'Tanggal & Waktu',
        options: [
          'TIMESTAMP WITH TIME ZONE', 'TIMESTAMP WITHOUT TIME ZONE', 'TIMESTAMPTZ', 'TIMESTAMP', 'DATE', 'TIME', 'INTERVAL'
        ]
      },
      {
        category: 'JSON, UUID & Khusus',
        options: [
          'JSONB', 'JSON', 'UUID', 'BYTEA', 'INET', 'CIDR', 'MACADDR', 'XML'
        ]
      }
    ];
  }

  if (eng === 'sqlite') {
    return [
      {
        category: 'Tipe Data Standar SQLite',
        options: [
          'TEXT', 'INTEGER', 'REAL', 'BLOB', 'NUMERIC', 'BOOLEAN', 'DATETIME', 'VARCHAR(255)'
        ]
      }
    ];
  }

  // MySQL & MariaDB default
  return [
    {
      category: 'Teks & String',
      options: [
        'VARCHAR(255)', 'VARCHAR(100)', 'VARCHAR(50)', 'TEXT', 'MEDIUMTEXT', 'LONGTEXT', 'CHAR(36)', 'CHAR(1)'
      ]
    },
    {
      category: 'ENUM & Pilihan Nilai',
      options: [
        "ENUM('active', 'inactive')",
        "ENUM('pending', 'approved', 'rejected')",
        "ENUM('yes', 'no')",
        "ENUM('draft', 'published', 'archived')",
        "SET('a', 'b', 'c')"
      ]
    },
    {
      category: 'Numerik & Angka',
      options: [
        'INT', 'BIGINT', 'TINYINT', 'SMALLINT', 'DECIMAL(10,2)', 'FLOAT', 'DOUBLE', 'BOOLEAN'
      ]
    },
    {
      category: 'Tanggal & Waktu',
      options: [
        'DATETIME', 'TIMESTAMP', 'DATE', 'TIME', 'YEAR'
      ]
    },
    {
      category: 'Biner, JSON & Khusus',
      options: [
        'JSON', 'UUID', 'BLOB', 'LONGBLOB', 'VARBINARY(255)'
      ]
    }
  ];
});

const addColumnSqlPreview = computed(() => {
  if (!activeTable.value || !addColumnForm.value.name.trim() || !addColumnForm.value.dataType.trim()) return '';
  const tbl = qi(activeTable.value.name);
  const colName = addColumnForm.value.name.trim();
  const col = qi(colName);
  const type = addColumnForm.value.dataType.trim();
  const nullConstraint = addColumnForm.value.isNullable ? '' : ' NOT NULL';
  let defaultConstraint = '';
  if (addColumnForm.value.defaultValue.trim()) {
    const defVal = addColumnForm.value.defaultValue.trim();
    if (defVal.toUpperCase() === 'NULL') {
      defaultConstraint = ' DEFAULT NULL';
    } else if (defVal.toUpperCase() === 'CURRENT_TIMESTAMP' || defVal.toUpperCase() === 'NOW()') {
      defaultConstraint = ` DEFAULT ${defVal}`;
    } else if (isStrictNumericLiteral(defVal)) {
      defaultConstraint = ` DEFAULT ${defVal}`;
    } else {
      defaultConstraint = ` DEFAULT ${sqlLiteral(engine.value, defVal)}`;
    }
  }

  const baseSql = `ALTER TABLE ${tbl} ADD COLUMN ${col} ${type}${nullConstraint}${defaultConstraint};`;

  if (addColumnForm.value.addForeignKey && addColumnForm.value.fkTargetTable && addColumnForm.value.fkTargetColumn && engine.value !== 'sqlite') {
    const shortHash = Math.random().toString(36).substring(2, 6);
    const fkConstraint = `fk_${activeTable.value.name}_${colName}_${shortHash}`;
    const fkSql = `\nALTER TABLE ${tbl} ADD CONSTRAINT ${qi(fkConstraint)} FOREIGN KEY (${col}) REFERENCES ${qi(addColumnForm.value.fkTargetTable)} (${qi(addColumnForm.value.fkTargetColumn)}) ON DELETE ${addColumnForm.value.fkOnDelete} ON UPDATE ${addColumnForm.value.fkOnUpdate};`;
    return baseSql + fkSql;
  }

  return baseSql;
});

function openAddColumnModal() {
  if (!activeTable.value || engine.value === 'redis' || engine.value === 'mongodb') return;
  const defaultType = (engine.value === 'postgres' || engine.value === 'postgresql') ? 'VARCHAR(255)' : (engine.value === 'sqlite' ? 'TEXT' : 'VARCHAR(255)');
  addColumnForm.value = {
    name: '',
    dataType: defaultType,
    isNullable: true,
    defaultValue: '',
    addForeignKey: false,
    fkTargetTable: '',
    fkTargetColumn: '',
    fkOnDelete: 'RESTRICT',
    fkOnUpdate: 'RESTRICT',
  };
  isAddColumnModalOpen.value = true;
}

function closeAddColumnModal() {
  isAddColumnModalOpen.value = false;
}

async function executeAddColumn() {
  if (!addColumnSqlPreview.value || !props.tab.dbConnection) return;
  executing.value = true;
  try {
    const queries = splitSqlStatements(addColumnSqlPreview.value);

    for (const q of queries) {
      await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        q + ';'
      );
    }

    dialogStore.showToast(`Berhasil menambahkan kolom ${addColumnForm.value.name} ke tabel ${activeTable.value?.name}`, 'success', 3000);
    closeAddColumnModal();
    await loadSchemaOverview();
    if (activeTable.value) {
      // Re-select table to update structure metadata
      const updatedTbl = schemaOverview.value?.tables.find(t => t.name === activeTable.value?.name);
      if (updatedTbl) activeTable.value = updatedTbl;
    }
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menambah Kolom',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

// Custom Column Widths State & Resize
const columnWidths = ref<Record<string, number>>({});
const isResizingGridCol = ref<string | null>(null);
let activeResizeCleanup: (() => void) | null = null;

function registerResizeListeners(onMove: (e: MouseEvent) => void, onUp: () => void, cursor: string) {
  if (activeResizeCleanup) {
    activeResizeCleanup();
  }
  document.body.style.cursor = cursor;
  document.body.style.userSelect = 'none';
  const cleanup = () => {
    document.body.style.cursor = '';
    document.body.style.userSelect = '';
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', handleUp);
    if (activeResizeCleanup === cleanup) {
      activeResizeCleanup = null;
    }
  };
  const handleUp = () => {
    onUp();
    cleanup();
  };
  activeResizeCleanup = cleanup;
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', handleUp);
}

function startResizeGridColumn(e: MouseEvent, colName: string) {
  e.preventDefault();
  isResizingGridCol.value = colName;
  const startX = e.clientX;
  const th = (e.target as HTMLElement).closest('th');
  const startWidth = th ? th.offsetWidth : (columnWidths.value[colName] || 150);

  registerResizeListeners(
    (moveEvent: MouseEvent) => {
      const deltaX = moveEvent.clientX - startX;
      const newWidth = Math.max(60, Math.min(800, startWidth + deltaX));
      columnWidths.value = {
        ...columnWidths.value,
        [colName]: Math.round(newWidth),
      };
    },
    () => {
      isResizingGridCol.value = null;
    },
    'col-resize'
  );
}

function resetGridColumnWidth(colName: string) {
  const updated = { ...columnWidths.value };
  delete updated[colName];
  columnWidths.value = updated;
}

const isSidebarCollapsed = ref(false);

const DEFAULT_SIDEBAR_WIDTH = 256;
const MIN_SIDEBAR_WIDTH = 180;
const MAX_SIDEBAR_WIDTH = 800;
const sidebarWidth = ref(DEFAULT_SIDEBAR_WIDTH);
const isResizingSidebar = ref(false);

function startResizeSidebar(e: MouseEvent) {
  e.preventDefault();
  isResizingSidebar.value = true;
  const startX = e.clientX;
  const startWidth = sidebarWidth.value;

  registerResizeListeners(
    (moveEvent: MouseEvent) => {
      const deltaX = moveEvent.clientX - startX;
      const maxWidth = Math.min(window.innerWidth * 0.7, MAX_SIDEBAR_WIDTH);
      const newWidth = Math.max(MIN_SIDEBAR_WIDTH, Math.min(maxWidth, startWidth + deltaX));
      sidebarWidth.value = Math.round(newWidth);
    },
    () => {
      isResizingSidebar.value = false;
      try {
        localStorage.setItem('boba_dbms_sidebar_width', String(sidebarWidth.value));
      } catch {
        // Ignore storage errors
      }
    },
    'col-resize'
  );
}

function resetSidebarWidth() {
  sidebarWidth.value = DEFAULT_SIDEBAR_WIDTH;
  try {
    localStorage.setItem('boba_dbms_sidebar_width', String(DEFAULT_SIDEBAR_WIDTH));
  } catch {
    // Ignore storage errors
  }
}

// Horizontal Query Editor Height Resizer
const DEFAULT_QUERY_EDITOR_HEIGHT = 100;
const MIN_QUERY_EDITOR_HEIGHT = 50;
const MAX_QUERY_EDITOR_HEIGHT = 600;
const queryEditorHeight = ref(DEFAULT_QUERY_EDITOR_HEIGHT);
const isResizingQueryEditor = ref(false);

function startResizeQueryEditor(e: MouseEvent) {
  e.preventDefault();
  isResizingQueryEditor.value = true;
  const startY = e.clientY;
  const startHeight = queryEditorHeight.value;

  registerResizeListeners(
    (moveEvent: MouseEvent) => {
      const deltaY = moveEvent.clientY - startY;
      const newHeight = Math.max(MIN_QUERY_EDITOR_HEIGHT, Math.min(MAX_QUERY_EDITOR_HEIGHT, startHeight + deltaY));
      queryEditorHeight.value = Math.round(newHeight);
    },
    () => {
      isResizingQueryEditor.value = false;
      try {
        localStorage.setItem('boba_dbms_query_height', String(queryEditorHeight.value));
      } catch {
        // Ignore storage errors
      }
    },
    'row-resize'
  );
}

function resetQueryEditorHeight() {
  queryEditorHeight.value = DEFAULT_QUERY_EDITOR_HEIGHT;
  try {
    localStorage.setItem('boba_dbms_query_height', String(DEFAULT_QUERY_EDITOR_HEIGHT));
  } catch {
    // Ignore storage errors
  }
}

const editingTabId = ref<string | null>(null);
const editingTabTitle = ref('');

const vFocus = {
  mounted: (el: HTMLElement) => el.focus()
};

function startRenameTab(qTab: SubQueryTab) {
  if (qTab.tableName || qTab.isErd) return;
  editingTabId.value = qTab.id;
  editingTabTitle.value = qTab.title;
}

function saveRenameTab(qTab: SubQueryTab) {
  if (editingTabTitle.value.trim()) {
    qTab.title = editingTabTitle.value.trim();
  }
  editingTabId.value = null;
}

const isImporterOpen = ref(false);
const isDumpModalOpen = ref(false);
const dumpInitialTable = ref<string | undefined>(undefined);
const dumpQueueStore = useDbDumpQueueStore();
const importQueueStore = useDbImportQueueStore();
const migrateQueueStore = useDbMigrateQueueStore();
const vaultStore = useVaultStore();
const logViewerStore = useLogViewerStore();

let importRefreshTimer: ReturnType<typeof setTimeout> | null = null;
watch(
  () => importQueueStore.lastCompleted,
  (notice) => {
    if (!notice || !props.tab.dbConnection) return;
    const dbPart = activeDatabase.value || props.tab.dbConnection.database || 'default';
    const expectedKey = `${props.tab.dbConnection.id}_${dbPart}`.replace(/[^a-zA-Z0-9_-]/g, '_');
    if (notice.windowKey !== expectedKey) return;
    if (importRefreshTimer) clearTimeout(importRefreshTimer);
    importRefreshTimer = setTimeout(() => {
      importRefreshTimer = null;
      void loadSchemaOverview();
    }, 600);
  }
);

async function openDatabaseImportWindow() {
  if (props.tab.dbConnection) {
    try {
      await tauriBridge.openDbImportWindow(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        schemaOverview.value?.tables || []
      );
      return;
    } catch {
      // Fallback to modal if standalone window unavailable
    }
  }
  isImporterOpen.value = true;
}

async function openDatabaseDumpModal(tblName?: string) {
  if (props.tab.dbConnection) {
    try {
      await tauriBridge.openDbDumpWindow(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        schemaOverview.value?.tables || [],
        tblName
      );
      return;
    } catch {
      // Fallback to modal if standalone window unavailable
    }
  }
  dumpInitialTable.value = tblName;
  isDumpModalOpen.value = true;
}

async function openDatabaseMigrateWindow() {
  if (!props.tab.dbConnection) return;
  const saved = vaultStore.vault?.databases || [];
  const allConns = saved.some(c => c.id === props.tab.dbConnection!.id)
    ? saved
    : [props.tab.dbConnection, ...saved];
  try {
    await migrateQueueStore.ensureListener();
    await tauriBridge.openDbMigrateWindow(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      schemaOverview.value?.tables || [],
      allConns
    );
  } catch (err: any) {
    dialogStore.showToast(`Gagal membuka window Migrasi: ${err?.message || err}`, 'error', 4500);
  }
}

const isProcesslistOpen = ref(false);
const isTableDesignerOpen = ref(false);
const isUserManagerOpen = ref(false);
const tableDesigning = ref<DbTableMeta | null>(null);

function openTableDesigner(tbl?: DbTableMeta) {
  tableDesigning.value = tbl || null;
  isTableDesignerOpen.value = true;
}

function closeTableDesigner() {
  tableDesigning.value = null;
  isTableDesignerOpen.value = false;
}

function handleDataImported() {
  loadSchemaOverview();
  if (activeTable.value) {
    handlePageChange(currentPage.value);
  }
}

const loadingSchema = ref(false);
const schemaOverview = ref<DbSchemaOverview | null>(null);
const activeDatabase = ref<string>(props.tab.dbConnection?.database || '');
const tableFilter = ref('');

// Fitur 6: Multi-Tab SQL Queries
export interface FilterRule {
  id: string;
  conjunction: 'AND' | 'OR';
  column: string;
  operator: string;
  value: string;
}

export interface FilterState {
  rules: FilterRule[];
  active: boolean;
}

export interface PendingCellEdit {
  rIdx: number;
  cIdx: number;
  colName: string;
  oldVal: any;
  newVal: any;
  rowSnapshot: any[];
}

export interface PendingNewRow {
  tempId: string;
  values: Record<string, any>;
}

interface SubQueryTab {
  id: string;
  title: string;
  tableName?: string;
  isErd?: boolean;
  savedSnippetId?: string;
  text: string;
  showQueryEditor: boolean;
  queryResults: DbQueryResult[];
  activeResultIndex: number;
  activeTable: DbTableMeta | null;
  currentPage: number;
  pageSize: number;
  totalTableRows: number | null;
  lastExecutionTime: number | null;
  errorMessage: string | null;
  activeViewTab: 'data' | 'structure' | 'ddl' | 'erd';
  filterState: FilterState;
  pendingEdits: Record<string, PendingCellEdit>;
  pendingNewRows: PendingNewRow[];
  sortState: {
    colIdx: number | null;
    colName: string | null;
    direction: 'asc' | 'desc';
  };
}

function createDefaultTab(
  id = 'qtab_1',
  title = 'SQL 1',
  text = '',
  tableName?: string,
  targetTable: DbTableMeta | null = null,
  showQueryEditor = true
): SubQueryTab {
  return {
    id,
    title,
    tableName,
    text,
    showQueryEditor,
    queryResults: [],
    activeResultIndex: 0,
    activeTable: targetTable,
    currentPage: 1,
    pageSize: 100,
    totalTableRows: null,
    lastExecutionTime: null,
    errorMessage: null,
    activeViewTab: 'data',
    filterState: {
      rules: [
        {
          id: `rule_${Date.now()}_1`,
          conjunction: 'AND',
          column: '',
          operator: '=',
          value: '',
        },
      ],
      active: false,
    },
    pendingEdits: {},
    pendingNewRows: [],
    sortState: {
      colIdx: null,
      colName: null,
      direction: 'asc',
    },
  };
}

const queryTabs = ref<SubQueryTab[]>([createDefaultTab()]);
const activeQueryTabId = ref<string>('qtab_1');

const activeQueryTab = computed(() => {
  return queryTabs.value.find(t => t.id === activeQueryTabId.value) ?? queryTabs.value[0]!;
});

const isActiveErdTab = computed(() => Boolean(activeQueryTab.value?.isErd));

const showQueryEditor = computed({
  get: () => activeQueryTab.value?.showQueryEditor ?? true,
  set: (val: boolean) => {
    if (activeQueryTab.value) activeQueryTab.value.showQueryEditor = val;
  },
});

const currentQueryText = computed({
  get: () => activeQueryTab.value?.text || '',
  set: (val: string) => {
    if (activeQueryTab.value) activeQueryTab.value.text = val;
  },
});

const activeTable = computed({
  get: () => activeQueryTab.value?.activeTable || null,
  set: (val: DbTableMeta | null) => {
    if (activeQueryTab.value) activeQueryTab.value.activeTable = val;
  },
});

const queryResults = computed({
  get: () => activeQueryTab.value?.queryResults || [],
  set: (val: DbQueryResult[]) => {
    if (activeQueryTab.value) activeQueryTab.value.queryResults = val;
  },
});

const activeResultIndex = computed({
  get: () => activeQueryTab.value?.activeResultIndex || 0,
  set: (val: number) => {
    if (activeQueryTab.value) activeQueryTab.value.activeResultIndex = val;
  },
});

const queryResult = computed({
  get: () => {
    const list = queryResults.value;
    if (!list || list.length === 0) return null;
    const idx = Math.min(Math.max(0, activeResultIndex.value), list.length - 1);
    return list[idx] || null;
  },
  set: (val: DbQueryResult | null) => {
    if (activeQueryTab.value) {
      if (val === null) {
        activeQueryTab.value.queryResults = [];
      } else {
        const idx = activeResultIndex.value;
        if (activeQueryTab.value.queryResults[idx]) {
          activeQueryTab.value.queryResults[idx] = val;
        } else {
          activeQueryTab.value.queryResults = [val];
        }
      }
    }
  },
});

const hasTabularResults = computed(() => {
  return queryResults.value.some(r => (r.rows && r.rows.length > 0) || (r.columns && r.columns.length > 0));
});

const gridSearchQuery = ref('');

const selectedRowIndices = ref<number[]>([]);
const selectedRowSet = computed(() => new Set(selectedRowIndices.value));

const isAllSelected = computed(() => {
  const entries = displayRowEntries.value;
  if (!entries || entries.length === 0) return false;
  const selectedSet = selectedRowSet.value;
  return entries.every(e => selectedSet.has(e.origIdx));
});

const isIndeterminateSelected = computed(() => {
  return selectedRowIndices.value.length > 0 && !isAllSelected.value;
});

function toggleSelectRow(rIdx: number) {
  const pos = selectedRowIndices.value.indexOf(rIdx);
  if (pos >= 0) {
    selectedRowIndices.value.splice(pos, 1);
  } else {
    selectedRowIndices.value.push(rIdx);
  }
}

function toggleSelectAllRows() {
  if (isAllSelected.value) {
    selectedRowIndices.value = [];
  } else {
    selectedRowIndices.value = displayRowEntries.value.map(e => e.origIdx);
  }
}

async function confirmBulkDeleteRows() {
  if (selectedRowIndices.value.length === 0 || !activeTable.value || !queryResult.value) return;
  const pks = getTablePrimaryKeys(activeTable.value);
  const cols = queryResult.value.columns;
  const pkInfos = pks.map(pk => ({ pk, idx: cols.indexOf(pk.name) }));
  if (pkInfos.length === 0 || pkInfos.some(p => p.idx === -1)) {
    await dialogStore.alert({
      title: 'Hapus Massal Tidak Didukung',
      description: `Tabel "${activeTable.value.name}" tidak memiliki seluruh kolom primary key yang terlihat pada hasil query.`,
      variant: 'error',
    });
    return;
  }

  const selectedRows = selectedRowIndices.value.map(idx => queryResult.value?.rows[idx]).filter((r): r is any[] => Boolean(r));
  const validRows = selectedRows.filter(r => pkInfos.every(p => r[p.idx] !== null && r[p.idx] !== undefined));

  if (validRows.length === 0) {
    await dialogStore.alert({
      title: 'Hapus Gagal',
      description: 'Tidak ada nilai primary key yang valid pada baris yang dipilih.',
      variant: 'error',
    });
    return;
  }

  const confirmed = await dialogStore.confirm({
    title: `Hapus ${validRows.length} Baris Terpilih?`,
    description: `Apakah Anda yakin ingin menghapus ${validRows.length} baris data dari tabel "${activeTable.value.name}"? Tindakan ini tidak dapat dibatalkan.`,
    confirmText: `Hapus ${validRows.length} Baris`,
    isDestructive: true,
  });

  if (!confirmed) return;

  const targetTab = activeQueryTab.value;
  const page = currentPage.value;
  const tableName = activeTable.value.name;
  let whereClause = '';
  if (pkInfos.length === 1) {
    const only = pkInfos[0]!;
    const inList = validRows.map(r => sqlLiteral(engine.value, r[only.idx])).join(', ');
    whereClause = `${qi(only.pk.name)} IN (${inList})`;
  } else {
    whereClause = validRows
      .map(r => `(${pkInfos.map(p => `${qi(p.pk.name)} = ${sqlLiteral(engine.value, r[p.idx])}`).join(' AND ')})`)
      .join(' OR ');
  }
  const sql = `DELETE FROM ${qi(tableName)} WHERE ${whereClause};`;

  if (targetTab) {
    targetTab.text = sql;
  } else {
    currentQueryText.value = sql;
  }
  const ok = await executeQuery(sql, targetTab, { skipWriteConfirm: true });
  if (activeQueryTab.value?.id === targetTab?.id) {
    selectedRowIndices.value = [];
    if (ok) {
      handlePageChange(page);
    }
  }
}

const sortState = computed({
  get: () => activeQueryTab.value?.sortState ?? { colIdx: null, colName: null, direction: 'asc' },
  set: (val: { colIdx: number | null; colName: string | null; direction: 'asc' | 'desc' }) => {
    if (activeQueryTab.value) activeQueryTab.value.sortState = val;
  },
});

function isColSorted(cIdx: number, col: string): boolean {
  if (sortState.value.colName) {
    return sortState.value.colName === col;
  }
  return sortState.value.colIdx === cIdx;
}

function toggleSortColumn(cIdx: number) {
  if (isActiveTabExecuting.value) return;

  const colName = queryResult.value?.columns?.[cIdx] || activeTable.value?.columns?.[cIdx]?.name || null;
  const current = sortState.value;
  const isSame = current.colIdx === cIdx || (colName !== null && current.colName === colName);

  if (isSame) {
    if (current.direction === 'asc') {
      sortState.value = { colIdx: cIdx, colName, direction: 'desc' };
    } else {
      sortState.value = { colIdx: null, colName: null, direction: 'asc' };
    }
  } else {
    sortState.value = { colIdx: cIdx, colName, direction: 'asc' };
  }

  // Jika activeTable belum terpasang, coba deteksi tabel dari query saat ini
  if (!activeTable.value && schemaOverview.value?.tables) {
    const match = currentQueryText.value.match(/\bFROM\s+[`"']?([a-zA-Z0-9_]+)[`"']?/i);
    if (match && match[1]) {
      const found = schemaOverview.value.tables.find(t => t.name.toLowerCase() === match[1]!.toLowerCase());
      if (found) {
        activeTable.value = found;
        if (!activeQueryTab.value.tableName) {
          activeQueryTab.value.tableName = found.name;
        }
      }
    }
  }

  if (activeTable.value && isSqlEngine(engine.value)) {
    handlePageChange(1);
  }
}

const displayRowEntries = computed<{ row: any[]; origIdx: number }[]>(() => {
  if (!queryResult.value || !queryResult.value.rows) return [];
  let entries = queryResult.value.rows.map((row, origIdx) => ({ row, origIdx }));
  const q = gridSearchQuery.value.trim().toLowerCase();
  if (q) {
    entries = entries.filter(({ row }) =>
      row.some(v => v !== null && v !== undefined && String(v).toLowerCase().includes(q))
    );
  }

  // In-memory sort fallback jika query tidak berasal dari tabel SQL aktif
  if (!activeTable.value || !isSqlEngine(engine.value)) {
    const { colIdx, direction } = sortState.value;
    if (colIdx !== null) {
      entries.sort((a, b) => {
        const valA = a.row[colIdx];
        const valB = b.row[colIdx];

        if (valA === null || valA === undefined) return direction === 'asc' ? 1 : -1;
        if (valB === null || valB === undefined) return direction === 'asc' ? -1 : 1;

        if (typeof valA === 'number' && typeof valB === 'number') {
          return direction === 'asc' ? valA - valB : valB - valA;
        }

        const strA = String(valA).toLowerCase();
        const strB = String(valB).toLowerCase();
        return direction === 'asc' ? strA.localeCompare(strB) : strB.localeCompare(strA);
      });
    }
  }

  return entries;
});

const displayRows = computed(() => displayRowEntries.value.map(e => e.row));

// Windowed virtual scrolling for smooth large grid rendering & instant tab switches
const GRID_ROW_HEIGHT = 29;
const GRID_OVERSCAN = 12;
const GRID_VIRTUALIZE_THRESHOLD = 60;
const gridScrollRef = ref<HTMLElement | null>(null);
const structColumnsScrollRef = ref<HTMLElement | null>(null);
const structIndexesScrollRef = ref<HTMLElement | null>(null);
const ddlScrollRef = ref<HTMLElement | null>(null);
const gridScrollTop = ref(0);
const gridViewportHeight = ref(600);
let gridScrollRafId: number | null = null;
let gridResizeObserver: ResizeObserver | null = null;

interface ScrollCoords {
  top: number;
  left: number;
}

interface TabScrollState {
  grid: ScrollCoords;
  editor: ScrollCoords;
  structureColumns: ScrollCoords;
  structureIndexes: ScrollCoords;
  ddl: ScrollCoords;
}

type AuxScrollKey = 'structureColumns' | 'structureIndexes' | 'ddl';

function createEmptyTabScrollState(): TabScrollState {
  return {
    grid: { top: 0, left: 0 },
    editor: { top: 0, left: 0 },
    structureColumns: { top: 0, left: 0 },
    structureIndexes: { top: 0, left: 0 },
    ddl: { top: 0, left: 0 },
  };
}

const tabScrollStates = new Map<string, TabScrollState>();
let isRestoringScroll = false;
let scrollRestoreToken = 0;

function ensureTabScrollState(tabId: string): TabScrollState {
  let state = tabScrollStates.get(tabId);
  if (!state) {
    state = createEmptyTabScrollState();
    tabScrollStates.set(tabId, state);
  }
  return state;
}

function getActiveTabScrollState(): TabScrollState | null {
  const tabId = activeQueryTabId.value;
  return tabId ? (tabScrollStates.get(tabId) ?? null) : null;
}

function saveTabScrollState(tabId: string | null | undefined) {
  if (!tabId || isRestoringScroll) return;
  if (!queryTabs.value.some(t => t.id === tabId)) return;
  if (gridScrollRafId !== null) {
    cancelAnimationFrame(gridScrollRafId);
    gridScrollRafId = null;
  }
  const state = ensureTabScrollState(tabId);
  if (gridScrollRef.value) {
    state.grid.top = gridScrollRef.value.scrollTop;
    state.grid.left = gridScrollRef.value.scrollLeft;
  }
  if (sqlEditorTextareaRef.value) {
    state.editor.top = sqlEditorTextareaRef.value.scrollTop;
    state.editor.left = sqlEditorTextareaRef.value.scrollLeft;
  }
  if (structColumnsScrollRef.value) {
    state.structureColumns.top = structColumnsScrollRef.value.scrollTop;
    state.structureColumns.left = structColumnsScrollRef.value.scrollLeft;
  }
  if (structIndexesScrollRef.value) {
    state.structureIndexes.top = structIndexesScrollRef.value.scrollTop;
    state.structureIndexes.left = structIndexesScrollRef.value.scrollLeft;
  }
  if (ddlScrollRef.value) {
    state.ddl.top = ddlScrollRef.value.scrollTop;
    state.ddl.left = ddlScrollRef.value.scrollLeft;
  }
}

function applyAuxScrollEl(el: HTMLElement | null, key: AuxScrollKey) {
  if (!el) return;
  const coords = getActiveTabScrollState()?.[key];
  el.scrollTop = coords?.top ?? 0;
  el.scrollLeft = coords?.left ?? 0;
}

function applyEditorScrollEl(el: HTMLTextAreaElement | null) {
  if (!el) return;
  const coords = getActiveTabScrollState()?.editor;
  el.scrollTop = coords?.top ?? 0;
  el.scrollLeft = coords?.left ?? 0;
  if (sqlEditorHighlightRef.value) {
    sqlEditorHighlightRef.value.scrollTop = el.scrollTop;
    sqlEditorHighlightRef.value.scrollLeft = el.scrollLeft;
  }
  if (sqlEditorGutterRef.value) {
    sqlEditorGutterRef.value.scrollTop = el.scrollTop;
  }
}

function applyGridScrollEl(el: HTMLElement | null) {
  if (!el) return;
  const coords = getActiveTabScrollState()?.grid;
  const targetTop = coords?.top ?? 0;
  const targetLeft = coords?.left ?? 0;
  el.scrollTop = targetTop;
  el.scrollLeft = targetLeft;
  gridScrollTop.value = el.scrollTop;
}

function restoreTabScrollState(tabId: string) {
  if (gridScrollRafId !== null) {
    cancelAnimationFrame(gridScrollRafId);
    gridScrollRafId = null;
  }
  const saved = tabScrollStates.get(tabId);
  // Pre-seed virtual window scrollTop so rows render at the saved offset immediately on switch.
  gridScrollTop.value = saved?.grid.top ?? 0;
  const token = ++scrollRestoreToken;
  isRestoringScroll = true;
  nextTick(() => {
    if (token !== scrollRestoreToken) return;
    if (activeQueryTabId.value === tabId) {
      applyGridScrollEl(gridScrollRef.value);
      applyEditorScrollEl(sqlEditorTextareaRef.value);
      applyAuxScrollEl(structColumnsScrollRef.value, 'structureColumns');
      applyAuxScrollEl(structIndexesScrollRef.value, 'structureIndexes');
      applyAuxScrollEl(ddlScrollRef.value, 'ddl');
    }
    isRestoringScroll = false;
  });
}

function resetGridScroll() {
  if (gridScrollRafId !== null) {
    cancelAnimationFrame(gridScrollRafId);
    gridScrollRafId = null;
  }
  gridScrollTop.value = 0;
  const tabId = activeQueryTabId.value;
  if (tabId && tabScrollStates.has(tabId)) {
    const state = tabScrollStates.get(tabId)!;
    state.grid.top = 0;
    state.grid.left = 0;
  }
  if (gridScrollRef.value) {
    gridScrollRef.value.scrollTop = 0;
    gridScrollRef.value.scrollLeft = 0;
  }
}

function onAuxViewScroll(key: AuxScrollKey, e: Event) {
  if (isRestoringScroll) return;
  const tabId = activeQueryTabId.value;
  if (!tabId) return;
  const el = e.target as HTMLElement;
  const state = ensureTabScrollState(tabId);
  state[key].top = el.scrollTop;
  state[key].left = el.scrollLeft;
}

function onGridScroll(e: Event) {
  const el = e.target as HTMLElement;
  const tabId = activeQueryTabId.value;
  if (!isRestoringScroll && tabId) {
    const state = ensureTabScrollState(tabId);
    state.grid.top = el.scrollTop;
    state.grid.left = el.scrollLeft;
  }
  if (gridScrollRafId !== null) return;
  gridScrollRafId = requestAnimationFrame(() => {
    gridScrollRafId = null;
    if (gridScrollRef.value) {
      gridScrollTop.value = gridScrollRef.value.scrollTop;
    }
  });
}

watch(gridScrollRef, (el) => {
  if (gridResizeObserver) {
    gridResizeObserver.disconnect();
    gridResizeObserver = null;
  }
  if (!el) return;
  gridViewportHeight.value = el.clientHeight || 600;
  if (typeof ResizeObserver !== 'undefined') {
    gridResizeObserver = new ResizeObserver((entries) => {
      const h = entries[0]?.contentRect?.height;
      if (h && h > 0) {
        gridViewportHeight.value = h;
      }
    });
    gridResizeObserver.observe(el);
  }
  // Restore saved scroll when the data grid remounts (e.g. returning from structure/ddl/erd view).
  const tabId = activeQueryTabId.value;
  const token = ++scrollRestoreToken;
  isRestoringScroll = true;
  gridScrollTop.value = tabScrollStates.get(tabId)?.grid.top ?? 0;
  nextTick(() => {
    if (token !== scrollRestoreToken) return;
    if (activeQueryTabId.value === tabId) {
      applyGridScrollEl(gridScrollRef.value);
    }
    isRestoringScroll = false;
  });
});

watch(structColumnsScrollRef, (el) => {
  if (!el) return;
  const tabId = activeQueryTabId.value;
  nextTick(() => {
    if (activeQueryTabId.value === tabId) applyAuxScrollEl(structColumnsScrollRef.value, 'structureColumns');
  });
});

watch(structIndexesScrollRef, (el) => {
  if (!el) return;
  const tabId = activeQueryTabId.value;
  nextTick(() => {
    if (activeQueryTabId.value === tabId) applyAuxScrollEl(structIndexesScrollRef.value, 'structureIndexes');
  });
});

watch(ddlScrollRef, (el) => {
  if (!el) return;
  const tabId = activeQueryTabId.value;
  nextTick(() => {
    if (activeQueryTabId.value === tabId) applyAuxScrollEl(ddlScrollRef.value, 'ddl');
  });
});

const isGridVirtualized = computed(() => displayRowEntries.value.length > GRID_VIRTUALIZE_THRESHOLD);

const virtualRange = computed(() => {
  const total = displayRowEntries.value.length;
  if (!isGridVirtualized.value) {
    return { start: 0, end: total, topPad: 0, bottomPad: 0 };
  }
  const visibleCount = Math.max(10, Math.ceil(gridViewportHeight.value / GRID_ROW_HEIGHT));
  const start = Math.max(0, Math.floor(gridScrollTop.value / GRID_ROW_HEIGHT) - GRID_OVERSCAN);
  const end = Math.min(total, start + visibleCount + GRID_OVERSCAN * 2);
  return {
    start,
    end,
    topPad: start * GRID_ROW_HEIGHT,
    bottomPad: Math.max(0, (total - end) * GRID_ROW_HEIGHT),
  };
});

const visibleRowEntries = computed(() => {
  const entries = displayRowEntries.value;
  if (!isGridVirtualized.value) return entries;
  const { start, end } = virtualRange.value;
  return entries.slice(start, end);
});

const gridTotalColSpan = computed(() => (queryResult.value?.columns?.length ?? 0) + 3);

const lastExecutionTime = computed({
  get: () => activeQueryTab.value?.lastExecutionTime ?? null,
  set: (val: number | null) => {
    if (activeQueryTab.value) activeQueryTab.value.lastExecutionTime = val;
  },
});

const errorMessage = computed({
  get: () => activeQueryTab.value?.errorMessage ?? null,
  set: (val: string | null) => {
    if (activeQueryTab.value) activeQueryTab.value.errorMessage = val;
  },
});

const currentPage = computed({
  get: () => activeQueryTab.value?.currentPage || 1,
  set: (val: number) => {
    if (activeQueryTab.value) activeQueryTab.value.currentPage = val;
  },
});

const selectedGridCell = ref<{ rIdx: number; cIdx: number } | null>(null);

watch(
  [activeQueryTabId, gridSearchQuery, currentPage],
  ([newTabId, newSearch, newPage], [oldTabId, oldSearch, oldPage]) => {
    selectedGridCell.value = null;
    if (newTabId !== oldTabId) {
      restoreTabScrollState(newTabId);
      return;
    }
    if (newSearch !== oldSearch || newPage !== oldPage) {
      resetGridScroll();
    }
  }
);

watch(
  () => displayRowEntries.value.length,
  (len) => {
    if (isRestoringScroll) return;
    const maxScroll = Math.max(0, len * GRID_ROW_HEIGHT - gridViewportHeight.value);
    if (gridScrollTop.value > maxScroll) {
      resetGridScroll();
    }
    if (selectedGridCell.value && !displayRowEntries.value.some(e => e.origIdx === selectedGridCell.value?.rIdx)) {
      selectedGridCell.value = null;
    }
  }
);

const pageSize = computed({
  get: () => activeQueryTab.value?.pageSize || 100,
  set: (val: number) => {
    if (activeQueryTab.value) activeQueryTab.value.pageSize = val;
  },
});

const totalTableRows = computed({
  get: () => activeQueryTab.value?.totalTableRows ?? null,
  set: (val: number | null) => {
    if (activeQueryTab.value) activeQueryTab.value.totalTableRows = val;
  },
});

const activeViewTab = computed({
  get: () => activeQueryTab.value?.activeViewTab || 'data',
  set: (val: 'data' | 'structure' | 'ddl' | 'erd') => {
    if (activeQueryTab.value) activeQueryTab.value.activeViewTab = val;
  },
});

const filterState = computed({
  get: () =>
    activeQueryTab.value?.filterState || {
      rules: [{ id: 'rule_1', conjunction: 'AND', column: '', operator: '=', value: '' }],
      active: false,
    },
  set: (val: FilterState) => {
    if (activeQueryTab.value) activeQueryTab.value.filterState = val;
  },
});

const pendingEdits = computed({
  get: () => activeQueryTab.value?.pendingEdits || {},
  set: (val: Record<string, PendingCellEdit>) => {
    if (activeQueryTab.value) activeQueryTab.value.pendingEdits = val;
  },
});

const pendingNewRows = computed({
  get: () => activeQueryTab.value?.pendingNewRows || [],
  set: (val: PendingNewRow[]) => {
    if (activeQueryTab.value) activeQueryTab.value.pendingNewRows = val;
  },
});

const pendingEditsCount = computed(() => {
  return Object.keys(pendingEdits.value).length;
});

function isCellPending(rIdx: number, cIdx: number): boolean {
  return `${rIdx}_${cIdx}` in pendingEdits.value;
}

function insertDraftRow() {
  if (!activeTable.value || !queryResult.value) return;
  const tempId = `draft_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`;
  const initialValues: Record<string, any> = {};

  activeTable.value.columns.forEach(c => {
    if (c.default_value) {
      initialValues[c.name] = c.default_value;
    } else {
      initialValues[c.name] = '';
    }
  });

  pendingNewRows.value.push({
    tempId,
    values: initialValues,
  });
}

function cloneRow(row: any[]) {
  if (!activeTable.value || !queryResult.value) return;
  const tempId = `clone_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`;
  const initialValues: Record<string, any> = {};

  queryResult.value.columns.forEach((colName, cIdx) => {
    const val = row[cIdx];
    initialValues[colName] = val === null ? '' : String(val);
  });

  pendingNewRows.value.push({
    tempId,
    values: initialValues,
  });
}

function removeDraftRow(tempId: string) {
  pendingNewRows.value = pendingNewRows.value.filter(r => r.tempId !== tempId);
}

const committingEdits = ref(false);

function addNewQueryTab(
  customTitle?: string,
  customText?: string,
  tableName?: string,
  targetTable: DbTableMeta | null = null,
  showEditor = true
) {
  const newId = `qtab_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`;
  const title = customTitle || `SQL ${queryTabs.value.length + 1}`;
  const newTab = createDefaultTab(newId, title, customText || '', tableName, targetTable, showEditor);
  queryTabs.value.push(newTab);
  if (selectedRowIndices.value.length > 0) selectedRowIndices.value = [];
  if (editingCell.value !== null) editingCell.value = null;
  if (editingTabId.value !== null) editingTabId.value = null;
  if (gridSearchQuery.value !== '') gridSearchQuery.value = '';
  if (explainResult.value) {
    explainResult.value = null;
    explainTabId.value = null;
  }
  saveTabScrollState(activeQueryTabId.value);
  if (showSuggestions.value) showSuggestions.value = false;
  pageInput.value = '1';
  activeQueryTabId.value = newId;
  tabScrollStates.set(newId, createEmptyTabScrollState());
  scrollQueryTabIntoView(newId);
  return newTab;
}

const subTabBarRef = ref<HTMLElement | null>(null);

function scrollQueryTabIntoView(tabId: string) {
  nextTick(() => {
    const bar = subTabBarRef.value;
    if (!bar) return;
    const el = Array.from(bar.querySelectorAll<HTMLElement>('[data-query-tab-id]')).find(
      node => node.dataset.queryTabId === tabId
    );
    el?.scrollIntoView({ behavior: 'auto', block: 'nearest', inline: 'nearest' });
  });
}

function selectQueryTab(qTab: SubQueryTab) {
  if (activeQueryTabId.value !== qTab.id) {
    saveTabScrollState(activeQueryTabId.value);
    if (showSuggestions.value) showSuggestions.value = false;
    if (selectedRowIndices.value.length > 0) selectedRowIndices.value = [];
    if (editingCell.value !== null) editingCell.value = null;
    if (editingTabId.value !== null) editingTabId.value = null;
    if (gridSearchQuery.value !== '') gridSearchQuery.value = '';
    if (explainResult.value && explainTabId.value !== qTab.id) {
      explainResult.value = null;
      explainTabId.value = null;
    }
    activeQueryTabId.value = qTab.id;
  }
  const nextPageStr = String(qTab.currentPage ?? 1);
  if (pageInput.value !== nextPageStr) {
    pageInput.value = nextPageStr;
  }
  if (qTab.tableName && qTab.activeTable?.name !== qTab.tableName && schemaOverview.value?.tables) {
    const target = schemaOverview.value.tables.find(t => t.name === qTab.tableName);
    if (target) qTab.activeTable = target;
  }
  loadRestoredTableTabData(qTab);
  scrollQueryTabIntoView(qTab.id);
}

let isConfirmingCloseTab = false;

function openErdTab() {
  if (!schemaOverview.value?.tables || schemaOverview.value.tables.length === 0) return;
  const existing = queryTabs.value.find(t => t.isErd);
  if (existing) {
    selectQueryTab(existing);
    return;
  }
  const newId = `qtab_erd_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`;
  const erdTab = createDefaultTab(newId, 'ERD Diagram', '', undefined, null, false);
  erdTab.isErd = true;
  queryTabs.value.push(erdTab);
  selectQueryTab(erdTab);
}

async function closeQueryTab(id: string) {
  const targetTab = queryTabs.value.find(t => t.id === id);
  if (!targetTab) return;

  if (!targetTab.tableName && !targetTab.isErd) {
    if (isConfirmingCloseTab || dialogStore.isOpen) return;
    isConfirmingCloseTab = true;
    try {
      const running = isTabExecuting(id);
      const hasContent = targetTab.text.trim().length > 0 || targetTab.queryResults.length > 0;
      const description = running
        ? `Query pada tab "${targetTab.title}" sedang berjalan (tetap berjalan di server). Jika ditutup, isi editor dan hasil pada tab ini akan hilang.`
        : hasContent
          ? `Isi query dan hasil pada tab "${targetTab.title}" akan dihapus setelah tab ditutup.`
          : `Apakah Anda yakin ingin menutup tab query "${targetTab.title}"?`;

      const confirmed = await dialogStore.confirm({
        title: `Tutup tab query "${targetTab.title}"?`,
        description,
        confirmText: 'Tutup Tab',
        cancelText: 'Batal',
        isDestructive: true,
      });
      if (!confirmed) return;
    } finally {
      isConfirmingCloseTab = false;
    }

    if (!queryTabs.value.some(t => t.id === id)) return;
  }

  // Closing a tab intentionally does NOT cancel the running query on the server.
  restoredPendingLoadTabIds.delete(id);
  delete queryReqSeqByTab[id];
  delete countReqSeqByTab[id];
  if (editingTabId.value === id) {
    editingTabId.value = null;
  }
  if (id in activeQueryIdsByTab.value) {
    const copy = { ...activeQueryIdsByTab.value };
    delete copy[id];
    activeQueryIdsByTab.value = copy;
  }
  if (cancellingTabId.value === id) {
    cancellingTabId.value = null;
  }
  if (explainTabId.value === id) {
    explainResult.value = null;
    explainTabId.value = null;
  }
  if (id in runningTabCounts.value) {
    const copy = { ...runningTabCounts.value };
    delete copy[id];
    runningTabCounts.value = copy;
  }
  if (queryTabs.value.length <= 1) {
    tabScrollStates.clear();
    if (showSuggestions.value) showSuggestions.value = false;
    queryTabs.value = [createDefaultTab('qtab_1', 'SQL 1', '')];
    selectedRowIndices.value = [];
    editingCell.value = null;
    editingTabId.value = null;
    gridSearchQuery.value = '';
    pageInput.value = '1';
    activeQueryTabId.value = 'qtab_1';
    resetGridScroll();
    return;
  }
  const idx = queryTabs.value.findIndex(t => t.id === id);
  tabScrollStates.delete(id);
  queryTabs.value = queryTabs.value.filter(t => t.id !== id);
  if (activeQueryTabId.value === id) {
    const nextTab = queryTabs.value[Math.max(0, idx - 1)]!;
    selectQueryTab(nextTab);
  }
}

const executing = ref(false);
const runningTabCounts = ref<Record<string, number>>({});
const activeQueryIdsByTab = ref<Record<string, string>>({});
const cancellingTabId = ref<string | null>(null);
const cancelledQueryIds = new Set<string>();
const queryReqSeqByTab: Record<string, number> = {};
const countReqSeqByTab: Record<string, number> = {};
let explainReqSeq = 0;
let schemaReqSeq = 0;

const activeTabQueryId = computed<string | null>(() => {
  const id = activeQueryTabId.value;
  return id ? (activeQueryIdsByTab.value[id] ?? null) : null;
});

function clearActiveQueryState(tabId: string, queryId: string, showMessage: boolean) {
  cancelledQueryIds.add(queryId);
  // Invalidate the in-flight request sequence so a late resolve/reject cannot overwrite UI state.
  queryReqSeqByTab[tabId] = (queryReqSeqByTab[tabId] ?? 0) + 1;
  if (activeQueryIdsByTab.value[tabId] === queryId) {
    const copy = { ...activeQueryIdsByTab.value };
    delete copy[tabId];
    activeQueryIdsByTab.value = copy;
  }
  if (queryTabs.value.some(t => t.id === tabId)) {
    markTabExecuting(tabId, -1);
    if (showMessage) {
      const targetTab = queryTabs.value.find(t => t.id === tabId);
      if (targetTab) {
        targetTab.errorMessage = 'Query dibatalkan oleh pengguna.';
      }
    }
  }
}

async function cancelActiveTabQuery() {
  const tabId = activeQueryTabId.value;
  const queryId = activeTabQueryId.value;
  if (!tabId || !queryId || cancellingTabId.value === tabId) return;
  cancellingTabId.value = tabId;
  dialogStore.showToast('Membatalkan query di server...', 'info', 2500);
  try {
    const cancelled = await tauriBridge.dbmsCancelQuery(queryId);
    // Always stop the UI loading state for this exact query once backend acknowledges cancel or completion.
    if (activeQueryIdsByTab.value[tabId] === queryId) {
      clearActiveQueryState(tabId, queryId, cancelled);
    }
    if (cancelled) {
      dialogStore.showToast('Query dibatalkan.', 'info', 2500);
    } else {
      dialogStore.showToast('Query sudah selesai sebelum dibatalkan.', 'info', 2500);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membatalkan query di server: ${err?.message || err}`, 'error', 4000);
  } finally {
    if (cancellingTabId.value === tabId) {
      cancellingTabId.value = null;
    }
  }
}

function isTabExecuting(tabId: string | undefined): boolean {
  if (!tabId) return false;
  return (runningTabCounts.value[tabId] ?? 0) > 0;
}

function markTabExecuting(tabId: string | undefined, delta: 1 | -1) {
  if (!tabId) return;
  const next = (runningTabCounts.value[tabId] ?? 0) + delta;
  if (next <= 0) {
    const copy = { ...runningTabCounts.value };
    delete copy[tabId];
    runningTabCounts.value = copy;
  } else {
    runningTabCounts.value = { ...runningTabCounts.value, [tabId]: next };
  }
}

const isActiveTabExecuting = computed(() => isTabExecuting(activeQueryTabId.value));

const showHistory = ref(false);
const queryHistory = ref<string[]>([]);
const queryHistorySearch = ref('');
const pinnedTables = ref<string[]>([]);

const filteredQueryHistory = computed(() => {
  const q = queryHistorySearch.value.trim().toLowerCase();
  if (!q) return queryHistory.value;
  return queryHistory.value.filter(item => item.toLowerCase().includes(q));
});

async function clearQueryHistory() {
  const confirmed = await dialogStore.confirm({
    title: 'Hapus Riwayat Query',
    description: 'Hapus semua riwayat query tersimpan untuk database ini?',
    confirmText: 'Hapus Semua',
    isDestructive: true,
  });
  if (!confirmed) return;
  queryHistory.value = [];
  queryHistorySearch.value = '';
}

function isTablePinned(tableName: string): boolean {
  return pinnedTables.value.includes(tableName);
}

function togglePinTable(tableName: string) {
  const idx = pinnedTables.value.indexOf(tableName);
  if (idx >= 0) {
    pinnedTables.value = pinnedTables.value.filter(name => name !== tableName);
  } else {
    pinnedTables.value = [tableName, ...pinnedTables.value];
  }
}

function getTableColumnMatchHint(tbl: DbTableMeta): string | null {
  const q = tableFilter.value.trim().toLowerCase();
  if (!q) return null;
  if (tbl.name.toLowerCase().includes(q)) return null;
  const matchedCol = tbl.columns?.find(c => c.name.toLowerCase().includes(q));
  return matchedCol ? matchedCol.name : null;
}

const queryTabContextMenu = ref<{
  visible: boolean;
  x: number;
  y: number;
  tab: SubQueryTab | null;
}>({
  visible: false,
  x: 0,
  y: 0,
  tab: null,
});

function openQueryTabContextMenu(e: MouseEvent, qTab: SubQueryTab) {
  closeAllContextMenus();
  queryTabContextMenu.value = {
    visible: true,
    x: Math.min(e.clientX, window.innerWidth - 220),
    y: Math.min(e.clientY, window.innerHeight - 240),
    tab: qTab,
  };
}

function closeQueryTabContextMenu() {
  queryTabContextMenu.value.visible = false;
}

function canCloseTabsRight(tabId: string): boolean {
  const idx = queryTabs.value.findIndex(t => t.id === tabId);
  return idx !== -1 && idx < queryTabs.value.length - 1;
}

async function handleQueryTabContextAction(
  action: 'rename' | 'duplicate' | 'copy_table' | 'close' | 'close_others' | 'close_right'
) {
  const qTab = queryTabContextMenu.value.tab;
  closeQueryTabContextMenu();
  if (!qTab) return;

  if (action === 'rename') {
    startRenameTab(qTab);
  } else if (action === 'duplicate') {
    const dup = addNewQueryTab(
      `${qTab.title} (Copy)`,
      qTab.text,
      qTab.tableName,
      qTab.activeTable,
      qTab.showQueryEditor
    );
    dup.currentPage = qTab.currentPage;
    dup.pageSize = qTab.pageSize;
    dup.activeViewTab = qTab.activeViewTab;
    dup.filterState = {
      active: qTab.filterState.active,
      rules: qTab.filterState.rules.map(r => ({ ...r, id: `rule_${Date.now()}_${Math.random().toString(36).substring(2, 5)}` })),
    };
    dup.sortState = { ...qTab.sortState };
    if (dup.tableName && !dup.showQueryEditor && dup.text.trim()) {
      executeQuery(dup.text);
    }
  } else if (action === 'copy_table' && qTab.tableName) {
    await navigator.clipboard.writeText(qTab.tableName);
    dialogStore.showToast(`Nama tabel "${qTab.tableName}" disalin`, 'success', 1500);
  } else if (action === 'close') {
    closeQueryTab(qTab.id);
  } else if (action === 'close_others') {
    const others = queryTabs.value.filter(t => t.id !== qTab.id).map(t => t.id);
    others.forEach(id => closeQueryTab(id));
  } else if (action === 'close_right') {
    const idx = queryTabs.value.findIndex(t => t.id === qTab.id);
    if (idx !== -1) {
      const rightIds = queryTabs.value.slice(idx + 1).map(t => t.id);
      rightIds.forEach(id => closeQueryTab(id));
    }
  }
}

const selectedCell = ref<{
  rIdx: number;
  cIdx: number;
  column: string;
  value: any;
  draftText: string;
  isNull: boolean;
  kind: ColumnInputKind;
  colMeta: DbColumnMeta | null;
  jsonError: string | null;
  editable: boolean;
} | null>(null);

// Fitur 4: EXPLAIN Plan Result
const explainResult = ref<DbExplainResult | null>(null);
const explainTabId = ref<string | null>(null);
const schemaError = ref<string | null>(null);

// Fitur 5: Server Health Metrics
const isHealthModalOpen = ref(false);
const loadingHealth = ref(false);
const serverMetrics = ref<DbServerMetrics | null>(null);

// Fitur 3: Saved Queries / Snippets
const isSnippetsDrawerOpen = ref(false);
const newSnippetTitle = ref('');
const snippetScope = ref<'connection' | 'all'>('connection');

const filteredSnippets = computed(() => {
  const list = dbmsStore.savedQueries || [];
  if (snippetScope.value === 'connection') {
    return list.filter(s => !s.db_connection_id || s.db_connection_id === props.tab.dbConnection?.id);
  }
  return list;
});

const currentConnectionSnippetsCount = computed(() => {
  const list = dbmsStore.savedQueries || [];
  return list.filter(s => !s.db_connection_id || s.db_connection_id === props.tab.dbConnection?.id).length;
});

const isInsertModalOpen = ref(false);
const isEditModalOpen = ref(false);
const editingRowOriginal = ref<any[] | null>(null);
const rowFormValues = ref<Record<string, string>>({});
const rowFormNulls = ref<Record<string, boolean>>({});

// Inline Cell Editing State
const editingCell = ref<{
  rIdx: number;
  cIdx: number;
  tempValue: string;
  originalVal: any;
  isNull: boolean;
  kind: ColumnInputKind;
  options: string[];
} | null>(null);

const inlineInputRef = ref<(HTMLInputElement | HTMLSelectElement)[] | HTMLInputElement | HTMLSelectElement | null>(null);
let isTransitioningInlineCell = false;

// Undo stack for pending edits (per-tab in memory)
interface PendingUndoEntry {
  tabId: string;
  key: string;
  rIdx: number;
  cIdx: number;
  prevEdit: PendingCellEdit | null;
  prevValue: any;
}
const pendingUndoStack = ref<PendingUndoEntry[]>([]);

// Commit SQL Preview Modal State
const isCommitPreviewOpen = ref(false);
const commitUseTransaction = ref(true);

// Bulk Edit Modal State
const isBulkEditModalOpen = ref(false);
const bulkEditForm = ref<{
  column: string;
  mode: 'set' | 'replace';
  value: string;
  isNull: boolean;
  find: string;
  replace: string;
  caseSensitive: boolean;
}>({
  column: '',
  mode: 'set',
  value: '',
  isNull: false,
  find: '',
  replace: '',
  caseSensitive: false,
});

const bulkEditColMeta = computed(() => {
  return activeTable.value?.columns.find(c => c.name === bulkEditForm.value.column) || null;
});
const bulkEditColKind = computed<ColumnInputKind>(() => detectColumnInputKind(bulkEditColMeta.value?.data_type));
const bulkEditColOptions = computed<string[]>(() => parseEnumSetOptions(bulkEditColMeta.value?.data_type));

const canUndoPendingEdit = computed(() => {
  const tid = activeQueryTab.value?.id;
  return Boolean(tid && pendingUndoStack.value.some(e => e.tabId === tid));
});

const pendingEditErrors = computed<Record<string, string>>(() => {
  const map: Record<string, string> = {};
  const tbl = activeTable.value;
  if (!tbl) return map;
  const colMap = new Map(tbl.columns.map(c => [c.name, c]));
  for (const [key, edit] of Object.entries(pendingEdits.value)) {
    const err = validateCellValueForColumn(edit.newVal, colMap.get(edit.colName), { isInsert: false });
    if (err) map[key] = err;
  }
  return map;
});

const pendingValidationErrorCount = computed(() => Object.keys(pendingEditErrors.value).length);

const commitPreviewResult = computed(() => {
  const tbl = activeTable.value;
  const res = queryResult.value;
  if (!tbl || !res) {
    return { updateStatements: [], insertStatements: [], allStatements: [], sqlText: '', validationErrors: [] as string[], blockedError: undefined as string | undefined };
  }
  return buildPendingCommitStatements({
    engine: engine.value,
    tableName: tbl.name,
    columns: tbl.columns,
    resultColumns: res.columns,
    edits: Object.values(pendingEdits.value),
    draftRows: pendingNewRows.value,
    buildPkWhereClause: (rowSnap) => buildRowPkWhereClause(tbl, res.columns, rowSnap),
    wrapInTransaction: commitUseTransaction.value && isSqlEngine(engine.value),
  });
});

// Cell Context Menu State
const cellContextMenu = ref<{
  visible: boolean;
  x: number;
  y: number;
  rIdx: number;
  cIdx: number;
  column: string;
  row: any[];
  value: any;
}>({
  visible: false,
  x: 0,
  y: 0,
  rIdx: 0,
  cIdx: 0,
  column: '',
  row: [],
  value: null,
});

const tableContextMenu = ref<{
  visible: boolean;
  x: number;
  y: number;
  table: DbTableMeta | null;
}>({
  visible: false,
  x: 0,
  y: 0,
  table: null,
});

// Drag & Drop Query Sub-Tab Reordering
const draggedQueryTabId = ref<string | null>(null);
const dragOverQueryTabId = ref<string | null>(null);
const dragOverQueryTabSide = ref<'left' | 'right'>('left');

function onQueryTabDragStart(tabId: string, e: DragEvent) {
  if (editingTabId.value === tabId || queryTabs.value.length <= 1) {
    e.preventDefault();
    return;
  }
  draggedQueryTabId.value = tabId;
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', tabId);
  }
}

function onQueryTabDragOver(targetTabId: string, e: DragEvent) {
  if (!draggedQueryTabId.value || draggedQueryTabId.value === targetTabId) return;
  const targetEl = e.currentTarget as HTMLElement | null;
  if (targetEl) {
    const rect = targetEl.getBoundingClientRect();
    dragOverQueryTabSide.value = e.clientX < rect.left + rect.width / 2 ? 'left' : 'right';
  }
  dragOverQueryTabId.value = targetTabId;
  if (e.dataTransfer) {
    e.dataTransfer.dropEffect = 'move';
  }
}

function onQueryTabDragLeave(targetTabId: string) {
  if (dragOverQueryTabId.value === targetTabId) {
    dragOverQueryTabId.value = null;
  }
}

function onQueryTabDrop(targetTabId: string) {
  const srcId = draggedQueryTabId.value;
  const side = dragOverQueryTabSide.value;
  onQueryTabDragEnd();

  if (!srcId || srcId === targetTabId) return;

  const list = [...queryTabs.value];
  const fromIdx = list.findIndex((t) => t.id === srcId);
  const targetIdx = list.findIndex((t) => t.id === targetTabId);
  if (fromIdx === -1 || targetIdx === -1) return;

  const [moved] = list.splice(fromIdx, 1);
  if (!moved) return;

  let insertIdx = list.findIndex((t) => t.id === targetTabId);
  if (side === 'right') insertIdx += 1;
  list.splice(insertIdx, 0, moved);

  queryTabs.value = list;
}

function onQueryTabDragEnd() {
  draggedQueryTabId.value = null;
  dragOverQueryTabId.value = null;
}

// Drag & Drop Structure Columns Reordering
const draggedStructIdx = ref<number | null>(null);
const dragOverStructIdx = ref<number | null>(null);

function onStructDragStart(idx: number, e: DragEvent) {
  if (engine.value !== 'mysql' && engine.value !== 'mariadb') return;
  draggedStructIdx.value = idx;
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', String(idx));
  }
}

function onStructDragOver(idx: number) {
  if (engine.value !== 'mysql' && engine.value !== 'mariadb') return;
  dragOverStructIdx.value = idx;
}

function onStructDragEnd() {
  draggedStructIdx.value = null;
  dragOverStructIdx.value = null;
}

async function onStructDrop(targetIdx: number) {
  if (engine.value !== 'mysql' && engine.value !== 'mariadb') return;
  const srcIdx = draggedStructIdx.value;
  onStructDragEnd();

  if (srcIdx === null || srcIdx === targetIdx || !activeTable.value) return;

  const cols = [...activeTable.value.columns];
  const movedCol = cols[srcIdx];
  if (!movedCol) return;

  const targetCol = cols[targetIdx];
  if (!targetCol) return;

  // Build target position clause for MySQL (FIRST or AFTER col)
  let positionClause = '';
  if (targetIdx === 0) {
    positionClause = 'FIRST';
  } else {
    // If moving downwards, target column is targetIdx; if moving upwards, target column is targetIdx-1
    const afterColName = targetIdx > srcIdx ? cols[targetIdx]?.name : cols[targetIdx - 1]?.name;
    if (afterColName) {
      positionClause = `AFTER ${qi(afterColName)}`;
    } else {
      positionClause = 'FIRST';
    }
  }

  // Construct column full definition
  let colDef = `${qi(movedCol.name)} ${movedCol.data_type.toUpperCase()}`;
  if (!movedCol.is_nullable) colDef += ' NOT NULL';
  if (movedCol.default_value) {
    colDef += ` DEFAULT ${movedCol.default_value}`;
  }
  if (movedCol.is_primary_key) colDef += ' PRIMARY KEY';

  const reorderSql = `ALTER TABLE ${qi(activeTable.value.name)} MODIFY COLUMN ${colDef} ${positionClause};`;

  const confirmed = await dialogStore.confirm({
    title: 'Konfirmasi Perubahan Urutan Kolom',
    description: `Pindahkan kolom "${movedCol.name}" ke posisi ${positionClause}?\n\nQuery yang akan dijalankan:\n${reorderSql}`,
    confirmText: 'Pindahkan Kolom',
    isDestructive: false,
  });

  if (!confirmed) return;

  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection!,
      activeDatabase.value || undefined,
      reorderSql
    );
    dialogStore.showToast(`Urutan kolom "${movedCol.name}" berhasil diubah!`, 'success', 2500);
    await loadSchemaOverview();
    if (activeTable.value) {
      const updatedTbl = schemaOverview.value?.tables.find(t => t.name === activeTable.value?.name);
      if (updatedTbl) activeTable.value = updatedTbl;
    }
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Mengubah Urutan Kolom',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

// --- Edit Column State ---
const isEditColumnModalOpen = ref(false);
const editColumnForm = ref<{
  originalName: string;
  name: string;
  dataType: string;
  isNullable: boolean;
  defaultValue: string;
}>({
  originalName: '',
  name: '',
  dataType: 'VARCHAR(255)',
  isNullable: true,
  defaultValue: '',
});

const editEnumValues = ref<string[]>(['active', 'inactive']);

const isEditEnumType = computed(() => {
  const dt = editColumnForm.value.dataType.trim().toUpperCase();
  return dt.startsWith('ENUM') || dt.startsWith('SET');
});

function addEditEnumValue() {
  editEnumValues.value.push('');
}

function setEditDefaultEnumValue(val: string) {
  if (!val || !val.trim()) return;
  editColumnForm.value.defaultValue = val.trim();
}

function removeEditEnumValue(index: number) {
  const removedVal = editEnumValues.value[index];
  if (editEnumValues.value.length > 1) {
    editEnumValues.value.splice(index, 1);
    if (editColumnForm.value.defaultValue === removedVal) {
      editColumnForm.value.defaultValue = '';
    }
    syncEditEnumToDataType();
  }
}

function syncEditEnumToDataType() {
  const isSet = editColumnForm.value.dataType.trim().toUpperCase().startsWith('SET');
  const tag = isSet ? 'SET' : 'ENUM';
  const formatted = editEnumValues.value
    .map(v => v.trim())
    .filter(v => v.length > 0)
    .map(v => `'${v.replace(/'/g, "\\'")}'`)
    .join(', ');
  editColumnForm.value.dataType = `${tag}(${formatted || "''"})`;
}

function handleEditDataTypeSelect(val: string) {
  editColumnForm.value.dataType = val;
  const upper = val.trim().toUpperCase();
  if (upper.startsWith('ENUM') || upper.startsWith('SET')) {
    const match = val.match(/\((.*)\)/);
    if (match && match[1]) {
      const items = match[1]
        .split(',')
        .map(s => s.trim().replace(/^['"]|['"]$/g, ''))
        .filter(s => s.length > 0);
      editEnumValues.value = items.length > 0 ? items : [''];
    } else {
      editEnumValues.value = ['active', 'inactive'];
    }
  }
}

function openEditColumnModal(col: DbColumnMeta) {
  if (!activeTable.value) return;
  // Normalize uppercase representation for standard types so dropdown option matches
  const rawType = col.data_type.trim();
  const matchedOpt = engineDataTypes.value
    .flatMap(g => g.options)
    .find(opt => opt.toUpperCase() === rawType.toUpperCase());

  const initialDataType = matchedOpt || rawType.toUpperCase();

  editColumnForm.value = {
    originalName: col.name,
    name: col.name,
    dataType: initialDataType,
    isNullable: col.is_nullable,
    defaultValue: col.default_value ?? '',
  };

  const upper = rawType.toUpperCase();
  if (upper.startsWith('ENUM') || upper.startsWith('SET')) {
    const match = col.data_type.match(/\((.*)\)/);
    if (match && match[1]) {
      const items = match[1]
        .split(',')
        .map((s: string) => s.trim().replace(/^['"]|['"]$/g, ''))
        .filter((s: string) => s.length > 0);
      editEnumValues.value = items.length > 0 ? items : [''];
    } else {
      editEnumValues.value = ['active', 'inactive'];
    }
  } else {
    editEnumValues.value = ['active', 'inactive'];
  }

  isEditColumnModalOpen.value = true;
}

const editColumnSqlPreview = computed(() => {
  if (!activeTable.value || !editColumnForm.value.name.trim() || !editColumnForm.value.dataType.trim()) return '';
  const tbl = qi(activeTable.value.name);
  const origCol = qi(editColumnForm.value.originalName);
  const newCol = qi(editColumnForm.value.name.trim());
  const type = editColumnForm.value.dataType.trim();
  const nullConstraint = editColumnForm.value.isNullable ? '' : ' NOT NULL';
  let defaultConstraint = '';
  if (editColumnForm.value.defaultValue.trim()) {
    const defVal = editColumnForm.value.defaultValue.trim();
    if (defVal.toUpperCase() === 'NULL') {
      defaultConstraint = ' DEFAULT NULL';
    } else if (defVal.toUpperCase() === 'CURRENT_TIMESTAMP' || defVal.toUpperCase() === 'NOW()') {
      defaultConstraint = ` DEFAULT ${defVal}`;
    } else if (isStrictNumericLiteral(defVal)) {
      defaultConstraint = ` DEFAULT ${defVal}`;
    } else {
      defaultConstraint = ` DEFAULT ${sqlLiteral(engine.value, defVal)}`;
    }
  }

  const eng = engine.value;
  if (eng === 'postgres' || eng === 'postgresql') {
    const stmts: string[] = [];
    if (editColumnForm.value.originalName !== editColumnForm.value.name.trim()) {
      stmts.push(`ALTER TABLE ${tbl} RENAME COLUMN ${origCol} TO ${newCol};`);
    }
    stmts.push(`ALTER TABLE ${tbl} ALTER COLUMN ${newCol} TYPE ${type};`);
    stmts.push(`ALTER TABLE ${tbl} ALTER COLUMN ${newCol} ${editColumnForm.value.isNullable ? 'DROP NOT NULL' : 'SET NOT NULL'};`);
    if (defaultConstraint) {
      stmts.push(`ALTER TABLE ${tbl} ALTER COLUMN ${newCol} SET${defaultConstraint};`);
    } else {
      stmts.push(`ALTER TABLE ${tbl} ALTER COLUMN ${newCol} DROP DEFAULT;`);
    }
    return stmts.join('\n');
  }

  if (eng === 'mysql' || eng === 'mariadb') {
    if (editColumnForm.value.originalName !== editColumnForm.value.name.trim()) {
      return `ALTER TABLE ${tbl} CHANGE COLUMN ${origCol} ${newCol} ${type}${nullConstraint}${defaultConstraint};`;
    }
    return `ALTER TABLE ${tbl} MODIFY COLUMN ${newCol} ${type}${nullConstraint}${defaultConstraint};`;
  }

  return `ALTER TABLE ${tbl} RENAME COLUMN ${origCol} TO ${newCol};`;
});

async function executeEditColumn() {
  if (!editColumnSqlPreview.value || !props.tab.dbConnection) return;
  executing.value = true;
  try {
    const stmts = splitSqlStatements(editColumnSqlPreview.value);

    for (const stmt of stmts) {
      await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        stmt + ';'
      );
    }

    dialogStore.showToast(`Kolom "${editColumnForm.value.name}" berhasil diperbarui`, 'success', 3000);
    isEditColumnModalOpen.value = false;
    await loadSchemaOverview();
    if (activeTable.value) {
      const updatedTbl = schemaOverview.value?.tables.find(t => t.name === activeTable.value?.name);
      if (updatedTbl) activeTable.value = updatedTbl;
    }
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Memodifikasi Kolom',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

async function confirmDropColumn(colName: string) {
  if (!activeTable.value || !props.tab.dbConnection) return;
  const tbl = activeTable.value.name;

  if (activeTable.value.columns.length <= 1) {
    dialogStore.alert({
      title: 'Tidak Dapat Menghapus Kolom',
      description: 'Tabel harus memiliki minimal 1 kolom tersisa.',
      variant: 'error',
    });
    return;
  }

  const confirmed = await dialogStore.confirm({
    title: 'Hapus Kolom?',
    description: `Apakah Anda yakin ingin menghapus kolom "${colName}" dari tabel "${tbl}"? Tindakan ini akan menghapus seluruh data pada kolom tersebut secara permanen.`,
    confirmText: 'Hapus Kolom (DROP)',
    isDestructive: true,
  });

  if (!confirmed) return;

  const dropSql = `ALTER TABLE ${qi(tbl)} DROP COLUMN ${qi(colName)};`;

  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      dropSql
    );
    dialogStore.showToast(`Kolom "${colName}" berhasil dihapus`, 'success', 3000);
    await loadSchemaOverview();
    if (activeTable.value) {
      const updatedTbl = schemaOverview.value?.tables.find(t => t.name === activeTable.value?.name);
      if (updatedTbl) activeTable.value = updatedTbl;
    }
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menghapus Kolom',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

// --- Structure Sub-Tab & Indexes State ---
const structSubTab = ref<'columns' | 'indexes'>('columns');
const structSearchQuery = ref('');
const loadingIndexes = ref(false);
const copiedColumnName = ref<string | null>(null);
let copiedColumnTimer: ReturnType<typeof setTimeout> | null = null;

const isFilterRulesExpanded = ref(true);
const highlightedGridCol = ref<string | null>(null);
let highlightGridColTimer: ReturnType<typeof setTimeout> | null = null;

const gridJumpColumnOptions = computed(() => {
  const cols = queryResult.value?.columns ?? [];
  const metaMap = new Map((activeTable.value?.columns ?? []).map((c) => [c.name, c]));
  return cols.map((col) => ({
    value: col,
    label: col,
    meta: metaMap.get(col)?.data_type,
  }));
});

const fkTargetTableOptions = computed(() =>
  (schemaOverview.value?.tables ?? []).map((t) => ({
    value: t.name,
    label: t.name,
    meta: t.table_type,
  }))
);

const bulkEditColumnOptions = computed<DbColumnMeta[]>(() => {
  const resultCols = queryResult.value?.columns ?? [];
  const metaMap = new Map((activeTable.value?.columns ?? []).map((c) => [c.name, c]));
  return resultCols.map((name) =>
    metaMap.get(name) ?? {
      name,
      data_type: 'column',
      is_primary_key: false,
      is_nullable: true,
      default_value: null,
    }
  );
});

watch(
  () => [activeQueryTabId.value, activeTable.value?.name],
  () => {
    structSearchQuery.value = '';
  }
);

function focusFilterValueInput(ruleId: string) {
  nextTick(() => {
    const input = document.querySelector(`[data-filter-value-id="${ruleId}"]`) as HTMLInputElement | null;
    input?.focus();
    input?.select?.();
  });
}

function onFilterRuleColumnChange(rule: { id: string; operator: string; column: string }) {
  if (!rule.column) return;
  if (['IS NULL', 'IS NOT NULL'].includes(rule.operator)) return;
  focusFilterValueInput(rule.id);
}

function jumpToGridColumn(colName: string) {
  if (!colName) return;
  const scroller = gridScrollRef.value;
  if (!scroller) return;
  const th = scroller.querySelector(`th[data-grid-col="${CSS.escape(colName)}"]`) as HTMLElement | null;
  if (!th) return;
  th.scrollIntoView({ behavior: 'smooth', block: 'nearest', inline: 'center' });
  highlightedGridCol.value = colName;
  if (highlightGridColTimer) clearTimeout(highlightGridColTimer);
  highlightGridColTimer = setTimeout(() => {
    if (highlightedGridCol.value === colName) highlightedGridCol.value = null;
  }, 1600);
}

async function copyColumnName(colName: string) {
  try {
    await navigator.clipboard.writeText(colName);
    copiedColumnName.value = colName;
    if (copiedColumnTimer) clearTimeout(copiedColumnTimer);
    copiedColumnTimer = setTimeout(() => {
      if (copiedColumnName.value === colName) copiedColumnName.value = null;
    }, 1400);
  } catch {
    // Fallback ignored if clipboard is unavailable
  }
}

function quickFilterByColumn(colName: string) {
  activeViewTab.value = 'data';
  isFilterRulesExpanded.value = true;
  if (!filterState.value.rules) filterState.value.rules = [];
  let targetRule = filterState.value.rules.find((r) => !r.value?.trim() && !['IS NULL', 'IS NOT NULL'].includes(r.operator));
  if (targetRule) {
    targetRule.column = colName;
  } else {
    const newId = `rule_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`;
    filterState.value.rules.push({
      id: newId,
      conjunction: 'AND',
      column: colName,
      operator: '=',
      value: '',
    });
    targetRule = filterState.value.rules[filterState.value.rules.length - 1];
  }
  if (targetRule) {
    focusFilterValueInput(targetRule.id);
  }
}

const filteredStructColumns = computed(() => {
  const cols = activeTable.value?.columns ?? [];
  const q = structSearchQuery.value.trim().toLowerCase();
  if (!q) return cols.map((col, origIdx) => ({ col, origIdx }));
  return cols
    .map((col, origIdx) => ({ col, origIdx }))
    .filter(({ col }) => {
      if (col.name.toLowerCase().includes(q)) return true;
      if (col.data_type?.toLowerCase().includes(q)) return true;
      if (col.default_value && String(col.default_value).toLowerCase().includes(q)) return true;
      return false;
    });
});

const filteredStructIndexes = computed(() => {
  const q = structSearchQuery.value.trim().toLowerCase();
  if (!q) return tableIndexes.value;
  return tableIndexes.value.filter((idx) => {
    if (idx.name.toLowerCase().includes(q)) return true;
    if (idx.columns?.some((c) => c.toLowerCase().includes(q))) return true;
    if (idx.index_type?.toLowerCase().includes(q)) return true;
    return false;
  });
});

interface TableIndexItem {
  name: string;
  is_unique: boolean;
  columns: string[];
  index_type?: string;
}

const tableIndexes = ref<TableIndexItem[]>([]);
const isAddIndexModalOpen = ref(false);
const addIndexForm = ref<{
  name: string;
  type: 'INDEX' | 'UNIQUE' | 'FULLTEXT';
  columns: string[];
}>({
  name: '',
  type: 'INDEX',
  columns: [],
});

async function loadTableIndexes() {
  if (!activeTable.value || !props.tab.dbConnection || !isSqlEngine(engine.value)) {
    tableIndexes.value = [];
    return;
  }

  loadingIndexes.value = true;
  try {
    const eng = engine.value;
    const tblName = activeTable.value.name;

    if (eng === 'mysql' || eng === 'mariadb') {
      const res = await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        `SHOW INDEX FROM ${qi(tblName)};`
      );

      if (res && res[0]?.rows) {
        const keyMap = new Map<string, { is_unique: boolean; columns: string[]; index_type: string }>();
        const rows = res[0].rows;
        // SHOW INDEX columns: Key_name (col index 2), Non_unique (col index 1), Column_name (col index 4), Index_type (col index 10)
        // Find column indices
        const cols = res[0].columns.map(c => c.toLowerCase());
        const keyNameIdx = cols.indexOf('key_name');
        const nonUniqueIdx = cols.indexOf('non_unique');
        const colNameIdx = cols.indexOf('column_name');
        const indexTypeIdx = cols.indexOf('index_type');

        for (const r of rows) {
          const kName = String(r[keyNameIdx >= 0 ? keyNameIdx : 2] || '');
          const nonUnique = Number(r[nonUniqueIdx >= 0 ? nonUniqueIdx : 1]) === 1;
          const cName = String(r[colNameIdx >= 0 ? colNameIdx : 4] || '');
          const iType = String(r[indexTypeIdx >= 0 ? indexTypeIdx : 10] || 'BTREE');

          if (!keyMap.has(kName)) {
            keyMap.set(kName, { is_unique: !nonUnique, columns: [cName], index_type: iType });
          } else {
            keyMap.get(kName)!.columns.push(cName);
          }
        }

        tableIndexes.value = Array.from(keyMap.entries()).map(([name, val]) => ({
          name,
          is_unique: val.is_unique,
          columns: val.columns,
          index_type: val.index_type,
        }));
      }
    } else if (eng === 'postgres' || eng === 'postgresql') {
      const res = await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        `SELECT indexname, indexdef FROM pg_indexes WHERE tablename = '${tblName.replace(/'/g, "''")}';`
      );

      if (res && res[0]?.rows) {
        tableIndexes.value = res[0].rows.map(r => {
          const idxName = String(r[0]);
          const idxDef = String(r[1] || '');
          const isUnique = idxDef.toUpperCase().includes('UNIQUE');
          const colsMatch = idxDef.match(/\((.*)\)/);
          const cols = colsMatch && colsMatch[1] ? colsMatch[1].split(',').map(s => s.trim()) : [idxName];
          return {
            name: idxName,
            is_unique: isUnique,
            columns: cols,
            index_type: 'BTREE',
          };
        });
      }
    } else if (eng === 'sqlite') {
      const res = await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        `PRAGMA index_list(${qi(tblName)});`
      );

      if (res && res[0]?.rows) {
        const list: TableIndexItem[] = [];
        for (const r of res[0].rows) {
          const idxName = String(r[1]);
          const isUnique = Number(r[2]) === 1;
          list.push({
            name: idxName,
            is_unique: isUnique,
            columns: [idxName],
            index_type: 'BTREE',
          });
        }
        tableIndexes.value = list;
      }
    }
  } catch (err) {
    console.debug('Failed to load table indexes', err);
    tableIndexes.value = [];
  } finally {
    loadingIndexes.value = false;
  }
}

function openAddIndexModal() {
  if (!activeTable.value) return;
  addIndexForm.value = {
    name: `idx_${activeTable.value.name}_`,
    type: 'INDEX',
    columns: [],
  };
  isAddIndexModalOpen.value = true;
}

const addIndexSqlPreview = computed(() => {
  if (!activeTable.value || !addIndexForm.value.name.trim() || addIndexForm.value.columns.length === 0) return '';
  const tbl = qi(activeTable.value.name);
  const idx = qi(addIndexForm.value.name.trim());
  const cols = addIndexForm.value.columns.map(c => qi(c)).join(', ');
  const type = addIndexForm.value.type;

  const eng = engine.value;
  if (eng === 'mysql' || eng === 'mariadb') {
    if (type === 'UNIQUE') {
      return `ALTER TABLE ${tbl} ADD UNIQUE KEY ${idx} (${cols});`;
    }
    if (type === 'FULLTEXT') {
      return `ALTER TABLE ${tbl} ADD FULLTEXT KEY ${idx} (${cols});`;
    }
    return `ALTER TABLE ${tbl} ADD INDEX ${idx} (${cols});`;
  }

  if (type === 'UNIQUE') {
    return `CREATE UNIQUE INDEX ${idx} ON ${tbl} (${cols});`;
  }
  return `CREATE INDEX ${idx} ON ${tbl} (${cols});`;
});

async function executeAddIndex() {
  if (!addIndexSqlPreview.value || !props.tab.dbConnection) return;
  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      addIndexSqlPreview.value
    );
    dialogStore.showToast(`Indeks "${addIndexForm.value.name}" berhasil dibuat`, 'success', 3000);
    isAddIndexModalOpen.value = false;
    await loadTableIndexes();
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Membuat Indeks',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

async function confirmDropIndex(idxName: string) {
  if (!activeTable.value || !props.tab.dbConnection) return;
  const tbl = activeTable.value.name;

  const confirmed = await dialogStore.confirm({
    title: 'Hapus Indeks?',
    description: `Apakah Anda yakin ingin menghapus indeks "${idxName}" dari tabel "${tbl}"?`,
    confirmText: 'Hapus Indeks (DROP)',
    isDestructive: true,
  });

  if (!confirmed) return;

  const eng = engine.value;
  let dropSql = '';
  if (eng === 'mysql' || eng === 'mariadb') {
    dropSql = `ALTER TABLE ${qi(tbl)} DROP INDEX ${qi(idxName)};`;
  } else {
    dropSql = `DROP INDEX ${qi(idxName)};`;
  }

  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      dropSql
    );
    dialogStore.showToast(`Indeks "${idxName}" berhasil dihapus`, 'success', 3000);
    await loadTableIndexes();
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menghapus Indeks',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

// --- Create Database State ---
const isCreateDbModalOpen = ref(false);
const newDbForm = ref<{
  name: string;
  charset: string;
  collation: string;
}>({
  name: '',
  charset: 'utf8mb4',
  collation: 'utf8mb4_unicode_ci',
});

const createDbSqlPreview = computed(() => {
  if (!newDbForm.value.name.trim()) return '';
  const dbName = qi(newDbForm.value.name.trim());
  const eng = engine.value;
  if (eng === 'postgres' || eng === 'postgresql') {
    return `CREATE DATABASE ${dbName};`;
  }
  if (eng === 'mysql' || eng === 'mariadb') {
    return `CREATE DATABASE ${dbName} CHARACTER SET ${newDbForm.value.charset} COLLATE ${newDbForm.value.collation};`;
  }
  return `CREATE DATABASE ${dbName};`;
});

function openCreateDbModal() {
  newDbForm.value = {
    name: '',
    charset: 'utf8mb4',
    collation: 'utf8mb4_unicode_ci',
  };
  isCreateDbModalOpen.value = true;
}

async function executeCreateDatabase() {
  if (!createDbSqlPreview.value || !props.tab.dbConnection) return;
  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      undefined,
      createDbSqlPreview.value
    );
    dialogStore.showToast(`Database ${newDbForm.value.name} berhasil dibuat`, 'success', 3000);
    const createdName = newDbForm.value.name.trim();
    isCreateDbModalOpen.value = false;
    await switchToDatabase(createdName);
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Membuat Database',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

async function confirmDropDatabase() {
  if (!activeDatabase.value || !props.tab.dbConnection) return;
  const dbToDrop = activeDatabase.value;

  const confirmed = await dialogStore.confirm({
    title: `Hapus Database "${dbToDrop}"?`,
    description: `PERINGATAN: Database "${dbToDrop}" beserta seluruh tabel, skema, dan data di dalamnya akan DIHAPUS PERMANEN (DROP DATABASE). Tindakan ini tidak dapat dibatalkan.`,
    confirmText: `Hapus Database ${dbToDrop}`,
    isDestructive: true,
  });

  if (!confirmed) return;

  const dropSql = `DROP DATABASE ${qi(dbToDrop)};`;

  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      undefined,
      dropSql
    );
    dialogStore.showToast(`Database "${dbToDrop}" berhasil dihapus`, 'success', 3000);
    const connId = props.tab.dbConnection?.id;
    if (connId) {
      cancelPendingDbmsWorkspaceSave(connId, dbToDrop);
    }
    workspaceSaveEnabled = false;
    activeDatabase.value = '';
    loadedWorkspaceDatabase = '';
    applyPersistedWorkspace(null);
    await loadSchemaOverview();
    if (!isComponentUnmounted) {
      if (activeDatabase.value) {
        await switchToDatabase(activeDatabase.value, { skipFlushOld: true, loadSchema: false });
        reconcileRestoredTableTabs();
      } else {
        workspaceSaveEnabled = true;
      }
    }
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menghapus Database',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

// --- Add Foreign Key State ---
const isAddFkModalOpen = ref(false);
const addFkForm = ref<{
  sourceTable: string;
  sourceColumn: string;
  targetTable: string;
  targetColumn: string;
  constraintName: string;
  onDelete: 'CASCADE' | 'RESTRICT' | 'SET NULL' | 'NO ACTION';
  onUpdate: 'CASCADE' | 'RESTRICT' | 'SET NULL' | 'NO ACTION';
}>({
  sourceTable: '',
  sourceColumn: '',
  targetTable: '',
  targetColumn: '',
  constraintName: '',
  onDelete: 'RESTRICT',
  onUpdate: 'RESTRICT',
});

const targetTableColumns = computed(() => {
  if (!addFkForm.value.targetTable || !schemaOverview.value?.tables) return [];
  const target = schemaOverview.value.tables.find(t => t.name === addFkForm.value.targetTable);
  return target ? target.columns : [];
});

const addFkSqlPreview = computed(() => {
  const f = addFkForm.value;
  if (!f.sourceTable || !f.sourceColumn || !f.targetTable || !f.targetColumn) return '';
  return `ALTER TABLE ${qi(f.sourceTable)}\n  ADD CONSTRAINT ${qi(f.constraintName)}\n  FOREIGN KEY (${qi(f.sourceColumn)})\n  REFERENCES ${qi(f.targetTable)} (${qi(f.targetColumn)})\n  ON DELETE ${f.onDelete} ON UPDATE ${f.onUpdate};`;
});

function openAddFkModal(columnName: string) {
  if (!activeTable.value || engine.value === 'sqlite') return;
  const shortHash = Math.random().toString(36).substring(2, 6);
  addFkForm.value = {
    sourceTable: activeTable.value.name,
    sourceColumn: columnName,
    targetTable: '',
    targetColumn: '',
    constraintName: `fk_${activeTable.value.name}_${columnName}_${shortHash}`,
    onDelete: 'RESTRICT',
    onUpdate: 'RESTRICT',
  };
  isAddFkModalOpen.value = true;
}

function closeAddFkModal() {
  isAddFkModalOpen.value = false;
}

function onTargetTableChange() {
  addFkForm.value.targetColumn = '';
  // Try to auto-select primary key of target table
  const tcols = targetTableColumns.value;
  if (tcols && tcols.length > 0) {
    const pk = tcols.find(c => c.is_primary_key);
    if (pk) {
      addFkForm.value.targetColumn = pk.name;
    } else if (tcols.length > 0 && tcols[0]) {
      addFkForm.value.targetColumn = tcols[0].name;
    }
  }
}

async function executeAddFk() {
  if (!addFkSqlPreview.value || !props.tab.dbConnection) return;
  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      addFkSqlPreview.value
    );
    dialogStore.showToast(`Berhasil menambahkan konstrain Foreign Key pada kolom ${addFkForm.value.sourceColumn}`, 'success', 3000);
    closeAddFkModal();
    // Reload schema to update structure & ERD views
    await loadSchemaOverview();
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menambah Foreign Key',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

async function confirmDropForeignKey(fk: DbForeignKeyRelation) {
  if (!fk.constraint_name || !props.tab.dbConnection) return;
  const cName = fk.constraint_name;
  const srcTable = fk.from_table;
  const tgtTable = fk.to_table;
  const srcCol = fk.from_column;
  const tgtCol = fk.to_column;

  const confirmed = await dialogStore.confirm({
    title: 'Hapus Foreign Key?',
    description: `Apakah Anda yakin ingin menghapus relasi Foreign Key "${cName}" (${srcTable}.${srcCol} ➔ ${tgtTable}.${tgtCol})?`,
    confirmText: 'Hapus Relasi',
    isDestructive: true,
  });

  if (!confirmed) return;

  const eng = engine.value;
  let dropSql = '';
  if (eng === 'mysql' || eng === 'mariadb') {
    dropSql = `ALTER TABLE ${qi(srcTable)} DROP FOREIGN KEY ${qi(cName)};`;
  } else if (eng === 'postgres' || eng === 'postgresql') {
    dropSql = `ALTER TABLE ${qi(srcTable)} DROP CONSTRAINT ${qi(cName)};`;
  } else {
    dialogStore.alert({
      title: 'Tidak Didukung',
      description: `Engine ${eng} tidak mendukung DROP FOREIGN KEY secara langsung.`,
      variant: 'error',
    });
    return;
  }

  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      dropSql
    );
    dialogStore.showToast(`Relasi FK ${cName} berhasil dihapus`, 'success', 3000);
    await loadSchemaOverview();
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menghapus Foreign Key',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

function getEngineBadge(engine?: string): string {
  switch (engine?.toLowerCase()) {
    case 'mysql':
    case 'mariadb':
      return 'MY';
    case 'postgres':
    case 'postgresql':
      return 'PG';
    case 'sqlite':
      return 'LT';
    case 'redis':
      return 'RD';
    case 'mongodb':
      return 'MG';
    default:
      return 'DB';
  }
}

const filteredTables = computed(() => {
  const all = schemaOverview.value?.tables ?? [];
  const q = tableFilter.value.trim().toLowerCase();
  const matched = !q
    ? all
    : all.filter(
        t =>
          t.name.toLowerCase().includes(q) ||
          (t.columns?.some(c => c.name.toLowerCase().includes(q)) ?? false)
      );
  if (pinnedTables.value.length === 0) return matched;
  const pinSet = new Set(pinnedTables.value);
  const pinned: DbTableMeta[] = [];
  const unpinned: DbTableMeta[] = [];
  for (const t of matched) {
    if (pinSet.has(t.name)) pinned.push(t);
    else unpinned.push(t);
  }
  return [...pinned, ...unpinned];
});

function getTablePrimaryKeys(tbl: DbTableMeta) {
  return tbl.columns.filter(c => c.is_primary_key);
}

function buildRowPkWhereClause(
  tbl: DbTableMeta,
  columns: string[],
  row: any[]
): { ok: true; whereClause: string; summary: string } | { ok: false; reason: string } {
  const pks = getTablePrimaryKeys(tbl);
  if (pks.length === 0) {
    return { ok: false, reason: `Tabel "${tbl.name}" tidak memiliki primary key.` };
  }
  const parts: string[] = [];
  const summaryParts: string[] = [];
  for (const pk of pks) {
    const idx = columns.indexOf(pk.name);
    if (idx === -1) {
      return {
        ok: false,
        reason: `Kolom primary key "${pk.name}" tidak terlihat pada hasil query sehingga baris tidak dapat ditunjuk secara unik.`,
      };
    }
    const val = row[idx];
    if (val === null || val === undefined) {
      return {
        ok: false,
        reason: `Nilai primary key "${pk.name}" pada baris ini kosong sehingga baris tidak dapat ditunjuk secara unik.`,
      };
    }
    parts.push(`${qi(pk.name)} = ${sqlLiteral(engine.value, val)}`);
    summaryParts.push(`${pk.name} = "${val}"`);
  }
  return {
    ok: true,
    whereClause: parts.join(' AND '),
    summary: summaryParts.join(', '),
  };
}

const engine = computed(() => (props.tab.dbConnection?.engine || '').toLowerCase());

/** Quotes an identifier the way the connected engine expects it. */
function qi(name: string): string {
  return quoteIdent(engine.value, name);
}

async function loadSchemaOverview() {
  if (!props.tab.dbConnection) return;
  const reqSeq = ++schemaReqSeq;
  const requestedDb = activeDatabase.value;
  loadingSchema.value = true;
  schemaError.value = null;

  try {
    const overview = await tauriBridge.dbmsGetSchemaOverview(
      props.tab.dbConnection,
      requestedDb || undefined
    );
    if (isComponentUnmounted || reqSeq !== schemaReqSeq) return;
    schemaOverview.value = overview;
    if (overview.current_database) {
      activeDatabase.value = overview.current_database;
    } else if (!activeDatabase.value && overview.databases && overview.databases.length > 0) {
      const found = overview.databases.find(d =>
        !['information_schema', 'performance_schema', 'mysql', 'sys'].includes(d.toLowerCase())
      );
      activeDatabase.value = found || overview.databases[0] || '';
    }

    // Refresh foreign keys for structure badges if not SQLite/NoSQL
    if (engine.value !== 'redis' && engine.value !== 'mongodb') {
      try {
        const fks = await tauriBridge.dbmsGetForeignKeys(props.tab.dbConnection, activeDatabase.value || undefined);
        if (isComponentUnmounted || reqSeq !== schemaReqSeq) return;
        foreignKeysList.value = fks || [];
      } catch (fkErr) {
        console.debug('Failed to load foreign keys for schema overview', fkErr);
      }
    }
  } catch (err: any) {
    schemaError.value = String(err?.message || err);
  } finally {
    loadingSchema.value = false;
  }
}

function handleDatabaseChange(nextDb?: string) {
  const target = typeof nextDb === 'string' ? nextDb : activeDatabase.value;
  if (target === loadedWorkspaceDatabase && target === activeDatabase.value) {
    void loadSchemaOverview();
    return;
  }
  void switchToDatabase(target);
}

async function fetchTableCount(tableName: string, targetTab: SubQueryTab | undefined = activeQueryTab.value) {
  if (!props.tab.dbConnection) return;
  const tabId = targetTab?.id || '__global__';
  const reqId = (countReqSeqByTab[tabId] = (countReqSeqByTab[tabId] ?? 0) + 1);
  if (isSqlEngine(engine.value)) {
    try {
      const res = await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        `SELECT COUNT(*) AS total FROM ${qi(tableName)};`
      );
      if (countReqSeqByTab[tabId] !== reqId) return;
      if (targetTab && !queryTabs.value.some(t => t.id === targetTab.id)) return;
      if (res && res[0]?.rows?.[0]?.[0] !== undefined) {
        const val = Number(res[0].rows[0][0]);
        if (targetTab) {
          targetTab.totalTableRows = val;
        } else {
          totalTableRows.value = val;
        }
      }
    } catch {
      if (countReqSeqByTab[tabId] !== reqId) return;
      if (targetTab) {
        if (queryTabs.value.some(t => t.id === targetTab.id)) {
          targetTab.totalTableRows = null;
        }
      } else {
        totalTableRows.value = null;
      }
    }
  } else if (targetTab) {
    targetTab.totalTableRows = null;
  } else {
    totalTableRows.value = null;
  }
}

function handleSelectTable(tbl: DbTableMeta) {
  if (tbl.schema && !activeDatabase.value) {
    activeDatabase.value = tbl.schema;
  }

  const generatedSql = engine.value === 'redis'
    ? `GET ${tbl.name}`
    : buildSelectTableQuery({
        engine: engine.value,
        table: tbl.name,
        limit: 100,
        offset: 0,
      });

  // Cek apakah tab untuk tabel ini sudah terbuka
  const existingTab = queryTabs.value.find(t => !t.isErd && (t.tableName === tbl.name || t.title === tbl.name));
  let targetTab: SubQueryTab;
  if (existingTab) {
    restoredPendingLoadTabIds.delete(existingTab.id);
    if (activeQueryTabId.value !== existingTab.id) {
      saveTabScrollState(activeQueryTabId.value);
      if (showSuggestions.value) showSuggestions.value = false;
      activeQueryTabId.value = existingTab.id;
    }
    pageInput.value = String(existingTab.currentPage ?? 1);
    existingTab.activeTable = tbl;
    if (!existingTab.tableName) existingTab.tableName = tbl.name;
    targetTab = existingTab;
    if (existingTab.queryResults.length === 0) {
      if (!existingTab.text.trim()) existingTab.text = generatedSql;
      executeQuery(generatedSql);
    }
  } else {
    // Jika tab tunggal saat ini masih berupa tab default kosong "SQL 1", gunakan & beri nama tabel (dan hide query editor)
    const firstTab = queryTabs.value[0];
    if (queryTabs.value.length === 1 && !firstTab?.isErd && firstTab?.title === 'SQL 1' && !firstTab.text.trim() && firstTab.queryResults.length === 0) {
      firstTab.title = tbl.name;
      firstTab.tableName = tbl.name;
      firstTab.text = generatedSql;
      firstTab.activeTable = tbl;
      firstTab.sortState = { colIdx: null, colName: null, direction: 'asc' };
      firstTab.showQueryEditor = false; // Sembunyikan query jika dibuka dari tabel
      activeQueryTabId.value = firstTab.id;
      targetTab = firstTab;
      executeQuery(generatedSql);
    } else {
      // Buka tab query baru otomatis dengan nama tabel & sembunyikan query editor
      targetTab = addNewQueryTab(tbl.name, generatedSql, tbl.name, tbl, false);
      executeQuery(generatedSql);
    }
  }

  fetchTableCount(tbl.name, targetTab);
  activeViewTab.value = 'data';
}

async function refreshData() {
  if (isActiveTabExecuting.value) return;

  if (activeViewTab.value === 'structure') {
    if (activeTable.value) {
      await loadTableIndexes();
    }
    await loadSchemaOverview();
    dialogStore.showToast('Struktur tabel dimuat ulang', 'info', 1500);
    return;
  }

  if (isActiveErdTab.value || activeViewTab.value === 'erd') {
    await loadSchemaOverview();
    dialogStore.showToast(isActiveErdTab.value ? 'Diagram ERD dimuat ulang' : 'Relasi ERD tabel dimuat ulang', 'info', 1500);
    return;
  }

  // Jika sedang membuka data tabel langsung (query editor tersembunyi)
  if (activeTable.value && !showQueryEditor.value && isSqlEngine(engine.value)) {
    fetchTableCount(activeTable.value.name);
    handlePageChange(currentPage.value);
    dialogStore.showToast('Data tabel dimuat ulang', 'info', 1500);
    return;
  }

  // Jika ada teks query aktif
  if (currentQueryText.value.trim()) {
    if (activeTable.value && isSqlEngine(engine.value)) {
      fetchTableCount(activeTable.value.name);
    }
    await executeQuery(currentQueryText.value);
    dialogStore.showToast('Data query dimuat ulang', 'info', 1500);
    return;
  }

  // Fallback
  if (activeTable.value && isSqlEngine(engine.value)) {
    fetchTableCount(activeTable.value.name);
    handlePageChange(1);
    dialogStore.showToast('Data tabel dimuat ulang', 'info', 1500);
  } else {
    await loadSchemaOverview();
    dialogStore.showToast('Skema database dimuat ulang', 'info', 1500);
  }
}

const totalPages = computed<number | null>(() => {
  if (typeof totalTableRows.value !== 'number' || totalTableRows.value < 0 || pageSize.value <= 0) {
    return null;
  }
  return Math.max(1, Math.ceil(totalTableRows.value / pageSize.value));
});

const pageInput = ref<string>(String(currentPage.value));

watch(currentPage, (val) => {
  pageInput.value = String(val);
});

function jumpToPage() {
  const raw = String(pageInput.value ?? '').trim();
  const parsed = Number.parseInt(raw, 10);
  if (!Number.isFinite(parsed) || parsed < 1) {
    pageInput.value = String(currentPage.value);
    return;
  }
  const target = totalPages.value !== null ? Math.min(parsed, totalPages.value) : parsed;
  pageInput.value = String(target);
  if (target !== currentPage.value) {
    handlePageChange(target);
  }
}

function handlePageChange(page: number) {
  if (!activeTable.value) return;
  const minClamped = Math.max(1, Math.floor(page));
  const target = totalPages.value !== null ? Math.min(minClamped, totalPages.value) : minClamped;
  currentPage.value = target;
  pageInput.value = String(target);
  editingCell.value = null;
  selectedRowIndices.value = [];
  if (activeQueryTab.value) {
    pendingUndoStack.value = pendingUndoStack.value.filter(e => e.tabId !== activeQueryTab.value?.id);
  }
  const offset = (target - 1) * pageSize.value;
  const whereClause = filterState.value.active ? buildWhereClause() : '';
  const { colName, colIdx, direction } = sortState.value;
  const targetCol = colName || (colIdx !== null && queryResult.value?.columns?.[colIdx] ? queryResult.value.columns[colIdx] : null);

  const sql = buildSelectTableQuery({
    engine: engine.value,
    table: activeTable.value.name,
    whereClause,
    orderByColumn: targetCol,
    orderDirection: direction,
    limit: pageSize.value,
    offset,
  });

  currentQueryText.value = sql;
  executeQuery(sql);
}

function addFilterRule() {
  if (!filterState.value.rules) filterState.value.rules = [];
  const defaultCol = activeTable.value?.columns[0]?.name || '';
  filterState.value.rules.push({
    id: `rule_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`,
    conjunction: 'AND',
    column: defaultCol,
    operator: '=',
    value: '',
  });
}

function removeFilterRule(ruleId: string) {
  filterState.value.rules = filterState.value.rules.filter(r => r.id !== ruleId);
  if (filterState.value.rules.length === 0) {
    addFilterRule();
    resetMultiFilter();
  }
}

function buildWhereClause(): string {
  const { rules } = filterState.value;
  const validRules = rules.filter(
    r => r.column && (['IS NULL', 'IS NOT NULL'].includes(r.operator) || r.value.trim() !== '')
  );
  if (validRules.length === 0) return '';

  let clause = '';
  validRules.forEach((r, idx) => {
    const col = qi(r.column);
    const val = r.value.trim();
    let expr = '';
    if (r.operator === 'IS NULL' || r.operator === 'IS NOT NULL') {
      expr = `${col} ${r.operator}`;
    } else if (r.operator === 'LIKE') {
      expr = `${col} LIKE ${sqlLiteral(engine.value, `%${val}%`)}`;
    } else if (r.operator === 'STARTS WITH') {
      expr = `${col} LIKE ${sqlLiteral(engine.value, `${val}%`)}`;
    } else if (r.operator === 'ENDS WITH') {
      expr = `${col} LIKE ${sqlLiteral(engine.value, `%${val}`)}`;
    } else if (
      isStrictNumericLiteral(val) &&
      /(INT|NUMERIC|DECIMAL|FLOAT|DOUBLE|REAL|SERIAL)/i.test(
        activeTable.value?.columns.find(c => c.name === r.column)?.data_type || ''
      )
    ) {
      expr = `${col} ${r.operator} ${val.trim()}`;
    } else {
      expr = `${col} ${r.operator} ${sqlLiteral(engine.value, val)}`;
    }

    if (idx === 0) {
      clause = expr;
    } else {
      const conj = r.conjunction || 'AND';
      clause += ` ${conj} ${expr}`;
    }
  });

  return clause;
}

function applyMultiFilter() {
  if (!activeTable.value) return;
  const whereClause = buildWhereClause();
  if (!whereClause) {
    resetMultiFilter();
    return;
  }
  filterState.value.active = true;
  handlePageChange(1);
}

function resetMultiFilter() {
  filterState.value.active = false;
  if (filterState.value.rules) {
    filterState.value.rules.forEach(r => {
      r.value = '';
    });
  }
  handlePageChange(1);
}

function extractStatementAtCursor(sql: string, cursor: number): string {
  if (!sql.trim()) return '';
  const statements: { start: number; end: number; text: string }[] = [];
  let start = 0;
  let inSingle = false;
  let inDouble = false;
  let inBacktick = false;
  let inLineComment = false;
  let inBlockComment = false;

  for (let i = 0; i < sql.length; i++) {
    const ch = sql[i];
    const next = sql[i + 1];

    if (inLineComment) {
      if (ch === '\n') inLineComment = false;
      continue;
    }
    if (inBlockComment) {
      if (ch === '*' && next === '/') {
        inBlockComment = false;
        i++;
      }
      continue;
    }
    if (inSingle) {
      if (ch === '\\') { i++; continue; }
      if (ch === "'" && next === "'") { i++; continue; }
      if (ch === "'") inSingle = false;
      continue;
    }
    if (inDouble) {
      if (ch === '\\') { i++; continue; }
      if (ch === '"' && next === '"') { i++; continue; }
      if (ch === '"') inDouble = false;
      continue;
    }
    if (inBacktick) {
      if (ch === '`') inBacktick = false;
      continue;
    }

    if (ch === '-' && next === '-') {
      inLineComment = true;
      i++;
      continue;
    }
    if (ch === '/' && next === '*') {
      inBlockComment = true;
      i++;
      continue;
    }
    if (ch === "'") { inSingle = true; continue; }
    if (ch === '"') { inDouble = true; continue; }
    if (ch === '`') { inBacktick = true; continue; }

    if (ch === ';') {
      const text = sql.slice(start, i + 1).trim();
      if (text) statements.push({ start, end: i + 1, text });
      start = i + 1;
    }
  }

  if (start < sql.length) {
    const text = sql.slice(start).trim();
    if (text) statements.push({ start, end: sql.length, text });
  }

  if (statements.length === 0) return '';
  const hit = statements.find((s) => cursor >= s.start && cursor <= s.end);
  if (hit) return hit.text;
  const prev = [...statements].reverse().find((s) => s.end <= cursor);
  return prev ? prev.text : statements[0]!.text;
}

function executeStatementAtCursor() {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) {
    executeQuery();
    return;
  }
  if (textarea.selectionStart !== textarea.selectionEnd) {
    executeQuery();
    return;
  }
  const stmt = extractStatementAtCursor(textarea.value, textarea.selectionStart);
  if (stmt) {
    executeQuery(stmt);
  }
}

let isConfirmingWriteQuery = false;

async function executeQuery(
  customQuery?: string,
  overrideTab?: SubQueryTab | null,
  options?: { skipWriteConfirm?: boolean }
): Promise<boolean> {
  if (!props.tab.dbConnection) return false;

  let q = customQuery;
  if (!q) {
    const textarea = sqlEditorTextareaRef.value;
    if (textarea && textarea.selectionStart !== textarea.selectionEnd) {
      const selected = textarea.value.slice(textarea.selectionStart, textarea.selectionEnd).trim();
      if (selected) {
        q = selected;
      }
    }
  }

  if (!q) {
    q = currentQueryText.value;
  }

  if (!q.trim()) return false;

  const targetTab = overrideTab !== undefined ? overrideTab : activeQueryTab.value;
  const targetTabId = targetTab?.id;

  if (!options?.skipWriteConfirm && isSqlEngine(engine.value)) {
    const writeCheck = detectWriteDmlStatements(q);
    if (writeCheck) {
      if (isConfirmingWriteQuery || dialogStore.isOpen) return false;
      isConfirmingWriteQuery = true;
      try {
        const opLabel = writeCheck.operations.join(' / ');
        const preview = q.trim().replace(/\s+/g, ' ');
        const shortPreview = preview.length > 220 ? `${preview.slice(0, 220)}...` : preview;
        const whereWarning = writeCheck.missingWhere
          ? '\n\nPERINGATAN: Tidak ditemukan klausa WHERE — semua baris pada tabel dapat terpengaruh!'
          : '';
        const confirmed = await dialogStore.confirm({
          title: `Konfirmasi Eksekusi ${opLabel}`,
          description: `Query ini mengandung operasi ${opLabel} yang akan mengubah/menghapus data di database.${whereWarning}\n\n${shortPreview}`,
          confirmText: 'Jalankan Query',
          cancelText: 'Batal',
          isDestructive: true,
        });
        if (!confirmed) return false;
      } finally {
        isConfirmingWriteQuery = false;
      }
      if (targetTabId && !queryTabs.value.some(t => t.id === targetTabId)) return false;
    }
  }

  const reqKey = targetTabId || '__global__';
  const reqId = (queryReqSeqByTab[reqKey] = (queryReqSeqByTab[reqKey] ?? 0) + 1);
  const queryId = `dbq_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
  if (targetTabId) {
    activeQueryIdsByTab.value = { ...activeQueryIdsByTab.value, [targetTabId]: queryId };
  }
  markTabExecuting(targetTabId, 1);
  if (targetTab) {
    targetTab.errorMessage = null;
  } else {
    errorMessage.value = null;
  }

  try {
    const resList = await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      q,
      queryId
    );
    // Ignore stale response if a newer query ran on this tab or tab was closed
    if (queryReqSeqByTab[reqKey] !== reqId) return false;
    if (targetTabId && !queryTabs.value.some(t => t.id === targetTabId)) return false;

    // Keep reactive so inline edits, modal edits, and rollbacks immediately update displayRowEntries
    const rawResList = resList;
    if (targetTab) {
      targetTab.queryResults = rawResList;
      targetTab.activeResultIndex = Math.max(0, rawResList.length - 1);
      if (rawResList.length > 0) {
        const totalTime = rawResList.reduce((acc, r) => acc + (r.execution_time_ms || 0), 0);
        targetTab.lastExecutionTime = totalTime;
      }
    } else {
      queryResults.value = rawResList;
      activeResultIndex.value = Math.max(0, rawResList.length - 1);
      if (rawResList.length > 0) {
        const totalTime = rawResList.reduce((acc, r) => acc + (r.execution_time_ms || 0), 0);
        lastExecutionTime.value = totalTime;
      }
    }

    const trimmedQuery = q.trim();
    if (trimmedQuery) {
      const existingIdx = queryHistory.value.indexOf(trimmedQuery);
      if (existingIdx !== -1) {
        queryHistory.value.splice(existingIdx, 1);
      }
      queryHistory.value.unshift(trimmedQuery);
      if (queryHistory.value.length > 100) queryHistory.value.pop();
    }
    return true;
  } catch (err: any) {
    if (queryReqSeqByTab[reqKey] !== reqId) return false;
    if (targetTabId && !queryTabs.value.some(t => t.id === targetTabId)) return false;

    const msg = String(err?.message || err);
    if (targetTab) {
      targetTab.errorMessage = msg;
    } else {
      errorMessage.value = msg;
    }
    return false;
  } finally {
    if (!cancelledQueryIds.delete(queryId)) {
      if (targetTabId && activeQueryIdsByTab.value[targetTabId] === queryId) {
        const copy = { ...activeQueryIdsByTab.value };
        delete copy[targetTabId];
        activeQueryIdsByTab.value = copy;
      }
      if (targetTabId && cancellingTabId.value === targetTabId) {
        cancellingTabId.value = null;
      }
      if (!targetTabId || queryTabs.value.some(t => t.id === targetTabId)) {
        markTabExecuting(targetTabId, -1);
      }
    }
  }
}

async function handleExplainQuery() {
  if (!props.tab.dbConnection || !currentQueryText.value.trim()) return;
  const targetTab = activeQueryTab.value;
  const targetTabId = targetTab?.id;
  const queryText = currentQueryText.value;
  const reqId = ++explainReqSeq;
  markTabExecuting(targetTabId, 1);
  if (targetTab) {
    targetTab.errorMessage = null;
  } else {
    errorMessage.value = null;
  }

  try {
    const res = await tauriBridge.dbmsExplainQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      queryText
    );
    // Only pop the EXPLAIN modal if this is still the latest request and the originating tab is still active
    if (reqId !== explainReqSeq) return;
    if (targetTabId && (!queryTabs.value.some(t => t.id === targetTabId) || activeQueryTabId.value !== targetTabId)) {
      return;
    }
    explainResult.value = res;
    explainTabId.value = targetTabId ?? null;
  } catch (err: any) {
    if (reqId !== explainReqSeq) return;
    if (targetTabId && !queryTabs.value.some(t => t.id === targetTabId)) return;
    const msg = `EXPLAIN gagal: ${String(err?.message || err)}`;
    if (targetTab) {
      targetTab.errorMessage = msg;
    } else {
      errorMessage.value = msg;
    }
  } finally {
    if (!targetTabId || queryTabs.value.some(t => t.id === targetTabId)) {
      markTabExecuting(targetTabId, -1);
    }
  }
}

async function openHealthMonitor() {
  if (!props.tab.dbConnection) return;
  isHealthModalOpen.value = true;
  loadingHealth.value = true;

  try {
    const metrics = await tauriBridge.dbmsGetServerMetrics(props.tab.dbConnection);
    serverMetrics.value = metrics;
  } catch (err: any) {
    serverMetrics.value = null;
    dialogStore.showToast(`Gagal memuat metrik server: ${err?.message || err}`, 'error', 3500);
  } finally {
    loadingHealth.value = false;
  }
}

const isSavingQuery = ref(false);

async function saveCurrentQuery() {
  const targetTab = activeQueryTab.value;
  if (!targetTab) return;
  const sql = targetTab.text.trim();
  if (!sql) {
    dialogStore.showToast('Query masih kosong, tidak ada yang bisa disimpan.', 'warning', 2500);
    return;
  }
  if (isSavingQuery.value || dialogStore.isOpen) return;

  const existing = targetTab.savedSnippetId
    ? dbmsStore.savedQueries.find(s => s.id === targetTab.savedSnippetId)
    : undefined;

  if (existing) {
    isSavingQuery.value = true;
    try {
      await dbmsStore.saveSavedQuery({
        ...existing,
        query: sql,
        engine: props.tab.dbConnection?.engine ?? existing.engine,
        db_name: existing.db_name ?? (activeDatabase.value || props.tab.dbConnection?.database),
      });
      dialogStore.showToast(`Snippet "${existing.title}" diperbarui.`, 'success', 2500);
    } catch (err: any) {
      dialogStore.showToast(`Gagal menyimpan query: ${err?.message || err}`, 'error', 3500);
    } finally {
      isSavingQuery.value = false;
    }
    return;
  }

  const inputTitle = await dialogStore.prompt({
    title: 'Simpan Query ke Snippets',
    description: 'Masukkan judul untuk menyimpan query ini ke Snippets.',
    placeholder: 'Misal: Laporan Penjualan',
    defaultValue: targetTab.title || '',
    confirmText: 'Simpan',
    cancelText: 'Batal',
  });
  const title = inputTitle?.trim();
  if (!title) return;

  isSavingQuery.value = true;
  try {
    const newId = `snip_${Date.now()}`;
    await dbmsStore.saveSavedQuery({
      id: newId,
      title,
      query: sql,
      engine: props.tab.dbConnection?.engine,
      db_connection_id: props.tab.dbConnection?.id,
      db_name: activeDatabase.value || props.tab.dbConnection?.database,
      createdAt: Date.now(),
    });
    targetTab.savedSnippetId = newId;
    if (/^SQL \d+$/.test(targetTab.title)) {
      targetTab.title = title;
    }
    dialogStore.showToast(`Query disimpan ke Snippets sebagai "${title}".`, 'success', 2500);
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyimpan query: ${err?.message || err}`, 'error', 3500);
  } finally {
    isSavingQuery.value = false;
  }
}

async function handleSaveSnippet() {
  const title = newSnippetTitle.value.trim();
  const sql = currentQueryText.value.trim();
  if (!title || !sql) return;
  const targetTab = activeQueryTab.value;
  const newId = `snip_${Date.now()}`;
  try {
    await dbmsStore.saveSavedQuery({
      id: newId,
      title,
      query: sql,
      engine: props.tab.dbConnection?.engine,
      db_connection_id: props.tab.dbConnection?.id,
      db_name: activeDatabase.value || props.tab.dbConnection?.database,
      createdAt: Date.now(),
    });
    if (targetTab) {
      targetTab.savedSnippetId = newId;
    }
    newSnippetTitle.value = '';
    dialogStore.showToast(`Query disimpan ke Snippets sebagai "${title}".`, 'success', 2500);
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyimpan snippet: ${err?.message || err}`, 'error', 3500);
  }
}

function useSnippet(snippet: { id: string; query: string }) {
  if (activeQueryTab.value) {
    activeQueryTab.value.savedSnippetId = snippet.id;
  }
  currentQueryText.value = snippet.query;
  isSnippetsDrawerOpen.value = false;
}

async function confirmDeleteSnippet(snippet: { id: string; title: string }) {
  const confirmed = await dialogStore.confirm({
    title: `Hapus Snippet "${snippet.title}"?`,
    description: 'Snippet SQL ini akan dihapus secara permanen dari proteksi data Anda.',
    confirmText: 'Hapus Snippet',
    isDestructive: true,
  });
  if (confirmed) {
    await dbmsStore.removeSavedQuery(snippet.id);
  }
}

function formatQuickSql() {
  if (!currentQueryText.value.trim()) return;
  currentQueryText.value = formatSql(currentQueryText.value);
}

function loadHistoryQuery(q: string) {
  currentQueryText.value = q;
  showHistory.value = false;
  executeQuery();
}

// IntelliSense Autocomplete & Line Numbers State
const showSuggestions = ref(false);
const suggestionAllowEmpty = ref(false);
const suggestionTextBeforeCursor = ref('');
const activeSuggestionIndex = ref(0);
const suggestionPos = ref({ top: 38, left: 56 });
const activeEditorLine = ref(1);
const sqlEditorTextareaRef = ref<HTMLTextAreaElement | null>(null);
const sqlEditorHighlightRef = ref<HTMLPreElement | null>(null);
const sqlEditorGutterRef = ref<HTMLElement | null>(null);
const suggestionsBoxRef = ref<HTMLElement | null>(null);

const highlightedQueryHtml = computed(() => {
  return highlightSql(currentQueryText.value);
});

const editorLineCount = computed(() => {
  const text = currentQueryText.value;
  if (!text) return 1;
  let count = 1;
  for (let i = 0; i < text.length; i++) {
    if (text.charCodeAt(i) === 10) count++;
  }
  return count;
});

const editorGutterWidthPx = computed(() => {
  const digits = String(editorLineCount.value).length;
  return Math.max(42, digits * 8 + 20);
});

const editorLineNumbersText = computed(() => {
  const total = editorLineCount.value;
  const lines = new Array<string>(total);
  for (let i = 0; i < total; i++) {
    lines[i] = String(i + 1);
  }
  return lines.join('\n');
});

function updateActiveEditorLine() {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) {
    activeEditorLine.value = 1;
    return;
  }
  const pos = textarea.selectionStart ?? 0;
  const val = textarea.value;
  let line = 1;
  for (let i = 0; i < pos && i < val.length; i++) {
    if (val.charCodeAt(i) === 10) line++;
  }
  activeEditorLine.value = line;
}

function syncEditorScroll() {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) return;
  if (sqlEditorHighlightRef.value) {
    sqlEditorHighlightRef.value.scrollTop = textarea.scrollTop;
    sqlEditorHighlightRef.value.scrollLeft = textarea.scrollLeft;
  }
  if (sqlEditorGutterRef.value) {
    sqlEditorGutterRef.value.scrollTop = textarea.scrollTop;
  }
  if (!isRestoringScroll && activeQueryTabId.value) {
    const state = ensureTabScrollState(activeQueryTabId.value);
    state.editor.top = textarea.scrollTop;
    state.editor.left = textarea.scrollLeft;
  }
}

watch(sqlEditorTextareaRef, (el) => {
  if (!el) return;
  const tabId = activeQueryTabId.value;
  nextTick(() => {
    if (activeQueryTabId.value === tabId) {
      applyEditorScrollEl(sqlEditorTextareaRef.value);
      updateActiveEditorLine();
    }
  });
});

watch(currentQueryText, () => {
  nextTick(() => {
    syncEditorScroll();
    updateActiveEditorLine();
  });
});

function updateCursorPosition() {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) return;

  const cursorIndex = textarea.selectionStart;
  const textBeforeCursor = textarea.value.slice(0, cursorIndex);
  const lines = textBeforeCursor.split('\n');
  const currentLineIndex = lines.length - 1;
  const currentLineText = lines[currentLineIndex] ?? '';

  // Match font-mono text-xs with leading-[20px] and p-3 (12px) plus outer p-2 (8px) + gutter width
  const charWidth = 7.25;
  const lineHeight = 20;
  const outerPad = 8;
  const editorPadLeft = 12;
  const editorPadTop = 12;

  const tokenLen = currentLineText.match(/([a-zA-Z0-9_]+)$/)?.[1]?.length ?? 0;
  const colIndex = Math.max(0, currentLineText.length - tokenLen);
  const gutterW = editorGutterWidthPx.value;
  const popupWidth = 320; // matches w-80
  const maxLeft = Math.max(outerPad + gutterW + 4, outerPad + gutterW + textarea.clientWidth - popupWidth);
  const rawLeft = outerPad + gutterW + editorPadLeft + colIndex * charWidth - textarea.scrollLeft;
  const left = Math.min(maxLeft, Math.max(outerPad + gutterW + 4, rawLeft));
  const top = outerPad + editorPadTop + (currentLineIndex + 1) * lineHeight - textarea.scrollTop + 4;

  suggestionPos.value = {
    top: Math.max(outerPad + 24, top),
    left,
  };
}

function scrollActiveSuggestionIntoView() {
  nextTick(() => {
    const box = suggestionsBoxRef.value;
    if (!box) return;
    const item = box.querySelector<HTMLElement>(`[data-suggestion-idx="${activeSuggestionIndex.value}"]`);
    item?.scrollIntoView({ block: 'nearest' });
  });
}

const allKnownTableNames = computed<string[]>(() => {
  return (schemaOverview.value?.tables || []).map(t => t.name);
});

const allKnownColumns = computed<string[]>(() => {
  const set = new Set<string>();
  schemaOverview.value?.tables.forEach(t => {
    t.columns.forEach(c => set.add(c.name));
  });
  return Array.from(set);
});

const filteredSuggestions = computed<SqlSuggestionItem[]>(() => {
  if (!showSuggestions.value) return [];
  return getSqlSuggestions({
    textBeforeCursor: suggestionTextBeforeCursor.value,
    engine: engine.value,
    tables: allKnownTableNames.value,
    columns: allKnownColumns.value,
    allowEmpty: suggestionAllowEmpty.value,
    limit: 15,
  });
});

function refreshSuggestions(allowEmpty = false) {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) return;
  const cursor = textarea.selectionStart;
  const textBeforeCursor = textarea.value.slice(0, cursor);
  suggestionTextBeforeCursor.value = textBeforeCursor;
  suggestionAllowEmpty.value = allowEmpty;
  const hasToken = /([a-zA-Z0-9_]+)$/.test(textBeforeCursor);
  if (hasToken || allowEmpty) {
    activeSuggestionIndex.value = 0;
    updateCursorPosition();
    showSuggestions.value = true;
  } else {
    showSuggestions.value = false;
  }
}

function handleEditorInput() {
  syncEditorScroll();
  updateActiveEditorLine();
  refreshSuggestions(false);
}

function handleEditorBlur() {
  setTimeout(() => {
    showSuggestions.value = false;
  }, 200);
}

function insertSuggestion(sug: SqlSuggestionItem) {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) return;
  const cursor = textarea.selectionStart;
  const textAfterCursor = textarea.value.slice(cursor);
  const start = Math.max(0, Math.min(cursor, sug.replaceStart));
  const replacement = sug.value;
  const cursorOffset = replacement.endsWith('()') ? replacement.length - 1 : replacement.length;
  currentQueryText.value = textarea.value.slice(0, start) + replacement + textAfterCursor;
  nextTick(() => {
    textarea.selectionStart = textarea.selectionEnd = start + cursorOffset;
    textarea.focus();
    updateActiveEditorLine();
    syncEditorScroll();
  });
  showSuggestions.value = false;
}

function toggleLineComment() {
  const textarea = sqlEditorTextareaRef.value;
  if (!textarea) return;

  const text = textarea.value;
  const start = textarea.selectionStart;
  const end = textarea.selectionEnd;

  const lineStart = text.lastIndexOf('\n', start - 1) + 1;
  let lineEnd = text.indexOf('\n', end);
  if (lineEnd === -1) lineEnd = text.length;

  const selectedBlock = text.slice(lineStart, lineEnd);
  const lines = selectedBlock.split('\n');

  const nonEmpties = lines.filter(l => l.trim().length > 0);
  const allCommented = nonEmpties.length > 0 && nonEmpties.every(l => l.trimStart().startsWith('--'));

  const newLines = lines.map(line => {
    if (allCommented) {
      const match = line.match(/^(\s*)--\s?(.*)$/);
      return (match && match[1] !== undefined && match[2] !== undefined) ? match[1] + match[2] : line;
    } else {
      if (line.trim().length === 0) return line;
      const match = line.match(/^(\s*)(.*)$/);
      return match ? `${match[1]}-- ${match[2]}` : `-- ${line}`;
    }
  });

  const replaced = newLines.join('\n');
  const lengthDiff = replaced.length - selectedBlock.length;
  currentQueryText.value = text.slice(0, lineStart) + replaced + text.slice(lineEnd);

  nextTick(() => {
    if (start === end) {
      const newPos = Math.max(lineStart, Math.min(lineStart + replaced.length, start + lengthDiff));
      textarea.selectionStart = textarea.selectionEnd = newPos;
    } else {
      textarea.selectionStart = start;
      textarea.selectionEnd = Math.max(start, end + lengthDiff);
    }
    syncEditorScroll();
  });
}

function handleEditorKeyDown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 's' || e.key === 'S')) {
    e.preventDefault();
    e.stopPropagation();
    void saveCurrentQuery();
    return;
  }

  if ((e.ctrlKey || e.metaKey) && (e.key === '/' || e.code === 'Slash')) {
    e.preventDefault();
    e.stopPropagation();
    toggleLineComment();
    return;
  }

  if ((e.ctrlKey || e.metaKey) && e.code === 'Space') {
    e.preventDefault();
    e.stopPropagation();
    refreshSuggestions(true);
    return;
  }

  if (showSuggestions.value && filteredSuggestions.value.length > 0) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      activeSuggestionIndex.value = (activeSuggestionIndex.value + 1) % filteredSuggestions.value.length;
      scrollActiveSuggestionIntoView();
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      activeSuggestionIndex.value = (activeSuggestionIndex.value - 1 + filteredSuggestions.value.length) % filteredSuggestions.value.length;
      scrollActiveSuggestionIntoView();
      return;
    }
    if (e.key === 'Tab' || (e.key === 'Enter' && !e.ctrlKey && !e.metaKey)) {
      e.preventDefault();
      const suggestion = filteredSuggestions.value[activeSuggestionIndex.value];
      if (suggestion) insertSuggestion(suggestion);
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      showSuggestions.value = false;
      return;
    }
  }

  if ((e.ctrlKey || e.metaKey) && (e.key === 'r' || e.key === 'R')) {
    e.preventDefault();
    e.stopPropagation();
    refreshData();
    return;
  }

  if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === 'Enter') {
    e.preventDefault();
    executeStatementAtCursor();
    return;
  }

  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
    e.preventDefault();
    executeQuery();
  }
}

function getCellTooltip(rIdx: number, cIdx: number, val: any): string {
  const key = `${rIdx}_${cIdx}`;
  const err = pendingEditErrors.value[key];
  if (err) return `Error validasi: ${err}`;
  if (isCellPending(rIdx, cIdx)) {
    const oldVal = pendingEdits.value[key]?.oldVal;
    const oldLabel = oldVal === null ? 'NULL' : (oldVal === '' ? '(kosong)' : String(oldVal));
    return `Perubahan belum disimpan (Sebelumnya: ${oldLabel})`;
  }
  if (val === null) return 'NULL';
  if (val === '') return '(string kosong)';
  return typeof val === 'object' ? JSON.stringify(val) : String(val);
}

function getOriginalRowSnapshot(rIdx: number, currentRow: any[]): any[] {
  const existingRowEdit = Object.values(pendingEdits.value).find(e => e.rIdx === rIdx);
  return existingRowEdit ? [...existingRowEdit.rowSnapshot] : [...currentRow];
}

function pushUndoEntry(key: string, rIdx: number, cIdx: number, prevEdit: PendingCellEdit | null, prevValue: any) {
  const tid = activeQueryTab.value?.id;
  if (!tid) return;
  pendingUndoStack.value.push({
    tabId: tid,
    key,
    rIdx,
    cIdx,
    prevEdit: prevEdit ? { ...prevEdit, rowSnapshot: [...prevEdit.rowSnapshot] } : null,
    prevValue,
  });
  if (pendingUndoStack.value.length > 200) {
    pendingUndoStack.value.shift();
  }
}

function applyPendingCellValue(rIdx: number, cIdx: number, nextVal: any, recordUndo = true): boolean {
  if (!activeTable.value || !queryResult.value) return false;
  const colName = queryResult.value.columns[cIdx];
  const row = queryResult.value.rows[rIdx];
  if (colName === undefined || !row) return false;

  const curVal = row[cIdx];
  if (cellValuesEqual(nextVal, curVal)) return false;

  const key = `${rIdx}_${cIdx}`;
  const existingPending = pendingEdits.value[key] || null;
  const initialOldVal = existingPending ? existingPending.oldVal : curVal;
  const rowSnapshot = getOriginalRowSnapshot(rIdx, row);

  if (recordUndo) {
    pushUndoEntry(key, rIdx, cIdx, existingPending, curVal);
  }

  if (cellValuesEqual(nextVal, initialOldVal)) {
    delete pendingEdits.value[key];
  } else {
    pendingEdits.value[key] = {
      rIdx,
      cIdx,
      colName,
      oldVal: initialOldVal,
      newVal: nextVal,
      rowSnapshot,
    };
  }

  row[cIdx] = nextVal;
  return true;
}

function revertPendingCell(rIdx: number, cIdx: number) {
  const key = `${rIdx}_${cIdx}`;
  const existing = pendingEdits.value[key];
  if (!existing || !queryResult.value) return;
  const row = queryResult.value.rows[rIdx];
  pushUndoEntry(key, rIdx, cIdx, existing, row ? row[cIdx] : existing.newVal);
  if (row) row[cIdx] = existing.oldVal;
  delete pendingEdits.value[key];
  dialogStore.showToast('Nilai sel dikembalikan ke semula', 'success', 1500);
}

function undoLastPendingEdit() {
  const tid = activeQueryTab.value?.id;
  if (!tid || !queryResult.value) return;
  let foundIdx = -1;
  for (let i = pendingUndoStack.value.length - 1; i >= 0; i--) {
    if (pendingUndoStack.value[i]?.tabId === tid) {
      foundIdx = i;
      break;
    }
  }
  if (foundIdx === -1) return;
  const [entry] = pendingUndoStack.value.splice(foundIdx, 1);
  if (!entry) return;
  const row = queryResult.value.rows[entry.rIdx];
  if (row) row[entry.cIdx] = entry.prevValue;
  if (entry.prevEdit) {
    pendingEdits.value[entry.key] = entry.prevEdit;
  } else {
    delete pendingEdits.value[entry.key];
  }
  selectedGridCell.value = { rIdx: entry.rIdx, cIdx: entry.cIdx };
  dialogStore.showToast('Undo edit sel terakhir', 'success', 1200);
}

function openCellDetail(column: string, value: any, rIdx = -1, cIdx = -1) {
  const colMeta = activeTable.value?.columns.find(c => c.name === column) || null;
  const kind = detectColumnInputKind(colMeta?.data_type);
  const isNull = value === null || value === undefined;
  const draftText = isNull
    ? ''
    : (typeof value === 'object' ? JSON.stringify(value, null, 2) : String(value));
  const editable = Boolean(activeTable.value && rIdx >= 0 && cIdx >= 0);
  selectedCell.value = {
    rIdx,
    cIdx,
    column,
    value,
    draftText,
    isNull,
    kind,
    colMeta,
    jsonError: null,
    editable,
  };
}

function closeCellDetailModal() {
  selectedCell.value = null;
  restoreGridFocus();
}

function formatCellDetailJson() {
  if (!selectedCell.value) return;
  if (selectedCell.value.isNull) {
    selectedCell.value.jsonError = 'Sel sedang diset NULL.';
    return;
  }
  const formatted = prettyFormatJson(selectedCell.value.draftText);
  if (!formatted.ok) {
    selectedCell.value.jsonError = `JSON tidak valid: ${formatted.error}`;
    return;
  }
  selectedCell.value.draftText = formatted.value;
  selectedCell.value.jsonError = null;
}

function saveCellDetailModal() {
  if (!selectedCell.value || !selectedCell.value.editable) {
    closeCellDetailModal();
    return;
  }
  const { rIdx, cIdx, draftText, isNull, colMeta, kind } = selectedCell.value;
  if (!isNull && kind === 'json') {
    const check = prettyFormatJson(draftText);
    if (!check.ok) {
      selectedCell.value.jsonError = `JSON tidak valid: ${check.error}`;
      return;
    }
  }
  const parsed = isNull
    ? null
    : parseCellValuePreservingEmpty(draftText, colMeta);
  applyPendingCellValue(rIdx, cIdx, parsed);
  closeCellDetailModal();
}

function restoreGridFocus() {
  nextTick(() => {
    if (!editingCell.value && !selectedCell.value) {
      gridScrollRef.value?.focus({ preventScroll: true });
    }
  });
}

function getColumnMetaByIdx(cIdx: number): DbColumnMeta | null {
  const colName = queryResult.value?.columns[cIdx];
  if (!colName || !activeTable.value) return null;
  return activeTable.value.columns.find(c => c.name === colName) || null;
}

function startInlineCellEdit(rIdx: number, cIdx: number, val: any) {
  const colMeta = getColumnMetaByIdx(cIdx);
  const kind = detectColumnInputKind(colMeta?.data_type);
  const options = kind === 'enum' ? parseEnumSetOptions(colMeta?.data_type) : [];
  const isNull = val === null || val === undefined;

  let tempValue = '';
  if (isNull) {
    tempValue = (kind === 'boolean' || (kind === 'enum' && options.length > 0)) ? '__NULL__' : '';
  } else if (kind === 'boolean' || kind === 'date' || kind === 'datetime' || kind === 'time') {
    tempValue = toHtmlInputValue(val, kind);
  } else if (typeof val === 'object') {
    tempValue = JSON.stringify(val);
  } else {
    tempValue = String(val);
  }

  selectedGridCell.value = { rIdx, cIdx };
  editingCell.value = { rIdx, cIdx, tempValue, originalVal: isNull ? null : val, isNull, kind, options };

  nextTick(() => {
    if (editingCell.value?.rIdx !== rIdx || editingCell.value?.cIdx !== cIdx) return;
    const rawRef = inlineInputRef.value;
    const input = Array.isArray(rawRef) ? rawRef[0] : rawRef;
    if (!input) return;
    input.focus();
    if ('select' in input && typeof input.select === 'function' && (kind === 'text' || kind === 'numeric' || kind === 'json' || kind === 'set')) {
      input.select();
    }
  });
}

function setInlineEditorNow() {
  if (!editingCell.value) return;
  const k = editingCell.value.kind;
  if (k !== 'date' && k !== 'datetime' && k !== 'time') return;
  const formatted = formatCurrentTimestampForKind(k);
  editingCell.value.tempValue = toHtmlInputValue(formatted, k);
  editingCell.value.isNull = false;
}

function cancelInlineCellEdit(returnFocus = false) {
  editingCell.value = null;
  if (returnFocus) restoreGridFocus();
}

function handleInlineBlur(rIdx: number, cIdx: number) {
  if (isTransitioningInlineCell) return;
  saveInlineCellEdit(rIdx, cIdx, { returnFocus: false });
}

function scrollCellIntoViewport(rIdx: number, cIdx: number) {
  const scroller = gridScrollRef.value;
  if (!scroller) return;
  const displayIdx = displayRowEntries.value.findIndex(item => item.origIdx === rIdx);
  if (displayIdx >= 0) {
    const headerHeight = 32;
    const rowTop = displayIdx * GRID_ROW_HEIGHT;
    const rowBottom = rowTop + GRID_ROW_HEIGHT;
    if (rowTop < scroller.scrollTop) {
      scroller.scrollTop = rowTop;
      gridScrollTop.value = rowTop;
    } else if (rowBottom > scroller.scrollTop + scroller.clientHeight - headerHeight) {
      const targetTop = Math.max(0, rowBottom - (scroller.clientHeight - headerHeight));
      scroller.scrollTop = targetTop;
      gridScrollTop.value = targetTop;
    }
  }
  nextTick(() => {
    const cell = scroller.querySelector<HTMLElement>(`[data-grid-cell="${rIdx}_${cIdx}"]`);
    if (!cell) return;
    const cellRect = cell.getBoundingClientRect();
    const scrollerRect = scroller.getBoundingClientRect();
    const pad = 24;
    if (cellRect.left < scrollerRect.left + pad) {
      scroller.scrollLeft -= (scrollerRect.left + pad) - cellRect.left;
    } else if (cellRect.right > scrollerRect.right - pad) {
      scroller.scrollLeft += cellRect.right - (scrollerRect.right - pad);
    }
  });
}

function saveInlineCellEdit(
  rIdx: number,
  cIdx: number,
  opts: boolean | { returnFocus?: boolean; moveRowDelta?: number; moveColDelta?: number; forceNull?: boolean } = false
) {
  const options = typeof opts === 'boolean' ? { returnFocus: opts } : opts;
  const returnFocus = Boolean(options.returnFocus);
  const moveRowDelta = options.moveRowDelta ?? 0;
  const moveColDelta = options.moveColDelta ?? 0;
  const forceNull = Boolean(options.forceNull);

  if (!editingCell.value) return;
  if (!activeTable.value || !queryResult.value) {
    editingCell.value = null;
    if (returnFocus) restoreGridFocus();
    return;
  }

  const { tempValue, originalVal, isNull, kind } = editingCell.value;
  const colName = queryResult.value.columns[cIdx];
  const row = queryResult.value.rows[rIdx];
  if (colName === undefined || !row) {
    editingCell.value = null;
    if (returnFocus) restoreGridFocus();
    return;
  }

  const colMeta = getColumnMetaByIdx(cIdx);
  const wantsNull = forceNull || isNull || ((kind === 'boolean' || kind === 'enum') && tempValue === '__NULL__');

  let parsedVal: any;
  if (wantsNull) {
    parsedVal = null;
  } else if (kind === 'datetime' || kind === 'time') {
    const normalized = fromHtmlInputValue(tempValue, kind);
    parsedVal = parseCellValuePreservingEmpty(normalized, colMeta);
  } else {
    parsedVal = parseCellValuePreservingEmpty(tempValue, colMeta);
  }

  // Only stage change when value truly differs from current row value (preserves NULL vs '')
  if (!cellValuesEqual(parsedVal, originalVal)) {
    applyPendingCellValue(rIdx, cIdx, parsedVal);
  }

  const entries = displayRowEntries.value;
  const colCount = queryResult.value.columns.length;
  const curDisplayIdx = entries.findIndex(e => e.origIdx === rIdx);

  // Tab / Shift+Tab saves and immediately enters edit mode on adjacent cell
  if (moveColDelta !== 0 && curDisplayIdx >= 0 && colCount > 0) {
    let nextCol = cIdx + moveColDelta;
    let nextDisplayIdx = curDisplayIdx;
    if (nextCol >= colCount) {
      nextCol = 0;
      nextDisplayIdx = Math.min(entries.length - 1, curDisplayIdx + 1);
    } else if (nextCol < 0) {
      nextCol = colCount - 1;
      nextDisplayIdx = Math.max(0, curDisplayIdx - 1);
    }
    const nextEntry = entries[nextDisplayIdx];
    if (nextEntry && (nextEntry.origIdx !== rIdx || nextCol !== cIdx)) {
      isTransitioningInlineCell = true;
      editingCell.value = null;
      nextTick(() => {
        isTransitioningInlineCell = false;
        scrollCellIntoViewport(nextEntry.origIdx, nextCol);
        startInlineCellEdit(nextEntry.origIdx, nextCol, nextEntry.row[nextCol]);
      });
      return;
    }
  }

  editingCell.value = null;

  if (moveRowDelta !== 0 && curDisplayIdx >= 0) {
    const nextDisplayIdx = Math.max(0, Math.min(entries.length - 1, curDisplayIdx + moveRowDelta));
    const nextEntry = entries[nextDisplayIdx];
    if (nextEntry) {
      selectedGridCell.value = { rIdx: nextEntry.origIdx, cIdx };
      scrollCellIntoViewport(nextEntry.origIdx, cIdx);
    }
  }

  if (returnFocus) restoreGridFocus();
}

async function pasteClipboardIntoGrid() {
  if (!selectedGridCell.value || !activeTable.value || !queryResult.value) return;
  let text = '';
  try {
    text = await navigator.clipboard.readText();
  } catch (err: any) {
    dialogStore.showToast(`Gagal membaca clipboard: ${err?.message || err}`, 'error', 2500);
    return;
  }
  const matrix = parseClipboardGridText(text);
  if (matrix.length === 0) return;

  const entries = displayRowEntries.value;
  const cols = queryResult.value.columns;
  const startDisplayIdx = entries.findIndex(e => e.origIdx === selectedGridCell.value?.rIdx);
  const startColIdx = selectedGridCell.value.cIdx;
  if (startDisplayIdx < 0) return;

  let appliedCount = 0;
  for (let dr = 0; dr < matrix.length; dr++) {
    const entry = entries[startDisplayIdx + dr];
    if (!entry) break;
    const pasteRow = matrix[dr]!;
    for (let dc = 0; dc < pasteRow.length; dc++) {
      const targetCol = startColIdx + dc;
      if (targetCol >= cols.length) break;
      const colMeta = getColumnMetaByIdx(targetCol);
      const rawCell = pasteRow[dc] ?? '';
      const parsed = parseCellValuePreservingEmpty(rawCell, colMeta);
      if (applyPendingCellValue(entry.origIdx, targetCol, parsed)) {
        appliedCount++;
      }
    }
  }

  if (appliedCount > 0) {
    dialogStore.showToast(`${appliedCount} sel ditempel ke draft (belum di-commit)`, 'success', 2200);
  }
}

function openCommitPreviewModal() {
  isCommitPreviewOpen.value = true;
}

async function copyCommitPreviewSql() {
  const sql = commitPreviewResult.value.sqlText;
  if (!sql) return;
  try {
    await navigator.clipboard.writeText(sql);
    dialogStore.showToast('SQL commit disalin ke clipboard', 'success', 1500);
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyalin SQL: ${err?.message || err}`, 'error', 2500);
  }
}

function openBulkEditModal() {
  if (!queryResult.value?.columns?.length) return;
  const defaultCol =
    (selectedGridCell.value && queryResult.value.columns[selectedGridCell.value.cIdx]) ||
    queryResult.value.columns[0] ||
    '';
  const meta = activeTable.value?.columns.find(c => c.name === defaultCol) || null;
  const kind = detectColumnInputKind(meta?.data_type);
  const opts = parseEnumSetOptions(meta?.data_type);
  bulkEditForm.value = {
    column: defaultCol,
    mode: 'set',
    value: kind === 'boolean' ? '1' : (kind === 'enum' && opts.length > 0 ? opts[0]! : ''),
    isNull: false,
    find: '',
    replace: '',
    caseSensitive: false,
  };
  isBulkEditModalOpen.value = true;
}

function applyBulkEdit() {
  if (!activeTable.value || !queryResult.value) return;
  const { column, mode, value, isNull, find, replace, caseSensitive } = bulkEditForm.value;
  const cIdx = queryResult.value.columns.indexOf(column);
  if (cIdx === -1) return;
  const colMeta = getColumnMetaByIdx(cIdx);
  const kind = detectColumnInputKind(colMeta?.data_type);

  let changedCount = 0;
  for (const rIdx of selectedRowIndices.value) {
    const row = queryResult.value.rows[rIdx];
    if (!row) continue;

    if (mode === 'set') {
      const normalized = (kind === 'datetime' || kind === 'time') ? fromHtmlInputValue(value, kind) : value;
      const nextVal = isNull ? null : parseCellValuePreservingEmpty(normalized, colMeta);
      if (applyPendingCellValue(rIdx, cIdx, nextVal)) changedCount++;
    } else {
      if (!find) continue;
      const cur = row[cIdx];
      if (cur === null || cur === undefined) continue;
      const curStr = typeof cur === 'object' ? JSON.stringify(cur) : String(cur);
      const flags = caseSensitive ? 'g' : 'gi';
      const escaped = find.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const nextStr = curStr.replace(new RegExp(escaped, flags), replace);
      if (nextStr !== curStr) {
        const parsed = parseCellValuePreservingEmpty(nextStr, colMeta);
        if (applyPendingCellValue(rIdx, cIdx, parsed)) changedCount++;
      }
    }
  }

  isBulkEditModalOpen.value = false;
  dialogStore.showToast(
    changedCount > 0
      ? `${changedCount} sel diubah ke draft (belum di-commit)`
      : 'Tidak ada sel yang berubah.',
    changedCount > 0 ? 'success' : 'info',
    2200
  );
}

function setRowFormNow(col: DbColumnMeta) {
  const kind = detectColumnInputKind(col.data_type);
  if (kind !== 'date' && kind !== 'datetime' && kind !== 'time') return;
  const formatted = formatCurrentTimestampForKind(kind);
  rowFormValues.value[col.name] = toHtmlInputValue(formatted, kind);
  rowFormNulls.value[col.name] = false;
}

function toggleRowFormNull(colName: string) {
  const nextNull = !rowFormNulls.value[colName];
  rowFormNulls.value[colName] = nextNull;
  const colMeta = activeTable.value?.columns.find(c => c.name === colName);
  const kind = detectColumnInputKind(colMeta?.data_type);
  if (nextNull) {
    if (kind === 'boolean' || kind === 'enum') {
      rowFormValues.value[colName] = '__NULL__';
    }
  } else if (rowFormValues.value[colName] === '__NULL__') {
    rowFormValues.value[colName] = '';
  }
}

function formatRowFormJson(colName: string) {
  const raw = rowFormValues.value[colName] || '';
  const res = prettyFormatJson(raw);
  if (!res.ok) {
    dialogStore.showToast(`JSON "${colName}" tidak valid: ${res.error}`, 'error', 2800);
    return;
  }
  rowFormValues.value[colName] = res.value;
  rowFormNulls.value[colName] = false;
}

function selectGridCell(rIdx: number, cIdx: number) {
  selectedGridCell.value = { rIdx, cIdx };
  if (!editingCell.value) {
    gridScrollRef.value?.focus({ preventScroll: true });
  }
}

async function copySelectedGridCell(): Promise<boolean> {
  if (!selectedGridCell.value || !queryResult.value?.rows) return false;
  const { rIdx, cIdx } = selectedGridCell.value;
  const row = queryResult.value.rows[rIdx];
  if (!row || cIdx < 0 || cIdx >= row.length) return false;
  const val = row[cIdx];
  const textToCopy = val === null ? 'NULL' : (typeof val === 'object' ? JSON.stringify(val) : String(val));
  try {
    await navigator.clipboard.writeText(textToCopy);
    dialogStore.showToast('Nilai sel berhasil disalin', 'success', 1500);
    return true;
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyalin sel: ${err?.message || err}`, 'error', 2500);
    return false;
  }
}

function isEditableElementFocused(): boolean {
  const el = document.activeElement as HTMLElement | null;
  if (!el) return false;
  const tag = el.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
}

function handleGridKeyDown(e: KeyboardEvent) {
  if (activeViewTab.value !== 'data' || !queryResult.value?.columns?.length) return;
  if (editingCell.value || isEditableElementFocused()) return;

  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 'c' || e.key === 'C')) {
    const selText = window.getSelection()?.toString() || '';
    if (selText.length > 0) return;
    if (selectedGridCell.value) {
      e.preventDefault();
      e.stopPropagation();
      void copySelectedGridCell();
    }
    return;
  }

  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 'v' || e.key === 'V')) {
    if (selectedGridCell.value && activeTable.value) {
      e.preventDefault();
      e.stopPropagation();
      void pasteClipboardIntoGrid();
    }
    return;
  }

  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 'z' || e.key === 'Z')) {
    if (canUndoPendingEdit.value) {
      e.preventDefault();
      e.stopPropagation();
      undoLastPendingEdit();
    }
    return;
  }

  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 's' || e.key === 'S')) {
    if (pendingEditsCount.value > 0 || pendingNewRows.value.length > 0) {
      e.preventDefault();
      e.stopPropagation();
      void commitPendingEdits();
    }
    return;
  }

  if (!selectedGridCell.value) return;

  if ((e.ctrlKey || e.metaKey) && (e.key === 'Delete' || e.key === 'Backspace')) {
    if (activeTable.value) {
      e.preventDefault();
      e.stopPropagation();
      applyPendingCellValue(selectedGridCell.value.rIdx, selectedGridCell.value.cIdx, null);
    }
    return;
  }

  const entries = displayRowEntries.value;
  const colCount = queryResult.value.columns.length;
  if (entries.length === 0 || colCount === 0) return;

  const curDisplayIdx = entries.findIndex(item => item.origIdx === selectedGridCell.value?.rIdx);
  if (curDisplayIdx < 0) return;
  const curCol = selectedGridCell.value.cIdx;

  if (e.key === 'Escape') {
    e.preventDefault();
    selectedGridCell.value = null;
    return;
  }

  if (e.key === 'Enter' || e.key === 'F2') {
    e.preventDefault();
    const entry = entries[curDisplayIdx];
    if (entry) {
      startInlineCellEdit(entry.origIdx, curCol, entry.row[curCol]);
    }
    return;
  }

  let nextDisplayIdx = curDisplayIdx;
  let nextCol = curCol;
  if (e.key === 'ArrowDown') nextDisplayIdx = Math.min(entries.length - 1, curDisplayIdx + 1);
  else if (e.key === 'ArrowUp') nextDisplayIdx = Math.max(0, curDisplayIdx - 1);
  else if (e.key === 'ArrowRight') nextCol = Math.min(colCount - 1, curCol + 1);
  else if (e.key === 'ArrowLeft') nextCol = Math.max(0, curCol - 1);
  else return;

  e.preventDefault();
  const nextEntry = entries[nextDisplayIdx];
  if (!nextEntry) return;
  selectedGridCell.value = { rIdx: nextEntry.origIdx, cIdx: nextCol };

  // Keep newly focused row & column inside the virtualized viewport
  const scroller = gridScrollRef.value;
  if (scroller) {
    const headerHeight = 32;
    const rowTop = nextDisplayIdx * GRID_ROW_HEIGHT;
    const rowBottom = rowTop + GRID_ROW_HEIGHT;
    if (rowTop < scroller.scrollTop) {
      scroller.scrollTop = rowTop;
      gridScrollTop.value = rowTop;
    } else if (rowBottom > scroller.scrollTop + scroller.clientHeight - headerHeight) {
      const targetTop = Math.max(0, rowBottom - (scroller.clientHeight - headerHeight));
      scroller.scrollTop = targetTop;
      gridScrollTop.value = targetTop;
    }

    // Horizontal auto-scroll so Left/Right arrow keys keep the selected cell visible
    nextTick(() => {
      const cell = scroller.querySelector<HTMLElement>(`[data-grid-cell="${nextEntry.origIdx}_${nextCol}"]`);
      if (!cell) return;
      const cellRect = cell.getBoundingClientRect();
      const scrollerRect = scroller.getBoundingClientRect();
      const pad = 24;
      if (cellRect.left < scrollerRect.left + pad) {
        scroller.scrollLeft -= (scrollerRect.left + pad) - cellRect.left;
      } else if (cellRect.right > scrollerRect.right - pad) {
        scroller.scrollLeft += cellRect.right - (scrollerRect.right - pad);
      }
    });
  }
}

function openCellContextMenu(e: MouseEvent, rIdx: number, cIdx: number, row: any[], value: any) {
  if (!queryResult.value) return;
  const colName = queryResult.value.columns[cIdx];
  if (colName === undefined) return;
  selectedGridCell.value = { rIdx, cIdx };
  cellContextMenu.value = {
    visible: true,
    x: Math.min(e.clientX, window.innerWidth - 220),
    y: Math.min(e.clientY, window.innerHeight - 220),
    rIdx,
    cIdx,
    column: colName,
    row,
    value,
  };
}

function closeCellContextMenu() {
  cellContextMenu.value.visible = false;
}

const cellContextOutgoingFks = computed(() => {
  if (!activeTable.value || !cellContextMenu.value.column) return [];
  return getColumnOutgoingFks(activeTable.value.name, cellContextMenu.value.column);
});

function closeAllContextMenus() {
  closeTableContextMenu();
  closeCellContextMenu();
  closeQueryTabContextMenu();
}

function applyCellQuickFilter(column: string, value: any, isNegated: boolean) {
  if (!activeTable.value || !column) return;
  isFilterRulesExpanded.value = true;
  if (!filterState.value.rules) filterState.value.rules = [];

  const isNullVal = value === null || value === undefined;
  const operator = isNullVal ? (isNegated ? 'IS NOT NULL' : 'IS NULL') : (isNegated ? '!=' : '=');
  const strVal = isNullVal ? '' : (typeof value === 'object' ? JSON.stringify(value) : String(value));

  const newRule = {
    id: `rule_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`,
    conjunction: 'AND' as const,
    column,
    operator,
    value: strVal,
  };

  if (
    filterState.value.rules.length === 1 &&
    !filterState.value.rules[0]?.value?.trim() &&
    !['IS NULL', 'IS NOT NULL'].includes(filterState.value.rules[0]?.operator || '')
  ) {
    filterState.value.rules = [newRule];
  } else {
    filterState.value.rules.push(newRule);
  }
  applyMultiFilter();
}

function handleCellFkJump(fk: DbForeignKeyRelation) {
  const val = cellContextMenu.value.value;
  closeCellContextMenu();
  if (val === null || val === undefined) return;
  const targetTable = schemaOverview.value?.tables?.find(t => t.name === fk.to_table);
  if (!targetTable) {
    dialogStore.showToast(`Tabel referensi "${fk.to_table}" tidak ditemukan.`, 'error', 2500);
    return;
  }
  handleSelectTable(targetTable);
  const strVal = typeof val === 'object' ? JSON.stringify(val) : String(val);
  nextTick(() => {
    filterState.value.rules = [
      {
        id: `rule_${Date.now()}_${Math.random().toString(36).substring(2, 5)}`,
        conjunction: 'AND',
        column: fk.to_column,
        operator: '=',
        value: strVal,
      },
    ];
    activeViewTab.value = 'data';
    isFilterRulesExpanded.value = true;
    applyMultiFilter();
  });
}

async function copyRowAsMarkdown(row: any[]) {
  if (!queryResult.value?.columns) return;
  const cols = queryResult.value.columns;
  const header = '| ' + cols.join(' | ') + ' |';
  const separator = '| ' + cols.map(() => '---').join(' | ') + ' |';
  const rowStr = '| ' + row.map(v => v === null ? 'NULL' : String(v).replace(/\|/g, '\\|')).join(' | ') + ' |';
  const md = `${header}\n${separator}\n${rowStr}`;
  await navigator.clipboard.writeText(md);
  dialogStore.showToast('1 Baris (Markdown Table) disalin ke clipboard!', 'success', 2000);
}

async function copyRowAsCsv(row: any[]) {
  if (!queryResult.value?.columns) return;
  const cols = queryResult.value.columns;
  const header = cols.map(c => `"${String(c).replace(/"/g, '""')}"`).join(',');
  const rowStr = row.map(v => `"${formatCellValue(v).replace(/"/g, '""')}"`).join(',');
  const csv = `${header}\n${rowStr}`;
  await navigator.clipboard.writeText(csv);
  dialogStore.showToast('1 Baris (CSV) disalin ke clipboard!', 'success', 2000);
}

async function copyRowAsJson(row: any[]) {
  if (!queryResult.value?.columns) return;
  const obj: Record<string, any> = {};
  queryResult.value.columns.forEach((col, idx) => {
    obj[col] = row[idx];
  });
  await navigator.clipboard.writeText(JSON.stringify(obj, null, 2));
  dialogStore.showToast('1 Baris (JSON) berhasil disalin ke clipboard!', 'success', 2000);
}

async function handleCellContextAction(action: 'edit_inline' | 'set_null' | 'revert_cell' | 'edit_row' | 'clone' | 'filter_eq' | 'filter_neq' | 'copy_cell' | 'copy_row_markdown' | 'copy_row_csv' | 'copy_row_json' | 'copy_row_sql' | 'detail' | 'delete') {
  const { rIdx, cIdx, row, value, column } = cellContextMenu.value;
  closeCellContextMenu();

  if (action === 'edit_inline') {
    startInlineCellEdit(rIdx, cIdx, value);
  } else if (action === 'set_null') {
    applyPendingCellValue(rIdx, cIdx, null);
  } else if (action === 'revert_cell') {
    revertPendingCell(rIdx, cIdx);
  } else if (action === 'edit_row') {
    openEditRowModal(row);
  } else if (action === 'clone') {
    cloneRow(row);
  } else if (action === 'filter_eq') {
    applyCellQuickFilter(column, value, false);
  } else if (action === 'filter_neq') {
    applyCellQuickFilter(column, value, true);
  } else if (action === 'copy_cell') {
    const textToCopy = value === null ? 'NULL' : (typeof value === 'object' ? JSON.stringify(value) : String(value));
    await navigator.clipboard.writeText(textToCopy);
    dialogStore.showToast('Nilai sel berhasil disalin', 'success', 1500);
  } else if (action === 'copy_row_markdown') {
    await copyRowAsMarkdown(row);
  } else if (action === 'copy_row_csv') {
    await copyRowAsCsv(row);
  } else if (action === 'copy_row_json') {
    await copyRowAsJson(row);
  } else if (action === 'copy_row_sql') {
    const tableName = activeTable.value?.name || 'my_table';
    const cols = queryResult.value?.columns || [];
    const vals = row.map(v => sqlLiteral(engine.value, v));
    const sql = `INSERT INTO ${qi(tableName)} (${cols.map(c => qi(c)).join(', ')}) VALUES (${vals.join(', ')});`;
    await navigator.clipboard.writeText(sql);
    dialogStore.showToast('1 Baris (SQL INSERT) disalin ke clipboard!', 'success', 2000);
  } else if (action === 'detail') {
    openCellDetail(column, value, rIdx, cIdx);
  } else if (action === 'delete') {
    handleDeleteRow(row);
  }
}

function openTableContextMenu(e: MouseEvent, tbl: DbTableMeta) {
  tableContextMenu.value = {
    visible: true,
    x: Math.min(e.clientX, window.innerWidth - 220),
    y: Math.min(e.clientY, window.innerHeight - 200),
    table: tbl,
  };
}

function closeTableContextMenu() {
  tableContextMenu.value.visible = false;
  tableContextMenu.value.table = null;
}

async function confirmTruncateTable(tbl: DbTableMeta) {
  if (engine.value === 'redis' || engine.value === 'mongodb') {
    await dialogStore.alert({
      title: 'Operasi Tidak Didukung',
      description: `Engine ${engine.value} tidak mendukung TRUNCATE. Gunakan perintah khusus engine tersebut.`,
      variant: 'error',
    });
    return;
  }

  const useTruncate = supportsTruncate(engine.value);
  const confirm = await dialogStore.confirm({
    title: `Kosongkan Tabel "${tbl.name}"?`,
    description: useTruncate
      ? `Semua baris data di dalam tabel "${tbl.name}" akan dihapus secara permanen (TRUNCATE).`
      : `SQLite tidak mendukung TRUNCATE. Semua baris data di dalam tabel "${tbl.name}" akan dihapus permanen memakai DELETE FROM.`,
    confirmText: 'Kosongkan Sekarang',
    isDestructive: true,
  });
  if (confirm) {
    const sql = useTruncate
      ? `TRUNCATE TABLE ${qi(tbl.name)};`
      : `DELETE FROM ${qi(tbl.name)};`;
    currentQueryText.value = sql;
    await executeQuery(sql, undefined, { skipWriteConfirm: true });
    handleSelectTable(tbl);
  }
}

async function openRenameTableModal(tbl: DbTableMeta) {
  const currentName = tbl.name;
  const newName = await dialogStore.prompt({
    title: 'Ubah Nama Tabel',
    description: `Masukkan nama baru untuk tabel "${currentName}":`,
    defaultValue: currentName,
    placeholder: currentName,
    confirmText: 'Ubah Nama',
  });
  if (!newName || !newName.trim() || newName.trim() === currentName || !props.tab.dbConnection) return;

  const trimmedNewName = newName.trim();
  const eng = engine.value;
  let renameSql = '';
  if (eng === 'postgres' || eng === 'postgresql') {
    renameSql = `ALTER TABLE ${qi(currentName)} RENAME TO ${qi(trimmedNewName)};`;
  } else if (eng === 'sqlite') {
    renameSql = `ALTER TABLE ${qi(currentName)} RENAME TO ${qi(trimmedNewName)};`;
  } else {
    // MySQL / MariaDB
    renameSql = `RENAME TABLE ${qi(currentName)} TO ${qi(trimmedNewName)};`;
  }

  executing.value = true;
  try {
    await tauriBridge.dbmsExecuteQuery(
      props.tab.dbConnection,
      activeDatabase.value || undefined,
      renameSql
    );
    dialogStore.showToast(`Tabel berhasil diubah menjadi "${trimmedNewName}"`, 'success', 3000);
    await loadSchemaOverview();
    const updatedTbl = schemaOverview.value?.tables.find(t => t.name === trimmedNewName);
    if (updatedTbl) activeTable.value = updatedTbl;
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Mengubah Nama Tabel',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

async function handleCloneTable(tbl: DbTableMeta) {
  if (!isSqlEngine(engine.value) || !props.tab.dbConnection) {
    await dialogStore.alert({
      title: 'Operasi Tidak Didukung',
      description: `Engine ${engine.value} tidak mendukung clone table secara otomatis.`,
      variant: 'error',
    });
    return;
  }

  const defaultNewName = `${tbl.name}_copy`;
  const targetName = await dialogStore.prompt({
    title: 'Duplikat Tabel',
    description: `Masukkan nama tabel baru untuk menduplikasi "${tbl.name}":`,
    defaultValue: defaultNewName,
    placeholder: defaultNewName,
    confirmText: 'Duplikat',
  });
  if (!targetName || !targetName.trim() || targetName.trim() === tbl.name) return;

  const newTbl = targetName.trim();
  const withData = await dialogStore.confirm({
    title: 'Duplikat Termasuk Data?',
    description: `Apakah Anda ingin menyalin data dari "${tbl.name}" ke tabel baru "${newTbl}" juga? (Pilih 'Batal' untuk struktur saja)`,
    confirmText: 'Struktur + Data',
    cancelText: 'Hanya Struktur',
  });

  const eng = engine.value;
  let queries: string[] = [];

  if (eng === 'mysql' || eng === 'mariadb') {
    queries.push(`CREATE TABLE ${qi(newTbl)} LIKE ${qi(tbl.name)};`);
    if (withData) {
      queries.push(`INSERT INTO ${qi(newTbl)} SELECT * FROM ${qi(tbl.name)};`);
    }
  } else if (eng === 'postgres' || eng === 'postgresql') {
    if (withData) {
      queries.push(`CREATE TABLE ${qi(newTbl)} AS TABLE ${qi(tbl.name)};`);
    } else {
      queries.push(`CREATE TABLE ${qi(newTbl)} (LIKE ${qi(tbl.name)} INCLUDING ALL);`);
    }
  } else if (eng === 'sqlite') {
    if (withData) {
      queries.push(`CREATE TABLE ${qi(newTbl)} AS SELECT * FROM ${qi(tbl.name)};`);
    } else {
      queries.push(`CREATE TABLE ${qi(newTbl)} AS SELECT * FROM ${qi(tbl.name)} WHERE 1=0;`);
    }
  }

  executing.value = true;
  try {
    for (const q of queries) {
      await tauriBridge.dbmsExecuteQuery(
        props.tab.dbConnection,
        activeDatabase.value || undefined,
        q
      );
    }
    dialogStore.showToast(`Tabel "${newTbl}" berhasil dibuat!`, 'success', 3000);
    await loadSchemaOverview();
    const cloned = schemaOverview.value?.tables.find(t => t.name === newTbl);
    if (cloned) {
      handleSelectTable(cloned);
    }
  } catch (err: any) {
    dialogStore.alert({
      title: 'Gagal Menduplikasi Tabel',
      description: String(err?.message || err),
      variant: 'error',
    });
  } finally {
    executing.value = false;
  }
}

async function handleContextAction(action: 'select' | 'structure' | 'alter' | 'clone_table' | 'copy_name' | 'ddl' | 'dump_table' | 'truncate' | 'drop') {
  const tbl = tableContextMenu.value.table;
  closeTableContextMenu();
  if (!tbl) return;

  if (action === 'select') {
    handleSelectTable(tbl);
  } else if (action === 'structure') {
    activeTable.value = tbl;
    activeViewTab.value = 'structure';
  } else if (action === 'alter') {
    openTableDesigner(tbl);
  } else if (action === 'clone_table') {
    await handleCloneTable(tbl);
  } else if (action === 'copy_name') {
    await navigator.clipboard.writeText(tbl.name);
    dialogStore.showToast(`Nama tabel "${tbl.name}" disalin ke clipboard`, 'success', 2000);
  } else if (action === 'dump_table') {
    openDatabaseDumpModal(tbl.name);
  } else if (action === 'ddl') {
    activeTable.value = tbl;
    activeViewTab.value = 'ddl';
  } else if (action === 'truncate') {
    await confirmTruncateTable(tbl);
  } else if (action === 'drop') {
    if (!isSqlEngine(engine.value)) {
      await dialogStore.alert({
        title: 'Operasi Tidak Didukung',
        description: `Engine ${engine.value} tidak mendukung DROP TABLE dari antarmuka ini.`,
        variant: 'error',
      });
      return;
    }
    const confirm = await dialogStore.confirm({
      title: `Hapus Tabel "${tbl.name}"?`,
      description: 'Tabel beserta seluruh strukturnya akan dihapus dari database (DROP TABLE).',
      confirmText: 'Hapus Tabel',
      isDestructive: true,
    });
    if (confirm) {
      const sql = `DROP TABLE ${qi(tbl.name)};`;
      currentQueryText.value = sql;
      await executeQuery(sql);
      loadSchemaOverview();
    }
  }
}

function generateTableDdl(): string {
  if (!activeTable.value) return '-- Pilih tabel untuk melihat DDL';
  const cols = activeTable.value.columns.map(c => {
    let def = `  ${qi(c.name)} ${c.data_type.toUpperCase()}`;
    if (!c.is_nullable) def += ' NOT NULL';
    if (c.default_value) def += ` DEFAULT ${c.default_value}`;
    if (c.is_primary_key) def += ' PRIMARY KEY';
    return def;
  }).join(',\n');

  return `CREATE TABLE ${qi(activeTable.value.name)} (\n${cols}\n);`;
}

function closeRowModals() {
  isInsertModalOpen.value = false;
  isEditModalOpen.value = false;
  editingRowOriginal.value = null;
  rowFormValues.value = {};
  rowFormNulls.value = {};
}

function openEditRowModal(row: any[]) {
  if (!activeTable.value || !queryResult.value) return;
  editingRowOriginal.value = row;
  const form: Record<string, string> = {};
  const nulls: Record<string, boolean> = {};
  queryResult.value.columns.forEach((col, idx) => {
    const colMeta = activeTable.value?.columns.find(c => c.name === col);
    const kind = detectColumnInputKind(colMeta?.data_type);
    const raw = row[idx];
    const isNull = raw === null || raw === undefined;
    nulls[col] = isNull;
    if (isNull) {
      form[col] = (kind === 'boolean' || kind === 'enum') ? '__NULL__' : '';
    } else if (kind === 'json') {
      form[col] = typeof raw === 'object' ? JSON.stringify(raw, null, 2) : String(raw);
    } else if (kind === 'boolean' || kind === 'date' || kind === 'datetime' || kind === 'time') {
      form[col] = toHtmlInputValue(raw, kind);
    } else {
      form[col] = typeof raw === 'object' ? JSON.stringify(raw) : String(raw);
    }
  });
  rowFormValues.value = form;
  rowFormNulls.value = nulls;
  isEditModalOpen.value = true;
}

async function handleCommitInsert() {
  if (!activeTable.value) return;
  const cols: string[] = [];
  const vals: string[] = [];

  for (const colMeta of activeTable.value.columns) {
    const colName = colMeta.name;
    const isNull = Boolean(rowFormNulls.value[colName]);
    const raw = rowFormValues.value[colName];
    const kind = detectColumnInputKind(colMeta.data_type);

    if (isNull || raw === '__NULL__') {
      if (colMeta.is_nullable) {
        cols.push(qi(colName));
        vals.push('NULL');
      }
      continue;
    }
    if (raw === undefined || raw === '') continue;
    const normalized = (kind === 'datetime' || kind === 'time') ? fromHtmlInputValue(raw, kind) : raw;
    const parsed = parseCellValuePreservingEmpty(normalized, colMeta);
    cols.push(qi(colName));
    vals.push(sqlLiteral(engine.value, parsed));
  }

  if (cols.length === 0) {
    await dialogStore.alert({
      title: 'Data Kosong',
      description: 'Harap isi minimal satu kolom untuk memasukkan baris baru.',
      variant: 'error',
    });
    return;
  }

  const targetTab = activeQueryTab.value;
  const page = currentPage.value;
  const sql = `INSERT INTO ${qi(activeTable.value.name)} (${cols.join(', ')}) VALUES (${vals.join(', ')});`;
  closeRowModals();
  currentQueryText.value = sql;
  const ok = await executeQuery(sql);
  if (ok && activeQueryTab.value?.id === targetTab?.id) {
    handlePageChange(page);
  }
}

function handleCommitEdit() {
  if (!activeTable.value || !editingRowOriginal.value || !queryResult.value) return;
  const result = queryResult.value;
  const originalRow = editingRowOriginal.value;
  const rIdx = result.rows.findIndex(r => r === originalRow);
  if (rIdx === -1) {
    closeRowModals();
    return;
  }

  result.columns.forEach((colName, cIdx) => {
    const colMeta = activeTable.value?.columns.find(c => c.name === colName);
    const kind = detectColumnInputKind(colMeta?.data_type);
    const isNull = Boolean(rowFormNulls.value[colName]) || rowFormValues.value[colName] === '__NULL__';
    const raw = rowFormValues.value[colName] ?? '';

    const normalized = (kind === 'datetime' || kind === 'time') ? fromHtmlInputValue(raw, kind) : raw;
    const parsedVal = isNull ? null : parseCellValuePreservingEmpty(normalized, colMeta);
    applyPendingCellValue(rIdx, cIdx, parsedVal);
  });

  closeRowModals();
}

async function commitPendingEdits() {
  if (
    !activeTable.value ||
    !queryResult.value ||
    (pendingEditsCount.value === 0 && pendingNewRows.value.length === 0)
  )
    return;
  const result = queryResult.value;
  const table = activeTable.value;
  const dbConfig = props.tab.dbConnection;
  if (!result || !table || !dbConfig) return;

  const targetTab = activeQueryTab.value;
  const targetDb = activeDatabase.value || undefined;
  const plan = buildPendingCommitStatements({
    engine: engine.value,
    tableName: table.name,
    columns: table.columns,
    resultColumns: result.columns,
    edits: Object.values(pendingEdits.value).map(e => ({ ...e })),
    draftRows: pendingNewRows.value.map(r => ({ ...r, values: { ...r.values } })),
    buildPkWhereClause: (rowSnap) => buildRowPkWhereClause(table, result.columns, rowSnap),
    wrapInTransaction: commitUseTransaction.value && isSqlEngine(engine.value),
  });

  if (plan.blockedError) {
    await dialogStore.alert({
      title: 'Perubahan Tidak Dapat Disimpan',
      description: `${plan.blockedError} Gunakan tab Query untuk menulis UPDATE/DELETE dengan klausa WHERE yang eksplisit.`,
      variant: 'error',
    });
    return;
  }

  if (plan.validationErrors.length > 0) {
    const previewErrs = plan.validationErrors.slice(0, 5).join('\n');
    const extra = plan.validationErrors.length > 5 ? `\n...dan ${plan.validationErrors.length - 5} error lainnya.` : '';
    const proceed = await dialogStore.confirm({
      title: `Ada ${plan.validationErrors.length} Peringatan Validasi`,
      description: `${previewErrs}${extra}\n\nTetap kirim perubahan ke database?`,
      confirmText: 'Tetap Commit',
      isDestructive: true,
    });
    if (!proceed) return;
  }

  if (plan.allStatements.length === 0) return;

  committingEdits.value = true;
  if (targetTab) {
    targetTab.errorMessage = null;
  } else {
    errorMessage.value = null;
  }

  try {
    await tauriBridge.dbmsExecuteQuery(
      dbConfig,
      targetDb,
      plan.allStatements.join('\n')
    );

    // Clear staging buffers and undo history on the originating tab
    if (targetTab) {
      targetTab.pendingEdits = {};
      targetTab.pendingNewRows = [];
      pendingUndoStack.value = pendingUndoStack.value.filter(e => e.tabId !== targetTab.id);
    } else {
      pendingEdits.value = {};
      pendingNewRows.value = [];
    }

    // Reload table data only if the originating tab is still active
    if (activeQueryTab.value?.id === targetTab?.id) {
      handlePageChange(currentPage.value);
    }

    await dialogStore.alert({
      title: 'Perubahan Berhasil Disimpan',
      description: `Berhasil menjalankan ${plan.updateStatements.length} UPDATE dan ${plan.insertStatements.length} INSERT${commitUseTransaction.value && plan.updateStatements.length + plan.insertStatements.length > 1 ? ' dalam 1 transaksi atomik' : ''}.`,
      variant: 'success',
    });
  } catch (err: any) {
    const rolledBackNote =
      commitUseTransaction.value && plan.updateStatements.length + plan.insertStatements.length > 1
        ? '\n\nTransaksi dibatalkan otomatis (rollback), tidak ada perubahan sebagian yang tersimpan.'
        : '';
    await dialogStore.alert({
      title: 'Gagal Menyimpan Perubahan',
      description: `${String(err?.message || err)}${rolledBackNote}`,
      variant: 'error',
    });
  } finally {
    committingEdits.value = false;
  }
}

function rollbackPendingEdits() {
  const result = queryResult.value;
  if (!result) return;
  // Revert edited cells
  Object.values(pendingEdits.value).forEach(edit => {
    const row = result.rows[edit.rIdx];
    if (row) row[edit.cIdx] = edit.oldVal;
  });
  pendingEdits.value = {};
  pendingNewRows.value = [];
  const tid = activeQueryTab.value?.id;
  if (tid) {
    pendingUndoStack.value = pendingUndoStack.value.filter(e => e.tabId !== tid);
  }
}

async function handleDeleteRow(row: any[]) {
  if (!activeTable.value || !queryResult.value) return;
  const pkRes = buildRowPkWhereClause(activeTable.value, queryResult.value.columns, row);
  if (!pkRes.ok) {
    await dialogStore.alert({
      title: 'Hapus Baris Tidak Didukung',
      description: `${pkRes.reason} Jalankan DELETE ... WHERE secara manual dari tab Query.`,
      variant: 'error',
    });
    return;
  }

  const pkClause = pkRes.whereClause;

  const targetTab = activeQueryTab.value;
  const page = currentPage.value;
  const tableName = activeTable.value.name;
  const confirm = await dialogStore.confirm({
    title: 'Hapus Baris Data?',
    description: `Baris dengan ${pkRes.summary} akan dihapus dari tabel.`,
    confirmText: 'Hapus Baris',
    isDestructive: true,
  });

  if (confirm) {
    const sql = `DELETE FROM ${qi(tableName)} WHERE ${pkClause};`;
    if (targetTab) {
      targetTab.text = sql;
    } else {
      currentQueryText.value = sql;
    }
    const ok = await executeQuery(sql, targetTab, { skipWriteConfirm: true });
    if (ok && activeQueryTab.value?.id === targetTab?.id) {
      handlePageChange(page);
    }
  }
}

function exportData(type: 'csv' | 'json' | 'sql' | 'excel') {
  isExportDropdownOpen.value = false;
  if (!queryResult.value || queryResult.value.columns.length === 0) return;

  try {
    const cols = queryResult.value.columns;
    const rows = gridSearchQuery.value.trim() ? displayRows.value : queryResult.value.rows;
    let content = '';
    let mimeType = 'text/plain;charset=utf-8;';
    let filename = `${activeTable.value?.name || 'export'}_${Date.now()}`;

    if (type === 'csv') {
      content = cols.map(c => `"${String(c).replace(/"/g, '""')}"`).join(',') + '\n';
      content += rows.map(r => r.map(v => `"${formatCellValue(v).replace(/"/g, '""')}"`).join(',')).join('\n');
      filename += '.csv';
    } else if (type === 'json') {
      const objects = rows.map(r => {
        const obj: Record<string, any> = {};
        cols.forEach((c, idx) => {
          obj[c] = r[idx];
        });
        return obj;
      });
      content = JSON.stringify(objects, null, 2);
      filename += '.json';
    } else if (type === 'sql') {
      const tableName = activeTable.value?.name || 'exported_table';
      content = rows.map(r => {
        const vals = r.map(v => sqlLiteral(engine.value, v)).join(', ');
        return `INSERT INTO ${qi(tableName)} (${cols.map(c => qi(c)).join(', ')}) VALUES (${vals});`;
      }).join('\n');
      filename += '.sql';
    } else if (type === 'excel') {
      const tableName = escapeHtml(activeTable.value?.name || 'Data');
      let html = `<html xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel" xmlns="http://www.w3.org/TR/REC-html40">
      <head><meta charset="utf-8"><!--[if gte mso 9]><xml><x:ExcelWorkbook><x:ExcelWorksheets><x:ExcelWorksheet><x:Name>${tableName}</x:Name><x:WorksheetOptions><x:DisplayGridlines/></x:WorksheetOptions></x:ExcelWorksheet></x:ExcelWorksheets></x:ExcelWorkbook></xml><![endif]--></head>
      <body><table border="1"><thead><tr>`;
      cols.forEach(c => {
        html += `<th style="background-color:#1e293b;color:#ffffff;font-weight:bold;">${escapeHtml(String(c))}</th>`;
      });
      html += `</tr></thead><tbody>`;
      rows.forEach(r => {
        html += `<tr>`;
        r.forEach(v => {
          const text = v !== null && v !== undefined ? formatCellValue(v) : '';
          html += `<td style="mso-number-format:'\\@';">${escapeHtml(text)}</td>`;
        });
        html += `</tr>`;
      });
      html += `</tbody></table></body></html>`;
      content = html;
      mimeType = 'application/vnd.ms-excel;charset=utf-8;';
      filename += '.xls';
    }

    const blob = new Blob([content], { type: mimeType });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(blob);
    link.download = filename;
    link.click();
    URL.revokeObjectURL(link.href);

    dialogStore.showToast(`Berhasil mengekspor data ke ${filename}`, 'success', 3000);
  } catch (err: any) {
    dialogStore.showToast(`Gagal mengekspor data: ${err?.message || err}`, 'error', 3000);
  }
}

async function copyDataToClipboard(type: 'excel' | 'json') {
  isExportDropdownOpen.value = false;
  if (!queryResult.value || queryResult.value.columns.length === 0) return;

  try {
    const cols = queryResult.value.columns;
    const rows = gridSearchQuery.value.trim() ? displayRows.value : queryResult.value.rows;

    if (type === 'excel') {
      const header = cols.join('\t');
      const lines = rows.map(r => r.map(v => {
        if (v === null || v === undefined) return '';
        return String(v).replace(/[\t\r\n]+/g, ' ');
      }).join('\t'));
      const text = [header, ...lines].join('\n');
      await navigator.clipboard.writeText(text);
      dialogStore.showToast(`${rows.length} baris data disalin ke clipboard (format Excel)`, 'success', 3000);
    } else if (type === 'json') {
      const objects = rows.map(r => {
        const obj: Record<string, any> = {};
        cols.forEach((c, idx) => {
          obj[c] = r[idx];
        });
        return obj;
      });
      await navigator.clipboard.writeText(JSON.stringify(objects, null, 2));
      dialogStore.showToast(`${rows.length} baris data disalin ke clipboard (format JSON)`, 'success', 3000);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyalin data: ${err?.message || err}`, 'error', 3000);
  }
}

async function copyTableDdl() {
  const ddl = generateTableDdl();
  if (!ddl) return;
  try {
    await navigator.clipboard.writeText(ddl);
    dialogStore.showToast('Skrip DDL tabel disalin ke clipboard', 'success', 2500);
  } catch (err: any) {
    dialogStore.showToast(`Gagal menyalin DDL: ${err?.message || err}`, 'error', 3000);
  }
}

function formatUptime(seconds: number): string {
  if (!seconds || seconds <= 0) return '0s';
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (d > 0) return `${d}d ${h}h ${m}m`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m ${seconds % 60}s`;
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
}

function handleCloseSubTabEvent(e: any) {
  if (e.detail?.tabId && e.detail.tabId !== props.tab.id) return;
  closeQueryTab(activeQueryTabId.value);
}

function handleNewSubTabEvent(e: any) {
  if (e.detail?.tabId && e.detail.tabId !== props.tab.id) return;
  addNewQueryTab();
}

function handleSwitchSubTabEvent(e: CustomEvent<{ tabId?: string; direction?: 'next' | 'prev' }>) {
  if (e.detail?.tabId !== props.tab.id) return;
  const list = queryTabs.value;
  if (list.length <= 1) return;
  if (
    isTableDesignerOpen.value ||
    isProcesslistOpen.value ||
    isUserManagerOpen.value
  ) {
    return;
  }
  e.preventDefault();
  editingTabId.value = null;
  const curIdx = list.findIndex(t => t.id === activeQueryTabId.value);
  const step = e.detail?.direction === 'prev' ? -1 : 1;
  const nextIdx = curIdx < 0 ? 0 : (curIdx + step + list.length) % list.length;
  const target = list[nextIdx];
  if (target) {
    selectQueryTab(target);
  }
}

function handleWindowKeyDown(e: KeyboardEvent) {
  if (sessionStore.activeTabId !== props.tab.id) return;
  if (
    (e.ctrlKey || e.metaKey) &&
    !e.shiftKey &&
    !e.altKey &&
    (e.key === 's' || e.key === 'S') &&
    !isActiveErdTab.value &&
    !editingCell.value &&
    !isEditableElementFocused() &&
    !dialogStore.isOpen &&
    !isTableDesignerOpen.value &&
    !isProcesslistOpen.value &&
    !isUserManagerOpen.value &&
    !isEditModalOpen.value &&
    !isInsertModalOpen.value &&
    !isCommitPreviewOpen.value &&
    !isBulkEditModalOpen.value &&
    !selectedCell.value &&
    !isHealthModalOpen.value &&
    !isSnippetsDrawerOpen.value
  ) {
    const hasPending = pendingEditsCount.value > 0 || pendingNewRows.value.length > 0;
    if (activeViewTab.value === 'data' && hasPending && (!showQueryEditor.value || document.activeElement === gridScrollRef.value)) {
      e.preventDefault();
      void commitPendingEdits();
      return;
    }
    if (showQueryEditor.value) {
      e.preventDefault();
      void saveCurrentQuery();
      return;
    }
  }
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === 'r' || e.key === 'R')) {
    e.preventDefault();
    refreshData();
    return;
  }
  if (
    (e.ctrlKey || e.metaKey) &&
    !e.shiftKey &&
    !e.altKey &&
    (e.key === 'c' || e.key === 'C') &&
    !isActiveErdTab.value &&
    activeViewTab.value === 'data' &&
    selectedGridCell.value &&
    !editingCell.value &&
    !isEditableElementFocused() &&
    !isTableDesignerOpen.value &&
    !isProcesslistOpen.value &&
    !isUserManagerOpen.value &&
    !isEditModalOpen.value &&
    !isInsertModalOpen.value &&
    !isCommitPreviewOpen.value &&
    !isBulkEditModalOpen.value &&
    !selectedCell.value &&
    !isHealthModalOpen.value &&
    !isSnippetsDrawerOpen.value
  ) {
    const selText = window.getSelection()?.toString() || '';
    if (selText.length === 0) {
      e.preventDefault();
      void copySelectedGridCell();
    }
  }
}

const restoredPendingLoadTabIds = new Set<string>();
let workspaceSaveEnabled = false;
let isComponentUnmounted = false;
let loadedWorkspaceDatabase = activeDatabase.value;
let databaseSwitchSeq = 0;

watch(
  activeDatabase,
  (dbName) => {
    // Keep top-level tab bar label in sync with the active database in this tab.
    (props.tab as ActiveTab).dbActiveDatabase = dbName || '';
  },
  { immediate: true }
);

function isQueryWorkspacePristine(): boolean {
  return (
    queryTabs.value.length === 1 &&
    queryTabs.value[0]?.id === 'qtab_1' &&
    !queryTabs.value[0]?.text.trim() &&
    !queryTabs.value[0]?.tableName &&
    !queryTabs.value[0]?.isErd &&
    queryTabs.value[0]?.queryResults.length === 0 &&
    activeQueryTabId.value === 'qtab_1'
  );
}

function applyPersistedWorkspace(saved: PersistedDbmsWorkspace | null) {
  restoredPendingLoadTabIds.clear();
  tabScrollStates.clear();
  showSuggestions.value = false;
  if (!saved) {
    const fresh = createDefaultTab('qtab_1', 'SQL 1', '', undefined, null, true);
    queryTabs.value = [fresh];
    activeQueryTabId.value = fresh.id;
    pageInput.value = '1';
    pinnedTables.value = [];
    queryHistory.value = [];
    return;
  }
  pinnedTables.value = Array.isArray(saved.pinnedTables) ? [...saved.pinnedTables] : [];
  queryHistory.value = Array.isArray(saved.queryHistory) ? [...saved.queryHistory] : [];
  const restoredTabs: SubQueryTab[] = saved.tabs.map(savedTab => {
    const t = createDefaultTab(
      savedTab.id,
      savedTab.title,
      savedTab.text,
      savedTab.tableName,
      null,
      savedTab.showQueryEditor
    );
    t.currentPage = savedTab.currentPage;
    t.pageSize = savedTab.pageSize;
    t.activeViewTab = savedTab.activeViewTab;
    t.isErd = savedTab.isErd;
    t.savedSnippetId = savedTab.savedSnippetId;
    t.filterState = {
      active: savedTab.filterState.active,
      rules: savedTab.filterState.rules.map(r => ({ ...r })),
    };
    t.sortState = { ...savedTab.sortState };
    if (t.tableName && !t.showQueryEditor) {
      restoredPendingLoadTabIds.add(t.id);
    }
    return t;
  });
  queryTabs.value = restoredTabs;
  activeQueryTabId.value = saved.activeQueryTabId;
  pageInput.value = String(activeQueryTab.value?.currentPage ?? 1);
}

function buildCurrentWorkspaceSnapshot() {
  return buildPersistedDbmsWorkspace({
    activeDatabase: loadedWorkspaceDatabase,
    activeQueryTabId: activeQueryTabId.value,
    tabs: queryTabs.value.map(t => ({
      id: t.id,
      title: t.title,
      tableName: t.tableName,
      isErd: t.isErd,
      savedSnippetId: t.savedSnippetId,
      text: t.text,
      showQueryEditor: t.showQueryEditor,
      currentPage: t.currentPage,
      pageSize: t.pageSize,
      activeViewTab: t.activeViewTab,
      filterState: t.filterState,
      sortState: t.sortState,
    })),
    pinnedTables: pinnedTables.value,
    queryHistory: queryHistory.value,
  });
}

function scheduleCurrentWorkspaceSave() {
  const connId = props.tab.dbConnection?.id;
  if (!workspaceSaveEnabled || isComponentUnmounted || !connId) return;
  scheduleDbmsWorkspaceSave(
    connId,
    buildCurrentWorkspaceSnapshot(),
    tauriBridge,
    { databaseName: loadedWorkspaceDatabase }
  );
}

function flushCurrentWorkspaceSave() {
  const connId = props.tab.dbConnection?.id;
  if (!workspaceSaveEnabled || !connId) return;
  void saveDbmsWorkspaceNow(
    connId,
    buildCurrentWorkspaceSnapshot(),
    tauriBridge,
    loadedWorkspaceDatabase
  );
}

async function switchToDatabase(
  nextDb: string,
  options?: { skipFlushOld?: boolean; loadSchema?: boolean }
) {
  const connId = props.tab.dbConnection?.id;
  const seq = ++databaseSwitchSeq;
  if (!options?.skipFlushOld) {
    flushCurrentWorkspaceSave();
  }
  workspaceSaveEnabled = false;
  activeDatabase.value = nextDb;
  loadedWorkspaceDatabase = nextDb;
  // Invalidate in-flight requests from the previous database so qtab_1 cannot collide across DBs
  schemaReqSeq += 1;
  explainReqSeq += 1;
  for (const k of Object.keys(queryReqSeqByTab)) queryReqSeqByTab[k] = (queryReqSeqByTab[k] ?? 0) + 1;
  for (const k of Object.keys(countReqSeqByTab)) countReqSeqByTab[k] = (countReqSeqByTab[k] ?? 0) + 1;
  runningTabCounts.value = {};
  activeQueryIdsByTab.value = {};
  cancellingTabId.value = null;
  editingCell.value = null;
  tableIndexes.value = [];
  foreignKeysList.value = [];

  const saved = connId
    ? await loadDbmsWorkspace(connId, tauriBridge, nextDb)
    : null;
  if (isComponentUnmounted || seq !== databaseSwitchSeq) return;

  applyPersistedWorkspace(saved);
  await nextTick();
  if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
  scrollQueryTabIntoView(activeQueryTabId.value);

  workspaceSaveEnabled = true;
  if (options?.loadSchema !== false) {
    await loadSchemaOverview();
    if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
    reconcileRestoredTableTabs();
  }
}

function buildSafeTableReadQuery(tab: SubQueryTab, tableName: string): string {
  if (engine.value === 'redis') {
    return `GET ${tableName}`;
  }
  const offset = Math.max(0, (tab.currentPage - 1) * tab.pageSize);
  const whereClause = tab.filterState.active ? buildWhereClause() : '';
  const { colName, direction } = tab.sortState;
  return buildSelectTableQuery({
    engine: engine.value,
    table: tableName,
    whereClause,
    orderByColumn: colName || null,
    orderDirection: direction,
    limit: tab.pageSize,
    offset,
  });
}

function loadRestoredTableTabData(tab: SubQueryTab | undefined) {
  if (!tab) return;
  if (!restoredPendingLoadTabIds.has(tab.id)) return;
  if (tab.id !== activeQueryTabId.value) return;
  if (tab.activeViewTab !== 'data') return;
  if (!tab.tableName || tab.showQueryEditor) {
    restoredPendingLoadTabIds.delete(tab.id);
    return;
  }
  // Schema may still be loading; keep pending until reconcileRestoredTableTabs links activeTable.
  if (!tab.activeTable) {
    return;
  }
  if (tab.queryResults.length > 0 || isTabExecuting(tab.id)) {
    restoredPendingLoadTabIds.delete(tab.id);
    return;
  }
  restoredPendingLoadTabIds.delete(tab.id);
  const sql = buildSafeTableReadQuery(tab, tab.activeTable.name);
  if (!tab.text.trim()) {
    tab.text = sql;
  }
  void executeQuery(sql, tab);
  void fetchTableCount(tab.activeTable.name, tab);
}

function reconcileRestoredTableTabs() {
  const tables = schemaOverview.value?.tables || [];
  if (tables.length === 0) {
    restoredPendingLoadTabIds.clear();
    return;
  }
  for (const tab of queryTabs.value) {
    if (!tab.tableName) continue;
    const target = tables.find(t => t.name === tab.tableName);
    if (target) {
      tab.activeTable = target;
    } else {
      restoredPendingLoadTabIds.delete(tab.id);
    }
  }
  loadRestoredTableTabData(activeQueryTab.value);
}

async function restoreWorkspaceAndLoadSchema() {
  const connId = props.tab.dbConnection?.id;
  const initialDb = activeDatabase.value.trim();
  const seq = databaseSwitchSeq;

  if (initialDb && connId) {
    const saved = await loadDbmsWorkspace(connId, tauriBridge, initialDb);
    if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
    if (saved && isQueryWorkspacePristine()) {
      applyPersistedWorkspace(saved);
      await nextTick();
      if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
      scrollQueryTabIntoView(activeQueryTabId.value);
    }
    loadedWorkspaceDatabase = initialDb;
  }

  await loadSchemaOverview();
  if (isComponentUnmounted || seq !== databaseSwitchSeq) return;

  const resolvedDb = activeDatabase.value.trim();
  if (connId && resolvedDb !== loadedWorkspaceDatabase) {
    const savedResolved = await loadDbmsWorkspace(connId, tauriBridge, resolvedDb);
    if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
    if (!initialDb) {
      if (savedResolved && isQueryWorkspacePristine()) {
        applyPersistedWorkspace(savedResolved);
        await nextTick();
        if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
        scrollQueryTabIntoView(activeQueryTabId.value);
      }
      loadedWorkspaceDatabase = resolvedDb;
    } else if (isQueryWorkspacePristine()) {
      applyPersistedWorkspace(savedResolved);
      await nextTick();
      if (isComponentUnmounted || seq !== databaseSwitchSeq) return;
      scrollQueryTabIntoView(activeQueryTabId.value);
      loadedWorkspaceDatabase = resolvedDb;
    }
    // Otherwise keep loadedWorkspaceDatabase pinned to initialDb so its tabs never overwrite resolvedDb.
  }

  workspaceSaveEnabled = true;
  reconcileRestoredTableTabs();
}

watch(
  () => [
    activeQueryTabId.value,
    pinnedTables.value,
    queryHistory.value,
    queryTabs.value.map(t => ({
      id: t.id,
      title: t.title,
      tableName: t.tableName,
      isErd: t.isErd,
      savedSnippetId: t.savedSnippetId,
      text: t.text,
      showQueryEditor: t.showQueryEditor,
      currentPage: t.currentPage,
      pageSize: t.pageSize,
      activeViewTab: t.activeViewTab,
      filterState: t.filterState,
      sortState: t.sortState,
    })),
  ],
  () => {
    scheduleCurrentWorkspaceSave();
  },
  { deep: true }
);

watch(activeViewTab, (view) => {
  if (view === 'data') {
    loadRestoredTableTabData(activeQueryTab.value);
  }
});

function handleBeforeUnload() {
  flushCurrentWorkspaceSave();
}

onMounted(() => {
  try {
    const savedWidth = localStorage.getItem('boba_dbms_sidebar_width');
    if (savedWidth) {
      const parsed = parseInt(savedWidth, 10);
      if (!isNaN(parsed) && parsed >= MIN_SIDEBAR_WIDTH && parsed <= MAX_SIDEBAR_WIDTH) {
        sidebarWidth.value = parsed;
      }
    }
    const savedHeight = localStorage.getItem('boba_dbms_query_height');
    if (savedHeight) {
      const parsedH = parseInt(savedHeight, 10);
      if (!isNaN(parsedH) && parsedH >= MIN_QUERY_EDITOR_HEIGHT && parsedH <= MAX_QUERY_EDITOR_HEIGHT) {
        queryEditorHeight.value = parsedH;
      }
    }
  } catch {
    // Ignore storage errors
  }
  void restoreWorkspaceAndLoadSchema();
  void migrateQueueStore.ensureListener();
  window.addEventListener('click', handleExportDropdownOutside);
  window.addEventListener('keydown', handleWindowKeyDown);
  window.addEventListener('beforeunload', handleBeforeUnload);
  window.addEventListener('boba:dbms-close-subtab', handleCloseSubTabEvent as EventListener);
  window.addEventListener('boba:dbms-new-subtab', handleNewSubTabEvent as EventListener);
  window.addEventListener('boba:dbms-switch-subtab', handleSwitchSubTabEvent as EventListener);
});

onUnmounted(() => {
  isComponentUnmounted = true;
  flushCurrentWorkspaceSave();
  if (gridScrollRafId !== null) {
    cancelAnimationFrame(gridScrollRafId);
    gridScrollRafId = null;
  }
  if (gridResizeObserver) {
    gridResizeObserver.disconnect();
    gridResizeObserver = null;
  }
  if (activeResizeCleanup) {
    activeResizeCleanup();
  }
  if (importRefreshTimer) {
    clearTimeout(importRefreshTimer);
    importRefreshTimer = null;
  }
  if (copiedColumnTimer) {
    clearTimeout(copiedColumnTimer);
    copiedColumnTimer = null;
  }
  if (highlightGridColTimer) {
    clearTimeout(highlightGridColTimer);
    highlightGridColTimer = null;
  }
  window.removeEventListener('click', handleExportDropdownOutside);
  window.removeEventListener('keydown', handleWindowKeyDown);
  window.removeEventListener('beforeunload', handleBeforeUnload);
  window.removeEventListener('boba:dbms-close-subtab', handleCloseSubTabEvent as EventListener);
  window.removeEventListener('boba:dbms-new-subtab', handleNewSubTabEvent as EventListener);
  window.removeEventListener('boba:dbms-switch-subtab', handleSwitchSubTabEvent as EventListener);
});
</script>
