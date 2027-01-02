<template>
  <aside
    class="flex h-full select-none relative bg-boba-950"
    @click="closeContextMenu"
  >
    <!-- Left Activity Bar Rail (48px) -->
    <div class="w-12 bg-[#090c14] border-r border-boba-800 flex flex-col items-center py-2.5 justify-between shrink-0">
      <!-- Top Modes: Sessions / Databases / SFTP -->
      <div class="flex flex-col items-center space-y-2.5 w-full">
        <!-- Brand Logo -->
        <div class="p-1 mb-1 cursor-pointer" @click="$emit('open-update')" :title="`BOBA Desktop Suite v${currentAppVersion} (Klik untuk cek update)`">
          <img src="/logo-mark.svg" alt="BOBA" class="w-7 h-7 object-contain transition-opacity hover:opacity-70" />
        </div>

        <!-- Mode 1: SSH Sessions / Terminal -->
        <button
          @click="handleModeClick('sessions')"
          :class="[
            'w-9 h-9 flex items-center justify-center rounded-lg transition relative',
            activeMode === 'sessions' && !isCollapsed
              ? 'bg-boba-800 text-sky-400 shadow-md border border-sky-500/30'
              : 'text-slate-400 hover:text-slate-200 hover:bg-boba-850'
          ]"
          :title="activeMode === 'sessions' && !isCollapsed ? 'Klik untuk sembunyikan sidebar' : 'Sessions & Remote SSH'"
        >
          <Icon icon="lucide:terminal" class="w-5 h-5" />
          <span v-if="activeMode === 'sessions' && !isCollapsed" class="absolute left-0 top-2 bottom-2 w-1 bg-sky-400 rounded-r"></span>
        </button>

        <!-- Mode 2: Databases (DBMS) -->
        <button
          @click="handleModeClick('databases')"
          :class="[
            'w-9 h-9 flex items-center justify-center rounded-lg transition relative',
            activeMode === 'databases' && !isCollapsed
              ? 'bg-boba-800 text-sky-400 shadow-md border border-sky-500/30'
              : 'text-slate-400 hover:text-slate-200 hover:bg-boba-850'
          ]"
          :title="activeMode === 'databases' && !isCollapsed ? 'Klik untuk sembunyikan sidebar' : 'Databases (DBMS Client & ERD)'"
        >
          <Icon icon="lucide:database" class="w-5 h-5" />
          <span v-if="activeMode === 'databases' && !isCollapsed" class="absolute left-0 top-2 bottom-2 w-1 bg-sky-400 rounded-r"></span>
        </button>

        <!-- Mode 3: SFTP Manager -->
        <button
          @click="sessionStore.openSftpTab()"
          class="w-9 h-9 flex items-center justify-center rounded-lg text-slate-400 hover:text-sky-300 hover:bg-boba-850 transition"
          title="Buka SFTP Manager Dedicated"
        >
          <Icon icon="lucide:folder-sync" class="w-5 h-5" />
        </button>

        <!-- Mode 4: Fleet / Multi-Server Overview & Broadcast -->
        <button
          @click="sessionStore.openFleetTab()"
          :class="[
            'w-9 h-9 flex items-center justify-center rounded-lg transition relative',
            sessionStore.activeTab?.type === 'fleet'
              ? 'bg-boba-800 text-cyan-300 shadow-md border border-cyan-500/30'
              : 'text-slate-400 hover:text-cyan-300 hover:bg-boba-850'
          ]"
          title="Fleet Overview & Broadcast Command (Multi-Server)"
        >
          <Icon icon="lucide:layout-grid" class="w-5 h-5" />
          <span v-if="sessionStore.activeTab?.type === 'fleet'" class="absolute left-0 top-2 bottom-2 w-1 bg-cyan-400 rounded-r"></span>
        </button>
      </div>

      <!-- Bottom Tools: Keys, Security, Sync, Lock, Update -->
      <div class="flex flex-col items-center space-y-1.5 w-full">
        <!-- Update -->
        <button
          @click="$emit('open-update')"
          title="Periksa Update Aplikasi"
          class="w-8 h-8 flex items-center justify-center text-slate-400 hover:text-sky-400 hover:bg-boba-850 rounded-md transition relative"
        >
          <Icon icon="lucide:rocket" class="w-4 h-4" />
          <span v-if="hasUpdateAvailable" class="absolute top-1 right-1 w-2 h-2 rounded-full bg-sky-400 animate-ping"></span>
        </button>

        <!-- SSH Key Vault -->
        <button
          @click="$emit('open-keys')"
          title="Proteksi Kunci SSH (E2EE)"
          class="w-8 h-8 flex items-center justify-center text-slate-400 hover:text-amber-400 hover:bg-boba-850 rounded-md transition"
        >
          <Icon icon="lucide:key" class="w-4 h-4" />
        </button>

        <!-- Security Master Password -->
        <button
          @click="$emit('open-change-password')"
          title="Master Password (E2EE)"
          class="w-8 h-8 flex items-center justify-center text-slate-400 hover:text-sky-400 hover:bg-boba-850 rounded-md transition"
        >
          <Icon icon="lucide:shield-check" class="w-4 h-4" />
        </button>

        <!-- Cloud Sync -->
        <button
          @click="$emit('open-sync')"
          :title="syncStore.token ? `Logged in: ${syncStore.userEmail}` : 'Cloud Sync'"
          class="w-8 h-8 flex items-center justify-center text-slate-400 hover:text-slate-200 hover:bg-boba-850 rounded-md transition"
        >
          <Icon icon="lucide:cloud" :class="['w-4 h-4', syncStore.token ? 'text-emerald-400' : 'text-slate-400']" />
        </button>

        <!-- Lock Vault -->
        <button
          @click="vaultStore.lock"
          title="Kunci Proteksi Data (Ctrl+Shift+L)"
          class="w-8 h-8 flex items-center justify-center text-slate-400 hover:text-rose-400 hover:bg-boba-850 rounded-md transition"
        >
          <Icon icon="lucide:lock" class="w-4 h-4" />
        </button>
      </div>
    </div>

    <!-- Main Sidebar Drawer (w-64) -->
    <div v-show="!isCollapsed" class="w-64 bg-boba-900 border-r border-boba-800 flex flex-col h-full animate-in slide-in-from-left-2 duration-150">
      <!-- ================= PANEL 1: SESSIONS & SSH ================= -->
      <template v-if="activeMode === 'sessions'">
        <!-- Action Toolbar (Add Session / Folder) -->
        <div class="px-3 py-2 flex items-center justify-between gap-1 border-b border-boba-800 text-xs">
          <div class="flex items-center gap-1.5 min-w-0">
            <Icon icon="lucide:server" class="w-3.5 h-3.5 text-sky-400 shrink-0" />
            <span class="text-[11px] font-semibold uppercase tracking-wider text-slate-300 truncate">Sessions</span>
          </div>
          <div class="flex items-center gap-0.5 shrink-0">
            <button
              @click="promptNewFolder"
              title="Buat Folder Baru"
              aria-label="Buat Folder Baru"
              class="w-6 h-6 flex items-center justify-center rounded text-slate-400 hover:text-amber-300 hover:bg-boba-800 transition"
            >
              <Icon icon="lucide:folder-plus" class="w-3.5 h-3.5" />
            </button>
            <button
              @click="$emit('new-session')"
              title="Sesi SSH Baru"
              aria-label="Sesi SSH Baru"
              class="w-6 h-6 flex items-center justify-center rounded text-boba-accent hover:text-white hover:bg-boba-accent transition"
            >
              <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            </button>
            <button
              @click="isCollapsed = true"
              title="Sembunyikan Sidebar (Ctrl+B)"
              aria-label="Sembunyikan Sidebar"
              class="w-6 h-6 flex items-center justify-center rounded text-slate-400 hover:text-slate-200 hover:bg-boba-800 transition"
            >
              <Icon icon="lucide:panel-left-close" class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <!-- Search / Filter Sessions -->
        <div class="px-2.5 py-2 border-b border-boba-800">
          <input
            v-model="searchQuery"
            type="text"
            placeholder="Filter sessions..."
            class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-2.5 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none transition font-sans"
          />
        </div>

        <!-- Session Hierarchy Tree (Supports Drag and Drop) -->
        <div
          ref="treeContainer"
          class="flex-1 overflow-y-auto p-2 space-y-1 text-xs font-sans"
          data-unorg-zone
        >
          <div v-if="filteredFolders.length === 0 && unorganizedSessions.length === 0" class="p-6 text-center text-slate-500">
            No sessions found. Click "+ Session" to add.
          </div>

          <!-- Folders -->
          <div
            v-for="folder in filteredFolders"
            :key="folder.id"
            class="space-y-0.5"
            :data-folder-id="folder.id"
          >
            <!-- Folder Header Card -->
            <div
              @contextmenu.prevent="openFolderContextMenu($event, folder)"
              @pointerdown="onPointerDownFolder($event, folder)"
              :class="[
                'flex items-center justify-between px-2 py-1.5 rounded-md cursor-pointer group transition select-none relative',
                dragOverFolderId === folder.id ? 'bg-sky-950/70 border border-sky-500/60 shadow-sm' : 'hover:bg-boba-800/80',
                draggingFolderId === folder.id ? 'opacity-40' : ''
              ]"
            >
              <!-- Folder Insertion Drop Indicators -->
              <div
                v-if="dragOverFolderTargetId === folder.id && dragOverFolderPos === 'top'"
                class="absolute -top-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>
              <div
                v-if="dragOverFolderTargetId === folder.id && dragOverFolderPos === 'bottom'"
                class="absolute -bottom-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>

              <div
                class="flex items-center space-x-2 truncate mr-2"
                @click="toggleFolder(folder.id)"
              >
                <span class="text-slate-500 text-[10px] transform transition-transform duration-150 inline-block w-3 text-center">
                  {{ isFolderExpanded(folder.id, !!searchQuery.trim()) ? '▼' : '▶' }}
                </span>
                <span class="text-slate-400 group-hover:text-amber-400 transition-colors">
                  <Icon icon="lucide:folder" class="w-3.5 h-3.5 inline" />
                </span>
                <span class="font-medium text-slate-200 truncate">{{ folder.name }}</span>
                <span class="text-[10px] text-slate-500 font-mono">({{ getSessionsInFolder(folder.id).length }})</span>
              </div>

              <!-- Folder Actions -->
              <div class="opacity-0 group-hover:opacity-100 flex items-center space-x-1 shrink-0 transition-opacity">
                <button
                  @click.stop="promptRenameFolder(folder)"
                  title="Rename folder"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-slate-200 text-xs transition"
                >
                  ✎
                </button>
                <button
                  @click.stop="deleteFolder(folder)"
                  title="Delete folder (Sessions will be unorganized)"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-rose-950/60 text-slate-400 hover:text-rose-400 text-xs transition"
                >
                  ✕
                </button>
              </div>
            </div>

            <!-- Folder Sessions List -->
            <div
              v-show="isFolderExpanded(folder.id, !!searchQuery.trim())"
              class="pl-4 space-y-0.5 border-l border-boba-800/80 ml-3.5 my-0.5"
            >
              <div
                v-if="getSessionsInFolder(folder.id).length === 0"
                class="py-1 px-2 text-[11px] text-slate-500 italic"
              >
                Empty folder
              </div>

              <div
                v-for="session in getSessionsInFolder(folder.id)"
                :key="session.id"
                :data-session-id="session.id"
                :data-parent-folder="folder.id"
                @dblclick="connectSession(session)"
                @contextmenu.prevent="openSessionContextMenu($event, session)"
                @pointerdown="onPointerDownSession($event, session)"
                :class="[
                  'flex items-center justify-between px-2 py-1.5 rounded-md cursor-pointer group transition select-none relative',
                  draggingSessionId === session.id ? 'opacity-40' : 'hover:bg-boba-800/80',
                  sessionStore.activeTab?.sessionConfig?.id === session.id ? 'bg-boba-800 text-sky-300 font-medium' : 'text-slate-300'
                ]"
              >
                <!-- Insertion Drop Line Indicators -->
                <div
                  v-if="dragOverSessionId === session.id && dragOverSessionPos === 'top'"
                  class="absolute -top-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
                ></div>
                <div
                  v-if="dragOverSessionId === session.id && dragOverSessionPos === 'bottom'"
                  class="absolute -bottom-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
                ></div>

                <div class="flex items-center space-x-2 truncate mr-1.5">
                  <span class="w-1.5 h-1.5 rounded-full bg-slate-600 group-hover:bg-sky-400 shrink-0 transition-colors"></span>
                  <span class="truncate text-[12px]">{{ session.name }}</span>
                </div>

                <div class="opacity-0 group-hover:opacity-100 flex items-center space-x-1 shrink-0 transition-opacity">
                  <button
                    @click.stop="$emit('edit-session', session)"
                    title="Edit session"
                    class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-slate-200 text-xs transition"
                  >
                    ✎
                  </button>
                  <button
                    @click.stop="deleteSession(session)"
                    title="Delete session"
                    class="w-5 h-5 flex items-center justify-center rounded hover:bg-rose-950/60 text-slate-400 hover:text-rose-400 text-xs transition"
                  >
                    ✕
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- Unorganized Sessions -->
          <div v-if="unorganizedSessions.length > 0" class="pt-1.5 space-y-0.5">
            <div
              v-if="filteredFolders.length > 0"
              class="px-2 py-1 text-[10px] font-semibold tracking-wider text-slate-500 uppercase"
            >
              Ungrouped
            </div>

            <div
              v-for="session in unorganizedSessions"
              :key="session.id"
              :data-session-id="session.id"
              @dblclick="connectSession(session)"
              @contextmenu.prevent="openSessionContextMenu($event, session)"
              @pointerdown="onPointerDownSession($event, session)"
              :class="[
                'flex items-center justify-between px-2 py-1.5 rounded-md cursor-pointer group transition select-none relative',
                draggingSessionId === session.id ? 'opacity-40' : 'hover:bg-boba-800/80',
                sessionStore.activeTab?.sessionConfig?.id === session.id ? 'bg-boba-800 text-sky-300 font-medium' : 'text-slate-300'
              ]"
            >
              <!-- Insertion Drop Line Indicators -->
              <div
                v-if="dragOverSessionId === session.id && dragOverSessionPos === 'top'"
                class="absolute -top-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>
              <div
                v-if="dragOverSessionId === session.id && dragOverSessionPos === 'bottom'"
                class="absolute -bottom-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>

              <div class="flex items-center space-x-2 truncate mr-1.5">
                <span class="w-1.5 h-1.5 rounded-full bg-slate-600 group-hover:bg-sky-400 shrink-0 transition-colors"></span>
                <span class="truncate text-[12px]">{{ session.name }}</span>
              </div>

              <div class="opacity-0 group-hover:opacity-100 flex items-center space-x-1 shrink-0 transition-opacity">
                <button
                  @click.stop="$emit('edit-session', session)"
                  title="Edit session"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-slate-200 text-xs transition"
                >
                  ✎
                </button>
                <button
                  @click.stop="deleteSession(session)"
                  title="Delete session"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-rose-950/60 text-slate-400 hover:text-rose-400 text-xs transition"
                >
                  ✕
                </button>
              </div>
            </div>
          </div>
        </div>
      </template>

      <!-- ================= PANEL 2: DATABASES (DBMS) ================= -->
      <template v-else-if="activeMode === 'databases'">
        <!-- Action Toolbar for DB -->
        <div class="px-3 py-2 flex items-center justify-between gap-1 border-b border-boba-800 text-xs">
          <div class="flex items-center gap-1.5 min-w-0">
            <Icon icon="lucide:database" class="w-3.5 h-3.5 text-emerald-400 shrink-0" />
            <span class="text-[11px] font-semibold uppercase tracking-wider text-slate-300 truncate">Databases</span>
            <span class="text-[10px] text-slate-500 font-mono shrink-0">({{ dbmsStore.databases.length }})</span>
          </div>
          <div class="flex items-center gap-0.5 shrink-0">
            <button
              @click="promptNewDbFolder"
              title="Buat Folder Database"
              aria-label="Buat Folder Database"
              class="w-6 h-6 flex items-center justify-center rounded text-slate-400 hover:text-amber-300 hover:bg-boba-800 transition"
            >
              <Icon icon="lucide:folder-plus" class="w-3.5 h-3.5" />
            </button>
            <button
              @click="dbmsStore.openNewModal()"
              title="Koneksi Database Baru"
              aria-label="Koneksi Database Baru"
              class="w-6 h-6 flex items-center justify-center rounded text-emerald-400 hover:text-white hover:bg-emerald-600 transition"
            >
              <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            </button>
            <button
              @click="isCollapsed = true"
              title="Sembunyikan Sidebar (Ctrl+B)"
              aria-label="Sembunyikan Sidebar"
              class="w-6 h-6 flex items-center justify-center rounded text-slate-400 hover:text-slate-200 hover:bg-boba-800 transition"
            >
              <Icon icon="lucide:panel-left-close" class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <!-- Search / Filter Databases -->
        <div class="px-2.5 py-2 border-b border-boba-800">
          <input
            v-model="dbSearchQuery"
            type="text"
            placeholder="Filter databases..."
            class="w-full bg-boba-950 border border-boba-700 focus:border-emerald-500 rounded-lg px-2.5 py-1.5 text-xs text-slate-200 placeholder-slate-500 focus:outline-none transition font-sans"
          />
        </div>

        <!-- Database Connections Hierarchy List (Supports Drag and Drop) -->
        <div
          ref="dbTreeContainer"
          class="flex-1 overflow-y-auto p-2 space-y-1 text-xs font-sans"
          data-unorg-zone
        >
          <div v-if="filteredDbFolders.length === 0 && unorganizedDatabases.length === 0" class="p-6 text-center text-slate-500 text-xs">
            <div class="mb-2">Belum ada koneksi database.</div>
            <button
              @click="dbmsStore.openNewModal()"
              class="px-3 py-1.5 bg-boba-800 hover:bg-boba-750 text-emerald-300 rounded text-xs transition border border-boba-700"
            >
              + Tambah Database
            </button>
          </div>

          <!-- DB Folders -->
          <div
            v-for="folder in filteredDbFolders"
            :key="folder.id"
            class="space-y-0.5 mb-1"
            :data-folder-id="folder.id"
          >
            <!-- DB Folder Header -->
            <div
              @contextmenu.prevent="openFolderContextMenu($event, folder)"
              @pointerdown="onPointerDownFolder($event, folder)"
              :class="[
                'flex items-center justify-between px-2 py-1.5 rounded-md cursor-pointer group transition select-none relative',
                dragOverFolderId === folder.id ? 'bg-sky-950/70 border border-sky-500/60 shadow-sm' : 'hover:bg-boba-800/80',
                draggingFolderId === folder.id ? 'opacity-40' : ''
              ]"
            >
              <!-- Folder Insertion Drop Indicators -->
              <div
                v-if="dragOverFolderTargetId === folder.id && dragOverFolderPos === 'top'"
                class="absolute -top-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>
              <div
                v-if="dragOverFolderTargetId === folder.id && dragOverFolderPos === 'bottom'"
                class="absolute -bottom-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>

              <div
                class="flex items-center space-x-2 truncate mr-2"
                @click="toggleFolder(folder.id)"
              >
                <span class="text-slate-500 text-[10px] transform transition-transform duration-150 inline-block w-3 text-center">
                  {{ isFolderExpanded(folder.id, !!dbSearchQuery.trim()) ? '▼' : '▶' }}
                </span>
                <span class="text-slate-400 group-hover:text-amber-400 transition-colors">
                  <Icon icon="lucide:folder" class="w-3.5 h-3.5 inline" />
                </span>
                <span class="font-medium text-slate-200 truncate">{{ folder.name }}</span>
                <span class="text-[10px] text-slate-500 font-mono">({{ getDatabasesInFolder(folder.id).length }})</span>
              </div>

              <div class="opacity-0 group-hover:opacity-100 flex items-center space-x-1 shrink-0 transition-opacity">
                <button
                  @click.stop="dbmsStore.openNewModal(folder.id)"
                  title="Tambah Database di Folder Ini"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-emerald-300 text-xs transition"
                >
                  +
                </button>
                <button
                  @click.stop="promptRenameFolder(folder)"
                  title="Rename folder"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-slate-200 text-xs transition"
                >
                  ✎
                </button>
                <button
                  @click.stop="deleteFolder(folder)"
                  title="Delete folder"
                  class="w-5 h-5 flex items-center justify-center rounded hover:bg-rose-950/60 text-slate-400 hover:text-rose-400 text-xs transition"
                >
                  ✕
                </button>
              </div>
            </div>

            <!-- Databases in Folder -->
            <div
              v-show="isFolderExpanded(folder.id, !!dbSearchQuery.trim())"
              class="pl-3.5 space-y-1 border-l border-boba-800/80 ml-3.5 my-1"
            >
              <div
                v-if="getDatabasesInFolder(folder.id).length === 0"
                class="py-1 px-2 text-[11px] text-slate-500 italic"
              >
                Folder kosong
              </div>

              <div
                v-for="db in getDatabasesInFolder(folder.id)"
                :key="db.id"
                :data-db-id="db.id"
                :data-parent-folder="folder.id"
                @dblclick="dbmsStore.connectDatabase(db)"
                @contextmenu.prevent="openDbContextMenu($event, db)"
                @pointerdown="onPointerDownDb($event, db)"
                :class="[
                  'p-2 bg-boba-950/70 border border-boba-800 rounded-lg cursor-pointer group transition select-none flex flex-col space-y-1 relative',
                  draggingDbId === db.id ? 'opacity-40' : 'hover:bg-boba-800/80 hover:border-sky-500/40'
                ]"
                :title="`Double click untuk membuka DBMS Manager (${db.engine.toUpperCase()})`"
              >
                <!-- Insertion Drop Line Indicators -->
                <div
                  v-if="dragOverDbId === db.id && dragOverDbPos === 'top'"
                  class="absolute -top-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
                ></div>
                <div
                  v-if="dragOverDbId === db.id && dragOverDbPos === 'bottom'"
                  class="absolute -bottom-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
                ></div>

                <div class="flex items-center justify-between">
                  <div class="flex items-center space-x-1.5 truncate mr-1">
                    <span v-if="db.color" class="w-2 h-2 rounded-full shrink-0" :class="getDbColorClass(db.color)"></span>
                    <Icon :icon="getDbIcon(db.engine)" class="w-3.5 h-3.5 shrink-0" />
                    <span class="text-slate-200 font-bold truncate text-[11px] font-mono">{{ db.name }}</span>
                  </div>

                  <div class="opacity-0 group-hover:opacity-100 flex items-center space-x-1 shrink-0 transition-opacity">
                    <button
                      @click.stop="dbmsStore.openEditModal(db)"
                      title="Edit database connection"
                      class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-slate-200 text-xs transition"
                    >
                      ✎
                    </button>
                    <button
                      @click.stop="handleDeleteDb(db)"
                      title="Delete database connection"
                      class="w-5 h-5 flex items-center justify-center rounded hover:bg-rose-950/60 text-slate-400 hover:text-rose-400 text-xs transition"
                    >
                      ✕
                    </button>
                  </div>
                </div>

                <div class="flex items-center justify-between text-[10px] text-slate-400 font-mono">
                  <span class="truncate text-[10px]">{{ db.engine.toUpperCase() }} • {{ db.host || 'Local' }}:{{ db.port || 3306 }}</span>
                  <button
                    @click.stop="dbmsStore.connectDatabase(db)"
                    class="px-1.5 py-0.2 bg-sky-950 hover:bg-sky-800 text-sky-300 rounded border border-sky-800/60 text-[9px] transition"
                  >
                    Buka
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- Unorganized / Root Databases -->
          <div v-if="unorganizedDatabases.length > 0" class="pt-1 space-y-1">
            <div
              v-if="filteredDbFolders.length > 0"
              class="px-2 py-0.5 text-[10px] font-semibold tracking-wider text-slate-500 uppercase"
            >
              Ungrouped
            </div>

            <div
              v-for="db in unorganizedDatabases"
              :key="db.id"
              :data-db-id="db.id"
              @dblclick="dbmsStore.connectDatabase(db)"
              @contextmenu.prevent="openDbContextMenu($event, db)"
              @pointerdown="onPointerDownDb($event, db)"
              :class="[
                'p-2.5 bg-boba-950/60 border border-boba-800 rounded-lg cursor-pointer group transition select-none flex flex-col space-y-1.5 relative',
                draggingDbId === db.id ? 'opacity-40' : 'hover:bg-boba-800/80 hover:border-sky-500/40'
              ]"
              :title="`Double click untuk membuka DBMS Manager (${db.engine.toUpperCase()})`"
            >
              <!-- Insertion Drop Line Indicators -->
              <div
                v-if="dragOverDbId === db.id && dragOverDbPos === 'top'"
                class="absolute -top-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>
              <div
                v-if="dragOverDbId === db.id && dragOverDbPos === 'bottom'"
                class="absolute -bottom-1 left-0 right-0 h-0.5 bg-sky-400 rounded-full z-20 pointer-events-none shadow-[0_0_8px_#38bdf8]"
              ></div>

              <!-- Top Row: Icon, Name, Actions -->
              <div class="flex items-center justify-between">
                <div class="flex items-center space-x-2 truncate mr-1">
                  <span v-if="db.color" class="w-2 h-2 rounded-full shrink-0" :class="getDbColorClass(db.color)"></span>
                  <Icon :icon="getDbIcon(db.engine)" class="w-4 h-4 shrink-0" />
                  <span class="text-slate-200 font-bold truncate text-[12px] font-mono">{{ db.name }}</span>
                </div>

                <div class="opacity-0 group-hover:opacity-100 flex items-center space-x-1 shrink-0 transition-opacity">
                  <button
                    @click.stop="dbmsStore.openEditModal(db)"
                    title="Edit database connection"
                    class="w-5 h-5 flex items-center justify-center rounded hover:bg-boba-700 text-slate-400 hover:text-slate-200 text-xs transition"
                  >
                    ✎
                  </button>
                  <button
                    @click.stop="handleDeleteDb(db)"
                    title="Delete database connection"
                    class="w-5 h-5 flex items-center justify-center rounded hover:bg-rose-950/60 text-slate-400 hover:text-rose-400 text-xs transition"
                  >
                    ✕
                  </button>
                </div>
              </div>

              <!-- Details Row -->
              <div class="flex items-center justify-between text-[10px] text-slate-400 font-mono">
                <span class="truncate">{{ db.engine.toUpperCase() }} • {{ db.host || 'Local' }}:{{ db.port || 3306 }}</span>
                <button
                  @click.stop="dbmsStore.connectDatabase(db)"
                  class="px-1.5 py-0.5 bg-sky-950 hover:bg-sky-800 text-sky-300 rounded border border-sky-800/60 text-[10px] transition"
                >
                  Buka
                </button>
              </div>
            </div>
          </div>
        </div>
      </template>
    </div>

    <!-- Drag Ghost Indicator -->
    <div
      v-if="dragGhost"
      class="pointer-events-none fixed z-[10000] flex items-center space-x-2 bg-[#1b2230] border border-sky-500/70 shadow-2xl rounded-md px-3 py-1.5 text-xs font-mono text-slate-100"
      :style="{ left: `${dragGhost.x}px`, top: `${dragGhost.y}px`, transform: 'translate(-50%, -130%)' }"
    >
      <span>{{ dragGhost.type === 'folder' ? '📁' : (dragGhost.type === 'db' ? '🗄️' : '>') }}</span>
      <span class="truncate max-w-[200px]">{{ dragGhost.label }}</span>
    </div>

    <!-- Custom Session Context Menu -->
    <div
      v-if="contextMenu.show"
      class="fixed z-[9999] bg-[#141721] border border-[#2e3748] rounded-lg shadow-2xl p-1 w-52 text-xs font-sans text-slate-200 select-none backdrop-blur-md animate-in fade-in zoom-in-95 duration-100"
      :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
      @click.stop
    >
      <!-- Session Menu Items -->
      <template v-if="contextMenu.type === 'session' && contextMenu.session">
        <button
          @click="handleContextConnect(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:terminal" class="w-3.5 h-3.5" />
          <span>Connect Terminal</span>
        </button>

        <button
          @click="handleContextOpenSftp(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:folder-sync" class="w-3.5 h-3.5" />
          <span>Open SFTP Manager</span>
        </button>

        <button
          @click="handleContextCut(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:scissors" class="w-3.5 h-3.5" />
          <span>Cut (Move)</span>
        </button>

        <button
          @click="handleContextCopy(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:copy" class="w-3.5 h-3.5" />
          <span>Copy</span>
        </button>

        <button
          @click="handleContextDuplicate(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:copy-plus" class="w-3.5 h-3.5" />
          <span>Duplicate</span>
        </button>

        <div class="h-px bg-[#2e3748] my-1"></div>

        <button
          @click="handleContextEdit(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
          <span>Edit</span>
        </button>

        <button
          @click="handleContextDeleteSession(contextMenu.session)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-rose-600 hover:text-white text-rose-400 transition"
        >
          <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
          <span>Delete</span>
        </button>
      </template>

      <!-- Folder Menu Items -->
      <template v-else-if="contextMenu.type === 'folder' && contextMenu.folder">
        <button
          v-if="contextMenu.folder.type === 'db'"
          @click="handleContextNewDbInFolder(contextMenu.folder)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition text-emerald-400"
        >
          <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
          <span>Tambah Database Baru</span>
        </button>

        <button
          v-else
          @click="handleContextNewSessionInFolder(contextMenu.folder)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
          <span>New Session Inside</span>
        </button>

        <button
          v-if="clipboard"
          @click="handleContextPasteIntoFolder(contextMenu.folder)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white text-sky-400 transition"
        >
          <Icon icon="lucide:clipboard-paste" class="w-3.5 h-3.5" />
          <span>Paste {{ clipboard.type === 'session' ? 'Session' : (clipboard.type === 'db' ? 'Database' : 'Folder') }}</span>
        </button>

        <button
          @click="handleContextRenameFolder(contextMenu.folder)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
          <span>Rename Folder</span>
        </button>

        <div class="h-px bg-[#2e3748] my-1"></div>

        <button
          @click="handleContextDeleteFolder(contextMenu.folder)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-rose-600 hover:text-white text-rose-400 transition"
        >
          <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
          <span>Delete Folder</span>
        </button>
      </template>

      <!-- Database Menu Items -->
      <template v-else-if="contextMenu.type === 'db' && contextMenu.db">
        <button
          @click="handleContextConnectDb(contextMenu.db)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:database" class="w-3.5 h-3.5 text-emerald-400" />
          <span>Buka DBMS Manager</span>
        </button>

        <button
          @click="handleContextCutDb(contextMenu.db)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:scissors" class="w-3.5 h-3.5" />
          <span>Cut (Move)</span>
        </button>

        <button
          @click="handleContextCopyDb(contextMenu.db)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:copy" class="w-3.5 h-3.5" />
          <span>Copy</span>
        </button>

        <button
          @click="handleContextDuplicateDb(contextMenu.db)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:copy-plus" class="w-3.5 h-3.5" />
          <span>Duplicate</span>
        </button>

        <div class="h-px bg-[#2e3748] my-1"></div>

        <button
          @click="handleContextEditDb(contextMenu.db)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
        >
          <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
          <span>Edit Connection</span>
        </button>

        <button
          @click="handleContextDeleteDb(contextMenu.db)"
          class="w-full flex items-center space-x-2 px-2.5 py-1.5 rounded hover:bg-rose-600 hover:text-white text-rose-400 transition"
        >
          <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
          <span>Delete Connection</span>
        </button>
      </template>
    </div>
  </aside>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useSyncStore } from '../stores/syncStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useUpdater } from '../composables/useUpdater.js';
import { useDbmsStore } from '../stores/dbmsStore.js';
import type { SshSessionConfig, Folder, DbConnectionConfig } from '../types/index.js';

defineProps<{
  hasUpdateAvailable?: boolean;
}>();

const emit = defineEmits(['new-session', 'edit-session', 'open-sync', 'open-keys', 'open-change-password', 'open-update']);

const vaultStore = useVaultStore();
/** Version shown in the logo tooltip, from the updater module. */
const { currentAppVersion } = useUpdater();
const syncStore = useSyncStore();
const sessionStore = useSessionStore();
const dialogStore = useDialogStore();
const dbmsStore = useDbmsStore();

// Sidebar Modes: 'sessions' | 'databases'
const activeMode = ref<'sessions' | 'databases'>('sessions');
const isCollapsed = ref(false);

function handleModeClick(mode: 'sessions' | 'databases') {
  if (activeMode.value === mode) {
    isCollapsed.value = !isCollapsed.value;
  } else {
    activeMode.value = mode;
    isCollapsed.value = false;
  }
}

function handleKeyDown(e: KeyboardEvent) {
  if (e.ctrlKey && (e.key === 'b' || e.key === 'B')) {
    e.preventDefault();
    isCollapsed.value = !isCollapsed.value;
  }
}

const searchQuery = ref('');
const dbSearchQuery = ref('');

/* Collapse state is session-only. Persisting it put a write on every folder
   click, and it was the straw that broke once the origin hit its storage quota.
   Folders start closed by default on launch for both SSH and DBMS sidebars. */
const expandedFolders = ref<Record<string, boolean>>({});

function isFolderExpanded(folderId: string, forceOpen = false): boolean {
  return forceOpen || Boolean(expandedFolders.value[folderId]);
}

function toggleFolder(folderId: string) {
  // Replace the object rather than mutating it: assigning a property on a ref's
  // `.value` does not trigger reactivity.
  expandedFolders.value = { ...expandedFolders.value, [folderId]: !expandedFolders.value[folderId] };
}

function getDbIcon(engine?: string): string {
  switch (engine?.toLowerCase()) {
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

async function handleDeleteDb(db: DbConnectionConfig) {
  const confirmed = await dialogStore.confirm({
    title: `Hapus Koneksi "${db.name}"?`,
    description: 'Koneksi database ini akan dihapus dari proteksi data Anda.',
    confirmText: 'Hapus Database',
    isDestructive: true,
  });
  if (confirmed) {
    await dbmsStore.removeDatabase(db.id);
  }
}

// Drag and Drop States (Pointer-based, works reliably in WebView2)
const dragType = ref<'session' | 'db' | 'folder' | null>(null);
const draggingSessionId = ref<string | null>(null);
const draggingDbId = ref<string | null>(null);
const draggingFolderId = ref<string | null>(null);

const dragOverFolderId = ref<string | null>(null);
const dragOverFolderTargetId = ref<string | null>(null);
const dragOverFolderPos = ref<'top' | 'bottom' | null>(null);

const dragOverSessionId = ref<string | null>(null);
const dragOverSessionPos = ref<'top' | 'bottom' | null>(null);

const dragOverDbId = ref<string | null>(null);
const dragOverDbPos = ref<'top' | 'bottom' | null>(null);

const dragOverRoot = ref(false);

const dragGhost = ref<{
  type: 'session' | 'db' | 'folder';
  id: string;
  label: string;
  x: number;
  y: number;
} | null>(null);

// Pointer drag tracking
let dragStartX = 0;
let dragStartY = 0;
let isDragging = false;
let pendingDragItem: { type: 'session' | 'db' | 'folder'; item: any } | null = null;

// Clipboard State for Cut/Copy/Paste
const clipboard = ref<{
  action: 'cut' | 'copy';
  type: 'session' | 'db' | 'folder';
  data: SshSessionConfig | DbConnectionConfig | Folder;
} | null>(null);

// Context Menu State
const contextMenu = ref<{
  show: boolean;
  x: number;
  y: number;
  type: 'session' | 'db' | 'folder' | null;
  session?: SshSessionConfig;
  db?: DbConnectionConfig;
  folder?: Folder;
}>({
  show: false,
  x: 0,
  y: 0,
  type: null,
});

// Computed Filters
const filteredFolders = computed(() => {
  const folders = (vaultStore.vault.folders || []).filter(f => !f.type || f.type === 'session');
  if (!searchQuery.value.trim()) return folders;
  const q = searchQuery.value.toLowerCase();

  return folders.filter(f => {
    if (f.name.toLowerCase().includes(q)) return true;
    const folderSessions = vaultStore.vault.sessions.filter(s => s.folder_id === f.id);
    return folderSessions.some(s => s.name.toLowerCase().includes(q) || s.host.toLowerCase().includes(q));
  });
});

const unorganizedSessions = computed(() => {
  const validFolderIds = new Set((vaultStore.vault.folders || []).filter(f => !f.type || f.type === 'session').map(f => f.id));
  const sessions = (vaultStore.vault.sessions || []).filter(s => !s.folder_id || !validFolderIds.has(s.folder_id));
  if (!searchQuery.value.trim()) return sessions;
  const q = searchQuery.value.toLowerCase();
  return sessions.filter(s => s.name.toLowerCase().includes(q) || s.host.toLowerCase().includes(q));
});

function getSessionsInFolder(folderId: string) {
  const sessions = (vaultStore.vault.sessions || []).filter(s => s.folder_id === folderId);
  if (!searchQuery.value.trim()) return sessions;
  const q = searchQuery.value.toLowerCase();
  return sessions.filter(s => s.name.toLowerCase().includes(q) || s.host.toLowerCase().includes(q));
}

// Database Folders and Grouping
const filteredDbFolders = computed(() => {
  const folders = (vaultStore.vault.folders || []).filter(f => f.type === 'db');
  if (!dbSearchQuery.value.trim()) return folders;
  const q = dbSearchQuery.value.toLowerCase();
  return folders.filter(f => {
    if (f.name.toLowerCase().includes(q)) return true;
    const folderDbs = (vaultStore.vault.databases || []).filter(d => d.folder_id === f.id);
    return folderDbs.some(d => d.name.toLowerCase().includes(q) || (d.host && d.host.toLowerCase().includes(q)));
  });
});

const unorganizedDatabases = computed(() => {
  const validFolderIds = new Set((vaultStore.vault.folders || []).filter(f => f.type === 'db').map(f => f.id));
  const dbs = (vaultStore.vault.databases || []).filter(d => !d.folder_id || !validFolderIds.has(d.folder_id));
  if (!dbSearchQuery.value.trim()) return dbs;
  const q = dbSearchQuery.value.toLowerCase();
  return dbs.filter(d => d.name.toLowerCase().includes(q) || (d.host && d.host.toLowerCase().includes(q)));
});

function getDatabasesInFolder(folderId: string) {
  const dbs = (vaultStore.vault.databases || []).filter(d => d.folder_id === folderId);
  if (!dbSearchQuery.value.trim()) return dbs;
  const q = dbSearchQuery.value.toLowerCase();
  return dbs.filter(d => d.name.toLowerCase().includes(q) || (d.host && d.host.toLowerCase().includes(q)));
}

async function promptNewDbFolder() {
  const folderName = await dialogStore.prompt({
    title: 'Buat Folder Database Baru',
    description: 'Masukkan nama folder untuk mengelompokkan koneksi database:',
    placeholder: 'Nama folder (misal: Production, Staging, Cache)',
    confirmText: 'Buat Folder',
  });

  if (folderName && folderName.trim()) {
    await vaultStore.addFolder(folderName.trim(), null, 'db');
  }
}

const colorClassMap: Record<string, string> = {
  emerald: 'bg-emerald-400 shadow-[0_0_6px_rgba(52,211,153,0.6)]',
  sky: 'bg-sky-400 shadow-[0_0_6px_rgba(56,189,248,0.6)]',
  amber: 'bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.6)]',
  rose: 'bg-rose-400 shadow-[0_0_6px_rgba(251,113,133,0.6)]',
  purple: 'bg-purple-400 shadow-[0_0_6px_rgba(192,132,252,0.6)]',
  indigo: 'bg-indigo-400 shadow-[0_0_6px_rgba(129,140,248,0.6)]',
  cyan: 'bg-cyan-400 shadow-[0_0_6px_rgba(34,211,238,0.6)]',
};

function getDbColorClass(color?: string) {
  return color && colorClassMap[color] ? colorClassMap[color] : '';
}

function renameFolder(folderId: string, name: string) {
  const folder = vaultStore.vault.folders.find(item => item.id === folderId);
  if (!folder) return;
  folder.name = name;
  void vaultStore.persist(true);
}

function storeDeleteFolder(folderId: string) {
  void vaultStore.removeFolder(folderId);
}

function storeDeleteSession(sessionId: string) {
  void vaultStore.removeSession(sessionId);
}

function moveSessionToFolder(sessionId: string, folderId: string | null) {
  const session = vaultStore.vault.sessions.find(item => item.id === sessionId);
  if (!session) return;
  session.folder_id = folderId;
  void vaultStore.persist(true);
}

function moveDbToFolder(dbId: string, folderId: string | null) {
  if (!vaultStore.vault.databases) return;
  const db = vaultStore.vault.databases.find(item => item.id === dbId);
  if (!db) return;
  db.folder_id = folderId;
  void vaultStore.persist(true);
}

function reorderSession(sessionId: string, targetSessionId: string, position: 'top' | 'bottom', targetFolderId: string | null) {
  const sourceIndex = vaultStore.vault.sessions.findIndex(item => item.id === sessionId);
  let targetIndex = vaultStore.vault.sessions.findIndex(item => item.id === targetSessionId);
  const session = vaultStore.vault.sessions[sourceIndex];
  if (!session || sourceIndex === -1 || targetIndex === -1) return;
  session.folder_id = targetFolderId;
  vaultStore.vault.sessions.splice(sourceIndex, 1);
  if (sourceIndex < targetIndex) targetIndex--;
  vaultStore.vault.sessions.splice(targetIndex + (position === 'bottom' ? 1 : 0), 0, session);
  void vaultStore.persist(true);
}

function reorderDb(dbId: string, targetDbId: string, position: 'top' | 'bottom', targetFolderId: string | null) {
  if (!vaultStore.vault.databases) return;
  const sourceIndex = vaultStore.vault.databases.findIndex(item => item.id === dbId);
  let targetIndex = vaultStore.vault.databases.findIndex(item => item.id === targetDbId);
  const db = vaultStore.vault.databases[sourceIndex];
  if (!db || sourceIndex === -1 || targetIndex === -1) return;
  db.folder_id = targetFolderId;
  vaultStore.vault.databases.splice(sourceIndex, 1);
  if (sourceIndex < targetIndex) targetIndex--;
  vaultStore.vault.databases.splice(targetIndex + (position === 'bottom' ? 1 : 0), 0, db);
  void vaultStore.persist(true);
}

function reorderFolder(folderId: string, targetFolderId: string, position: 'top' | 'bottom') {
  const sourceIndex = vaultStore.vault.folders.findIndex(folder => folder.id === folderId);
  let targetIndex = vaultStore.vault.folders.findIndex(folder => folder.id === targetFolderId);
  const folder = vaultStore.vault.folders[sourceIndex];
  if (!folder || sourceIndex === -1 || targetIndex === -1) return;
  vaultStore.vault.folders.splice(sourceIndex, 1);
  if (sourceIndex < targetIndex) targetIndex--;
  vaultStore.vault.folders.splice(targetIndex + (position === 'bottom' ? 1 : 0), 0, folder);
  void vaultStore.persist(true);
}

function duplicateSession(sessionId: string, folderId?: string) {
  const source = vaultStore.vault.sessions.find(item => item.id === sessionId);
  if (!source) return;
  const duplicate: SshSessionConfig = {
    ...source,
    id: `session_${Date.now()}_${Math.random().toString(36).substring(2, 8)}`,
    name: `${source.name} (Copy)`,
    folder_id: folderId === undefined ? source.folder_id : folderId,
    snippets: source.snippets?.map(snippet => ({ ...snippet })),
  };
  vaultStore.vault.sessions.push(duplicate);
  void vaultStore.persist(true);
}

function duplicateDb(dbId: string, folderId?: string) {
  if (!vaultStore.vault.databases) return;
  const source = vaultStore.vault.databases.find(item => item.id === dbId);
  if (!source) return;
  const duplicate: DbConnectionConfig = {
    ...source,
    id: `db_${Date.now()}_${Math.random().toString(36).substring(2, 8)}`,
    name: `${source.name} (Copy)`,
    folder_id: folderId === undefined ? source.folder_id : folderId,
  };
  vaultStore.vault.databases.push(duplicate);
  void vaultStore.persist(true);
}

function connectSession(session: SshSessionConfig) {
  sessionStore.openSession(session);
}

// Dialog-based Folder Prompts
async function promptNewFolder() {
  const folderName = await dialogStore.prompt({
    title: 'Buat Folder Baru',
    description: 'Masukkan nama folder untuk mengelompokkan sesi:',
    placeholder: 'Nama folder (misal: Production, Staging)',
    confirmText: 'Buat Folder',
  });

  if (folderName && folderName.trim()) {
    vaultStore.addFolder(folderName.trim());
  }
}

async function promptRenameFolder(folder: Folder) {
  const newName = await dialogStore.prompt({
    title: 'Ubah Nama Folder',
    description: 'Masukkan nama baru untuk folder ini:',
    defaultValue: folder.name,
    confirmText: 'Simpan',
  });

  if (newName && newName.trim() && newName.trim() !== folder.name) {
    renameFolder(folder.id, newName.trim());
  }
}

async function deleteFolder(folder: Folder) {
  const confirmed = await dialogStore.confirm({
    title: `Hapus Folder "${folder.name}"?`,
    description: 'Sesi di dalam folder ini tidak akan dihapus, melainkan dipindahkan ke daftar tidak terkelompok (Ungrouped).',
    confirmText: 'Hapus Folder',
    isDestructive: true,
  });

  if (confirmed) {
    storeDeleteFolder(folder.id);
  }
}

async function deleteSession(session: SshSessionConfig) {
  const confirmed = await dialogStore.confirm({
    title: `Hapus Sesi "${session.name}"?`,
    description: 'Sesi ini akan dihapus secara permanen dari vault Anda.',
    confirmText: 'Hapus Sesi',
    isDestructive: true,
  });

  if (confirmed) {
    storeDeleteSession(session.id);
  }
}

function bindDragListeners() {
  window.addEventListener('pointermove', onPointerMove);
  window.addEventListener('pointerup', onPointerUp);
  window.addEventListener('pointercancel', cancelPointerDrag);
  window.addEventListener('blur', cancelPointerDrag);
}

function unbindDragListeners() {
  window.removeEventListener('pointermove', onPointerMove);
  window.removeEventListener('pointerup', onPointerUp);
  window.removeEventListener('pointercancel', cancelPointerDrag);
  window.removeEventListener('blur', cancelPointerDrag);
}

function cancelPointerDrag() {
  unbindDragListeners();
  isDragging = false;
  pendingDragItem = null;
  dragType.value = null;
  draggingSessionId.value = null;
  draggingDbId.value = null;
  draggingFolderId.value = null;
  dragOverFolderId.value = null;
  dragOverSessionId.value = null;
  dragOverSessionPos.value = null;
  dragOverDbId.value = null;
  dragOverDbPos.value = null;
  dragOverFolderTargetId.value = null;
  dragOverFolderPos.value = null;
  dragOverRoot.value = false;
  dragGhost.value = null;
}

// Pointer Drag and Drop Handlers
function onPointerDownDb(e: PointerEvent, db: DbConnectionConfig) {
  if (e.button !== 0) return;
  dragStartX = e.clientX;
  dragStartY = e.clientY;
  pendingDragItem = { type: 'db', item: db };
  bindDragListeners();
}

function onPointerDownSession(e: PointerEvent, session: SshSessionConfig) {
  if (e.button !== 0) return;
  dragStartX = e.clientX;
  dragStartY = e.clientY;
  pendingDragItem = { type: 'session', item: session };
  bindDragListeners();
}

function onPointerDownFolder(e: PointerEvent, folder: Folder) {
  if (e.button !== 0) return;
  dragStartX = e.clientX;
  dragStartY = e.clientY;
  pendingDragItem = { type: 'folder', item: folder };
  bindDragListeners();
}

function onPointerMove(e: PointerEvent) {
  if (!pendingDragItem) return;

  if (!isDragging) {
    const dist = Math.hypot(e.clientX - dragStartX, e.clientY - dragStartY);
    if (dist > 5) {
      isDragging = true;
      dragType.value = pendingDragItem.type;
      if (pendingDragItem.type === 'session') {
        draggingSessionId.value = pendingDragItem.item.id;
        dragGhost.value = {
          type: 'session',
          id: pendingDragItem.item.id,
          label: pendingDragItem.item.name,
          x: e.clientX,
          y: e.clientY,
        };
      } else if (pendingDragItem.type === 'db') {
        draggingDbId.value = pendingDragItem.item.id;
        dragGhost.value = {
          type: 'db',
          id: pendingDragItem.item.id,
          label: pendingDragItem.item.name,
          x: e.clientX,
          y: e.clientY,
        };
      } else {
        draggingFolderId.value = pendingDragItem.item.id;
        dragGhost.value = {
          type: 'folder',
          id: pendingDragItem.item.id,
          label: pendingDragItem.item.name,
          x: e.clientX,
          y: e.clientY,
        };
      }
    }
  }

  if (isDragging && dragGhost.value) {
    dragGhost.value.x = e.clientX;
    dragGhost.value.y = e.clientY;

    const elem = document.elementFromPoint(e.clientX, e.clientY);
    if (!elem) return;

    if (dragType.value === 'session') {
      const sessionCard = elem.closest('[data-session-id]') as HTMLElement | null;
      const folderCard = elem.closest('[data-folder-id]') as HTMLElement | null;
      const unorgZone = elem.closest('[data-unorg-zone]') as HTMLElement | null;

      if (sessionCard) {
        const targetId = sessionCard.getAttribute('data-session-id');
        if (targetId && targetId !== draggingSessionId.value) {
          const rect = sessionCard.getBoundingClientRect();
          const relY = e.clientY - rect.top;
          dragOverSessionId.value = targetId;
          dragOverSessionPos.value = relY < rect.height / 2 ? 'top' : 'bottom';
          dragOverFolderId.value = null;
          dragOverRoot.value = false;
          return;
        }
      }

      if (folderCard) {
        const folderId = folderCard.getAttribute('data-folder-id');
        if (folderId) {
          dragOverFolderId.value = folderId;
          dragOverSessionId.value = null;
          dragOverRoot.value = false;
          return;
        }
      }

      if (unorgZone && !sessionCard && !folderCard) {
        dragOverFolderId.value = null;
        dragOverSessionId.value = null;
        dragOverRoot.value = true;
        return;
      }
    } else if (dragType.value === 'db') {
      const dbCard = elem.closest('[data-db-id]') as HTMLElement | null;
      const folderCard = elem.closest('[data-folder-id]') as HTMLElement | null;
      const unorgZone = elem.closest('[data-unorg-zone]') as HTMLElement | null;

      if (dbCard) {
        const targetId = dbCard.getAttribute('data-db-id');
        if (targetId && targetId !== draggingDbId.value) {
          const rect = dbCard.getBoundingClientRect();
          const relY = e.clientY - rect.top;
          dragOverDbId.value = targetId;
          dragOverDbPos.value = relY < rect.height / 2 ? 'top' : 'bottom';
          dragOverFolderId.value = null;
          dragOverRoot.value = false;
          return;
        }
      }

      if (folderCard) {
        const folderId = folderCard.getAttribute('data-folder-id');
        if (folderId) {
          dragOverFolderId.value = folderId;
          dragOverDbId.value = null;
          dragOverRoot.value = false;
          return;
        }
      }

      if (unorgZone && !dbCard && !folderCard) {
        dragOverFolderId.value = null;
        dragOverDbId.value = null;
        dragOverRoot.value = true;
        return;
      }
    } else if (dragType.value === 'folder') {
      const folderCard = elem.closest('[data-folder-id]') as HTMLElement | null;
      if (folderCard) {
        const targetId = folderCard.getAttribute('data-folder-id');
        if (targetId && targetId !== draggingFolderId.value) {
          const rect = folderCard.getBoundingClientRect();
          const relY = e.clientY - rect.top;
          dragOverFolderTargetId.value = targetId;
          dragOverFolderPos.value = relY < rect.height / 2 ? 'top' : 'bottom';
          return;
        }
      }
    }

    dragOverFolderId.value = null;
    dragOverFolderTargetId.value = null;
    dragOverSessionId.value = null;
    dragOverDbId.value = null;
    dragOverRoot.value = false;
  }
}

async function onPointerUp() {
  unbindDragListeners();

  if (!isDragging) {
    pendingDragItem = null;
    return;
  }

  if (dragType.value === 'session' && draggingSessionId.value) {
    const sessId = draggingSessionId.value;

    if (dragOverFolderId.value) {
      moveSessionToFolder(sessId, dragOverFolderId.value);
    } else if (dragOverSessionId.value && dragOverSessionPos.value) {
      const targetSessionId = dragOverSessionId.value;
      const targetSession = vaultStore.vault.sessions.find(s => s.id === targetSessionId);
      const targetFolderId = targetSession ? targetSession.folder_id : null;

      reorderSession(sessId, targetSessionId, dragOverSessionPos.value, targetFolderId);
    } else if (dragOverRoot.value) {
      moveSessionToFolder(sessId, null);
    }
  } else if (dragType.value === 'db' && draggingDbId.value) {
    const dbId = draggingDbId.value;

    if (dragOverFolderId.value) {
      moveDbToFolder(dbId, dragOverFolderId.value);
    } else if (dragOverDbId.value && dragOverDbPos.value) {
      const targetDbId = dragOverDbId.value;
      const targetDb = vaultStore.vault.databases?.find(d => d.id === targetDbId);
      const targetFolderId = targetDb?.folder_id ?? null;

      reorderDb(dbId, targetDbId, dragOverDbPos.value, targetFolderId);
    } else if (dragOverRoot.value) {
      moveDbToFolder(dbId, null);
    }
  } else if (dragType.value === 'folder' && draggingFolderId.value) {
    const srcFolderId = draggingFolderId.value;
    if (dragOverFolderTargetId.value && dragOverFolderPos.value) {
      reorderFolder(srcFolderId, dragOverFolderTargetId.value, dragOverFolderPos.value);
    }
  }

  isDragging = false;
  pendingDragItem = null;
  dragType.value = null;
  draggingSessionId.value = null;
  draggingDbId.value = null;
  draggingFolderId.value = null;
  dragOverFolderId.value = null;
  dragOverFolderTargetId.value = null;
  dragOverFolderPos.value = null;
  dragOverSessionId.value = null;
  dragOverSessionPos.value = null;
  dragOverDbId.value = null;
  dragOverDbPos.value = null;
  dragOverRoot.value = false;
  dragGhost.value = null;
}

// Context Menu Handlers
function openSessionContextMenu(e: MouseEvent, session: SshSessionConfig) {
  contextMenu.value = {
    show: true,
    x: e.clientX,
    y: e.clientY,
    type: 'session',
    session,
  };
}

function openFolderContextMenu(e: MouseEvent, folder: Folder) {
  contextMenu.value = {
    show: true,
    x: e.clientX,
    y: e.clientY,
    type: 'folder',
    folder,
  };
}

function closeContextMenu() {
  contextMenu.value.show = false;
}

function handleContextConnect(session: SshSessionConfig) {
  closeContextMenu();
  connectSession(session);
}

function handleContextOpenSftp(session: SshSessionConfig) {
  closeContextMenu();
  sessionStore.openSftpTab(undefined, session);
}

function handleContextCut(session: SshSessionConfig) {
  closeContextMenu();
  clipboard.value = { action: 'cut', type: 'session', data: session };
}

function handleContextCopy(session: SshSessionConfig) {
  closeContextMenu();
  clipboard.value = { action: 'copy', type: 'session', data: session };
}

function handleContextDuplicate(session: SshSessionConfig) {
  closeContextMenu();
  duplicateSession(session.id);
}

function handleContextEdit(session: SshSessionConfig) {
  closeContextMenu();
  emit('edit-session', session);
}

function handleContextDeleteSession(session: SshSessionConfig) {
  closeContextMenu();
  deleteSession(session);
}

function handleContextNewSessionInFolder(folder: Folder) {
  closeContextMenu();
  emit('new-session', folder.id);
}

function handleContextNewDbInFolder(folder: Folder) {
  closeContextMenu();
  dbmsStore.openNewModal(folder.id);
}

function handleContextRenameFolder(folder: Folder) {
  closeContextMenu();
  promptRenameFolder(folder);
}

function handleContextDeleteFolder(folder: Folder) {
  closeContextMenu();
  deleteFolder(folder);
}

function handleContextPasteIntoFolder(folder: Folder) {
  closeContextMenu();
  if (!clipboard.value) return;

  if (clipboard.value.type === 'session') {
    const session = clipboard.value.data as SshSessionConfig;
    if (clipboard.value.action === 'cut') {
      moveSessionToFolder(session.id, folder.id);
      clipboard.value = null;
    } else {
      duplicateSession(session.id, folder.id);
    }
  } else if (clipboard.value.type === 'db') {
    const db = clipboard.value.data as DbConnectionConfig;
    if (clipboard.value.action === 'cut') {
      moveDbToFolder(db.id, folder.id);
      clipboard.value = null;
    } else {
      duplicateDb(db.id, folder.id);
    }
  }
}

// DBMS Context Menu Handlers
function openDbContextMenu(e: MouseEvent, db: DbConnectionConfig) {
  contextMenu.value = {
    show: true,
    x: e.clientX,
    y: e.clientY,
    type: 'db',
    db,
  };
}

function handleContextConnectDb(db: DbConnectionConfig) {
  closeContextMenu();
  dbmsStore.connectDatabase(db);
}

function handleContextCutDb(db: DbConnectionConfig) {
  closeContextMenu();
  clipboard.value = { action: 'cut', type: 'db', data: db };
}

function handleContextCopyDb(db: DbConnectionConfig) {
  closeContextMenu();
  clipboard.value = { action: 'copy', type: 'db', data: db };
}

function handleContextDuplicateDb(db: DbConnectionConfig) {
  closeContextMenu();
  duplicateDb(db.id);
}

function handleContextEditDb(db: DbConnectionConfig) {
  closeContextMenu();
  dbmsStore.openEditModal(db);
}

function handleContextDeleteDb(db: DbConnectionConfig) {
  closeContextMenu();
  handleDeleteDb(db);
}

onMounted(() => {
  window.addEventListener('keydown', handleKeyDown);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown);
  cancelPointerDrag();
});
</script>
