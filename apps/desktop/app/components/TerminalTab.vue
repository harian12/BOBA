<template>
  <div
    class="h-full w-full flex flex-col bg-[#0b0d13] overflow-hidden relative group"
    @click="focusThisTab"
  >
    <!-- Compact Terminal Quick Toolbar (Header) -->
    <div
      class="min-h-7 py-0.5 border-b flex items-center justify-between px-2 text-[11px] select-none shrink-0 transition-colors gap-2 relative z-30 flex-wrap"
      :class="[
        sessionStore.activeTabId === tab.id
          ? 'bg-[#181d28] border-sky-500/50 text-slate-100'
          : 'bg-[#12141c] border-[#232936] text-slate-400'
      ]"
    >
      <div class="flex items-center space-x-1.5 min-w-0 truncate shrink-0 max-w-[200px]">
        <span
          :class="['w-1.5 h-1.5 rounded-full shrink-0', tab.connected ? 'bg-emerald-400 shadow-[0_0_6px_#34d399]' : isReconnecting ? 'bg-amber-400 animate-ping' : 'bg-rose-500']"
        ></span>
        <span class="font-mono font-semibold truncate text-[11px]" :class="{ 'text-sky-300': sessionStore.activeTabId === tab.id }">
          {{ tab.title }}
        </span>
        <span v-if="tab.error" class="text-rose-400 truncate text-[10px]">({{ tab.error }})</span>
        <span v-else-if="isReconnecting" class="text-amber-400 font-mono text-[10px] animate-pulse">
          Auto-reconnecting in {{ reconnectCountdown }}s...
        </span>
      </div>

      <div class="flex items-center space-x-1 shrink-0 justify-end">
        <!-- Ask AI Copilot Button -->
        <button
          @click.stop="handleAskCopilot"
          class="px-2 py-0.5 bg-sky-950/60 hover:bg-sky-900/80 hover:text-sky-200 text-sky-300 border border-sky-700/60 rounded text-[10px] font-medium transition flex items-center space-x-1 shadow-sm shrink-0 cursor-pointer"
          title="Tanya AI Copilot tentang kendala atau diagnosa server ini"
        >
          <Icon icon="lucide:sparkles" class="w-3 h-3 text-purple-400" />
          <span class="hidden sm:inline">Copilot</span>
        </button>

        <!-- Quick Commands Toggle -->
        <button
          @click.stop="showCommandsBar = !showCommandsBar"
          :class="['px-2 py-0.5 rounded text-[10px] font-medium transition flex items-center space-x-1 shrink-0 cursor-pointer', showCommandsBar ? 'bg-amber-500/20 text-amber-300 border border-amber-500/40' : 'bg-[#1a1e29] text-slate-400 hover:text-slate-200']"
          title="Quick Commands"
        >
          <Icon icon="lucide:terminal" class="w-3 h-3 text-amber-400" />
          <span class="hidden sm:inline">Commands</span>
          <span class="text-[9px] px-1 rounded-full bg-slate-800 text-slate-300 font-mono">({{ allSnippets.length }})</span>
        </button>

        <!-- Cancel Auto Reconnect Button -->
        <button
          v-if="isReconnecting"
          @click.stop="cancelAutoReconnect"
          class="px-2 py-0.5 bg-rose-950/80 hover:bg-rose-900 border border-rose-800 text-rose-300 rounded text-[10px] font-medium transition shrink-0 cursor-pointer"
          title="Cancel auto reconnect"
        >
          Cancel
        </button>

        <!-- Manual Reconnect -->
        <button
          v-else
          @click.stop="reconnect"
          class="px-2 py-0.5 bg-[#1a1e29] hover:bg-[#232936] text-slate-300 rounded text-[10px] font-medium transition flex items-center space-x-1 shrink-0 cursor-pointer"
          title="Reconnect SSH"
        >
          <Icon icon="lucide:refresh-cw" class="w-3 h-3" />
          <span class="hidden md:inline">Reconnect</span>
        </button>

        <!-- SFTP Tab Open Button -->
        <button
          @click.stop="sessionStore.openSftpTab(tab)"
          class="px-2 py-0.5 bg-[#1a1e29] hover:bg-sky-950/60 hover:text-sky-300 text-slate-400 border border-[#2e3748] rounded text-[10px] font-medium transition flex items-center space-x-1 shrink-0 cursor-pointer"
          title="Open SFTP FileZilla Tab"
        >
          <Icon icon="lucide:folder-sync" class="w-3 h-3 text-sky-400" />
          <span class="hidden md:inline">SFTP</span>
        </button>

        <!-- Backdrop for Tool Menus -->
        <div
          v-if="activeToolMenu"
          class="fixed inset-0 z-40 cursor-default"
          @click.stop="activeToolMenu = null"
        ></div>

        <!-- 1. Sistem Dropdown -->
        <div class="relative shrink-0">
          <button
            @click.stop="activeToolMenu = activeToolMenu === 'system' ? null : 'system'"
            :class="[
              'px-2 py-0.5 rounded text-[10px] font-medium transition flex items-center space-x-1 border shadow-sm cursor-pointer',
              activeToolMenu === 'system'
                ? 'bg-emerald-950 border-emerald-500 text-emerald-200'
                : 'bg-[#1a1e29] hover:bg-[#232936] text-slate-300 border-[#2e3748]'
            ]"
            title="Sistem & Layanan"
          >
            <Icon icon="lucide:server" class="w-3 h-3 text-emerald-400" />
            <span class="font-medium">Sistem</span>
            <Icon icon="lucide:chevron-down" class="w-2.5 h-2.5 text-slate-400" />
          </button>

          <div
            v-if="activeToolMenu === 'system'"
            class="absolute right-0 top-full mt-1.5 w-52 bg-[#141824] border border-[#262c3d] rounded-lg shadow-2xl py-1 z-50 text-xs font-sans text-slate-200 animate-in fade-in zoom-in-95 duration-100 max-h-[80vh] overflow-y-auto no-scrollbar"
            @click.stop
          >
            <button
              @click="openMonitoringWindow(); activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-emerald-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:activity" class="w-3.5 h-3.5 text-emerald-400" />
              <span>Monitoring Server</span>
            </button>
            <button
              @click="openInstallerWindow(); activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-emerald-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:package-plus" class="w-3.5 h-3.5 text-emerald-400" />
              <span>App Installer & Setup</span>
            </button>
            <button
              @click="isSystemdModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-violet-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:cpu" class="w-3.5 h-3.5 text-violet-400" />
              <span>Systemd Manager</span>
            </button>
            <button
              @click="isDockerModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-sky-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:container" class="w-3.5 h-3.5 text-sky-400" />
              <span>Docker Manager</span>
            </button>
            <button
              @click="isCronModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-amber-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:calendar-clock" class="w-3.5 h-3.5 text-amber-400" />
              <span>Cron Job Manager</span>
            </button>
            <button
              @click="isBackupModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-amber-200 text-left cursor-pointer"
            >
              <Icon icon="lucide:archive-restore" class="w-3.5 h-3.5 text-amber-400" />
              <span>Backup &amp; Restore Center</span>
            </button>
            <button
              @click="isDeployModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-indigo-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:rocket" class="w-3.5 h-3.5 text-indigo-400" />
              <span>Deploy Profiles</span>
            </button>
            <button
              @click="isEnvDiffModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-teal-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:file-diff" class="w-3.5 h-3.5 text-teal-400" />
              <span>Env &amp; Config Diff</span>
            </button>
            <button
              @click="isAlertWebhookModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-amber-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:bell-ring" class="w-3.5 h-3.5 text-amber-400" />
              <span>Alert &amp; Webhook Watcher</span>
            </button>
          </div>
        </div>

        <!-- 2. Jaringan Dropdown -->
        <div class="relative shrink-0">
          <button
            @click.stop="activeToolMenu = activeToolMenu === 'network' ? null : 'network'"
            :class="[
              'px-2 py-0.5 rounded text-[10px] font-medium transition flex items-center space-x-1 border shadow-sm cursor-pointer',
              activeToolMenu === 'network'
                ? 'bg-sky-950 border-sky-500 text-sky-200'
                : 'bg-[#1a1e29] hover:bg-[#232936] text-slate-300 border-[#2e3748]'
            ]"
            title="Jaringan & Koneksi"
          >
            <Icon icon="lucide:network" class="w-3 h-3 text-sky-400" />
            <span class="font-medium">Jaringan</span>
            <Icon icon="lucide:chevron-down" class="w-2.5 h-2.5 text-slate-400" />
          </button>

          <div
            v-if="activeToolMenu === 'network'"
            class="absolute right-0 top-full mt-1.5 w-52 bg-[#141824] border border-[#262c3d] rounded-lg shadow-2xl py-1 z-50 text-xs font-sans text-slate-200 animate-in fade-in zoom-in-95 duration-100 max-h-[80vh] overflow-y-auto no-scrollbar"
            @click.stop
          >
            <button
              @click="isTunnelModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-teal-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:network" class="w-3.5 h-3.5 text-teal-400" />
              <span>SSH Tunnel / Port</span>
            </button>
            <button
              @click="isWireguardModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-blue-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:shield-check" class="w-3.5 h-3.5 text-blue-400" />
              <span>WireGuard VPN</span>
            </button>
            <button
              @click="isNetworkModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-cyan-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:network" class="w-3.5 h-3.5 text-cyan-400" />
              <span>Network & SSL Inspector</span>
            </button>
            <button
              @click="isReverseProxyModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-cyan-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:globe-lock" class="w-3.5 h-3.5 text-cyan-400" />
              <span>Reverse Proxy &amp; SSL</span>
            </button>
          </div>
        </div>

        <!-- 3. Keamanan Dropdown -->
        <div class="relative shrink-0">
          <button
            @click.stop="activeToolMenu = activeToolMenu === 'security' ? null : 'security'"
            :class="[
              'px-2 py-0.5 rounded text-[10px] font-medium transition flex items-center space-x-1 border shadow-sm cursor-pointer',
              activeToolMenu === 'security'
                ? 'bg-rose-950 border-rose-500 text-rose-200'
                : 'bg-[#1a1e29] hover:bg-[#232936] text-slate-300 border-[#2e3748]'
            ]"
            title="Keamanan Server"
          >
            <Icon icon="lucide:shield-alert" class="w-3 h-3 text-rose-400" />
            <span class="font-medium">Keamanan</span>
            <Icon icon="lucide:chevron-down" class="w-2.5 h-2.5 text-slate-400" />
          </button>

          <div
            v-if="activeToolMenu === 'security'"
            class="absolute right-0 top-full mt-1.5 w-52 bg-[#141824] border border-[#262c3d] rounded-lg shadow-2xl py-1 z-50 text-xs font-sans text-slate-200 animate-in fade-in zoom-in-95 duration-100 max-h-[80vh] overflow-y-auto no-scrollbar"
            @click.stop
          >
            <button
              @click="isFirewallModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-rose-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:shield-check" class="w-3.5 h-3.5 text-rose-400" />
              <span>Firewall & Ports</span>
            </button>
            <button
              @click="isFail2banModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-emerald-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:shield-ban" class="w-3.5 h-3.5 text-emerald-400" />
              <span>Fail2ban Manager</span>
            </button>
            <button
              @click="isSecurityLogModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-rose-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:radar" class="w-3.5 h-3.5 text-rose-400" />
              <span>Analisis Log &amp; Ancaman</span>
            </button>
            <button
              @click="isSecurityModalOpen = true; activeToolMenu = null"
              class="w-full px-3 py-1.5 hover:bg-[#1e2436] flex items-center space-x-2.5 text-rose-300 text-left cursor-pointer"
            >
              <Icon icon="lucide:shield-alert" class="w-3.5 h-3.5 text-rose-400" />
              <span>Security & Hardening</span>
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Quick Commands Bar (Responsive Auto Wrap) -->
    <div
      v-if="showCommandsBar"
      class="min-h-8 max-h-36 bg-[#161922] border-b border-[#232936] flex flex-wrap items-center px-2 py-1 gap-1.5 overflow-y-auto no-scrollbar shrink-0 text-xs"
    >
      <span class="text-[10px] font-semibold text-amber-400 flex items-center space-x-1 uppercase shrink-0 py-0.5">
        <Icon icon="lucide:terminal" class="w-3 h-3" />
        <span>Run:</span>
      </span>

      <!-- Empty state if no snippets -->
      <span v-if="allSnippets.length === 0" class="text-[11px] text-slate-500 italic py-0.5">
        No quick commands yet.
      </span>

      <!-- Snippet Buttons -->
      <div
        v-for="snp in allSnippets"
        :key="snp.id"
        class="group/snp flex items-center bg-[#232936] hover:bg-[#2e3748] rounded text-[11px] font-mono transition shrink-0 border border-[#2e3748] overflow-hidden"
      >
        <button
          @click.stop="executeSnippet(snp)"
          :title="`${snp.description ? snp.description + '\n' : ''}${snp.command}`"
          class="px-2.5 py-0.5 text-slate-200 hover:text-sky-300 hover:bg-sky-950/40 transition"
        >
          {{ snp.title }}
        </button>

        <!-- Edit Button -->
        <button
          @click.stop="openEditModal(snp)"
          class="px-1 py-0.5 text-slate-400 hover:text-amber-300 hover:bg-amber-950/60 transition text-[10px]"
          title="Edit this quick command"
        >
          ✏️
        </button>

        <!-- Delete Button -->
        <button
          @click.stop="deleteSnippet(snp)"
          class="px-1.5 py-0.5 text-slate-500 hover:text-rose-300 hover:bg-rose-950/60 transition text-[9px]"
          title="Delete this quick command"
        >
          ✕
        </button>
      </div>

      <!-- Add New Custom Command for this session -->
      <button
        @click.stop="openAddModal"
        class="px-2 py-0.5 bg-boba-800 hover:bg-boba-700 text-slate-300 hover:text-white rounded text-[11px] transition shrink-0 font-medium cursor-pointer"
        title="Add new quick command"
      >
        + Add Command
      </button>
    </div>

    <!-- Xterm Terminal Canvas Container with Disconnect Banners -->
    <div class="flex-1 w-full h-full relative overflow-hidden">
      <!-- Disconnected Banner -->
      <div
        v-if="!tab.connected && !isReconnecting"
        class="absolute top-2 right-4 z-20 flex items-center space-x-2 bg-rose-950/90 border border-rose-800/80 px-3 py-1.5 rounded-lg shadow-xl text-xs text-rose-200 backdrop-blur-sm animate-in fade-in slide-in-from-top-1 duration-150"
      >
        <span class="w-2 h-2 rounded-full bg-rose-500 animate-pulse"></span>
        <span class="font-medium">Koneksi SSH terputus</span>
        <button
          @click.stop="reconnect"
          class="ml-1 px-2 py-0.5 bg-rose-800 hover:bg-rose-700 text-white rounded font-medium text-[11px] transition shadow flex items-center space-x-1"
          title="Hubungkan kembali ke server ini"
        >
          <Icon icon="lucide:refresh-cw" class="w-3 h-3" />
          <span>Sambungkan Ulang</span>
        </button>
      </div>

      <!-- Auto-reconnecting Banner -->
      <div
        v-if="isReconnecting"
        class="absolute top-2 right-4 z-20 flex items-center space-x-2 bg-amber-950/90 border border-amber-800/80 px-3 py-1.5 rounded-lg shadow-xl text-xs text-amber-200 backdrop-blur-sm animate-in fade-in slide-in-from-top-1 duration-150"
      >
        <span class="w-2 h-2 rounded-full bg-amber-400 animate-ping"></span>
        <span>Menyambungkan kembali dalam <strong>{{ reconnectCountdown }}s</strong>...</span>
        <button
          @click.stop="reconnect"
          class="ml-1 px-2 py-0.5 bg-amber-800 hover:bg-amber-700 text-white rounded font-medium text-[11px] transition shadow"
        >
          Sekarang
        </button>
        <button
          @click.stop="cancelAutoReconnect"
          class="px-1.5 py-0.5 hover:bg-amber-900/60 text-amber-300 rounded text-[11px] transition"
        >
          Batal
        </button>
      </div>

      <div
        ref="terminalRef"
        class="w-full h-full p-1 bg-[#0b0d13] overflow-hidden"
        @contextmenu.prevent="openContextMenu"
      ></div>
    </div>

    <!-- Custom Sleek Dark Terminal Context Menu -->
    <div
      v-if="contextMenu.show"
      ref="contextMenuRef"
      class="fixed z-[999] bg-[#141721] border border-[#2e3748] rounded-lg shadow-2xl p-1 w-52 text-xs font-sans text-slate-200 select-none backdrop-blur-md animate-in fade-in zoom-in-95 duration-100"
      :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
      @click.stop
    >
      <!-- Copy -->
      <button
        @click="handleCopy"
        :disabled="!hasTextSelected"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition disabled:opacity-40 disabled:hover:bg-transparent"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">📋</span>
          <span>Copy</span>
        </div>
        <span class="text-[10px] font-mono opacity-60">Ctrl+Shift+C</span>
      </button>

      <!-- Ask AI Copilot Context -->
      <button
        @click="handleAskCopilotSelection"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white text-sky-300 transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">✨</span>
          <span>{{ hasTextSelected ? 'Tanya Copilot (Teks Terpilih)' : 'Diagnosa dengan Copilot' }}</span>
        </div>
      </button>

      <!-- Ask AI Copilot about selection -->
      <button
        @click="handleAskAiAboutSelection"
        :disabled="!hasTextSelected"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-purple-600 hover:text-white transition disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-slate-400 text-purple-300 font-medium"
        title="Kirim teks error/log yang dipilih ke AI Copilot untuk dianalisis"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">✨</span>
          <span>Analisis Error dengan AI</span>
        </div>
      </button>

      <!-- Paste -->
      <button
        @click="handlePaste"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">📥</span>
          <span>Paste</span>
        </div>
        <span class="text-[10px] font-mono opacity-60">Ctrl+V</span>
      </button>

      <!-- Select All -->
      <button
        @click="handleSelectAll"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🔲</span>
          <span>Select All</span>
        </div>
        <span class="text-[10px] font-mono opacity-60">Ctrl+A</span>
      </button>

      <div class="h-px bg-[#232936] my-1"></div>

      <!-- Clear Screen -->
      <button
        @click="handleClearScreen"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-1.5">
          <span class="text-xs">🧹</span>
          <span>Clear Screen</span>
        </div>
        <span class="text-[10px] font-mono opacity-60">Ctrl+L</span>
      </button>

      <!-- Reset Terminal State (Fix Garbled Mouse Characters) -->
      <button
        @click="handleResetTerminal"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-1.5">
          <span class="text-xs">⚙️</span>
          <span>Reset Terminal State</span>
        </div>
      </button>

      <!-- Open SFTP -->
      <button
        @click="handleToggleSftp"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">📁</span>
          <span>{{ tab.sftpOpen ? 'Close SFTP' : 'Open SFTP' }}</span>
        </div>
      </button>

      <!-- Duplicate Tab -->
      <button
        @click="handleDuplicateTab"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">⧉</span>
          <span>Duplicate Session</span>
        </div>
      </button>

      <!-- Open Docker Manager Context Menu -->
      <button
        v-if="hasDocker"
        @click="closeContextMenu(); isDockerModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🐳</span>
          <span>Docker Manager</span>
        </div>
      </button>

      <!-- Open App Installer Context Menu -->
      <button
        @click="closeContextMenu(); openInstallerWindow()"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-emerald-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">📦</span>
          <span>App Installer & Setup</span>
        </div>
      </button>

      <!-- Open Systemd Manager Context Menu -->
      <button
        v-if="hasSystemd"
        @click="closeContextMenu(); isSystemdModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-violet-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">⚙️</span>
          <span>Systemd Manager</span>
        </div>
      </button>

      <!-- Open Tunnel Manager Context Menu -->
      <button
        @click="closeContextMenu(); isTunnelModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-teal-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🌐</span>
          <span>SSH Tunnel (Port Forwarding)</span>
        </div>
      </button>

      <!-- Open WireGuard Manager Context Menu -->
      <button
        @click="closeContextMenu(); isWireguardModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-blue-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🛡️</span>
          <span>WireGuard VPN Manager</span>
        </div>
      </button>

      <!-- Open Cron Manager Context Menu -->
      <button
        @click="closeContextMenu(); isCronModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-amber-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">⏰</span>
          <span>Cron Job Manager</span>
        </div>
      </button>

      <!-- Open Firewall Ports Context Menu -->
      <button
        @click="closeContextMenu(); isFirewallModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-rose-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🛡️</span>
          <span>Firewall & Listening Ports</span>
        </div>
      </button>

      <!-- Open Network & SSL Context Menu -->
      <button
        @click="closeContextMenu(); isNetworkModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-cyan-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🌐</span>
          <span>Network & SSL Inspector</span>
        </div>
      </button>

      <!-- Open Reverse Proxy & SSL Context Menu -->
      <button
        @click="closeContextMenu(); isReverseProxyModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-cyan-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🔒</span>
          <span>Reverse Proxy &amp; SSL</span>
        </div>
      </button>

      <!-- Open Fail2ban Manager Context Menu -->
      <button
        @click="closeContextMenu(); isFail2banModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-emerald-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🚫</span>
          <span>Fail2ban Manager</span>
        </div>
      </button>

      <!-- Open Security Log Analyzer Context Menu -->
      <button
        @click="closeContextMenu(); isSecurityLogModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-rose-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">📡</span>
          <span>Analisis Log &amp; Ancaman</span>
        </div>
      </button>

      <!-- Open Security Auditor Context Menu -->
      <button
        @click="closeContextMenu(); isSecurityModalOpen = true"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-rose-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🛡️</span>
          <span>Security & Hardening Auditor</span>
        </div>
      </button>

      <div class="h-px bg-[#232936] my-1"></div>

      <!-- Reconnect -->
      <button
        @click="handleReconnect"
        class="w-full flex items-center justify-between px-2.5 py-1.5 rounded hover:bg-sky-600 hover:text-white transition"
      >
        <div class="flex items-center space-x-2">
          <span class="text-xs">🔄</span>
          <span>Reconnect Session</span>
        </div>
      </button>
    </div>

    <!-- Individual Terminal Footer Resource Monitor (CPU, RAM, Disk, Uptime) -->
    <div
      v-if="tab.connected"
      class="h-6 bg-[#0e1017] border-t border-[#232936] px-2.5 flex items-center justify-between text-[10px] font-mono select-none text-slate-400 shrink-0"
    >
      <!-- Left: Host & Uptime -->
      <div class="flex items-center space-x-2 truncate">
        <span class="text-slate-300 font-semibold truncate">{{ tab.sessionConfig.username }}@{{ tab.sessionConfig.host }}:{{ tab.sessionConfig.port }}</span>
        <span v-if="metrics?.uptime" class="text-slate-500 truncate hidden sm:inline">
          ⏱️ {{ metrics.uptime }}
        </span>
      </div>

      <!-- Right: Gauges -->
      <div class="flex items-center space-x-2.5 shrink-0">
        <!-- CPU Gauge -->
        <div class="flex items-center space-x-1" title="CPU Usage">
          <span class="text-slate-500">CPU:</span>
          <span
            :class="[
              'font-semibold',
              (metrics?.cpu_usage || 0) > 80 ? 'text-rose-400' : (metrics?.cpu_usage || 0) > 50 ? 'text-amber-400' : 'text-emerald-400'
            ]"
          >
            {{ metrics ? `${metrics.cpu_usage}%` : '...' }}
          </span>
        </div>

        <!-- RAM Gauge -->
        <div class="flex items-center space-x-1" title="RAM Usage">
          <span class="text-slate-500">RAM:</span>
          <span
            :class="[
              'font-semibold',
              (metrics?.ram_percent || 0) > 85 ? 'text-rose-400' : (metrics?.ram_percent || 0) > 65 ? 'text-amber-400' : 'text-sky-400'
            ]"
          >
            <template v-if="metrics">
              {{ formatMb(metrics.ram_used_mb) }} / {{ formatMb(metrics.ram_total_mb) }} ({{ metrics.ram_percent }}%)
            </template>
            <template v-else>...</template>
          </span>
        </div>

        <!-- Disk Gauge -->
        <div class="flex items-center space-x-1" title="Root Disk Usage">
          <span class="text-slate-500">Disk:</span>
          <span
            :class="[
              'font-semibold',
              (metrics?.disk_percent || 0) > 85 ? 'text-rose-400' : (metrics?.disk_percent || 0) > 70 ? 'text-amber-400' : 'text-purple-400'
            ]"
          >
            <template v-if="metrics">
              {{ metrics.disk_used }} / {{ metrics.disk_total }} ({{ metrics.disk_percent }}%)
            </template>
            <template v-else>...</template>
          </span>
        </div>

        <!-- Refresh Stats -->
        <button
          @click.stop="fetchMetrics"
          :disabled="loadingMetrics"
          class="hover:text-sky-400 transition text-[10px] p-0.5 disabled:opacity-50"
          title="Refresh Metrics"
        >
          <span :class="{ 'animate-spin': loadingMetrics }">🔄</span>
        </button>
      </div>
    </div>

    <!-- Single Add/Edit Quick Command Modal (Teleported to Body) -->
    <Teleport to="body">
      <div
        v-if="isAddModalOpen"
        class="fixed inset-0 bg-boba-950/80 backdrop-blur-sm z-[9999] flex items-center justify-center p-4 select-none animate-in fade-in duration-150"
        @click.stop
        @keydown.esc="isAddModalOpen = false"
      >
        <div
          class="bg-boba-900 border border-boba-700 rounded-xl max-w-md w-full p-5 shadow-2xl space-y-4"
          @click.stop
        >
          <div class="flex items-center justify-between border-b border-boba-800 pb-2.5">
            <h3 class="text-sm font-bold text-slate-100 flex items-center space-x-1.5">
              <span class="text-amber-400">{{ editingSnippetId ? '✏️' : '⚡' }}</span>
              <span>{{ editingSnippetId ? 'Edit Quick Command' : 'Add Quick Command' }}</span>
            </h3>
            <button @click="isAddModalOpen = false" class="text-slate-400 hover:text-slate-200 text-xs">✕</button>
          </div>

          <form @submit.prevent="saveCommand" class="space-y-3">
            <div>
              <label class="block text-xs font-semibold text-slate-300 mb-1">Command Title</label>
              <input
                ref="titleInputRef"
                v-model="newCmdTitle"
                type="text"
                placeholder="e.g. Restart Docker / Build App"
                required
                class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg px-3 py-1.5 text-xs text-slate-100 placeholder-slate-500 focus:outline-none font-sans"
              />
            </div>

            <div>
              <label class="block text-xs font-semibold text-slate-300 mb-1">Bash Command</label>
              <textarea
                v-model="newCmdBody"
                placeholder="e.g. cd /var/www && npm run build"
                rows="3"
                required
                class="w-full bg-boba-950 border border-boba-700 focus:border-boba-accent rounded-lg p-2.5 font-mono text-xs text-sky-300 placeholder-slate-500 focus:outline-none leading-relaxed resize-none"
              ></textarea>
              <p class="text-[10px] text-slate-500 mt-1">Tip: Use <code class="text-slate-400 font-mono">&&</code> to run multiple commands sequentially.</p>
            </div>

            <div class="space-y-1.5 pt-1">
              <label class="block text-[11px] font-semibold text-slate-400">Save Target</label>
              <div class="flex space-x-4 text-xs">
                <label class="flex items-center space-x-2 cursor-pointer text-slate-300">
                  <input type="radio" value="session" v-model="saveScope" class="text-boba-accent focus:ring-0" />
                  <span>This Server Only</span>
                </label>
                <label class="flex items-center space-x-2 cursor-pointer text-slate-300">
                  <input type="radio" value="global" v-model="saveScope" class="text-boba-accent focus:ring-0" />
                  <span>All Servers (Global)</span>
                </label>
              </div>
            </div>

            <div class="flex justify-end space-x-2 pt-3 border-t border-boba-800">
              <button
                type="button"
                @click="isAddModalOpen = false"
                class="px-3.5 py-1.5 border border-boba-700 hover:bg-boba-800 rounded-lg text-xs font-medium text-slate-300 transition"
              >
                Cancel
              </button>
              <button
                type="submit"
                class="px-4 py-1.5 bg-boba-accent hover:bg-boba-accent-hover text-white rounded-lg text-xs font-medium transition shadow-md"
              >
                {{ editingSnippetId ? 'Update Command' : 'Save Command' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Teleport>

    <!-- Modals Teleported to Body to avoid stacking & event capture issues -->
    <Teleport to="body">
      <!-- Docker Manager Modal -->
      <DockerManagerModal
        v-if="isDockerModalOpen"
        :isOpen="isDockerModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="dockerNeedsSudo"
        @close="isDockerModalOpen = false"
      />

      <!-- Systemd Manager Modal -->
      <SystemdManagerModal
        v-if="isSystemdModalOpen"
        :isOpen="isSystemdModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="systemdNeedsSudo"
        @close="isSystemdModalOpen = false"
      />

      <!-- Tunnel Manager Modal -->
      <TunnelManagerModal
        v-if="isTunnelModalOpen"
        :isOpen="isTunnelModalOpen"
        :sessionId="tab.id"
        :sessionConfig="tab.sessionConfig"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isTunnelModalOpen = false"
      />

      <!-- WireGuard VPN Manager Modal -->
      <WireguardManagerModal
        v-if="isWireguardModalOpen"
        :isOpen="isWireguardModalOpen"
        :sessionId="tab.id"
        :sessionConfig="tab.sessionConfig"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isWireguardModalOpen = false"
      />

      <!-- Cron Manager Modal -->
      <CronManagerModal
        v-if="isCronModalOpen"
        :isOpen="isCronModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isCronModalOpen = false"
      />

      <!-- Firewall & Ports Modal -->
      <FirewallPortsModal
        v-if="isFirewallModalOpen"
        :isOpen="isFirewallModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isFirewallModalOpen = false"
      />

      <!-- Network & SSL Inspector Modal -->
      <NetworkSslModal
        v-if="isNetworkModalOpen"
        :isOpen="isNetworkModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isNetworkModalOpen = false"
        @open-reverse-proxy="isNetworkModalOpen = false; isReverseProxyModalOpen = true"
      />

      <!-- Reverse Proxy & SSL Manager Modal -->
      <ReverseProxyModal
        v-if="isReverseProxyModalOpen"
        :isOpen="isReverseProxyModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isReverseProxyModalOpen = false"
      />

      <!-- Fail2ban Manager Modal -->
      <Fail2banManagerModal
        v-if="isFail2banModalOpen"
        :isOpen="isFail2banModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isFail2banModalOpen = false"
        @open-security-log="isFail2banModalOpen = false; isSecurityLogModalOpen = true"
      />

      <!-- Security Log Analyzer & Timeline Modal (Plan 04) -->
      <SecurityLogAnalyzerModal
        v-if="isSecurityLogModalOpen"
        :isOpen="isSecurityLogModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isSecurityLogModalOpen = false"
        @open-fail2ban="isSecurityLogModalOpen = false; isFail2banModalOpen = true"
      />

      <!-- Scheduled Backup & Restore Center Modal (Plan 05) -->
      <BackupCenterModal
        v-if="isBackupModalOpen"
        :isOpen="isBackupModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isBackupModalOpen = false"
      />

      <!-- App Deploy Profiles Modal (Plan 06) -->
      <DeployProfilesModal
        v-if="isDeployModalOpen"
        :isOpen="isDeployModalOpen"
        :sessionId="tab.id"
        :vaultSessionId="tab.sessionConfig.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isDeployModalOpen = false"
      />

      <!-- Env & Config Diff Modal (Plan 07) -->
      <EnvConfigDiffModal
        v-if="isEnvDiffModalOpen"
        :isOpen="isEnvDiffModalOpen"
        :sessionId="tab.id"
        :vaultSessionId="tab.sessionConfig.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isEnvDiffModalOpen = false"
      />

      <!-- Alerting Webhook & Watcher 24/7 Modal (Plan 08) -->
      <AlertWebhookModal
        v-if="isAlertWebhookModalOpen"
        :isOpen="isAlertWebhookModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        :initialUseSudo="tab.sessionConfig.username !== 'root'"
        @close="isAlertWebhookModalOpen = false"
      />

      <!-- Security & Hardening Auditor Modal -->
      <SecurityAuditorModal
        v-if="isSecurityModalOpen"
        :isOpen="isSecurityModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isSecurityModalOpen = false"
      />

      <!-- Server Setup & App Installer Modal -->
      <ServerInstallerModal
        v-if="isInstallerModalOpen"
        :isOpen="isInstallerModalOpen"
        :sessionId="tab.id"
        :hostTitle="`${tab.sessionConfig.username}@${tab.sessionConfig.host}`"
        @close="isInstallerModalOpen = false"
      />
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick, watch } from 'vue';
import { Icon } from '@iconify/vue';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { WebglAddon } from '@xterm/addon-webgl';
import '@xterm/xterm/css/xterm.css';

import { useVaultStore } from '../stores/vaultStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { useAiAgentStore } from '../stores/aiAgentStore.js';
import { tauriBridge } from '../services/tauriBridge.js';
import type { ActiveTab, SnippetItem, ServerMetrics } from '../types/index.js';
import DockerManagerModal from './DockerManagerModal.vue';
import SystemdManagerModal from './SystemdManagerModal.vue';
import TunnelManagerModal from './TunnelManagerModal.vue';
import WireguardManagerModal from './WireguardManagerModal.vue';
import CronManagerModal from './CronManagerModal.vue';
import FirewallPortsModal from './FirewallPortsModal.vue';
import Fail2banManagerModal from './Fail2banManagerModal.vue';
import NetworkSslModal from './NetworkSslModal.vue';
import ReverseProxyModal from './ReverseProxyModal.vue';
import SecurityLogAnalyzerModal from './SecurityLogAnalyzerModal.vue';
import BackupCenterModal from './BackupCenterModal.vue';
import DeployProfilesModal from './DeployProfilesModal.vue';
import EnvConfigDiffModal from './EnvConfigDiffModal.vue';
import AlertWebhookModal from './AlertWebhookModal.vue';
import SecurityAuditorModal from './SecurityAuditorModal.vue';
import ServerInstallerModal from './ServerInstallerModal.vue';

const props = defineProps<{
  tab: ActiveTab;
}>();

const vaultStore = useVaultStore();
const sessionStore = useSessionStore();
const dialogStore = useDialogStore();
const aiStore = useAiAgentStore();
const terminalRef = ref<HTMLDivElement | null>(null);

const showCommandsBar = ref(true);
const isReconnecting = ref(false);
const reconnectCountdown = ref(3);
let reconnectTimer: any = null;
let isExplicitlyClosed = false;
const hasConnectedOnce = ref(false);

// Docker Manager State
const hasDocker = ref(false);
const dockerNeedsSudo = ref(false);
const isDockerModalOpen = ref(false);

// Systemd Manager State
const hasSystemd = ref(true);
const systemdNeedsSudo = ref(false);
const isSystemdModalOpen = ref(false);

// Tunnel Manager State
const isTunnelModalOpen = ref(false);

// WireGuard VPN Manager State
const isWireguardModalOpen = ref(false);

// Cron Manager State
const isCronModalOpen = ref(false);

// Firewall & Ports State
const isFirewallModalOpen = ref(false);

// Fail2ban Manager State
const isFail2banModalOpen = ref(false);

// Network & SSL Inspector State
const isNetworkModalOpen = ref(false);

// Reverse Proxy & SSL Manager State
const isReverseProxyModalOpen = ref(false);

// Plan 04-08 Modal States
const isSecurityLogModalOpen = ref(false);
const isBackupModalOpen = ref(false);
const isDeployModalOpen = ref(false);
const isEnvDiffModalOpen = ref(false);
const isAlertWebhookModalOpen = ref(false);

// Security & Hardening Auditor State
const isSecurityModalOpen = ref(false);

// Server Setup & App Installer State
const isInstallerModalOpen = ref(false);

// Responsive Grouped Tool Dropdowns State
const activeToolMenu = ref<'system' | 'network' | 'security' | null>(null);

const isAnyModalOpen = computed(() =>
  isAddModalOpen.value ||
  isDockerModalOpen.value ||
  isSystemdModalOpen.value ||
  isTunnelModalOpen.value ||
  isWireguardModalOpen.value ||
  isCronModalOpen.value ||
  isFirewallModalOpen.value ||
  isFail2banModalOpen.value ||
  isNetworkModalOpen.value ||
  isReverseProxyModalOpen.value ||
  isSecurityLogModalOpen.value ||
  isBackupModalOpen.value ||
  isDeployModalOpen.value ||
  isEnvDiffModalOpen.value ||
  isAlertWebhookModalOpen.value ||
  isSecurityModalOpen.value ||
  isInstallerModalOpen.value
);

// Resource Metrics
const metrics = ref<ServerMetrics | null>(null);
const loadingMetrics = ref(false);
let metricsInterval: any = null;

// Context Menu State
const contextMenu = ref({
  show: false,
  x: 0,
  y: 0,
});
const hasTextSelected = ref(false);

function openContextMenu(e: MouseEvent) {
  focusThisTab();
  hasTextSelected.value = !!(term && term.hasSelection());
  
  // Calculate viewport boundaries
  const menuWidth = 210;
  const menuHeight = 240;
  let posX = e.clientX;
  let posY = e.clientY;

  if (posX + menuWidth > window.innerWidth) {
    posX = window.innerWidth - menuWidth - 10;
  }
  if (posY + menuHeight > window.innerHeight) {
    posY = window.innerHeight - menuHeight - 10;
  }

  contextMenu.value = {
    show: true,
    x: Math.max(10, posX),
    y: Math.max(10, posY),
  };
}

function closeContextMenu() {
  if (contextMenu.value.show) {
    contextMenu.value.show = false;
  }
  if (activeToolMenu.value) {
    activeToolMenu.value = null;
  }
}

function handleCopy() {
  closeContextMenu();
  if (term && term.hasSelection()) {
    const sel = term.getSelection();
    if (sel) {
      navigator.clipboard.writeText(sel);
    }
  }
}

function openMonitoringWindow() {
  const sessionId = props.tab.id;
  tauriBridge.openMonitoringWindow(sessionId, props.tab.title, props.tab.sessionConfig?.id);
}

function openInstallerWindow() {
  const sessionId = props.tab.id;
  tauriBridge.openInstallerWindow(sessionId, props.tab.title).catch(() => {
    // Fallback to modal if window opening fails
    isInstallerModalOpen.value = true;
  });
}

function handleAskCopilot() {
  const sessionId = props.tab.sessionConfig?.id || props.tab.id;
  aiStore.selectedSessionId = sessionId;
  aiStore.openDrawer();
}

function handleAskCopilotSelection() {
  closeContextMenu();
  if (term && term.hasSelection()) {
    handleAskAiAboutSelection();
  } else {
    handleAskCopilot();
  }
}

function handleAskAiAboutSelection() {
  closeContextMenu();
  if (!term) return;
  const selection = term.getSelection();
  if (!selection || !selection.trim()) return;

  if (aiStore.isThinking) {
    dialogStore.showToast('AI Copilot sedang memproses respon sebelumnya, mohon tunggu...', 'warning', 3000);
    return;
  }

  dialogStore.showToast('Mengirim teks pilihan terminal ke AI Copilot...', 'info', 2000);
  const sessionId = props.tab.sessionConfig?.id || props.tab.id;
  const prompt = `Tolong analisis potongan teks / pesan error dari terminal berikut dan berikan penjelasan serta solusi perbaikannya:\n\n\`\`\`\n${selection.trim()}\n\`\`\``;
  aiStore.sendPromptWithContext(prompt, sessionId);
}

async function handlePaste() {
  closeContextMenu();
  try {
    const text = await navigator.clipboard.readText();
    if (text) {
      tauriBridge.sshWrite(props.tab.id, text);
      if (term) term.focus();
    }
  } catch (err) {
    console.warn('Clipboard read failed', err);
  }
}

function handleSelectAll() {
  closeContextMenu();
  if (term) {
    term.selectAll();
    term.focus();
  }
}

function handleClearScreen() {
  closeContextMenu();
  if (term) {
    term.clear();
    term.focus();
  }
}

function handleResetTerminal() {
  closeContextMenu();
  if (term) {
    // Reset terminal state and disable stuck mouse tracking modes
    term.write('\x1b[!p\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[c');
    term.reset();
    term.focus();
  }
}

function handleToggleSftp() {
  closeContextMenu();
  sessionStore.toggleSftp(props.tab.id);
}

function handleDuplicateTab() {
  closeContextMenu();
  sessionStore.duplicateTab(props.tab.id);
}

function handleReconnect() {
  closeContextMenu();
  reconnect();
}

// Add / Edit Command Modal State
const isAddModalOpen = ref(false);
const editingSnippetId = ref<string | null>(null);
const newCmdTitle = ref('');
const newCmdBody = ref('');
const saveScope = ref<'session' | 'global'>('session');
const titleInputRef = ref<HTMLInputElement | null>(null);

let term: Terminal | null = null;
let fitAddon: FitAddon | null = null;
let unlistenData: (() => void) | null = null;
let unlistenClosed: (() => void) | null = null;
let resizeObserver: ResizeObserver | null = null;

// Combined snippets: Session-specific snippets + Global snippets (dynamically resolved from vault)
const allSnippets = computed<SnippetItem[]>(() => {
  const map = new Map<string, SnippetItem>();

  // 1. Global snippets from vault
  const globalSnippets = vaultStore.vault.snippets || [];
  globalSnippets.forEach(s => map.set(s.id, s));

  // 2. Session snippets directly from vault by matching session ID
  const vaultSession = vaultStore.vault.sessions.find(s => s.id === props.tab.sessionConfig.id);
  if (vaultSession && vaultSession.snippets) {
    vaultSession.snippets.forEach(s => map.set(s.id, s));
  } else if (props.tab.sessionConfig.snippets) {
    props.tab.sessionConfig.snippets.forEach(s => map.set(s.id, s));
  }

  return Array.from(map.values());
});

function formatMb(mb: number): string {
  if (!mb) return '0M';
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(1)}G`;
  }
  return `${mb}M`;
}

async function fetchMetrics() {
  if (!props.tab.connected) return;
  loadingMetrics.value = true;
  try {
    const res = await tauriBridge.sshGetServerMetrics(props.tab.id);
    metrics.value = res;
    props.tab.metrics = res;
  } catch (err) {
    // silently ignore
  } finally {
    loadingMetrics.value = false;
  }
}

function focusThisTab(e?: MouseEvent) {
  sessionStore.activeTabId = props.tab.id;
  if (isAnyModalOpen.value) return;

  const target = e?.target as HTMLElement | null;
  if (target && (target.tagName === 'INPUT' || target.tagName === 'SELECT' || target.tagName === 'TEXTAREA' || target.closest('[role="dialog"]') || target.closest('.fixed'))) {
    return;
  }

  if (term) {
    term.focus();
  }
}

// Watch active tab change: auto-focus terminal and fit viewport (only if modal is closed)
watch(
  () => sessionStore.activeTabId,
  (newActiveId) => {
    if (newActiveId === props.tab.id && !isAnyModalOpen.value && term) {
      nextTick(() => {
        fitTerminal();
        term?.focus();
      });
    }
  }
);

function executeSnippet(snp: SnippetItem) {
  if (!props.tab.connected) return;
  const cmd = snp.command.endsWith('\n') ? snp.command : `${snp.command}\n`;
  tauriBridge.sshWrite(props.tab.id, cmd);
  if (term) term.focus();
}

async function openAddModal() {
  editingSnippetId.value = null;
  newCmdTitle.value = '';
  newCmdBody.value = '';
  saveScope.value = 'session';
  isAddModalOpen.value = true;
  await nextTick();
  titleInputRef.value?.focus();
}

async function openEditModal(snp: SnippetItem) {
  editingSnippetId.value = snp.id;
  newCmdTitle.value = snp.title;
  newCmdBody.value = snp.command;

  // Determine if it was session or global
  const vaultSession = vaultStore.vault.sessions.find(s => s.id === props.tab.sessionConfig.id);
  const isSessionLevel = (vaultSession?.snippets || props.tab.sessionConfig.snippets || []).some(s => s.id === snp.id);
  saveScope.value = isSessionLevel ? 'session' : 'global';

  isAddModalOpen.value = true;
  await nextTick();
  titleInputRef.value?.focus();
}

async function saveCommand() {
  if (!newCmdTitle.value.trim() || !newCmdBody.value.trim()) return;

  const targetTitle = newCmdTitle.value.trim();
  const targetCommand = newCmdBody.value.trim().endsWith('\n') ? newCmdBody.value.trim() : `${newCmdBody.value.trim()}\n`;

  const snippetId = editingSnippetId.value || `snp_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`;
  const snippetItem: SnippetItem = {
    id: snippetId,
    title: targetTitle,
    command: targetCommand,
  };

  const targetSessionId = saveScope.value === 'session' ? props.tab.sessionConfig.id : null;

  // If editing and scope might have changed, remove old reference first
  if (editingSnippetId.value) {
    await vaultStore.removeSnippet(editingSnippetId.value, props.tab.sessionConfig.id);
  }

  // Save to persistent vault
  await vaultStore.saveSnippet(snippetItem, targetSessionId);

  // Synchronize local sessionConfig snippets array
  if (targetSessionId) {
    if (!props.tab.sessionConfig.snippets) props.tab.sessionConfig.snippets = [];
    const idx = props.tab.sessionConfig.snippets.findIndex(s => s.id === snippetId);
    if (idx >= 0) {
      props.tab.sessionConfig.snippets[idx] = { ...snippetItem };
    } else {
      props.tab.sessionConfig.snippets.push({ ...snippetItem });
    }
  }

  isAddModalOpen.value = false;
  editingSnippetId.value = null;
}

async function deleteSnippet(snp: SnippetItem) {
  const confirmed = await dialogStore.confirm({
    title: `Delete Command "${snp.title}"?`,
    description: `Are you sure you want to remove the quick command "${snp.command.trim()}"?`,
    confirmText: 'Delete',
    isDestructive: true,
  });
  if (!confirmed) return;

  await vaultStore.removeSnippet(snp.id, props.tab.sessionConfig.id);

  if (props.tab.sessionConfig.snippets) {
    props.tab.sessionConfig.snippets = props.tab.sessionConfig.snippets.filter(s => s.id !== snp.id);
  }
}

// Watch layout mode changes to trigger fit
watch(
  () => sessionStore.layoutMode,
  () => {
    setTimeout(() => {
      fitTerminal();
    }, 100);
  }
);

function handleKeydownCapture(e: KeyboardEvent) {
  // Intercept Ctrl+V at capture phase (before xterm sees it).
  // Read clipboard, send to SSH, drop the event entirely.
  if (e.ctrlKey && (e.key === 'v' || e.key === 'V') && !e.shiftKey && !e.altKey) {
    const target = e.target as Node | null;
    if (!terminalRef.value?.contains(target)) return;
    e.preventDefault();
    e.stopPropagation();
    navigator.clipboard.readText().then((text) => {
      if (text) tauriBridge.sshWrite(props.tab.id, text);
    }).catch(() => {});
  }
}

function onNetworkOnline() {
  if (!props.tab.connected && !isReconnecting.value && !isExplicitlyClosed) {
    if (term) term.writeln('\r\n\x1b[32m[Jaringan aktif kembali. Menyambungkan ulang SSH...]\x1b[0m\r\n');
    reconnect();
  }
}

function handleExternalReconnect(e: Event) {
  const detail = (e as CustomEvent<{ tabId?: string; force?: boolean }>).detail;
  if (!detail || detail.tabId !== props.tab.id || isExplicitlyClosed) return;
  if (isConnecting) return;
  if (!props.tab.connected || detail.force) {
    reconnect();
  }
}

onMounted(async () => {
  await nextTick();
  initTerminal();
  connectSsh();
  document.addEventListener('keydown', handleKeydownCapture, true);

  if (terminalRef.value) {
    resizeObserver = new ResizeObserver(() => {
      fitTerminal();
    });
    resizeObserver.observe(terminalRef.value);
  }

  // Global click listener to close context menu
  window.addEventListener('click', closeContextMenu);
  window.addEventListener('blur', closeContextMenu);
  window.addEventListener('online', onNetworkOnline);
  window.addEventListener('boba:ssh-reconnect-tab', handleExternalReconnect as EventListener);

  // Auto-fetch resource stats every 6 seconds for this tab
  metricsInterval = setInterval(() => {
    if (props.tab.connected) {
      fetchMetrics();
    }
  }, 6000);
});

onUnmounted(() => {
  window.removeEventListener('click', closeContextMenu);
  window.removeEventListener('blur', closeContextMenu);
  window.removeEventListener('online', onNetworkOnline);
  window.removeEventListener('boba:ssh-reconnect-tab', handleExternalReconnect as EventListener);
  window.removeEventListener('resize', handleWindowResize);
  if (resizeDebounceTimer) {
    clearTimeout(resizeDebounceTimer);
    resizeDebounceTimer = null;
  }
  isExplicitlyClosed = true;
  connectSeq += 1;
  cancelAutoReconnect();
  if (metricsInterval) {
    clearInterval(metricsInterval);
    metricsInterval = null;
  }
  if (resizeObserver) {
    resizeObserver.disconnect();
    resizeObserver = null;
  }
  cleanupListeners();
  document.removeEventListener('keydown', handleKeydownCapture, true);
  if (term) term.dispose();
  tauriBridge.sshClose(props.tab.id).catch(() => {});
});

function cleanupListeners() {
  if (unlistenData) {
    unlistenData();
    unlistenData = null;
  }
  if (unlistenClosed) {
    unlistenClosed();
    unlistenClosed = null;
  }
}

function cancelAutoReconnect() {
  if (reconnectTimer) {
    clearInterval(reconnectTimer);
    reconnectTimer = null;
  }
  isReconnecting.value = false;
  if (term) term.writeln('\r\n\x1b[90m[Auto-reconnect cancelled]\x1b[0m\r\n');
}

function scheduleAutoReconnect() {
  if (isExplicitlyClosed) return;
  cancelAutoReconnect();

  isReconnecting.value = true;
  reconnectCountdown.value = 3;

  if (term) {
    term.writeln(`\r\n\x1b[33m[Connection closed by remote host. Auto-reconnecting in 3s...]\x1b[0m\r\n`);
  }

  reconnectTimer = setInterval(() => {
    reconnectCountdown.value -= 1;
    if (reconnectCountdown.value <= 0) {
      clearInterval(reconnectTimer);
      reconnectTimer = null;
      isReconnecting.value = false;
      if (!isExplicitlyClosed) {
        connectSsh();
      }
    }
  }, 1000);
}

let resizeDebounceTimer: any = null;

function fitTerminal() {
  if (!fitAddon || !term || !terminalRef.value) return;
  if (terminalRef.value.clientWidth < 50 || terminalRef.value.clientHeight < 50) return;

  try {
    fitAddon.fit();
    const cols = term.cols;
    const rows = term.rows;

    // Strict validation: NEVER send 0 or negative dimensions to SSH PTY
    if (cols && rows && cols >= 10 && rows >= 2) {
      if (resizeDebounceTimer) clearTimeout(resizeDebounceTimer);
      resizeDebounceTimer = setTimeout(() => {
        if (props.tab.connected) {
          tauriBridge.sshResize(props.tab.id, cols, rows).catch(() => {});
        }
      }, 100);
    }
  } catch (e) {
    // Ignored if terminal container is temporarily hidden or reflowing
  }
}

function initTerminal() {
  if (!terminalRef.value) return;

  term = new Terminal({
    cursorBlink: true,
    fontFamily: '"Fira Code", "Cascadia Code", "Consolas", monospace',
    fontSize: 12,
    cursorStyle: 'bar',
    scrollback: 5000,
    allowTransparency: false,
    theme: {
      background: '#0b0d13',
      foreground: '#e2e8f0',
      cursor: '#38bdf8',
      selectionBackground: '#38bdf844',
      black: '#1e293b',
      red: '#f87171',
      green: '#4ade80',
      yellow: '#facc15',
      blue: '#60a5fa',
      magenta: '#c084fc',
      cyan: '#38bdf8',
      white: '#f1f5f9',
    },
  });

  // Track selection anchor & head for progressive keyboard selection
  let selAnchorCol = -1;
  let selAnchorRow = -1;
  let selHeadCol = -1;
  let selHeadRow = -1;
  let isKeyboardSelecting = false;

  // Key Event Interception: Handle text selection with Shift+Arrow & Navigation shortcuts
  term.attachCustomKeyEventHandler((e: KeyboardEvent) => {
    if (e.type === 'keydown') {
      // Standard Terminal Copy / Paste Shortcuts
      if (e.ctrlKey && e.shiftKey && (e.key === 'c' || e.key === 'C')) {
        handleCopy();
        return false;
      }
      if (e.ctrlKey && e.shiftKey && (e.key === 'v' || e.key === 'V')) {
        handlePaste();
        return false;
      }

      // If in full-screen curses apps (vim, nano, htop, less), let editing keys pass directly to remote app
      const isAltBuffer = term && term.buffer.active.type === 'alternate';

      // 1. Text Selection with Shift + Arrows & Ctrl + Shift + Left/Right (Word-by-word selection)
      if (!isAltBuffer && e.shiftKey && !e.altKey) {
        if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)) {
          if (!term) return false;
          const buffer = term.buffer.active;

          // Initialize anchor and head on first selection key press
          if (!isKeyboardSelecting || selAnchorCol === -1) {
            selAnchorCol = buffer.cursorX;
            selAnchorRow = buffer.baseY + buffer.cursorY;
            selHeadCol = buffer.cursorX;
            selHeadRow = buffer.baseY + buffer.cursorY;
            isKeyboardSelecting = true;
          }

          // Word-by-word jump with Ctrl+Shift+Left / Ctrl+Shift+Right
          if (e.ctrlKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
            const line = buffer.getLine(selHeadRow);
            const lineStr = line ? line.translateToString(false) : '';
             const isWordChar = (ch: string | undefined) => ch && /[a-zA-Z0-9_\-]/.test(ch);

            if (e.key === 'ArrowLeft') {
              let col = Math.min(selHeadCol, lineStr.length);
              // If at start of line, jump to end of previous line
              if (col <= 0) {
                if (selHeadRow > 0) {
                  selHeadRow -= 1;
                  const prevLine = buffer.getLine(selHeadRow);
                  selHeadCol = prevLine ? Math.max(0, prevLine.translateToString(true).length) : 0;
                }
              } else {
                col--;
                // Skip non-word chars backwards
                while (col > 0 && !isWordChar(lineStr[col])) {
                  col--;
                }
                // Skip word chars backwards
                while (col > 0 && isWordChar(lineStr[col - 1])) {
                  col--;
                }
                selHeadCol = Math.max(0, col);
              }
            } else if (e.key === 'ArrowRight') {
              let col = selHeadCol;
              const maxCol = lineStr.length;
              // If at or past end of line, jump to start of next line
              if (col >= maxCol || col >= term.cols) {
                if (selHeadRow < buffer.baseY + term.rows - 1) {
                  selHeadRow += 1;
                  selHeadCol = 0;
                }
              } else {
                // Skip current word chars forward
                while (col < maxCol && isWordChar(lineStr[col])) {
                  col++;
                }
                // Skip spaces/non-word chars forward to next word
                while (col < maxCol && !isWordChar(lineStr[col])) {
                  col++;
                }
                selHeadCol = Math.min(term.cols - 1, col);
              }
            }
          }
          // Character-by-character move with Shift+Left / Shift+Right / Up / Down / Home / End
          else if (!e.ctrlKey) {
            if (e.key === 'ArrowLeft') {
              if (selHeadCol > 0) {
                selHeadCol -= 1;
              } else if (selHeadRow > 0) {
                selHeadRow -= 1;
                selHeadCol = term.cols - 1;
              }
            } else if (e.key === 'ArrowRight') {
              if (selHeadCol < term.cols - 1) {
                selHeadCol += 1;
              } else {
                selHeadRow += 1;
                selHeadCol = 0;
              }
            } else if (e.key === 'ArrowUp') {
              selHeadRow = Math.max(0, selHeadRow - 1);
            } else if (e.key === 'ArrowDown') {
              selHeadRow = Math.min(buffer.baseY + term.rows - 1, selHeadRow + 1);
            } else if (e.key === 'Home') {
              selHeadCol = 0;
            } else if (e.key === 'End') {
              selHeadCol = term.cols - 1;
            }
          }

          // Determine start and end points in linear buffer terms
          const anchorLinear = selAnchorRow * term.cols + selAnchorCol;
          const headLinear = selHeadRow * term.cols + selHeadCol;

          const startLinear = Math.min(anchorLinear, headLinear);
          const endLinear = Math.max(anchorLinear, headLinear);
          const length = endLinear - startLinear;

          if (length > 0) {
            const startCol = startLinear % term.cols;
            const startRow = Math.floor(startLinear / term.cols);
            term.select(startCol, startRow, length);
          } else {
            term.clearSelection();
          }

          return false; // Prevent sending modifier sequence to remote shell
        }
      } else if (!e.shiftKey) {
        // Reset keyboard selection on regular arrow keys
        if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) {
          isKeyboardSelecting = false;
          selAnchorCol = -1;
          selAnchorRow = -1;
          selHeadCol = -1;
          selHeadRow = -1;
          if (term && term.hasSelection()) {
            term.clearSelection();
          }
        }
      }

      // 2. Delete selected text on Backspace or Delete key
      if (!isAltBuffer && (e.key === 'Backspace' || e.key === 'Delete') && !e.ctrlKey && !e.altKey && !e.shiftKey) {
        if (term && term.hasSelection()) {
          const selText = term.getSelection();
          const pos = term.getSelectionPosition();
          if (selText && pos) {
            const buffer = term.buffer.active;
            const curLinear = (buffer.baseY + buffer.cursorY) * term.cols + buffer.cursorX;
            const endLinear = pos.end.y * term.cols + pos.end.x;
            const length = Math.max(1, selText.length);

            let keysToSend = '';
            // Align cursor to the end of the selection before backspacing
            if (curLinear < endLinear) {
              const forwardSteps = endLinear - curLinear;
              keysToSend += '\x1b[C'.repeat(forwardSteps);
            } else if (curLinear > endLinear) {
              const backSteps = curLinear - endLinear;
              keysToSend += '\x1b[D'.repeat(backSteps);
            }

            // Send backspace for each character in selection
            keysToSend += '\x7f'.repeat(length);
            tauriBridge.sshWrite(props.tab.id, keysToSend);

            term.clearSelection();
            isKeyboardSelecting = false;
            selAnchorCol = -1;
            selAnchorRow = -1;
            selHeadCol = -1;
            selHeadRow = -1;
            return false;
          }
        }
      }

      // 3. Ctrl+C: Copy if text is selected, otherwise allow sending SIGINT (interrupt) to shell
      if (e.ctrlKey && (e.key === 'c' || e.key === 'C') && !e.shiftKey && !e.altKey) {
        if (term && term.hasSelection()) {
          const sel = term.getSelection();
          if (sel) {
            navigator.clipboard.writeText(sel);
            return false; // Don't send SIGINT when user is copying highlighted text
          }
        }
      }

      // 4. Tab Navigation Shortcuts
      if (e.ctrlKey && (e.key === 'Tab' || e.code === 'Tab')) {
        if (e.shiftKey) {
          sessionStore.prevTab();
        } else {
          sessionStore.nextTab();
        }
        return false;
      }

      if (e.ctrlKey && (e.key === '`' || e.code === 'Backquote')) {
        sessionStore.nextTab();
        return false;
      }

      if (e.ctrlKey && e.key === 'PageDown') {
        sessionStore.nextTab();
        return false;
      }
      if (e.ctrlKey && e.key === 'PageUp') {
        sessionStore.prevTab();
        return false;
      }

      if (e.altKey && e.key >= '1' && e.key <= '9') {
        sessionStore.selectTabByIndex(parseInt(e.key, 10) - 1);
        return false;
      }

      if (e.altKey && e.key === 'ArrowRight') {
        sessionStore.nextTab();
        return false;
      }
      if (e.altKey && e.key === 'ArrowLeft') {
        sessionStore.prevTab();
        return false;
      }
    }
    return true;
  });

  fitAddon = new FitAddon();
  term.loadAddon(fitAddon);

  term.open(terminalRef.value);

  // Intercept hidden textarea
  if (term.textarea) {
    term.textarea.addEventListener('keydown', (e: KeyboardEvent) => {
      if (e.ctrlKey && (e.key === 'Tab' || e.code === 'Tab')) {
        e.preventDefault();
        e.stopPropagation();
        if (e.shiftKey) {
          sessionStore.prevTab();
        } else {
          sessionStore.nextTab();
        }
        return false;
      }
    }, { capture: true });
  }



  try {
    const webgl = new WebglAddon();
    term.loadAddon(webgl);
  } catch (e) {
    console.warn('WebGL addon not supported, falling back to canvas', e);
  }

  fitTerminal();

  term.onData((data) => {
    if (isReconnecting.value) {
      cancelAutoReconnect();
      return;
    }
    tauriBridge.sshWrite(props.tab.id, data);
  });

  term.onResize((size) => {
    if (props.tab.connected && size.cols >= 10 && size.rows >= 2) {
      if (resizeDebounceTimer) clearTimeout(resizeDebounceTimer);
      resizeDebounceTimer = setTimeout(() => {
        if (props.tab.connected) {
          tauriBridge.sshResize(props.tab.id, size.cols, size.rows).catch(() => {});
        }
      }, 100);
    }
  });

  // Clamp selection so that dragging down into empty buffer space only selects up to the last content character
  let isClamping = false;
  const clampSelectionToContent = () => {
    if (!term || !term.hasSelection()) return;
    const pos = term.getSelectionPosition();
    if (!pos) return;

    const buffer = term.buffer.active;
    let lastRow = -1;
    let lastCol = -1;

    // Scan backwards from bottom visible row to find the true last line with text content
    const endScanRow = buffer.baseY + term.rows - 1;
    for (let y = endScanRow; y >= 0; y--) {
      const line = buffer.getLine(y);
      if (line) {
        const str = line.translateToString(true);
        if (str.length > 0) {
          lastRow = y;
          lastCol = str.length;
          break;
        }
      }
    }

    if (lastRow === -1) {
      lastRow = buffer.baseY + buffer.cursorY;
      lastCol = buffer.cursorX;
    }

    const endLinear = pos.end.y * term.cols + pos.end.x;
    const maxLinear = lastRow * term.cols + lastCol;

    if (endLinear > maxLinear) {
      const startLinear = pos.start.y * term.cols + pos.start.x;
      if (startLinear < maxLinear) {
        const startCol = startLinear % term.cols;
        const startRow = Math.floor(startLinear / term.cols);
        const length = maxLinear - startLinear;
        term.select(startCol, startRow, length);
      } else {
        term.clearSelection();
      }
    }
  };

  term.onSelectionChange(() => {
    if (isClamping || !term || !term.hasSelection()) return;
    isClamping = true;
    try {
      clampSelectionToContent();
    } finally {
      isClamping = false;
    }
  });

  terminalRef.value?.addEventListener('mouseup', () => {
    if (term && term.hasSelection()) {
      isClamping = true;
      try {
        clampSelectionToContent();
      } finally {
        isClamping = false;
      }
    }
  });

  window.addEventListener('resize', handleWindowResize);
}

function handleWindowResize() {
  fitTerminal();
}

let connectSeq = 0;
let isConnecting = false;

async function connectSsh() {
  if (!term || !fitAddon || isExplicitlyClosed) return;
  const seq = ++connectSeq;
  isConnecting = true;
  props.tab.connected = false;
  props.tab.error = undefined;

  // Cleanup existing listeners and old SSH backend session before connecting
  cleanupListeners();
  await tauriBridge.sshClose(props.tab.id).catch(() => {});
  if (seq !== connectSeq || isExplicitlyClosed || !term) {
    if (seq === connectSeq) isConnecting = false;
    return;
  }

  term.writeln(`\x1b[36mConnecting to ${props.tab.sessionConfig.username}@${props.tab.sessionConfig.host}:${props.tab.sessionConfig.port}...\x1b[0m\r\n`);

  try {
    // Register listeners
    const uData = await tauriBridge.onSshData(props.tab.id, (data) => {
      if (seq !== connectSeq || isExplicitlyClosed || !term) return;
      term.write(data);
    });

    const uClosed = await tauriBridge.onSshClosed(props.tab.id, () => {
      if (seq !== connectSeq || isExplicitlyClosed) return;
      props.tab.connected = false;
      scheduleAutoReconnect();
    });

    if (seq !== connectSeq || isExplicitlyClosed) {
      uData();
      uClosed();
      if (seq === connectSeq) isConnecting = false;
      return;
    }
    unlistenData = uData;
    unlistenClosed = uClosed;

    // Lookup SSH key if key auth is used
    let keyItem;
    if (props.tab.sessionConfig.auth_type === 'key') {
      if (props.tab.sessionConfig.key_id) {
        keyItem = vaultStore.vault.keys.find(k => k.id === props.tab.sessionConfig.key_id);
        if (!keyItem) {
          throw new Error(`Configured SSH Key (ID: ${props.tab.sessionConfig.key_id}) not found in vault.`);
        }
      } else {
        throw new Error('No SSH Key selected for this session. Please edit session and attach a key.');
      }
    }

    const { resolveJumpChain } = await import('../utils/fleetManager.js');
    const jumpRes = resolveJumpChain(
      props.tab.sessionConfig,
      vaultStore.vault.sessions,
      vaultStore.vault.keys,
    );
    if (jumpRes.error) {
      throw new Error(jumpRes.error);
    }

    const { cols, rows } = term;
    await tauriBridge.sshConnect(
      props.tab.id,
      props.tab.sessionConfig,
      keyItem,
      cols || 80,
      rows || 24,
      jumpRes.hops
    );
    if (seq !== connectSeq || isExplicitlyClosed || !term) {
      if (seq === connectSeq) isConnecting = false;
      return;
    }

    // Clear previous disconnect messages / history on successful connect
    term.clear();
    // Disable any lingering mouse reporting modes from previous sessions
    term.write('\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l');
    props.tab.connected = true;
    hasConnectedOnce.value = true;
    term.focus();

    // Fetch initial metrics
    setTimeout(() => {
      if (seq !== connectSeq || !props.tab.connected || isExplicitlyClosed) return;
      fetchMetrics();
      checkDockerAvailability();
      checkSystemdAvailability();
    }, 1000);
  } catch (err: any) {
    if (seq !== connectSeq || isExplicitlyClosed) return;
    props.tab.connected = false;
    props.tab.error = String(err);
    if (term) term.writeln(`\x1b[31mConnection error: ${err}\x1b[0m\r\n`);

    const errStr = String(err).toLowerCase();
    const isAuthError = errStr.includes('auth') || errStr.includes('credential') || errStr.includes('password') || errStr.includes('key') || errStr.includes('denied');

    // Only auto-reconnect if session was successfully established before and error is not authentication rejection
    if (!isExplicitlyClosed && !isAuthError && hasConnectedOnce.value) {
      scheduleAutoReconnect();
    }
  } finally {
    if (seq === connectSeq) isConnecting = false;
  }
}

async function checkDockerAvailability() {
  if (!props.tab.connected) return;
  try {
    const checkOut = await tauriBridge.sshExecCommand(props.tab.id, 'export PATH="$PATH:/usr/local/bin:/snap/bin"; which docker || command -v docker || [ -x /snap/bin/docker ] && echo "/snap/bin/docker"');
    if (checkOut && checkOut.trim() && !checkOut.toLowerCase().includes('not found') && !checkOut.toLowerCase().includes('no docker')) {
      hasDocker.value = true;

      // Check if docker needs sudo
      try {
        const testPs = await tauriBridge.sshExecCommand(props.tab.id, 'docker ps -q');
        if (testPs.toLowerCase().includes('permission denied')) {
          dockerNeedsSudo.value = true;
        }
      } catch {
        dockerNeedsSudo.value = true;
      }
    } else {
      hasDocker.value = false;
    }
  } catch {
    hasDocker.value = false;
  }
}

async function checkSystemdAvailability() {
  if (!props.tab.connected) return;
  try {
    const checkOut = await tauriBridge.sshExecCommand(props.tab.id, 'which systemctl || command -v systemctl');
    if (checkOut && checkOut.trim() && !checkOut.toLowerCase().includes('not found') && !checkOut.toLowerCase().includes('no systemctl')) {
      hasSystemd.value = true;

      if (props.tab.sessionConfig?.username && props.tab.sessionConfig.username !== 'root') {
        systemdNeedsSudo.value = true;
      }
    } else {
      hasSystemd.value = false;
    }
  } catch {
    hasSystemd.value = false;
  }
}

function reconnect() {
  cancelAutoReconnect();
  if (term) term.clear();
  connectSsh();
}
</script>
