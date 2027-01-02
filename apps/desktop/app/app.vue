<template>
  <!-- Dedicated App Installer Window View (Rendered when url query has window=installer) -->
  <div v-if="isInstallerWindow" class="h-screen w-screen overflow-hidden">
    <ServerInstallerModal
      :is-open="true"
      :session-id="installerSessionId"
      :host-title="installerHostTitle"
      :is-standalone-window="true"
    />
    <AppDialog />
  </div>

  <!-- Dedicated Monitoring Window View (Rendered when url query has window=monitoring) -->
  <div v-else-if="isMonitoringWindow" class="h-screen w-screen overflow-hidden">
    <ServerMonitoringView
      :session-id="monitoringSessionId"
      :host-title="monitoringHostTitle"
      :config-id="monitoringConfigId"
      :window-label="monitoringWindowLabel"
    />
    <AppDialog />
  </div>

  <!-- Dedicated Database Dump Window View (Rendered when url query has window=dbdump) -->
  <div v-else-if="isDbDumpWindow" class="h-screen w-screen overflow-hidden">
    <DatabaseDumpWindow :window-key="dbDumpWindowKey" />
    <AppDialog />
  </div>

  <!-- Dedicated Database Import Window View (Rendered when url query has window=dbimport) -->
  <div v-else-if="isDbImportWindow" class="h-screen w-screen overflow-hidden">
    <DatabaseImportWindow :window-key="dbImportWindowKey" />
    <AppDialog />
  </div>

  <!-- Dedicated Database Migration Window View (Rendered when url query has window=dbmigrate) -->
  <div v-else-if="isDbMigrateWindow" class="h-screen w-screen overflow-hidden">
    <DatabaseMigrateWindow :window-key="dbMigrateWindowKey" />
    <AppDialog />
  </div>

  <div v-else class="h-screen w-screen flex flex-col bg-boba-950 text-slate-100 overflow-hidden select-none">
    <!-- Top Global App Bar -->
    <header
      data-tauri-drag-region="deep"
      class="h-9 bg-boba-950 border-b border-boba-800 flex items-center justify-between pl-3 pr-0 text-xs shrink-0 select-none cursor-default"
    >
      <div class="flex items-center space-x-2 flex-1 h-full cursor-default">
        <span class="font-bold text-slate-300 pointer-events-none">BOBA</span>
        <button
          @click="isUpdateOpen = true"
          title="Versi Aplikasi BOBA (Klik untuk cek pembaruan)"
          class="px-1.5 py-0.2 bg-boba-900 hover:bg-boba-800 text-slate-400 hover:text-sky-300 border border-boba-750 rounded text-[10px] font-mono transition"
        >
          v{{ currentAppVersion }}
        </button>
        <span class="text-slate-600 pointer-events-none">|</span>
        <span class="text-slate-400 text-[11px] pointer-events-none">Windows Remote Terminal & SFTP Suite</span>
      </div>

      <!-- Sync Status Pill & Update Pill + Window Controls -->
      <div data-tauri-drag-region="false" class="flex items-center space-x-2 h-full">
        <!-- Command Palette Trigger -->
        <button
          @click="isCommandPaletteOpen = true"
          class="px-2 py-0.5 rounded-md text-[11px] font-mono flex items-center space-x-1.5 transition border bg-boba-900 border-boba-750 text-slate-400 hover:text-sky-300 hover:border-sky-500/50"
          title="Command Palette & Quick Switcher (Ctrl+K)"
        >
          <Icon icon="lucide:search" class="w-3 h-3 text-slate-400" />
          <span class="hidden md:inline text-[11px]">Cari...</span>
          <kbd class="text-[9px] px-1 py-0.2 bg-boba-800 text-slate-400 rounded border border-boba-700">Ctrl+K</kbd>
        </button>

        <button
          @click="isShortcutsOpen = true"
          class="w-6 h-6 flex items-center justify-center rounded-md text-slate-400 hover:text-sky-300 hover:bg-boba-800 transition"
          title="Daftar pintasan keyboard (Ctrl+/)"
          aria-label="Daftar pintasan keyboard"
        >
          <Icon icon="lucide:keyboard" class="w-3.5 h-3.5" />
        </button>

        <button
          v-if="hasUpdateAvailable"
          @click="isUpdateOpen = true"
          class="px-2.5 py-0.5 rounded-full text-[11px] font-mono flex items-center space-x-1.5 transition border bg-sky-950/70 border-sky-500 text-sky-300 hover:bg-sky-900"
          title="Versi baru tersedia! Klik untuk melihat rilis"
        >
          <span class="w-1.5 h-1.5 rounded-full bg-sky-400 animate-ping"></span>
          <span>Update v{{ latestVersionAvailable }}</span>
        </button>

        <!-- Lock Button -->
        <button
          v-if="vaultStore.isUnlocked"
          @click="handleLockVault"
          class="px-2.5 py-0.5 rounded-full text-[11px] font-mono flex items-center space-x-1.5 transition border bg-boba-900 border-boba-700 text-slate-400 hover:text-sky-300 hover:border-sky-500/50"
          title="Kunci Proteksi Data sekarang (Ctrl+Shift+L)"
        >
          <Icon icon="lucide:lock" class="w-3 h-3" />
          <span>Lock</span>
        </button>

        <!-- Auto-Lock Setting Indicator -->
        <button
          v-if="vaultStore.isUnlocked"
          @click="isAutoLockOpen = true"
          class="px-2 py-0.5 rounded-full text-[11px] font-mono flex items-center space-x-1 transition border bg-boba-900 border-boba-700 text-slate-400 hover:text-amber-300 hover:border-amber-500/40"
          :title="`Kunci Otomatis (Auto-Lock): ${timeoutMinutes > 0 ? timeoutMinutes + ' menit' : 'Nonaktif'} (Klik untuk ubah)`"
        >
          <Icon icon="lucide:timer" class="w-3 h-3 text-amber-400/90" />
          <span class="text-[10px]">{{ timeoutMinutes > 0 ? `${timeoutMinutes}m` : 'Off' }}</span>
        </button>

        <button
          @click="isSyncOpen = true"
          :class="['px-2.5 py-0.5 rounded-full text-[11px] font-mono flex items-center space-x-1.5 transition border', syncStore.token ? 'bg-emerald-950/40 border-emerald-800/50 text-emerald-400' : 'bg-boba-900 border-boba-700 text-slate-400']"
        >
          <span :class="['w-1.5 h-1.5 rounded-full', syncStore.token ? 'bg-emerald-400 animate-pulse' : 'bg-slate-500']"></span>
          <span>{{ syncStore.token ? `Cloud Sync: v${vaultStore.vault.vault_version}` : 'Local Mode' }}</span>
        </button>

        <!-- Window Controls (Minimize, Maximize/Restore, Close) -->
        <WindowControls class="ml-2" />
      </div>
    </header>

    <!-- Main Application Body -->
    <div class="flex-1 flex overflow-hidden">
      <!-- Left Sidebar (Session Organizer) -->
      <Sidebar
        :has-update-available="hasUpdateAvailable"
        @new-session="handleOpenNewSession"
        @edit-session="handleOpenEditSession"
        @open-sync="isSyncOpen = true"
        @open-keys="handleOpenKeyManager"
        @open-change-password="isChangePasswordOpen = true"
        @open-update="isUpdateOpen = true"
      />

      <!-- Right Workspace Area -->
      <main class="flex-1 flex flex-col bg-boba-950 overflow-hidden">
        <!-- Tab Bar & Grid Layout Switcher -->
        <div class="h-9 bg-boba-900 border-b border-boba-800 flex items-center justify-between px-1 shrink-0">
          <!-- Left: Tab List (DBMS tabs of the same connection are grouped by connection -> database) -->
          <div class="flex-1 flex items-center overflow-x-auto no-scrollbar h-full">
            <template v-for="entry in tabBarEntries" :key="entry.key">
              <!-- Single Tab (SSH / SFTP / Editor / single-tab DBMS connection) -->
              <div
                v-if="entry.kind === 'single'"
                @click="sessionStore.activeTabId = entry.tab.id"
                @mousedown.middle.prevent="handleCloseTab(entry.tab)"
                @contextmenu.prevent="openTabContextMenu($event, entry.tab)"
                :class="[
                  'group flex items-center space-x-2 px-3 py-1.5 border-r border-boba-800 text-xs cursor-pointer font-mono transition h-full select-none shrink-0',
                  sessionStore.activeTabId === entry.tab.id
                    ? ['bg-boba-950 text-slate-100 border-t-2 shadow-sm', getTabBadge(entry.tab).activeBorder]
                    : 'bg-boba-900 text-slate-400 hover:bg-boba-850 hover:text-slate-200 border-t-2 border-t-transparent'
                ]"
              >
                <!-- Tab Type Icon -->
                <Icon :icon="getTabIcon(entry.tab)" class="w-3.5 h-3.5 shrink-0" />

                <!-- Tab Category Badge (Distinct for SSH, DB, SFTP, FILE) -->
                <span
                  :class="[
                    'text-[9px] px-1 py-0.2 rounded font-mono font-bold border shrink-0',
                    getTabBadge(entry.tab).color
                  ]"
                >
                  {{ getTabBadge(entry.tab).label }}
                </span>

                <!-- Live Connected Dot (for SSH) -->
                <span
                  v-if="entry.tab.type === 'terminal'"
                  :class="['w-1.5 h-1.5 rounded-full shrink-0', entry.tab.connected ? 'bg-emerald-400 shadow-[0_0_6px_#34d399]' : 'bg-amber-400 animate-pulse']"
                  :title="entry.tab.connected ? 'Connected' : 'Connecting/Disconnected'"
                ></span>

                <span
                  class="truncate max-w-[130px]"
                  :title="entry.tab.type === 'dbms' && entry.tab.dbActiveDatabase ? `${entry.tab.title} — ${entry.tab.dbActiveDatabase}` : entry.tab.title"
                >{{ entry.tab.title }}</span>
                <span
                  v-if="entry.tab.type === 'dbms' && entry.tab.dbActiveDatabase"
                  class="text-[10px] text-sky-400/90 truncate max-w-[96px] shrink-0"
                  :title="`Database: ${entry.tab.dbActiveDatabase}`"
                >· {{ entry.tab.dbActiveDatabase }}</span>

                <!-- Modified dirty indicator for editor tabs -->
                <span
                  v-if="entry.tab.type === 'editor' && entry.tab.editorFile?.isDirty"
                  class="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0 animate-pulse"
                  title="Unsaved changes"
                ></span>

                <!-- Tab Quick Actions: Duplicate & Close -->
                <div class="flex items-center space-x-1 shrink-0">
                  <!-- Duplicate Tab Button (Terminal & DBMS) -->
                  <button
                    v-if="entry.tab.type === 'terminal' || entry.tab.type === 'dbms'"
                    @click.stop="sessionStore.duplicateTab(entry.tab.id)"
                    :title="entry.tab.type === 'dbms' ? 'Duplicate Tab (Buka tab baru untuk koneksi ini)' : 'Duplicate Tab (Open second SSH session)'"
                    class="opacity-0 group-hover:opacity-100 hover:text-sky-400 text-[11px] p-0.5 rounded hover:bg-boba-800 transition"
                  >
                    <Icon icon="lucide:copy" class="w-3 h-3" />
                  </button>

                  <!-- Close Tab Button -->
                  <button
                    @click.stop="handleCloseTab(entry.tab)"
                    :title="entry.tab.type === 'dbms' ? 'Close DBMS Tab (Ctrl+Shift+W atau Klik Tengah)' : 'Close Tab (Ctrl+W atau Klik Tengah)'"
                    :class="[
                      'text-[10px] p-0.5 rounded transition',
                      sessionStore.activeTabId === entry.tab.id
                        ? 'opacity-100 text-slate-400 hover:text-rose-400 hover:bg-boba-800'
                        : 'opacity-0 group-hover:opacity-100 text-slate-400 hover:text-rose-400 hover:bg-boba-800'
                    ]"
                  >
                    <Icon icon="lucide:x" class="w-3 h-3" />
                  </button>
                </div>
              </div>

              <!-- Grouped DBMS Connection Cluster (Connection -> Database Tabs) -->
              <div
                v-else
                :class="[
                  'flex items-center h-full border-r border-boba-700/80 shrink-0 transition',
                  entry.hasActive ? 'bg-indigo-950/30' : 'bg-boba-900/90'
                ]"
              >
                <!-- Connection Header -->
                <div
                  @click="!entry.hasActive && (sessionStore.activeTabId = entry.primaryTab.id)"
                  :class="[
                    'group/hdr flex items-center space-x-1.5 px-2.5 h-full text-[11px] font-mono cursor-pointer select-none border-t-2 shrink-0 transition',
                    entry.hasActive
                      ? 'text-indigo-200 border-t-indigo-400/80 bg-indigo-950/40'
                      : 'text-slate-400 border-t-transparent hover:text-slate-200 hover:bg-boba-850/60'
                  ]"
                  :title="`Koneksi: ${entry.label} (${entry.items.length} tab terbuka)`"
                >
                  <Icon :icon="getTabIcon(entry.primaryTab)" class="w-3.5 h-3.5 shrink-0" />
                  <span
                    :class="[
                      'text-[9px] px-1 py-0.2 rounded font-mono font-bold border shrink-0',
                      getTabBadge(entry.primaryTab).color
                    ]"
                  >
                    {{ getTabBadge(entry.primaryTab).label }}
                  </span>
                  <span class="font-semibold truncate max-w-[110px]">{{ entry.label }}</span>
                  <button
                    @click.stop="sessionStore.duplicateTab(entry.primaryTab.id)"
                    title="Buka tab baru untuk koneksi ini"
                    class="opacity-60 group-hover/hdr:opacity-100 hover:text-sky-300 p-0.5 rounded hover:bg-boba-800 transition"
                  >
                    <Icon icon="lucide:plus" class="w-3 h-3" />
                  </button>
                </div>

                <!-- Database Tabs Inside Connection -->
                <div
                  v-for="item in entry.items"
                  :key="item.tab.id"
                  @click="sessionStore.activeTabId = item.tab.id"
                  @mousedown.middle.prevent="handleCloseTab(item.tab)"
                  @contextmenu.prevent="openTabContextMenu($event, item.tab)"
                  :title="`${entry.label} — ${item.dbLabel}${item.dupIndex ? ` (#${item.dupIndex})` : ''}`"
                  :class="[
                    'group flex items-center space-x-1.5 px-2.5 h-full border-l border-boba-800/80 text-[11px] font-mono cursor-pointer transition select-none shrink-0',
                    sessionStore.activeTabId === item.tab.id
                      ? 'bg-boba-950 text-sky-300 border-t-2 border-t-indigo-500 shadow-sm'
                      : 'bg-transparent text-slate-400 hover:bg-boba-850 hover:text-slate-200 border-t-2 border-t-transparent'
                  ]"
                >
                  <Icon icon="lucide:database" class="w-3 h-3 shrink-0 opacity-75" />
                  <span class="truncate max-w-[105px]">{{ item.dbLabel }}</span>
                  <span
                    v-if="item.dupIndex"
                    class="text-[9px] text-slate-400 bg-boba-800/90 px-1 rounded shrink-0"
                  >#{{ item.dupIndex }}</span>
                  <button
                    @click.stop="handleCloseTab(item.tab)"
                    title="Close DBMS Tab (Ctrl+Shift+W atau Klik Tengah)"
                    :class="[
                      'text-[10px] p-0.5 rounded transition',
                      sessionStore.activeTabId === item.tab.id
                        ? 'opacity-100 text-slate-400 hover:text-rose-400 hover:bg-boba-800'
                        : 'opacity-0 group-hover:opacity-100 text-slate-400 hover:text-rose-400 hover:bg-boba-800'
                    ]"
                  >
                    <Icon icon="lucide:x" class="w-3 h-3" />
                  </button>
                </div>
              </div>
            </template>

            <!-- Empty State Tab Hint -->
            <div v-if="sessionStore.tabs.length === 0" class="px-3 text-xs text-slate-500 font-mono">
              No active session tabs. Double click a session on the left to connect.
            </div>
          </div>

          <!-- Right: Dynamic Grid Split Selector (1, 2, 3, 4) -->
          <div v-if="sessionStore.tabs.length > 0" class="flex items-center space-x-1 px-2 border-l border-boba-800 shrink-0 bg-boba-900">
            <span class="text-[10px] text-slate-500 font-mono uppercase mr-1">Grid:</span>
            
            <!-- 1 Single Tab -->
            <button
              @click="sessionStore.setLayoutMode('1')"
              :class="['px-2 py-1 rounded text-xs font-mono transition', sessionStore.layoutMode === '1' ? 'bg-boba-accent text-white font-bold' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="Single Fullscreen"
            >
              1
            </button>

            <!-- 2 Split Columns (Horizontal) -->
            <button
              @click="sessionStore.setLayoutMode('2-col')"
              :class="['px-2 py-1 rounded text-xs font-mono transition', sessionStore.layoutMode === '2-col' ? 'bg-boba-accent text-white font-bold' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="2 Split Columns (Side by Side)"
            >
              2❚❚
            </button>

            <!-- 2 Split Rows (Vertical) -->
            <button
              @click="sessionStore.setLayoutMode('2-row')"
              :class="['px-2 py-1 rounded text-xs font-mono transition', sessionStore.layoutMode === '2-row' ? 'bg-boba-accent text-white font-bold' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="2 Split Rows (Top & Bottom)"
            >
              2☰
            </button>

            <!-- 3 Grid -->
            <button
              @click="sessionStore.setLayoutMode('3')"
              :class="['px-2 py-1 rounded text-xs font-mono transition', sessionStore.layoutMode === '3' ? 'bg-boba-accent text-white font-bold' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="3 Split Columns"
            >
              3
            </button>

            <!-- 4 Grid (2x2 Quad) -->
            <button
              @click="sessionStore.setLayoutMode('4')"
              :class="['px-2 py-1 rounded text-xs font-mono transition', sessionStore.layoutMode === '4' ? 'bg-boba-accent text-white font-bold' : 'text-slate-400 hover:bg-boba-800 hover:text-slate-200']"
              title="4 Quadrant Grid (2x2)"
            >
              4⊞
            </button>
          </div>

          <!-- AI Copilot Button -->
          <button
            @click="aiAgentStore.toggleDrawer()"
            :class="[
              'px-2.5 py-1 rounded text-xs font-semibold flex items-center space-x-1.5 transition ml-2 border shrink-0',
              aiAgentStore.isDrawerOpen
                ? 'bg-gradient-to-r from-purple-600 to-indigo-600 text-white border-purple-400/60 shadow-[0_0_10px_rgba(168,85,247,0.4)]'
                : 'bg-boba-950 border-purple-900/50 text-purple-300 hover:text-white hover:border-purple-500'
            ]"
            title="Buka / Tutup AI Copilot (Ctrl+Shift+A)"
          >
            <span class="text-sm">✨</span>
            <span>AI Copilot</span>
          </button>
        </div>

        <!-- Workspace and AI Assistant Drawer Container -->
        <div class="flex-1 flex overflow-hidden">
          <!-- Dynamic Grid Workspace Content -->
          <div class="flex-1 flex overflow-hidden p-1 bg-black/40">
            <div
              v-if="sessionStore.tabs.length > 0"
              :class="[
                'w-full h-full gap-1',
                sessionStore.layoutMode === '1' ? 'flex' : '',
                sessionStore.layoutMode === '2-col' ? 'grid grid-cols-2' : '',
                sessionStore.layoutMode === '2-row' ? 'grid grid-rows-2' : '',
                sessionStore.layoutMode === '3' ? 'grid grid-cols-3' : '',
                sessionStore.layoutMode === '4' ? 'grid grid-cols-2 grid-rows-2' : ''
              ]"
            >
              <div
                v-for="tab in sessionStore.tabs"
                :key="tab.id"
                v-show="isTabVisible(tab.id)"
                @click="sessionStore.activeTabId = tab.id"
                :class="[
                  'flex h-full w-full overflow-hidden border rounded-lg shadow-inner bg-[#0b0d13] transition-colors',
                  sessionStore.layoutMode === '1' ? 'flex-1 border-boba-800/60' : '',
                  sessionStore.layoutMode !== '1' && sessionStore.activeTabId === tab.id ? 'border-sky-500/80 ring-1 ring-sky-500/40' : 'border-boba-800/80'
                ]"
              >
                <!-- Render Editor Tab, SFTP Manager Tab, DBMS Tab, Fleet Tab, or Terminal Tab -->
                <div class="flex-1 h-full overflow-hidden">
                  <EditorTab v-if="tab.type === 'editor'" :tab="tab" />
                  <SftpManagerTab v-else-if="tab.type === 'sftp'" :tab="tab" />
                  <DbmsTab v-else-if="tab.type === 'dbms'" :tab="tab" />
                  <FleetOverviewTab v-else-if="tab.type === 'fleet'" />
                  <TerminalTab v-else :tab="tab" />
                </div>

                <!-- Terminal SFTP Drawer -->
                <div v-if="tab.type === 'terminal' && tab.sftpOpen" class="h-full">
                  <SftpDrawer
                    :session-id="tab.id"
                    :connected="tab.connected"
                    :host="tab.sessionConfig.host"
                    :username="tab.sessionConfig.username"
                    @close="sessionStore.toggleSftp(tab.id)"
                  />
                </div>
              </div>

              <!-- Empty Slot placeholder for split layouts -->
              <div
                v-if="sessionStore.layoutMode !== '1' && sessionStore.visibleTabs.length < sessionStore.gridCapacity"
                v-for="emptyIdx in (sessionStore.gridCapacity - sessionStore.visibleTabs.length)"
                :key="'empty-' + emptyIdx"
                class="flex flex-col items-center justify-center border border-dashed border-boba-800/80 rounded-lg bg-boba-950/40 text-slate-500 text-xs p-4 space-y-3 select-none hover:border-boba-700 transition"
              >
                <div class="flex items-center space-x-2">
                  <button
                    v-if="sessionStore.activeTab && sessionStore.activeTab.type === 'terminal'"
                    @click="sessionStore.duplicateTab(sessionStore.activeTab.id)"
                    class="px-3 py-1.5 bg-boba-900 hover:bg-boba-800 text-slate-300 hover:text-white rounded-lg border border-boba-750 transition flex items-center space-x-1.5 shadow-sm text-xs font-mono"
                    title="Duplikasi tab SSH yang sedang aktif ke slot ini"
                  >
                    <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-sky-400" />
                    <span>Duplikasi Tab</span>
                  </button>
                  <button
                    @click="handleOpenNewSession()"
                    class="px-3 py-1.5 bg-boba-accent hover:bg-boba-accent-hover text-white rounded-lg transition flex items-center space-x-1.5 shadow-sm text-xs font-medium"
                    title="Buka sesi koneksi SSH baru"
                  >
                    <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
                    <span>Sesi Baru</span>
                  </button>
                </div>
                <span class="text-[10px] text-slate-600 font-mono tracking-wider uppercase">Slot Layar Terbagi</span>
              </div>
            </div>

            <!-- Welcome Workspace when no tabs are open -->
            <div v-if="sessionStore.tabs.length === 0" class="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-4">
              <img src="/logo.png" alt="BOBA" class="w-16 h-16 rounded-2xl" />
              <div>
                <h2 class="text-xl font-bold text-slate-100">Welcome to BOBA</h2>
                <p class="text-xs text-slate-400 mt-1 max-w-sm">
                  Tabbed SSH Terminal with integrated SFTP explorer, multi-tab dynamic grid split, and zero-knowledge encrypted cloud synchronization.
                </p>
              </div>
              <div class="flex space-x-3">
                <button
                  @click="handleOpenNewSession()"
                  class="px-4 py-2 bg-boba-accent hover:bg-boba-accent-hover text-white rounded-lg text-xs font-medium transition shadow-lg"
                >
                  + New SSH Session
                </button>
                <button
                  @click="isSyncOpen = true"
                  class="px-4 py-2 border border-boba-700 hover:bg-boba-800 rounded-lg text-xs font-medium text-slate-300 transition"
                >
                  Setup Cloud Sync
                </button>
              </div>
            </div>
          </div>

          <!-- AI Assistant Drawer Component -->
          <AiAssistantDrawer />
        </div>
      </main>
    </div>

    <!-- Modals & Overlays -->
    <DbConnectionModal
      :is-open="dbmsStore.isModalOpen"
      :db-config="dbmsStore.editingDbConfig"
      @close="dbmsStore.isModalOpen = false"
    />
    <UpdateModal :is-open="isUpdateOpen" @close="isUpdateOpen = false" />
    <ShortcutsModal :is-open="isShortcutsOpen" @close="isShortcutsOpen = false" />
    <CommandPaletteModal
      :is-open="isCommandPaletteOpen"
      @close="isCommandPaletteOpen = false"
      @new-session="handleOpenNewSession()"
      @new-db="dbmsStore.openNewModal()"
      @lock-vault="handleLockVault"
      @open-sync="isSyncOpen = true"
      @open-shortcuts="isShortcutsOpen = true"
      @open-update="isUpdateOpen = true"
      @open-autolock="isAutoLockOpen = true"
    />
    <AutoLockSettingsModal :is-open="isAutoLockOpen" @close="isAutoLockOpen = false" />
    <SyncModal :is-open="isSyncOpen" @close="isSyncOpen = false" />
    <KeyManagerModal :is-open="isKeyManagerOpen" @close="isKeyManagerOpen = false" />
    <ChangeMasterPasswordModal :is-open="isChangePasswordOpen" @close="isChangePasswordOpen = false" />
    <NewSessionModal
      :is-open="isNewSessionOpen"
      :session-to-edit="sessionEditing"
      :folder-id="activeFolderId"
      @close="isNewSessionOpen = false"
    />
    <VaultLockModal />
    <AppDialog />
    <AiProviderModal />
    <DbDumpTray />
    <DbImportTray />
    <AppErrorLogModal />

    <!-- Tab Context Menu Floating Overlay -->
    <div
      v-if="tabContextMenu.visible && tabContextMenu.tab"
      :style="{ top: `${tabContextMenu.y}px`, left: `${tabContextMenu.x}px` }"
      class="fixed z-[99999] bg-[#161a26] border border-[#2b354b] shadow-2xl rounded py-1 w-44 text-[11px] text-slate-200 select-none font-mono"
      @click.stop
    >
      <div class="px-2.5 py-1 text-[10px] text-slate-400 font-semibold truncate border-b border-[#232b3d] mb-0.5">
        {{ tabContextMenu.tab.title }}
      </div>
      <button
        v-if="tabContextMenu.tab.type === 'terminal'"
        @click="duplicateContextTab"
        class="w-full text-left px-2.5 py-1 hover:bg-[#232b3d] hover:text-white flex items-center space-x-2 transition"
      >
        <span>⧉</span>
        <span>Duplikat Tab</span>
      </button>
      <button
        @click="closeContextTab"
        class="w-full text-left px-2.5 py-1 hover:bg-rose-950/60 hover:text-rose-300 flex items-center space-x-2 text-rose-400 transition"
      >
        <span>✕</span>
        <span>Tutup Tab</span>
      </button>
      <button
        v-if="sessionStore.tabs.length > 1"
        @click="closeOtherContextTabs"
        class="w-full text-left px-2.5 py-1 hover:bg-[#232b3d] hover:text-white flex items-center space-x-2 transition border-t border-[#232b3d]/60 mt-0.5"
      >
        <span>🚫</span>
        <span>Tutup Tab Lainnya</span>
      </button>
    </div>

    <!-- Error Overlay Boundary -->
    <div
      v-if="appError"
      class="fixed inset-4 z-[999999] bg-rose-950/95 border-2 border-rose-500 rounded-xl p-6 shadow-2xl flex flex-col space-y-4 text-white font-mono overflow-auto select-text backdrop-blur-md"
    >
      <div class="flex items-center justify-between border-b border-rose-800 pb-3">
        <h2 class="text-base font-bold text-rose-200 flex items-center space-x-2">
          <span>⚠️</span>
          <span>Komponen Mengalami Error:</span>
        </h2>
        <button
          @click="appError = null"
          class="px-3 py-1 bg-rose-800 hover:bg-rose-700 rounded text-xs text-white transition"
        >
          Tutup Error
        </button>
      </div>
      <div class="text-sm font-bold text-rose-100">{{ appError.message }}</div>
      <div v-if="appError.info" class="text-xs text-rose-300">Lokasi: {{ appError.info }}</div>
      <pre class="flex-1 bg-black/60 p-4 rounded-lg text-xs text-rose-200 overflow-auto whitespace-pre-wrap font-mono">{{ appError.stack }}</pre>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, onErrorCaptured } from 'vue';
import { Icon } from '@iconify/vue';
import ServerMonitoringView from './components/ServerMonitoringView.vue';
import Sidebar from './components/Sidebar.vue';
import ServerInstallerModal from './components/ServerInstallerModal.vue';
import DatabaseDumpWindow from './components/DatabaseDumpWindow.vue';
import DatabaseImportWindow from './components/DatabaseImportWindow.vue';
import DatabaseMigrateWindow from './components/DatabaseMigrateWindow.vue';

// Check if this window was opened as dedicated window
const isMonitoringWindow = ref(false);
const monitoringSessionId = ref('');
const monitoringHostTitle = ref('');
const monitoringConfigId = ref('');
const monitoringWindowLabel = ref('');

const isInstallerWindow = ref(false);
const installerSessionId = ref('');
const installerHostTitle = ref('');

const isDbDumpWindow = ref(false);
const dbDumpWindowKey = ref('');

const isDbImportWindow = ref(false);
const dbImportWindowKey = ref('');

const isDbMigrateWindow = ref(false);
const dbMigrateWindowKey = ref('');

if (typeof window !== 'undefined') {
  const urlParams = new URLSearchParams(window.location.search);
  if (urlParams.get('window') === 'installer' || window.location.hash.includes('installer')) {
    isInstallerWindow.value = true;
    installerSessionId.value = urlParams.get('sessionId') || '';
    installerHostTitle.value = urlParams.get('title') || 'App Installer';
  } else if (urlParams.get('window') === 'monitoring' || window.location.hash.includes('monitoring')) {
    isMonitoringWindow.value = true;
    monitoringSessionId.value = urlParams.get('sessionId') || '';
    monitoringHostTitle.value = urlParams.get('title') || 'Server Monitoring';
    monitoringConfigId.value = urlParams.get('configId') || '';
    monitoringWindowLabel.value = urlParams.get('winLabel') || `monitoring-${monitoringSessionId.value.replace(/[^a-zA-Z0-9_-]/g, '_')}`;
  } else if (urlParams.get('window') === 'dbdump' || window.location.hash.includes('dbdump')) {
    isDbDumpWindow.value = true;
    dbDumpWindowKey.value = urlParams.get('key') || '';
  } else if (urlParams.get('window') === 'dbimport' || window.location.hash.includes('dbimport')) {
    isDbImportWindow.value = true;
    dbImportWindowKey.value = urlParams.get('key') || '';
  } else if (urlParams.get('window') === 'dbmigrate' || window.location.hash.includes('dbmigrate')) {
    isDbMigrateWindow.value = true;
    dbMigrateWindowKey.value = urlParams.get('key') || '';
  }
}
import TerminalTab from './components/TerminalTab.vue';
import EditorTab from './components/EditorTab.vue';
import SftpManagerTab from './components/SftpManagerTab.vue';
import DbmsTab from './components/DbmsTab.vue';
import FleetOverviewTab from './components/FleetOverviewTab.vue';
import SftpDrawer from './components/SftpDrawer.vue';
import VaultLockModal from './components/VaultLockModal.vue';
import SyncModal from './components/SyncModal.vue';
import KeyManagerModal from './components/KeyManagerModal.vue';
import ChangeMasterPasswordModal from './components/ChangeMasterPasswordModal.vue';
import NewSessionModal from './components/NewSessionModal.vue';
import AppDialog from './components/AppDialog.vue';
import AiAssistantDrawer from './components/AiAssistantDrawer.vue';
import AiProviderModal from './components/AiProviderModal.vue';
import UpdateModal from './components/UpdateModal.vue';
import ShortcutsModal from './components/ShortcutsModal.vue';
import CommandPaletteModal from './components/CommandPaletteModal.vue';
import AutoLockSettingsModal from './components/AutoLockSettingsModal.vue';
import DbConnectionModal from './components/DbConnectionModal.vue';
import DbDumpTray from './components/DbDumpTray.vue';
import DbImportTray from './components/DbImportTray.vue';
import AppErrorLogModal from './components/AppErrorLogModal.vue';
import WindowControls from './components/WindowControls.vue';

import { useVaultStore } from './stores/vaultStore.js';
import { useSyncStore } from './stores/syncStore.js';
import { useSessionStore } from './stores/sessionStore.js';
import { useDialogStore } from './stores/dialogStore.js';
import { useTransferQueueStore } from './stores/transferQueueStore.js';
import { useAiAgentStore } from './stores/aiAgentStore.js';
import { useDbmsStore } from './stores/dbmsStore.js';
import { tauriBridge } from './services/tauriBridge.js';
import { useTooltipLayer } from './composables/useTooltipLayer.js';
import { useUpdater } from './composables/useUpdater.js';
import { useAutoLock } from './composables/useAutoLock.js';
import type { SshSessionConfig, ActiveTab } from './types/index.js';

const vaultStore = useVaultStore();
const syncStore = useSyncStore();
const sessionStore = useSessionStore();
const dialogStore = useDialogStore();
const queueStore = useTransferQueueStore();
const aiAgentStore = useAiAgentStore();
const dbmsStore = useDbmsStore();

useTooltipLayer();
const { timeoutMinutes } = useAutoLock();
// Header version pill. Read from the updater module so it can never drift from
// the build: the literal string it replaced stayed at v0.2.5 for four releases.
const { currentAppVersion } = useUpdater();

type TabBarEntry =
  | { kind: 'single'; key: string; tab: ActiveTab }
  | {
      kind: 'dbms-group';
      key: string;
      connectionId: string;
      label: string;
      primaryTab: ActiveTab;
      items: Array<{ tab: ActiveTab; dbLabel: string; dupIndex: number }>;
      hasActive: boolean;
    };

const tabBarEntries = computed<TabBarEntry[]>(() => {
  const entries: TabBarEntry[] = [];
  const dbmsByConn = new Map<string, ActiveTab[]>();

  for (const tab of sessionStore.tabs) {
    if (tab.type === 'dbms' && tab.dbConnection?.id) {
      const connId = tab.dbConnection.id;
      const list = dbmsByConn.get(connId);
      if (list) list.push(tab);
      else dbmsByConn.set(connId, [tab]);
    }
  }

  const emittedConn = new Set<string>();
  for (const tab of sessionStore.tabs) {
    if (tab.type === 'dbms' && tab.dbConnection?.id) {
      const connId = tab.dbConnection.id;
      if (emittedConn.has(connId)) continue;
      emittedConn.add(connId);
      const groupTabs = dbmsByConn.get(connId) || [tab];
      if (groupTabs.length === 1) {
        entries.push({ kind: 'single', key: tab.id, tab });
      } else {
        const dbCounts = new Map<string, number>();
        const dbSeen = new Map<string, number>();
        for (const t of groupTabs) {
          const base = (t.dbActiveDatabase || t.dbConnection?.database || '').trim() || 'Default DB';
          dbCounts.set(base, (dbCounts.get(base) || 0) + 1);
        }
        const items = groupTabs.map((t) => {
          const base = (t.dbActiveDatabase || t.dbConnection?.database || '').trim() || 'Default DB';
          const count = dbCounts.get(base) || 1;
          const idx = (dbSeen.get(base) || 0) + 1;
          dbSeen.set(base, idx);
          return {
            tab: t,
            dbLabel: base,
            dupIndex: count > 1 ? idx : 0,
          };
        });
        entries.push({
          kind: 'dbms-group',
          key: `dbgrp_${connId}`,
          connectionId: connId,
          label: tab.dbConnection?.name || tab.title,
          primaryTab: tab,
          items,
          hasActive: groupTabs.some(t => t.id === sessionStore.activeTabId),
        });
      }
    } else {
      entries.push({ kind: 'single', key: tab.id, tab });
    }
  }

  return entries;
});

function getTabBadge(tab: ActiveTab) {
  if (tab.type === 'terminal') {
    return {
      label: 'SSH',
      color: 'bg-emerald-950/90 text-emerald-400 border-emerald-700/60',
      activeBorder: 'border-t-emerald-500'
    };
  }
  if (tab.type === 'dbms') {
    const engine = tab.dbConnection?.engine?.toUpperCase() || 'DB';
    return {
      label: engine,
      color: 'bg-indigo-950/90 text-indigo-300 border-indigo-700/60',
      activeBorder: 'border-t-indigo-500'
    };
  }
  if (tab.type === 'sftp') {
    return {
      label: 'SFTP',
      color: 'bg-sky-950/90 text-sky-300 border-sky-700/60',
      activeBorder: 'border-t-sky-500'
    };
  }
  if (tab.type === 'editor') {
    return {
      label: 'FILE',
      color: 'bg-amber-950/90 text-amber-300 border-amber-700/60',
      activeBorder: 'border-t-amber-500'
    };
  }
  if (tab.type === 'fleet') {
    return {
      label: 'FLEET',
      color: 'bg-cyan-950/90 text-cyan-300 border-cyan-700/60',
      activeBorder: 'border-t-cyan-500'
    };
  }
  return {
    label: 'TAB',
    color: 'bg-slate-800 text-slate-300 border-slate-700',
    activeBorder: 'border-t-sky-500'
  };
}

function getTabIcon(tab: ActiveTab): string {
  if (tab.type === 'terminal') return 'lucide:terminal';
  if (tab.type === 'sftp') return 'lucide:folder-sync';
  if (tab.type === 'editor') return 'lucide:file-code';
  if (tab.type === 'fleet') return 'lucide:layout-grid';
  if (tab.type === 'dbms') {
    switch (tab.dbConnection?.engine?.toLowerCase()) {
      case 'mysql':
      case 'mariadb':
        return 'logos:mysql';
      case 'postgres':
      case 'postgresql':
        return 'logos:postgresql';
      case 'sqlite':
        return 'logos:sqlite';
      case 'redis':
        return 'logos:redis';
      case 'mongodb':
        return 'logos:mongodb-icon';
      default:
        return 'lucide:database';
    }
  }
  return 'lucide:terminal';
}

const isUpdateOpen = ref(false);
const isShortcutsOpen = ref(false);
const isCommandPaletteOpen = ref(false);
const isAutoLockOpen = ref(false);
const hasUpdateAvailable = ref(false);
const latestVersionAvailable = ref('');
const isSyncOpen = ref(false);
const isKeyManagerOpen = ref(false);
const isChangePasswordOpen = ref(false);
const isNewSessionOpen = ref(false);
const sessionEditing = ref<SshSessionConfig | null>(null);
const activeFolderId = ref<string | null>(null);
const appError = ref<{ message: string; stack?: string; info?: string } | null>(null);

const tabContextMenu = ref<{
  visible: boolean;
  x: number;
  y: number;
  tab: ActiveTab | null;
}>({
  visible: false,
  x: 0,
  y: 0,
  tab: null,
});

function openTabContextMenu(e: MouseEvent, tab: ActiveTab) {
  e.preventDefault();
  tabContextMenu.value = {
    visible: true,
    x: Math.min(e.clientX, window.innerWidth - 180),
    y: e.clientY + 4,
    tab,
  };
}

function closeTabContextMenu() {
  tabContextMenu.value.visible = false;
  tabContextMenu.value.tab = null;
}

function duplicateContextTab() {
  if (tabContextMenu.value.tab) {
    sessionStore.duplicateTab(tabContextMenu.value.tab.id);
  }
  closeTabContextMenu();
}

function closeContextTab() {
  if (tabContextMenu.value.tab) {
    handleCloseTab(tabContextMenu.value.tab);
  }
  closeTabContextMenu();
}

async function closeOtherContextTabs() {
  if (tabContextMenu.value.tab) {
    const targetTab = tabContextMenu.value.tab;
    closeTabContextMenu();
    const dirtyOthers = sessionStore.tabs.filter(
      t => t.id !== targetTab.id && t.type === 'editor' && t.editorFile?.isDirty
    );
    if (dirtyOthers.length > 0) {
      const confirmDirty = await dialogStore.confirm({
        title: 'Buang Perubahan Belum Disimpan?',
        description: `Ada ${dirtyOthers.length} tab editor dengan perubahan yang belum disimpan. Menutup tab lain akan membuang perubahan tersebut.`,
        confirmText: 'Buang & Tutup',
        isDestructive: true,
      });
      if (!confirmDirty) return;
    }
    if (queueStore.hasActiveTransfers && sessionStore.tabs.some(t => t.id !== targetTab.id && t.type === 'sftp')) {
      const confirm = await dialogStore.confirm({
        title: 'Tutup Tab Lainnya?',
        description: 'Ada transfer yang mungkin sedang berjalan di tab lain. Menutup tab lain akan membatalkan transfer tersebut. Lanjutkan?',
        confirmText: 'Tutup Tab Lain',
        isDestructive: true,
      });
      if (!confirm) return;
      queueStore.cancelAll();
    }
    await sessionStore.closeOtherTabs(targetTab.id);
  }
}

onErrorCaptured((err, _instance, info) => {
  console.error('[CRITICAL APP ERROR]', err, info);
  appError.value = {
    message: String((err as any)?.message || err),
    stack: String((err as any)?.stack || ''),
    info: String(info || ''),
  };
  return false;
});

async function handleOpenKeyManager() {
  const enteredPassword = await dialogStore.prompt({
    title: 'Verifikasi Master Password',
    description: 'Proteksi Kunci SSH menyimpan private key terenkripsi. Masukkan Master Password untuk membuka akses:',
    placeholder: 'Ketik Master Password...',
    confirmText: 'Buka Proteksi Kunci',
    inputType: 'password',
  });

  if (!enteredPassword) return;

  if (enteredPassword === vaultStore.masterPassword) {
    isKeyManagerOpen.value = true;
  } else {
    await dialogStore.alert({
      title: 'Akses Ditolak',
      description: 'Master Password salah. Akses ke Proteksi Kunci SSH tidak diizinkan.',
      variant: 'error',
    });
  }
}

function isTabVisible(tabId: string): boolean {
  return sessionStore.visibleTabs.some(t => t.id === tabId);
}

async function handleCloseTab(tab: ActiveTab) {
  if (tab.type === 'editor' && tab.editorFile?.isDirty) {
    const confirm = await dialogStore.confirm({
      title: `Close without saving "${tab.editorFile.name}"?`,
      description: 'You have unsaved changes in this file. Closing the tab will discard them.',
      confirmText: 'Discard & Close',
      isDestructive: true,
    });
    if (!confirm) return;
  } else if (tab.type === 'sftp' && queueStore.hasActiveTransfers) {
    const confirm = await dialogStore.confirm({
      title: 'Batalkan Transfer & Tutup Tab?',
      description: `Masih ada transfer aktif (${queueStore.activeTransfers.length} aktif, ${queueStore.pendingTransfers.length} antrean). Menutup tab ini akan membatalkan semua transfer yang sedang berjalan. Yakin ingin menutup?`,
      confirmText: 'Tutup & Batalkan',
      isDestructive: true,
    });
    if (!confirm) return;
    queueStore.cancelAll();
  }
  sessionStore.closeTab(tab.id);
}

function handleKeyDown(e: KeyboardEvent) {
  // Prevent unintended full webview reload (Ctrl+R, Ctrl+Shift+R, F5)
  if (
    ((e.ctrlKey || e.metaKey) && (e.key === 'r' || e.key === 'R')) ||
    e.key === 'F5' ||
    e.code === 'F5'
  ) {
    e.preventDefault();
  }

  const target = e.target as HTMLElement | null;
  const isEditable = target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);

  // Ctrl+K: Toggle Command Palette
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key === 'k') {
    e.preventDefault();
    isCommandPaletteOpen.value = !isCommandPaletteOpen.value;
    return;
  }

  // Ctrl+/: Toggle Shortcuts panel (ignore if inside input/editor to allow line commenting)
  if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && (e.key === '/' || e.code === 'Slash')) {
    if (isEditable) return;
    e.preventDefault();
    if (!isCommandPaletteOpen.value) isShortcutsOpen.value = !isShortcutsOpen.value;
    return;
  }

  // Ctrl+Shift+A: Toggle AI Server Copilot Drawer
  if ((e.ctrlKey || e.metaKey) && e.shiftKey && (e.key === 'a' || e.key === 'A')) {
    e.preventDefault();
    aiAgentStore.toggleDrawer();
    return;
  }

  // Ctrl+Shift+L: Lock vault
  if ((e.ctrlKey || e.metaKey) && e.shiftKey && (e.key === 'l' || e.key === 'L')) {
    if (vaultStore.isUnlocked && !isSyncOpen.value && !isKeyManagerOpen.value && !isNewSessionOpen.value && !isUpdateOpen.value) {
      e.preventDefault();
      void handleLockVault();
    }
    return;
  }

  // Ctrl+Tab & Ctrl+Shift+Tab
  // Di tab DBMS yang memiliki >1 sub-tab query, pindah antar sub-tab query terlebih dahulu.
  const anyGlobalModalOpen =
    isSyncOpen.value ||
    isKeyManagerOpen.value ||
    isNewSessionOpen.value ||
    isUpdateOpen.value ||
    isCommandPaletteOpen.value ||
    isShortcutsOpen.value ||
    isAutoLockOpen.value;
  if (e.ctrlKey && !e.altKey && !e.metaKey && (e.key === 'Tab' || e.code === 'Tab')) {
    if (anyGlobalModalOpen) return;
    e.preventDefault();
    const direction = e.shiftKey ? 'prev' : 'next';
    const curTab = sessionStore.activeTabId
      ? sessionStore.tabs.find(t => t.id === sessionStore.activeTabId)
      : null;
    if (curTab && curTab.type === 'dbms') {
      const ev = new CustomEvent('boba:dbms-switch-subtab', {
        cancelable: true,
        detail: { tabId: curTab.id, direction },
      });
      const notHandled = window.dispatchEvent(ev);
      if (!notHandled) return;
    }
    if (e.shiftKey) {
      sessionStore.prevTab();
    } else {
      sessionStore.nextTab();
    }
  } else if (e.ctrlKey && (e.key === '`' || e.code === 'Backquote')) {
    e.preventDefault();
    sessionStore.nextTab();
  } else if (e.ctrlKey && e.key === 'PageDown') {
    e.preventDefault();
    sessionStore.nextTab();
  } else if (e.ctrlKey && e.key === 'PageUp') {
    e.preventDefault();
    sessionStore.prevTab();
  } else if (e.altKey && e.key >= '1' && e.key <= '9') {
    e.preventDefault();
    sessionStore.selectTabByIndex(parseInt(e.key, 10) - 1);
  } else if (e.altKey && e.key === 'ArrowRight') {
    e.preventDefault();
    sessionStore.nextTab();
  } else if (e.altKey && e.key === 'ArrowLeft') {
    e.preventDefault();
    sessionStore.prevTab();
  } else if ((e.ctrlKey || e.metaKey) && (e.key === 't' || e.key === 'T' || e.key === 'n' || e.key === 'N')) {
    if (sessionStore.activeTabId) {
      const curTab = sessionStore.tabs.find(t => t.id === sessionStore.activeTabId);
      if (curTab && curTab.type === 'dbms') {
        e.preventDefault();
        window.dispatchEvent(new CustomEvent('boba:dbms-new-subtab', { detail: { tabId: curTab.id } }));
      }
    }
  } else if ((e.ctrlKey || e.metaKey) && (e.key === 'w' || e.key === 'W')) {
    if (!isSyncOpen.value && !isKeyManagerOpen.value && !isNewSessionOpen.value) {
      if (sessionStore.activeTabId) {
        e.preventDefault();
        const curTab = sessionStore.tabs.find(t => t.id === sessionStore.activeTabId);
        if (curTab) {
          if (e.shiftKey) {
            // Ctrl+Shift+W: Selalu menutup tab sesi utama teratas (termasuk sesi DBMS)
            handleCloseTab(curTab);
          } else if (curTab.type === 'dbms') {
            // Ctrl+W di DBMS: Menutup sub-tab query SQL yang sedang aktif di DBMS
            window.dispatchEvent(new CustomEvent('boba:dbms-close-subtab', { detail: { tabId: curTab.id } }));
          } else {
            // Ctrl+W di luar DBMS (SSH, SFTP, File): Menutup tab sesi utama
            handleCloseTab(curTab);
          }
        }
      }
    }
  }
}

async function handleLockVault() {
  /* Flush pending edits first so nothing typed since the last autosave is lost. */
  await vaultStore.persist(false);
  await vaultStore.lock();
}

async function checkUpdateSilently() {
  const autoCheck = localStorage.getItem('boba_auto_check_update');
  if (autoCheck === 'false') return;

  try {
    const info = await tauriBridge.checkAppUpdate();
    if (info && info.has_update) {
      hasUpdateAvailable.value = true;
      latestVersionAvailable.value = info.latest_version;
    }
  } catch (e) {
    // Silent fail on background check
    console.debug('Background update check failed:', e);
  }
}

function handleGlobalContextMenu(e: MouseEvent) {
  // Prevent browser default context menu unless target is an input or textarea
  const target = e.target as HTMLElement | null;
  if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) {
    return;
  }
  e.preventDefault();
}

let unlistenMonitoringReconnect: (() => void) | null = null;

async function handleMonitoringReconnectRequest(payload: {
  sessionId: string;
  configId?: string;
  hostTitle: string;
  windowLabel: string;
  force?: boolean;
}) {
  if (!payload?.windowLabel) return;
  const terminalTabs = sessionStore.tabs.filter(t => t.type === 'terminal');

  // 1. Exact tab ID match
  const exactTab = terminalTabs.find(t => t.id === payload.sessionId);
  if (exactTab) {
    if (exactTab.connected && !payload.force) {
      await tauriBridge.emitMonitoringReconnectResult(payload.windowLabel, {
        status: 'already_connected',
        sessionId: exactTab.id,
        title: exactTab.title,
      }).catch(() => {});
      return;
    }
    window.dispatchEvent(new CustomEvent('boba:ssh-reconnect-tab', {
      detail: { tabId: exactTab.id, force: Boolean(payload.force) },
    }));
    await tauriBridge.emitMonitoringReconnectResult(payload.windowLabel, {
      status: 'reconnecting',
      sessionId: exactTab.id,
      title: exactTab.title,
    }).catch(() => {});
    return;
  }

  // 2. Fallback: original tab was closed — look for another terminal tab to the same server
  const candidates = terminalTabs.filter(t => {
    if (payload.configId && t.sessionConfig?.id === payload.configId) return true;
    if (payload.hostTitle && t.title === payload.hostTitle) return true;
    const baseName = t.sessionConfig?.name || `${t.sessionConfig?.username}@${t.sessionConfig?.host}`;
    return Boolean(payload.hostTitle && baseName === payload.hostTitle);
  });
  const match = candidates.find(t => t.connected) || candidates[0];
  if (match) {
    if (!match.connected) {
      window.dispatchEvent(new CustomEvent('boba:ssh-reconnect-tab', {
        detail: { tabId: match.id, force: Boolean(payload.force) },
      }));
    }
    await tauriBridge.emitMonitoringReconnectResult(payload.windowLabel, {
      status: 'rebound',
      sessionId: match.id,
      title: match.title,
    }).catch(() => {});
    return;
  }

  await tauriBridge.emitMonitoringReconnectResult(payload.windowLabel, {
    status: 'tab_not_found',
  }).catch(() => {});
}

onMounted(() => {
  window.addEventListener('keydown', handleKeyDown, { capture: true });
  window.addEventListener('click', closeTabContextMenu);
  window.addEventListener('contextmenu', handleGlobalContextMenu);
  if (!isMonitoringWindow.value && !isInstallerWindow.value && !isDbDumpWindow.value && !isDbImportWindow.value && !isDbMigrateWindow.value) {
    queueStore.initListener();
    checkUpdateSilently();
    tauriBridge.onMonitoringReconnectRequest((payload) => {
      void handleMonitoringReconnectRequest(payload);
    }).then((unlisten) => {
      unlistenMonitoringReconnect = unlisten;
    }).catch(() => {});
  }
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown, { capture: true });
  window.removeEventListener('click', closeTabContextMenu);
  window.removeEventListener('contextmenu', handleGlobalContextMenu);
  if (unlistenMonitoringReconnect) {
    unlistenMonitoringReconnect();
    unlistenMonitoringReconnect = null;
  }
});

function handleOpenNewSession(folderId?: string) {
  sessionEditing.value = null;
  activeFolderId.value = folderId || null;
  isNewSessionOpen.value = true;
}

function handleOpenEditSession(session: SshSessionConfig) {
  sessionEditing.value = session;
  isNewSessionOpen.value = true;
}
</script>
