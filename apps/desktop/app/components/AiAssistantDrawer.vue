<template>
  <aside
    v-show="aiStore.isDrawerOpen"
    :style="{ width: `${drawerWidth}px` }"
    :class="[
      'relative border-l border-boba-800 bg-boba-950 flex flex-col h-full shrink-0 select-none z-30 font-sans shadow-2xl',
      isResizing ? 'select-none pointer-events-auto' : 'transition-[width] duration-150'
    ]"
  >
    <!-- Resize Handle (Left Edge — kept inside drawer edge so it never overlaps workspace scrollbar) -->
    <div
      @mousedown="startResize"
      @dblclick="toggleExpandWidth"
      class="absolute left-0 top-0 bottom-0 w-1.5 cursor-col-resize hover:bg-boba-accent/60 active:bg-boba-accent transition-colors z-40 group flex items-center justify-center"
      title="Tarik untuk ubah ukuran chat (klik ganda untuk perlebar/kecilkan)"
    >
      <div class="h-8 w-0.5 rounded-full bg-slate-600/40 group-hover:bg-sky-400 transition-colors"></div>
    </div>

    <!-- Drawer Header -->
    <div class="h-11 px-3 bg-boba-900 border-b border-boba-800 flex items-center justify-between shrink-0">
      <div class="flex items-center space-x-2 truncate">
        <Icon icon="lucide:sparkles" class="w-4 h-4 text-purple-400" />
        <span class="font-bold text-xs text-sky-300">AI Server Copilot</span>
      </div>

      <div class="flex items-center space-x-1">
        <!-- Provider Settings Button -->
        <button
          @click="aiStore.isProviderModalOpen = true"
          class="p-1 rounded text-slate-400 hover:text-white hover:bg-boba-800 text-xs transition"
          title="Pengaturan Provider & Model AI"
        >
          <Icon icon="lucide:settings" class="w-3.5 h-3.5" />
        </button>

        <!-- Compact Context Button -->
        <button
          @click="handleCompactChat()"
          :disabled="!canCompactNow"
          class="p-1 rounded text-slate-400 hover:text-amber-300 hover:bg-boba-800 text-xs transition disabled:opacity-35 disabled:hover:text-slate-400 disabled:cursor-not-allowed"
          title="Ringkas (Compact) konteks chat untuk hemat token (/compact)"
        >
          <Icon icon="lucide:layers" :class="['w-3.5 h-3.5', aiStore.isCompacting ? 'animate-spin text-amber-400' : '']" />
        </button>

        <!-- Export Runbook Dropdown / Button -->
        <button
          @click="handleExportRunbook"
          class="p-1 rounded text-slate-400 hover:text-emerald-400 hover:bg-boba-800 text-xs transition"
          title="Ekspor Percakapan / Runbook (Markdown & Script)"
        >
          <Icon icon="lucide:file-text" class="w-3.5 h-3.5" />
        </button>

        <!-- Clear Chat History -->
        <button
          @click="handleClearChat"
          class="p-1 rounded text-slate-400 hover:text-rose-400 hover:bg-boba-800 text-xs transition"
          title="Bersihkan riwayat chat sesi ini"
        >
          <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
        </button>

        <!-- Toggle Expand / Shrink Width -->
        <button
          @click="toggleExpandWidth"
          class="p-1 rounded text-slate-400 hover:text-white hover:bg-boba-800 text-xs transition font-mono"
          :title="drawerWidth > 550 ? 'Kembalikan ukuran normal' : 'Perlebar room chat'"
        >
          <Icon :icon="drawerWidth > 550 ? 'lucide:minimize-2' : 'lucide:maximize-2'" class="w-3.5 h-3.5" />
        </button>

        <!-- Close Drawer Button -->
        <button
          @click="aiStore.closeDrawer"
          class="p-1 rounded text-slate-400 hover:text-white hover:bg-boba-800 text-xs transition"
          title="Tutup drawer AI Copilot (Ctrl+Shift+A)"
        >
          ✕
        </button>
      </div>
    </div>

    <!-- Target Server / Database Bar -->
    <div class="px-3 py-1.5 bg-boba-900/70 border-b border-boba-800 flex items-center justify-between text-[11px] text-slate-400">
      <div class="flex items-center space-x-1.5 shrink-0">
        <Icon :icon="isDbTarget ? 'lucide:database' : 'lucide:server'" :class="['w-3.5 h-3.5', isDbTarget ? 'text-indigo-400' : 'text-sky-400']" />
        <span class="text-[10px] uppercase font-mono text-slate-400 font-semibold tracking-wider">Target:</span>
      </div>
      <div class="flex-1 ml-2">
        <select
          v-model="aiStore.selectedSessionId"
          class="w-full bg-boba-950 border border-boba-800 text-sky-300 rounded px-2 py-0.5 text-[11px] focus:outline-none focus:border-boba-accent focus:ring-1 focus:ring-boba-accent/30 font-mono cursor-pointer transition"
        >
          <option value="">-- Pilih Target SSH / Database --</option>
          <optgroup v-if="availableDatabases.length > 0" :label="aiStore.aiLanguage === 'en' ? '🗄️ Database Connections' : '🗄️ Koneksi Database'">
            <option v-for="d in availableDatabases" :key="getDbTargetId(d.id)" :value="getDbTargetId(d.id)">
              🗄️ {{ d.name }} ({{ d.engine.toUpperCase() }} • {{ d.host || 'localhost' }})
            </option>
          </optgroup>
          <optgroup v-if="availableSessions.length > 0" :label="aiStore.aiLanguage === 'en' ? '💻 SSH Remote Sessions' : '💻 Sesi Remote SSH'">
            <option v-for="s in availableSessions" :key="s.id" :value="s.id">
              💻 {{ s.name }} ({{ s.username }}@{{ s.host }})
            </option>
          </optgroup>
        </select>
      </div>
    </div>

    <!-- Percakapan Aktif, Riwayat & Chat Baru Bar -->
    <div class="px-3 py-1.5 bg-boba-950/90 border-b border-boba-800/80 flex items-center justify-between text-xs shrink-0">
      <div class="flex items-center space-x-1.5 truncate flex-1 mr-2">
        <button
          @click="isHistoryOpen = !isHistoryOpen"
          type="button"
          :class="[
            'px-2 py-0.8 rounded border text-[10.5px] flex items-center space-x-1.5 transition truncate max-w-[200px] sm:max-w-[250px]',
            isHistoryOpen
              ? 'bg-sky-950 text-sky-200 border-sky-600/60 shadow-sm'
              : 'bg-boba-900/90 hover:bg-boba-850 text-slate-300 hover:text-white border-boba-800'
          ]"
          :title="`Klik untuk ${isHistoryOpen ? 'tutup' : 'buka'} riwayat chat server ini`"
        >
          <span>💬</span>
          <span class="truncate font-medium">{{ aiStore.activeThread?.title || 'Percakapan Baru' }}</span>
          <span class="text-[9px] text-slate-400">▼</span>
        </button>

        <span class="text-[10px] text-slate-500 font-mono hidden sm:inline">
          ({{ currentMessages.length }} pesan)
        </span>
        <button
          v-if="currentMessages.length > 0"
          @click="canCompactNow && handleCompactChat()"
          type="button"
          :disabled="!canCompactNow"
          :class="[
            'px-1.5 py-0.5 rounded border text-[9.5px] font-mono transition shrink-0',
            aiStore.autoCompactTokens > 0 && activeContextTokens >= aiStore.autoCompactTokens * 0.75
              ? 'bg-amber-950/50 border-amber-500/50 text-amber-300 hover:bg-amber-900/60'
              : 'bg-boba-900/80 border-boba-800 text-slate-400 hover:text-slate-200 hover:border-boba-700',
            !canCompactNow ? 'opacity-60 cursor-default' : 'cursor-pointer'
          ]"
          :title="`Estimasi konteks aktif: ~${activeContextTokens} token. Klik atau ketik /compact untuk meringkas.`"
        >
          ~{{ formattedActiveTokens }} tok
        </button>
        <button
          v-if="hostMemorySummary.hostKey"
          @click="toggleMemoryPanel"
          type="button"
          :class="[
            'px-1.5 py-0.5 rounded border text-[9.5px] font-mono transition shrink-0 cursor-pointer',
            isMemoryOpen
              ? 'bg-emerald-600/30 border-emerald-400 text-emerald-100'
              : hostMemoryTotal > 0
                ? 'bg-emerald-950/40 border-emerald-500/40 text-emerald-300 hover:bg-emerald-900/50'
                : 'bg-boba-900/80 border-boba-800 text-slate-500 hover:text-slate-300 hover:border-boba-700'
          ]"
          :title="`Memori Host (${hostMemorySummary.hostKey}): ${hostMemorySummary.factsCount} fakta, ${hostMemorySummary.playbooksCount} cache step, ${hostMemorySummary.incidentsCount} riwayat insiden. Klik untuk kelola (/memory).`"
        >
          🧠 {{ hostMemoryTotal }}
        </button>
        <span
          v-if="activeMemoryHitLabel"
          class="px-1.5 py-0.5 rounded border text-[9.5px] font-mono shrink-0 bg-amber-950/40 border-amber-500/40 text-amber-300"
          :title="`Smart Prompt aktif untuk ${hostMemorySummary.hostKey}: ${activeMemoryHitLabel}`"
        >
          {{ activeMemoryHitLabel }}
        </span>
      </div>

      <div class="flex items-center space-x-1.5 shrink-0">
        <!-- Tombol Riwayat Chat -->
        <button
          @click="isHistoryOpen = !isHistoryOpen; if (isHistoryOpen) isMemoryOpen = false;"
          type="button"
          :class="[
            'px-2 py-0.8 rounded text-[10.5px] border transition flex items-center space-x-1 font-medium',
            isHistoryOpen
              ? 'bg-sky-600/30 border-sky-500/60 text-sky-200'
              : 'bg-boba-900 hover:bg-boba-850 border-boba-800 text-slate-400 hover:text-slate-200'
          ]"
          title="Buka / tutup daftar riwayat chat server ini"
        >
          <span>🕒</span>
          <span>Riwayat ({{ aiStore.currentSessionThreads.length }})</span>
        </button>

        <!-- Tombol Buat Chat Baru -->
        <button
          @click="handleNewChat"
          type="button"
          class="px-2.5 py-0.8 rounded-lg bg-sky-600/20 hover:bg-sky-600/35 text-sky-200 border border-sky-500/40 hover:border-sky-400 text-[10.5px] font-semibold transition flex items-center space-x-1 shadow-sm"
          title="Mulai topik percakapan baru untuk server ini"
        >
          <span>+</span>
          <span>Chat Baru</span>
        </button>
      </div>
    </div>

    <!-- Panel Riwayat Percakapan (History View) -->
    <div
      v-if="isHistoryOpen"
      class="flex-1 overflow-y-auto p-3 space-y-2.5 no-scrollbar bg-boba-950/70"
    >
      <div class="flex items-center justify-between pb-2 border-b border-boba-800/80">
        <div class="flex items-center space-x-1.5 truncate mr-2">
          <span class="text-sm">🕒</span>
          <span class="font-bold text-xs text-slate-200">Riwayat Percakapan</span>
          <span class="text-[10px] text-sky-300/80 font-mono truncate max-w-[120px]">({{ currentTargetLabel }})</span>
        </div>
        <button
          @click="handleNewChat"
          type="button"
          class="px-2.5 py-1 bg-sky-600 hover:bg-sky-500 text-white font-medium rounded-lg text-[10.5px] transition flex items-center space-x-1 shadow shrink-0"
        >
          <span>+</span>
          <span>Buat Chat Baru</span>
        </button>
      </div>

      <!-- Thread Cards List -->
      <div v-if="aiStore.currentSessionThreads.length === 0" class="py-16 text-center text-slate-500 text-xs space-y-2">
        <div class="text-2xl">💬</div>
        <p>Belum ada riwayat percakapan untuk server ini.</p>
        <button
          @click="handleNewChat"
          type="button"
          class="px-3 py-1 bg-boba-900 hover:bg-boba-800 border border-boba-750 text-slate-300 rounded text-[11px] transition inline-flex items-center space-x-1"
        >
          <span>+ Mulai Chat Pertama</span>
        </button>
      </div>
      <div v-else class="space-y-2 pt-1">
        <div
          v-for="thread in aiStore.currentSessionThreads"
          :key="thread.id"
          @click="handleSelectThread(thread.id)"
          :class="[
            'p-3 rounded-xl border transition-all cursor-pointer group flex flex-col space-y-1.5 relative',
            thread.id === aiStore.activeThread?.id
              ? 'bg-sky-950/30 border-sky-500/60 shadow-[0_0_10px_rgba(14,165,233,0.15)]'
              : 'bg-boba-900/70 hover:bg-boba-900 border-boba-800 hover:border-boba-700'
          ]"
        >
          <div class="flex items-center justify-between">
            <div class="flex items-center space-x-2 truncate mr-2">
              <span class="text-xs">{{ thread.id === aiStore.activeThread?.id ? '💬' : '🗨️' }}</span>
              <span
                :class="[
                  'font-semibold text-[11.5px] truncate',
                  thread.id === aiStore.activeThread?.id ? 'text-sky-300' : 'text-slate-200 group-hover:text-white'
                ]"
              >
                {{ thread.title || 'Percakapan Tanpa Judul' }}
              </span>
              <span
                v-if="thread.id === aiStore.activeThread?.id"
                class="px-1.5 py-0.2 rounded text-[8.5px] bg-sky-900/60 text-sky-300 border border-sky-700 uppercase font-mono font-bold"
              >
                Aktif
              </span>
            </div>

            <!-- Action: Delete Thread -->
            <button
              @click.stop="handleDeleteThread(thread.id)"
              type="button"
              class="p-1 text-slate-500 hover:text-rose-400 hover:bg-rose-950/40 rounded transition"
              title="Hapus percakapan ini dari riwayat"
            >
              🗑️
            </button>
          </div>

          <!-- Snippet preview of last message -->
          <div class="text-[10.5px] text-slate-400 truncate pr-6 font-sans">
            {{ getThreadSnippet(thread) }}
          </div>

          <div class="flex items-center justify-between text-[9.5px] text-slate-500 font-mono pt-0.5">
            <span>{{ (thread.messages || []).filter(m => m.role !== 'tool').length }} pesan</span>
            <span>{{ formatDateTime(thread.updatedAt || thread.createdAt) }}</span>
          </div>
        </div>
      </div>
    </div>

    <!-- Panel Memori & Step Cache Host -->
    <div
      v-else-if="isMemoryOpen"
      class="flex-1 overflow-y-auto p-3 space-y-3 no-scrollbar bg-boba-950/70 text-xs text-slate-200"
    >
      <div class="flex items-center justify-between pb-2 border-b border-boba-800/80">
        <div class="flex items-center space-x-1.5 truncate mr-2">
          <span class="text-sm">🧠</span>
          <span class="font-bold text-xs text-slate-200">Memori &amp; Cache Host</span>
          <span v-if="hostMemorySummary.hostKey" class="text-[10px] text-emerald-300/90 font-mono truncate max-w-[130px]">
            ({{ hostMemorySummary.hostKey }})
          </span>
        </div>
        <div class="flex items-center space-x-1.5 shrink-0">
          <button
            v-if="hostMemoryTotal > 0"
            @click="handleClearHostMemory"
            type="button"
            class="px-2 py-1 bg-rose-950/50 hover:bg-rose-900/60 border border-rose-500/40 text-rose-300 rounded text-[10px] transition"
            title="Hapus semua memori untuk host ini"
          >
            Hapus Semua
          </button>
          <button
            @click="isMemoryOpen = false"
            type="button"
            class="px-2 py-1 bg-boba-900 hover:bg-boba-800 border border-boba-750 text-slate-300 rounded text-[10px] transition"
          >
            Tutup
          </button>
        </div>
      </div>

      <!-- Quick Add Note / Security History -->
      <div class="flex items-center space-x-1.5">
        <input
          v-model="memoryQuickInput"
          @keydown.enter.prevent="handleQuickRemember"
          type="text"
          placeholder="Tambah catatan / riwayat hack (mis. pernah kena xmrig di /tmp/.x)"
          class="flex-1 px-2.5 py-1.5 rounded-lg bg-boba-900 border border-boba-800 focus:border-emerald-500/60 focus:outline-none text-[11px] text-slate-200 placeholder-slate-500"
        />
        <button
          @click="handleQuickRemember"
          :disabled="!memoryQuickInput.trim()"
          type="button"
          class="px-2.5 py-1.5 rounded-lg bg-emerald-600/80 hover:bg-emerald-500 disabled:opacity-40 text-white text-[10.5px] font-semibold transition shrink-0"
        >
          Simpan
        </button>
      </div>

      <div v-if="hostMemoryTotal === 0" class="py-10 text-center text-slate-500 text-xs space-y-1.5">
        <div class="text-2xl">🧠</div>
        <p>Belum ada memori, cache langkah, atau riwayat keamanan untuk host ini.</p>
        <p class="text-[10.5px] text-slate-500">AI akan mencatat otomatis dari eksekusi yang berhasil, atau Anda bisa menambahkannya di atas / lewat <code class="text-emerald-300">/remember</code>.</p>
      </div>

      <template v-else>
        <!-- Security Incident History -->
        <div v-if="hostMemorySummary.incidents.length > 0" class="space-y-1.5">
          <div class="text-[10.5px] font-semibold uppercase tracking-wider text-rose-300 flex items-center space-x-1">
            <span>🛡️</span>
            <span>Riwayat Insiden Keamanan ({{ hostMemorySummary.incidents.length }})</span>
          </div>
          <div
            v-for="inc in hostMemorySummary.incidents"
            :key="inc.id"
            class="p-2.5 rounded-lg bg-rose-950/25 border border-rose-500/30 space-y-1 relative group"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="font-semibold text-[11px] text-rose-200 leading-snug">{{ inc.title }}</div>
              <button
                @click="handleDeleteMemoryItem('incident', inc.id)"
                type="button"
                class="text-slate-500 hover:text-rose-400 text-[11px] shrink-0"
                title="Hapus riwayat insiden ini"
              >
                🗑️
              </button>
            </div>
            <div class="text-[10px] text-slate-300 font-mono">Vektor: {{ inc.vector }}</div>
            <div v-if="inc.indicators.length > 0" class="text-[10px] text-amber-300/90 font-mono break-all">
              IOC: {{ inc.indicators.join(', ') }}
            </div>
            <div class="text-[9.5px] text-slate-500 font-mono">
              Dicatat: {{ formatDateTime(inc.recordedAt) }}
              <span v-if="inc.lastCheckedAt"> • Dicek ulang: {{ formatDateTime(inc.lastCheckedAt) }}</span>
            </div>
          </div>
        </div>

        <!-- Step Playbook Cache -->
        <div v-if="hostMemorySummary.playbooks.length > 0" class="space-y-1.5">
          <div class="text-[10.5px] font-semibold uppercase tracking-wider text-amber-300 flex items-center space-x-1">
            <span>⚡</span>
            <span>Cache Langkah Berhasil ({{ hostMemorySummary.playbooks.length }})</span>
          </div>
          <div
            v-for="pb in hostMemorySummary.playbooks"
            :key="pb.id"
            class="p-2.5 rounded-lg bg-boba-900/80 border border-boba-800 space-y-1"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="font-semibold text-[11px] text-slate-200 leading-snug">
                {{ pb.intent }}
                <span class="ml-1 text-[9.5px] font-mono text-amber-300/90">({{ pb.successCount }}x)</span>
              </div>
              <button
                @click="handleDeleteMemoryItem('playbook', pb.id)"
                type="button"
                class="text-slate-500 hover:text-rose-400 text-[11px] shrink-0"
                title="Hapus cache langkah ini"
              >
                🗑️
              </button>
            </div>
            <div class="text-[10px] text-slate-400 font-mono break-all">
              {{ pb.steps.map(s => s.commandOrQuery).join(' → ') }}
            </div>
          </div>
        </div>

        <!-- Server Facts -->
        <div v-if="hostMemorySummary.facts.length > 0" class="space-y-1.5">
          <div class="text-[10.5px] font-semibold uppercase tracking-wider text-emerald-300 flex items-center space-x-1">
            <span>📌</span>
            <span>Fakta Environment &amp; Kebiasaan ({{ hostMemorySummary.facts.length }})</span>
          </div>
          <div
            v-for="fact in hostMemorySummary.facts"
            :key="fact.id"
            class="px-2.5 py-2 rounded-lg bg-boba-900/70 border border-boba-800 flex items-start justify-between gap-2"
          >
            <div class="text-[10.5px] leading-snug">
              <span class="px-1 py-0.2 rounded bg-boba-800 text-emerald-300 font-mono text-[9.5px] mr-1">{{ fact.category }}</span>
              <span class="font-semibold text-slate-200">{{ fact.key }}:</span>
              <span class="text-slate-300 ml-1">{{ fact.value }}</span>
            </div>
            <button
              @click="handleDeleteMemoryItem('fact', fact.id)"
              type="button"
              class="text-slate-500 hover:text-rose-400 text-[11px] shrink-0"
              title="Hapus fakta ini"
            >
              🗑️
            </button>
          </div>
        </div>
      </template>
    </div>

    <!-- Chat Messages Feed -->
    <div
      v-else
      ref="chatFeedRef"
      @scroll="handleChatScroll"
      class="flex-1 overflow-y-auto p-3 space-y-3.5 text-xs text-slate-200 relative"
    >
      <!-- Empty State with Quick Starter Chips -->
      <div
        v-if="currentMessages.length === 0"
        class="h-full flex flex-col items-center justify-center text-center space-y-4 px-4 py-8 text-slate-400"
      >
        <div class="w-12 h-12 rounded-xl bg-boba-900 border border-boba-800 flex items-center justify-center text-2xl shadow-lg">
          <Icon :icon="isDbTarget ? 'lucide:database' : 'lucide:sparkles'" :class="isDbTarget ? 'text-indigo-400' : 'text-amber-400'" class="w-6 h-6" />
        </div>
        <div class="space-y-1">
          <h4 class="font-bold text-slate-100 text-sm">
            {{ isDbTarget ? 'BOBA AI Database Copilot' : 'BOBA AI Server Copilot' }}
          </h4>
          <p class="text-[11px] text-slate-400 leading-relaxed max-w-xs font-sans">
            {{
              aiStore.aiLanguage === 'en'
                ? (isDbTarget
                    ? `Connected to Database "${currentTargetLabel}". Instruct AI to analyze SQL queries, inspect table schemas, or search data.`
                    : 'Instruct AI to check logs, fix Nginx/Apache configuration, monitor metrics, or diagnose issues on the target server.')
                : (isDbTarget
                    ? `Terhubung ke Database "${currentTargetLabel}". Perintahkan AI untuk menganalisis query SQL, memeriksa skema tabel, atau mencari data.`
                    : 'Perintahkan AI untuk mengecek log, memperbaiki konfigurasi Nginx/Apache, memantau metrik, atau menjalankan diagnosa di server target.')
            }}
          </p>
        </div>

        <!-- Quick Starter Action Chips -->
        <div class="w-full space-y-2 pt-2">
          <div class="text-[10px] text-slate-500 font-semibold uppercase tracking-wider text-left">
            {{ aiStore.aiLanguage === 'en' ? 'Quick Starter Prompts:' : 'Contoh Perintah Cepat:' }}
          </div>
          <button
            v-for="chip in starterChips"
            :key="chip"
            @click="handleSendChip(chip)"
            class="w-full text-left p-2.5 rounded-lg bg-boba-900 border border-boba-800 hover:border-boba-accent/60 hover:bg-boba-850 text-slate-300 hover:text-white text-[11px] transition flex items-center space-x-2.5 shadow-sm group font-sans"
          >
            <Icon icon="lucide:lightbulb" class="w-3.5 h-3.5 text-amber-400 group-hover:scale-110 transition-transform shrink-0" />
            <span class="truncate">{{ chip }}</span>
          </button>
        </div>
      </div>

      <!-- Messages Stream -->
      <template v-else>
        <!-- Fallback Compaction Divider if boundary message is not visible -->
        <div
          v-if="aiStore.activeThread?.compaction && !compactDividerAfterMessageId"
          class="p-2.5 rounded-xl bg-emerald-950/25 border border-emerald-500/40 text-[11px] space-y-2"
        >
          <div class="flex items-center justify-between gap-2">
            <div class="flex items-center space-x-1.5 text-emerald-300 font-medium min-w-0">
              <Icon icon="lucide:layers" class="w-3.5 h-3.5 shrink-0 text-emerald-400" />
              <span class="truncate">
                Konteks Diringkas • ~{{ formatTokenCount(aiStore.activeThread.compaction.tokensBefore) }} → ~{{ formatTokenCount(aiStore.activeThread.compaction.tokensAfter) }} tok (hemat {{ compactionSavedPercent }}%)
              </span>
            </div>
            <div class="flex items-center space-x-1.5 shrink-0 text-[10px]">
              <button
                @click="isCompactionSummaryExpanded = !isCompactionSummaryExpanded"
                type="button"
                class="px-2 py-0.5 rounded bg-boba-900 hover:bg-boba-800 text-emerald-200 border border-emerald-700/60 transition"
              >
                {{ isCompactionSummaryExpanded ? 'Sembunyikan' : 'Lihat Ringkasan' }}
              </button>
              <button
                @click="aiStore.clearThreadCompaction(aiStore.activeThread?.id)"
                type="button"
                class="px-2 py-0.5 rounded bg-boba-900 hover:bg-rose-950/60 text-slate-400 hover:text-rose-300 border border-boba-700 transition"
                title="Batalkan ringkasan dan kirim ulang riwayat penuh pada permintaan berikutnya"
              >
                Batalkan
              </button>
            </div>
          </div>
          <div
            v-if="isCompactionSummaryExpanded"
            class="p-2.5 rounded-lg bg-boba-950/90 border border-boba-800 text-[10.5px] text-slate-300 whitespace-pre-wrap max-h-52 overflow-y-auto font-sans leading-relaxed"
          >
            {{ aiStore.activeThread.compaction.summary }}
          </div>
        </div>

        <template v-for="msg in currentMessages" :key="msg.id">
        <div
          :class="[
            'flex flex-col space-y-1.5',
            msg.role === 'user' ? 'items-end' : 'items-start'
          ]"
        >
          <!-- Message Bubble -->
          <div
            :class="[
              'max-w-[95%] p-3 rounded-2xl leading-relaxed text-[11.5px] select-text break-words shadow-sm',
              msg.role === 'user'
                ? 'bg-boba-accent/15 border border-boba-accent/40 text-slate-100 rounded-br-sm'
                : 'bg-boba-900 border border-boba-800 text-slate-200 rounded-bl-sm'
            ]"
          >
            <!-- Markdown / Pre-formatted Text -->
            <div v-if="formatMessageText(msg.content)" class="whitespace-pre-wrap font-sans">{{ formatMessageText(msg.content) }}</div>

            <!-- Connection Error Retry Button -->
            <div
              v-if="msg.role === 'assistant' && (msg.content.includes('⚠️ Connection Error') || msg.content.includes('⚠️ Error'))"
              class="mt-2.5 pt-2 border-t border-boba-800/80 flex items-center justify-end"
            >
              <button
                @click="retryConnection"
                :disabled="aiStore.isThinking"
                type="button"
                class="px-3 py-1 bg-amber-600/25 hover:bg-amber-600/40 text-amber-200 border border-amber-500/50 hover:border-amber-400 rounded-lg text-[10.5px] font-semibold transition flex items-center space-x-1.5 shadow disabled:opacity-50"
              >
                <span>🔄</span>
                <span>Coba Hubungkan Ulang</span>
              </button>
            </div>

            <!-- Tool Call Cards if any -->
            <div v-if="msg.toolCalls && msg.toolCalls.length > 0" class="mt-2.5 space-y-2">
              <div
                v-for="tc in msg.toolCalls"
                :key="tc.id"
                class="rounded-xl bg-boba-950 border border-boba-800 p-2.5 space-y-2 text-[11px] font-mono shadow-inner"
              >
                <div class="flex items-center justify-between border-b border-boba-800/80 pb-1.5">
                  <div class="flex items-center space-x-1.5 text-sky-300 font-semibold">
                    <span>⚡</span>
                    <span>{{ tc.name }}</span>
                  </div>
                  <!-- Status Badge -->
                  <span
                    :class="[
                      'px-1.5 py-0.2 rounded text-[9px] font-bold uppercase',
                      tc.status === 'completed' ? 'bg-emerald-950 text-emerald-300 border border-emerald-800' :
                      tc.status === 'failed' ? 'bg-rose-950 text-rose-300 border border-rose-800' :
                      tc.status === 'running' ? 'bg-sky-950 text-sky-300 border border-sky-800 animate-pulse' :
                      tc.status === 'rejected' ? 'bg-boba-800 text-slate-400' :
                      'bg-amber-950 text-amber-300 border border-amber-800'
                    ]"
                  >
                    {{ formatToolStatus(tc.status) }}
                  </span>
                </div>

                <!-- Keterangan Eksekusi untuk Pengguna Awam (Khusus exec_command) -->
                <div v-if="tc.name === 'exec_command'" class="rounded-lg bg-boba-900/90 border border-boba-800/80 p-2.5 space-y-2 font-sans">
                  <!-- Header Bar: Rencana & Badge Risiko -->
                  <div class="flex items-center justify-between gap-2">
                    <div class="flex items-center space-x-1.5 text-sky-300 font-semibold text-[11px]">
                      <span>💡</span>
                      <span>Rencana Eksekusi:</span>
                    </div>
                    <span
                      :class="[
                        'px-2 py-0.5 rounded text-[9.5px] font-bold tracking-wide flex items-center space-x-1 uppercase',
                        getCommandInsight(tc).badgeClass
                      ]"
                    >
                      <span>{{ getCommandInsight(tc).icon }}</span>
                      <span>{{ getCommandInsight(tc).riskLabel }}</span>
                    </span>
                  </div>

                  <!-- Deskripsi Tujuan Perintah -->
                  <div class="text-[11.5px] text-slate-200 leading-snug">
                    {{ getCommandInsight(tc).description }}
                  </div>

                  <!-- Dampak Terhadap Server -->
                  <div class="flex items-start space-x-2 text-[10.5px] bg-black/40 border border-white/5 p-2 rounded-md leading-relaxed">
                    <span class="text-amber-400 font-bold shrink-0 mt-0.5">⚡</span>
                    <div>
                      <span class="text-amber-300 font-semibold">Dampak: </span>
                      <span class="text-slate-300">{{ getCommandInsight(tc).impact }}</span>
                    </div>
                  </div>

                  <!-- Box Perintah Terminal Bash -->
                  <div class="pt-0.5">
                    <div class="flex items-center justify-between text-[9px] text-slate-400 font-mono mb-1">
                      <span>Perintah Terminal:</span>
                      <button
                        v-if="tc.args.command"
                        @click="copyCommand(tc.args.command)"
                        type="button"
                        class="text-slate-400 hover:text-slate-200 transition text-[9px] flex items-center space-x-1 font-sans"
                        title="Salin perintah bash"
                      >
                        <span>📋</span>
                        <span>Salin</span>
                      </button>
                    </div>
                    <div class="bg-black/60 border border-boba-800/80 p-2 rounded text-[10.5px] font-mono text-amber-200 overflow-x-auto select-all">
                      $ {{ tc.args.command || '(perintah kosong)' }}
                    </div>
                  </div>
                </div>

                <!-- Keterangan Eksekusi untuk Database Query (Khusus db_execute_query) -->
                <div v-else-if="tc.name === 'db_execute_query'" class="rounded-lg bg-boba-900/90 border border-boba-800/80 p-2.5 space-y-2 font-sans">
                  <!-- Header: DB Logo & Status Bahaya / Izin Data / Read-Only -->
                  <div class="flex items-center justify-between gap-2">
                    <div class="flex items-center space-x-1.5 text-indigo-300 font-semibold text-[11px]">
                      <Icon icon="lucide:database" class="w-3.5 h-3.5 text-indigo-400" />
                      <span>Eksekusi SQL Database:</span>
                    </div>
                    <span
                      v-if="isDbMutationQuery(tc.args.query)"
                      class="px-2 py-0.5 rounded text-[9.5px] font-bold tracking-wide flex items-center space-x-1 uppercase border bg-rose-950/80 text-rose-300 border-rose-700/60 animate-pulse shadow-[0_0_8px_rgba(244,63,94,0.3)]"
                    >
                      <span>⚠️ PERUBAHAN DATA</span>
                    </span>
                    <span
                      v-else-if="tc.args.include_data_for_ai"
                      class="px-2 py-0.5 rounded text-[9.5px] font-bold tracking-wide flex items-center space-x-1 uppercase border bg-amber-950/80 text-amber-300 border-amber-700/60"
                    >
                      <span>🔒 PERMINTAAN DATA BARIS</span>
                    </span>
                    <span
                      v-else
                      class="px-2 py-0.5 rounded text-[9.5px] font-bold tracking-wide flex items-center space-x-1 uppercase border bg-emerald-950/80 text-emerald-300 border-emerald-700/60"
                    >
                      <span>🛡️ READ-ONLY (LOKAL)</span>
                    </span>
                  </div>

                  <!-- Deskripsi Tujuan Query -->
                  <div class="text-[11.5px] text-slate-200 leading-snug">
                    {{ tc.args.description || 'Menjalankan query SQL pada database' }}
                  </div>

                  <!-- Dampak / Izin Privasi Terhadap Database -->
                  <div
                    :class="[
                      'flex items-start space-x-2 text-[10.5px] p-2 rounded-md leading-relaxed border',
                      isDbMutationQuery(tc.args.query)
                        ? 'bg-rose-950/40 border-rose-800/60 text-rose-200'
                        : (tc.args.include_data_for_ai ? 'bg-amber-950/40 border-amber-800/60 text-amber-200' : 'bg-black/40 border-white/5 text-slate-300')
                    ]"
                  >
                    <span class="font-bold shrink-0 mt-0.5">
                      {{ isDbMutationQuery(tc.args.query) ? '🚨' : (tc.args.include_data_for_ai ? '🔒' : '⚡') }}
                    </span>
                    <div>
                      <span :class="isDbMutationQuery(tc.args.query) ? 'text-rose-300 font-bold' : (tc.args.include_data_for_ai ? 'text-amber-300 font-bold' : 'text-slate-400 font-semibold')">
                        {{ isDbMutationQuery(tc.args.query) ? 'Peringatan: ' : (tc.args.include_data_for_ai ? 'Izin Privasi Data: ' : 'Dampak: ') }}
                      </span>
                      <span>
                        {{
                          tc.args.impact ||
                          (isDbMutationQuery(tc.args.query)
                            ? 'Perintah ini akan memodifikasi / menghapus data di database!'
                            : (tc.args.include_data_for_ai ? 'AI memerlukan izin Anda untuk membaca dan memproses baris data hasil query ini.' : 'Aman (Hanya membaca metadata secara lokal)'))
                        }}
                      </span>
                    </div>
                  </div>

                  <!-- SQL Query Code Box -->
                  <div class="pt-0.5">
                    <div class="flex items-center justify-between text-[9px] text-slate-400 font-mono mb-1">
                      <span>Query SQL Target:</span>
                      <button
                        v-if="tc.args.query"
                        @click="copyCommand(tc.args.query)"
                        type="button"
                        class="text-slate-400 hover:text-slate-200 transition text-[9px] flex items-center space-x-1 font-sans"
                        title="Salin query SQL"
                      >
                        <span>📋 Salin</span>
                      </button>
                    </div>
                    <div class="bg-black/60 border border-boba-800/80 p-2.5 rounded text-[11px] font-mono text-emerald-300 overflow-x-auto select-all whitespace-pre-wrap">
                      {{ tc.args.query || '(query kosong)' }}
                    </div>
                  </div>
                </div>

                <!-- Tool Arguments untuk selain exec_command & db_execute_query (read_file, write_file, db_get_schema, dll) -->
                <div v-else class="bg-boba-900/90 border border-boba-800/60 p-2.5 rounded-lg text-[10px] text-slate-300 space-y-2">
                  <div v-if="tc.name === 'db_list_databases'" class="text-sky-300 font-mono flex items-center space-x-1.5">
                    <Icon icon="lucide:database" class="w-3.5 h-3.5 text-sky-400" />
                    <span>Daftar Koneksi Database Terproteksi</span>
                  </div>
                  <div v-else-if="tc.name === 'db_get_schema'" class="text-indigo-300 font-mono flex items-center space-x-1.5">
                    <Icon icon="lucide:table" class="w-3.5 h-3.5 text-indigo-400" />
                    <span>Inspeksi Skema Tabel & Kolom Database {{ tc.args?.database ? `(${tc.args.database})` : '' }}</span>
                  </div>
                  <div v-else-if="tc.name === 'read_file'" class="text-sky-300 font-mono">
                    📄 Baca File: <span class="text-white font-semibold">{{ tc.args.path }}</span>
                  </div>
                  <div v-else-if="tc.name === 'write_file'" class="space-y-1.5 font-mono">
                    <div class="text-emerald-300">
                      ✏️ Tulis File: <span class="text-white font-semibold">{{ tc.args.path }}</span>
                      <span class="text-slate-400 text-[9px] ml-1.5">({{ (tc.args.content || '').length }} bytes)</span>
                    </div>
                    <!-- Diff / Preview Box -->
                    <div class="bg-black/70 border border-boba-800 rounded p-2 text-[10px] max-h-36 overflow-y-auto font-mono text-emerald-200 whitespace-pre-wrap select-all">
                      <div class="text-[9px] text-slate-500 mb-1 border-b border-white/10 pb-0.5">Konten Baru yang Akan Disimpan (Backup otomatis: .boba.bak):</div>
                      {{ (tc.args.content || '').slice(0, 1500) }}{{ (tc.args.content || '').length > 1500 ? '\n... (konten panjang dipotong)' : '' }}
                    </div>
                  </div>
                  <div v-else-if="tc.name === 'run_security_audit'" class="text-amber-300 font-mono">
                    🛡️ Audit Keamanan: Cakupan <span class="text-white uppercase font-bold">{{ tc.args.scope || 'FULL' }}</span>
                  </div>
                  <div v-else-if="tc.name === 'setup_security_hardening'" class="text-sky-300 font-mono">
                    🔒 Hardening Server: SSH Port {{ tc.args.ssh_port || 22 }} (UFW & Fail2ban safeguard)
                  </div>
                  <div v-else class="text-slate-400 font-mono">{{ JSON.stringify(tc.args) }}</div>
                </div>

                <!-- Running Tool Actions: Allow Cancellation -->
                <div v-if="tc.status === 'running'" class="flex items-center justify-between gap-2 pt-1.5 border-t border-boba-800/60 font-sans">
                  <div class="flex items-center space-x-1.5 text-[10.5px] text-sky-300 font-medium animate-pulse">
                    <span>⏳</span>
                    <span>Sedang dieksekusi di server...</span>
                  </div>
                  <button
                    @click="aiStore.cancelRunningTool(tc.id, aiStore.activeThread?.sessionId)"
                    type="button"
                    class="px-2.5 py-1 bg-rose-600/30 hover:bg-rose-600/50 text-rose-200 border border-rose-500/50 hover:border-rose-400 rounded-md text-[10px] font-semibold transition flex items-center space-x-1 shadow-sm"
                    title="Hentikan eksekusi perintah terminal yang sedang berjalan"
                  >
                    <span>⏹</span>
                    <span>Hentikan Proses</span>
                  </button>
                </div>

                <!-- Approval Actions for Pending Tool Calls -->
                <div v-if="tc.status === 'pending_approval'" class="flex flex-wrap items-center justify-between gap-2 pt-1.5 border-t border-boba-800/60 font-sans">
                  <div class="flex items-center space-x-1.5 text-[10.5px] text-amber-300 font-medium">
                    <span>🛡️</span>
                    <span>Menunggu persetujuan Anda (Langkah 1 demi 1)</span>
                  </div>
                  <div class="flex items-center space-x-2 ml-auto">
                    <button
                      @click="aiStore.rejectToolCall(tc.id, aiStore.activeThread?.sessionId)"
                      type="button"
                      class="px-2.5 py-1 bg-boba-850 hover:bg-rose-950/40 text-slate-300 hover:text-rose-300 border border-boba-750 hover:border-rose-800/60 rounded-md text-[10.5px] font-medium transition"
                    >
                      Tolak
                    </button>
                    <button
                      @click="aiStore.approveToolCall(tc.id, aiStore.activeThread?.sessionId)"
                      type="button"
                      :class="[
                        'px-3 py-1 text-white font-semibold rounded-md text-[10.5px] transition shadow flex items-center space-x-1',
                        tc.name === 'db_execute_query' && isDbMutationQuery(tc.args.query)
                          ? 'bg-rose-600 hover:bg-rose-500 ring-2 ring-rose-500/50'
                          : (tc.name === 'db_execute_query' && tc.args.include_data_for_ai
                              ? 'bg-amber-600 hover:bg-amber-500 ring-2 ring-amber-500/50'
                              : (tc.name === 'exec_command' ? getCommandInsight(tc).buttonClass : 'bg-emerald-600 hover:bg-emerald-500'))
                      ]"
                    >
                      <span>✓</span>
                      <span>
                        {{
                          tc.name === 'db_execute_query' && isDbMutationQuery(tc.args.query)
                            ? 'Setujui & Ubah Data'
                            : (tc.name === 'db_execute_query' && tc.args.include_data_for_ai ? 'Izinkan & Kirim Data ke AI' : 'Setujui & Jalankan')
                        }}
                      </span>
                    </button>
                  </div>
                </div>

                <!-- Terminal Execution Result Output Box -->
                <div v-if="tc.result" class="pt-1">
                  <div class="flex items-center justify-between text-[9px] text-slate-500 uppercase mb-0.5">
                    <span>Hasil Output:</span>
                    <button
                      @click="copyCommand(typeof tc.result === 'string' ? tc.result : JSON.stringify(tc.result, null, 2))"
                      type="button"
                      class="hover:text-slate-300 transition text-[9px] normal-case lowercase flex items-center space-x-1"
                      title="Salin hasil output"
                    >
                      <span>📋 Salin</span>
                    </button>
                  </div>
                  <pre class="bg-boba-950 border border-boba-800/60 p-2 rounded-lg text-[10px] text-slate-300 overflow-x-auto max-h-40 no-scrollbar whitespace-pre-wrap font-mono">{{ typeof tc.result === 'string' ? tc.result : JSON.stringify(tc.result, null, 2) }}</pre>
                </div>

                <!-- Error Display & Retry Actions -->
                <div v-if="tc.error || tc.status === 'failed'" class="space-y-1.5 pt-1">
                  <div v-if="tc.error" class="text-rose-400 text-[10px] bg-rose-950/40 p-2 rounded border border-rose-900/50">
                    {{ tc.error }}
                  </div>
                  <div class="flex items-center justify-between pt-0.5">
                    <span class="text-[9.5px] text-rose-400/80">Eksekusi gagal / timeout</span>
                    <div class="flex items-center space-x-1.5">
                      <button
                        v-if="tc.name === 'exec_command' && tc.args.command"
                        @click="copyCommand(tc.args.command)"
                        type="button"
                        class="px-2.5 py-1 bg-boba-900 hover:bg-boba-800 text-slate-300 border border-boba-750 rounded text-[10px] transition flex items-center space-x-1"
                        title="Salin perintah ke clipboard"
                      >
                        <span>📋</span>
                        <span>Salin</span>
                      </button>
                      <button
                        @click="aiStore.retryToolCall(tc.id, aiStore.activeThread?.sessionId)"
                        :disabled="aiStore.isThinking"
                        type="button"
                        class="px-3 py-1 bg-rose-600/25 hover:bg-rose-600/40 text-rose-200 border border-rose-500/50 hover:border-rose-400 rounded text-[10px] font-semibold transition flex items-center space-x-1 shadow-sm disabled:opacity-50"
                        title="Jalankan ulang perintah ini di server"
                      >
                        <span>🔄</span>
                        <span>Jalankan Ulang</span>
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <span class="text-[9px] text-slate-500 font-mono px-1">
            {{ formatTime(msg.createdAt) }}
          </span>
        </div>

        <!-- Inline Compaction Divider Card -->
        <div
          v-if="aiStore.activeThread?.compaction && msg.id === compactDividerAfterMessageId"
          class="p-2.5 rounded-xl bg-emerald-950/25 border border-emerald-500/40 text-[11px] space-y-2"
        >
          <div class="flex items-center justify-between gap-2">
            <div class="flex items-center space-x-1.5 text-emerald-300 font-medium min-w-0">
              <Icon icon="lucide:layers" class="w-3.5 h-3.5 shrink-0 text-emerald-400" />
              <span class="truncate">
                Konteks Diringkas • ~{{ formatTokenCount(aiStore.activeThread.compaction.tokensBefore) }} → ~{{ formatTokenCount(aiStore.activeThread.compaction.tokensAfter) }} tok (hemat {{ compactionSavedPercent }}%)
              </span>
            </div>
            <div class="flex items-center space-x-1.5 shrink-0 text-[10px]">
              <button
                @click="isCompactionSummaryExpanded = !isCompactionSummaryExpanded"
                type="button"
                class="px-2 py-0.5 rounded bg-boba-900 hover:bg-boba-800 text-emerald-200 border border-emerald-700/60 transition"
              >
                {{ isCompactionSummaryExpanded ? 'Sembunyikan' : 'Lihat Ringkasan' }}
              </button>
              <button
                @click="aiStore.clearThreadCompaction(aiStore.activeThread?.id)"
                type="button"
                class="px-2 py-0.5 rounded bg-boba-900 hover:bg-rose-950/60 text-slate-400 hover:text-rose-300 border border-boba-700 transition"
                title="Batalkan ringkasan dan kirim ulang riwayat penuh pada permintaan berikutnya"
              >
                Batalkan
              </button>
            </div>
          </div>
          <div
            v-if="isCompactionSummaryExpanded"
            class="p-2.5 rounded-lg bg-boba-950/90 border border-boba-800 text-[10.5px] text-slate-300 whitespace-pre-wrap max-h-52 overflow-y-auto font-sans leading-relaxed"
          >
            {{ aiStore.activeThread.compaction.summary }}
          </div>
        </div>
        </template>
      </template>

      <!-- Banner Jeda Batas Langkah Otomatis -->
      <div
        v-if="isPausedAtStepLimit"
        class="p-3 rounded-xl bg-amber-950/35 border border-amber-500/50 text-xs space-y-2 shadow-sm"
      >
        <div class="flex items-start space-x-2 text-amber-200">
          <Icon icon="lucide:pause-circle" class="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
          <div class="leading-relaxed">
            Batas <strong class="font-mono text-amber-100">{{ aiStore.maxAutoSteps }}</strong> langkah otomatis tercapai. Proses AI dijeda sementara.
          </div>
        </div>
        <div class="flex items-center justify-end space-x-2">
          <button
            @click="aiStore.openProviderModal()"
            type="button"
            class="px-2.5 py-1 bg-boba-900 hover:bg-boba-800 text-slate-300 border border-boba-700 rounded-lg text-[10.5px] font-medium transition"
          >
            Atur Batas
          </button>
          <button
            @click="handleResumeAutoSteps"
            type="button"
            class="px-3 py-1 bg-amber-600/35 hover:bg-amber-600/55 text-amber-100 border border-amber-500/60 rounded-lg text-[10.5px] font-semibold transition flex items-center space-x-1 shadow"
          >
            <span>▶</span>
            <span>Lanjutkan Proses</span>
          </button>
        </div>
      </div>

      <!-- Tombol Generate Balasan / Lanjutkan Analisis jika AI berhenti -->
      <div
        v-if="!aiStore.isThinking && currentMessages.length > 0 && !isPausedAtStepLimit"
        class="flex items-center justify-end pt-1"
      >
        <button
          v-if="currentMessages[currentMessages.length - 1]?.role === 'user'"
          @click="aiStore.continueAgentLoop(aiStore.activeThread?.sessionId || aiStore.selectedSessionId)"
          type="button"
          class="px-3 py-1 bg-sky-600/30 hover:bg-sky-600/50 text-sky-200 border border-sky-500/50 rounded-lg text-[10.5px] font-semibold transition flex items-center space-x-1.5 shadow"
        >
          <span>✨</span>
          <span>Dapatkan Balasan AI</span>
        </button>

        <button
          v-else-if="hasUnansweredToolResult"
          @click="handleResumeAutoSteps"
          type="button"
          class="px-3 py-1 bg-amber-600/30 hover:bg-amber-600/50 text-amber-200 border border-amber-500/50 rounded-lg text-[10.5px] font-semibold transition flex items-center space-x-1.5 shadow"
        >
          <span>✨</span>
          <span>Lanjutkan Proses AI</span>
        </button>

        <button
          v-else-if="canContinueAnalysis"
          @click="handleContinueAnalysis"
          type="button"
          class="px-3 py-1 bg-sky-600/25 hover:bg-sky-600/45 text-sky-200 border border-sky-500/50 rounded-lg text-[10.5px] font-semibold transition flex items-center space-x-1.5 shadow"
        >
          <span>✨</span>
          <span>Lanjutkan Analisis & Cari Solusi</span>
        </button>
      </div>

      <!-- Compacting Context Indicator -->
      <div v-if="aiStore.isCompacting" class="flex items-center justify-between text-xs p-2.5 bg-emerald-950/30 border border-emerald-700/50 rounded-xl animate-pulse text-emerald-300">
        <div class="flex items-center space-x-2">
          <Icon icon="lucide:layers" class="w-4 h-4 animate-spin shrink-0 text-emerald-400" />
          <span class="font-medium">Meringkas (compact) konteks percakapan untuk hemat token...</span>
        </div>
        <button
          @click="aiStore.stopThinking"
          type="button"
          class="px-2 py-0.5 bg-rose-600/30 hover:bg-rose-600/50 text-rose-200 border border-rose-500/50 rounded text-[10px] font-semibold transition"
          title="Batalkan proses compact"
        >
          Batalkan
        </button>
      </div>

      <!-- Thinking / Token Streaming Indicator -->
      <div v-else-if="aiStore.isThinking" class="flex items-center justify-between text-xs p-2.5 bg-boba-900/80 border border-boba-800/80 rounded-xl animate-pulse">
        <div class="flex items-center space-x-2 text-sky-400">
          <span class="text-sm">✨</span>
          <span class="font-medium">{{ aiStore.isExecutingTool ? 'Sedang mengeksekusi perintah di server remote...' : 'AI sedang berpikir & menganalisis server...' }}</span>
        </div>
        <button
          @click="aiStore.stopThinking"
          type="button"
          class="px-2 py-0.5 bg-rose-600/30 hover:bg-rose-600/50 text-rose-200 border border-rose-500/50 rounded text-[10px] font-semibold transition"
          title="Hentikan proses saat ini"
        >
          Hentikan
        </button>
      </div>

      <!-- Tombol Scroll ke Bawah saat user scroll ke atas -->
      <div
        v-if="isUserScrolledUp && currentMessages.length > 0"
        class="sticky bottom-2 flex justify-end pointer-events-none z-10"
      >
        <button
          @click="scrollToBottom(true)"
          type="button"
          class="pointer-events-auto px-2.5 py-1.5 rounded-full bg-boba-900/95 hover:bg-boba-800 border border-boba-700 text-slate-200 shadow-lg flex items-center space-x-1 text-[10.5px] font-medium transition backdrop-blur-sm"
          title="Gulir ke pesan paling bawah"
        >
          <Icon icon="lucide:arrow-down" class="w-3.5 h-3.5 text-sky-400" />
          <span>Ke Bawah</span>
        </button>
      </div>
    </div>

    <!-- Input Footer (Revamped Chat Form) -->
    <div class="p-3 bg-boba-950 border-t border-boba-800 shrink-0">
      <div class="bg-boba-900 border border-boba-800 focus-within:border-boba-accent focus-within:ring-1 focus-within:ring-boba-accent/30 rounded-xl p-2.5 transition-all shadow-inner space-y-2">
        <textarea
          v-model="promptInput"
          @keydown.enter.exact.prevent="handleSend"
          :disabled="aiStore.isThinking || aiStore.isCompacting"
          rows="2"
          placeholder="Ketik instruksi untuk server... (ketik /compact untuk ringkas konteks)"
          class="w-full bg-transparent border-none focus:outline-none text-xs text-slate-100 placeholder-slate-500 resize-none font-sans leading-relaxed"
        ></textarea>

        <!-- Form Action Bar -->
        <div class="flex flex-wrap items-center justify-between gap-1.5 pt-1.5 border-t border-boba-800/60">
          <!-- Left Controls: Model Selector / Setup Provider, Plan/Build, Confirm/Auto -->
          <div class="flex flex-wrap items-center gap-1.5 text-[10px] min-w-0">
            <!-- Setup Provider Prompt Button (If no API key / provider configured) -->
            <button
              v-if="!hasConfiguredProvider"
              @click="aiStore.openProviderModal()"
              type="button"
              class="px-2 py-1 bg-amber-950/80 hover:bg-amber-900 text-amber-300 hover:text-white border border-amber-600/70 rounded-md text-[10px] font-mono font-semibold transition flex items-center space-x-1 shrink-0 shadow-sm animate-pulse"
              title="Klik untuk memasukkan API Key AI (OpenAI, DeepSeek, Ollama, Gemini, Claude)"
            >
              <Icon icon="lucide:key" class="w-3 h-3 text-amber-400" />
              <span>+ Setup AI Provider</span>
            </button>

            <!-- Model Selector Dropdown (When provider is configured) -->
            <div v-else class="relative flex items-center">
              <select
                :value="currentSelectedModel"
                @change="handleModelChange"
                class="bg-boba-950 border border-boba-750 text-sky-300 rounded-md pl-2 pr-5 py-1 text-[10px] font-mono cursor-pointer focus:outline-none focus:border-boba-accent max-w-[130px] sm:max-w-[170px] truncate appearance-none transition"
                title="Pilih Model AI Aktif"
              >
                <option v-for="m in modelOptions" :key="m" :value="m">
                  {{ m }}
                </option>
              </select>
              <span class="absolute right-1.5 pointer-events-none text-[8px] text-slate-400">▼</span>
            </div>

            <!-- Copilot Mode Switch (Plan vs Build) -->
            <button
              @click="toggleCopilotMode"
              type="button"
              :class="[
                'px-2 py-1 rounded-md text-[10px] font-mono font-medium transition flex items-center space-x-1 border shrink-0',
                aiStore.copilotMode === 'plan'
                  ? 'bg-purple-950/80 border-purple-600 text-purple-200 shadow-[0_0_8px_rgba(168,85,247,0.25)]'
                  : 'bg-emerald-950/80 border-emerald-600 text-emerald-200 shadow-[0_0_8px_rgba(16,185,129,0.25)]'
              ]"
              :title="aiStore.copilotMode === 'plan' ? 'Mode Plan: Diagnosa & Analisis rencana (Read-Only)' : 'Mode Build: Eksekusi perubahan & perbaikan server'"
            >
              <Icon :icon="aiStore.copilotMode === 'plan' ? 'lucide:clipboard-list' : 'lucide:wrench'" class="w-3 h-3" />
              <span>{{ aiStore.copilotMode === 'plan' ? 'Plan' : 'Build' }}</span>
            </button>

            <!-- Execution Mode Switch (Confirm vs Auto) -->
            <button
              @click="toggleExecutionMode"
              type="button"
              :class="[
                'px-2 py-1 rounded-md text-[10px] font-mono font-medium transition flex items-center space-x-1 border shrink-0',
                aiStore.executionMode === 'auto'
                  ? 'bg-amber-950/80 border-amber-600 text-amber-300 shadow-[0_0_8px_rgba(245,158,11,0.25)]'
                  : 'bg-boba-850 border-boba-700 text-sky-300 hover:border-boba-600'
              ]"
              :title="aiStore.executionMode === 'auto' ? `Mode Otomatis: Perintah non-berbahaya langsung dieksekusi (Batas: ${aiStore.maxAutoSteps === 0 ? 'Tanpa Batas' : aiStore.maxAutoSteps + ' langkah'})` : 'Mode Konfirmasi: AI meminta persetujuan sebelum mengeksekusi perintah'"
            >
              <Icon :icon="aiStore.executionMode === 'auto' ? 'lucide:zap' : 'lucide:shield-alert'" class="w-3 h-3" />
              <span>{{ aiStore.executionMode === 'auto' ? 'Auto' : 'Confirm' }}</span>
            </button>

            <!-- Language Switch (EN vs ID) -->
            <button
              @click="toggleLanguage"
              type="button"
              class="px-2 py-1 rounded-md text-[10px] font-mono font-medium transition flex items-center space-x-1 border shrink-0 bg-boba-850 border-boba-700 text-sky-300 hover:border-boba-600 hover:text-white shadow-sm"
              :title="aiStore.aiLanguage === 'id' ? 'Bahasa Respon AI: Bahasa Indonesia (Klik untuk ganti ke English)' : `AI Response Language: ${(aiStore.aiLanguage || 'en').toUpperCase()} (Click to switch to Bahasa Indonesia)`"
            >
              <Icon icon="lucide:languages" class="w-3 h-3 text-sky-400" />
              <span>{{ (aiStore.aiLanguage || 'id').toUpperCase() }}</span>
            </button>
          </div>

          <!-- Right Controls: Clear & Send / Stop Button -->
          <div class="flex items-center space-x-1.5 ml-auto shrink-0">
            <!-- Clear input button if typed -->
            <button
              v-if="promptInput.trim()"
              @click="promptInput = ''"
              type="button"
              class="px-2 py-1 text-[10px] text-slate-400 hover:text-rose-400 transition"
              title="Kosongkan teks"
            >
              Hapus
            </button>

            <!-- Send / Stop Button -->
            <button
              v-if="aiStore.isThinking"
              @click="aiStore.stopThinking"
              class="px-3 py-1 bg-rose-600 hover:bg-rose-500 text-white rounded-lg text-xs font-semibold transition shadow flex items-center space-x-1.5 animate-pulse"
            >
              <span>⏹</span>
              <span>Stop</span>
            </button>
            <button
              v-else
              @click="handleSend"
              :disabled="!promptInput.trim() || aiStore.isCompacting"
              class="px-3 py-1 bg-boba-accent hover:bg-boba-accent-hover disabled:opacity-40 disabled:hover:bg-boba-accent text-white rounded-lg text-xs font-semibold transition shadow flex items-center space-x-1.5"
            >
              <span>Kirim</span>
              <span>➔</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  </aside>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted } from 'vue';
import { Icon } from '@iconify/vue';
import { useAiAgentStore } from '../stores/aiAgentStore.js';
import { useSessionStore } from '../stores/sessionStore.js';
import { useVaultStore } from '../stores/vaultStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { explainBashCommand } from '../services/commandExplainer.js';
import { stripToolCallsFromText } from '../services/aiAdapters.js';
import { safeSetItem } from '../utils/safeStorage';
import { hasPendingToolResult } from '../utils/aiAutoSteps';
import { formatTokenCount, findCompactionDividerMessageId } from '../utils/aiCompaction';

const aiStore = useAiAgentStore();
const sessionStore = useSessionStore();
const vaultStore = useVaultStore();
const dialogStore = useDialogStore();
const activeTab = computed(() => sessionStore.tabs.find(tab => tab.id === sessionStore.activeTabId) || null);

function getCommandInsight(tc: any) {
  const cmd = tc.args?.command || tc.args?.cmd || tc.args?.bash || (typeof tc.args === 'string' ? tc.args : '');
  return explainBashCommand(cmd, tc.args?.description, tc.args?.impact, aiStore.aiLanguage);
}

function isDbMutationQuery(sql?: string): boolean {
  if (!sql) return false;
  const sanitized = sql.replace(/--.*$/gm, '').replace(/\/\*[\s\S]*?\*\//g, '');
  return /\b(UPDATE|DELETE|DROP|TRUNCATE|ALTER|INSERT|CREATE|GRANT|REVOKE|REPLACE|RENAME)\b/i.test(sanitized);
}

function formatToolStatus(status: string): string {
  const isEn = aiStore.aiLanguage === 'en';
  switch (status) {
    case 'pending_approval': return isEn ? 'Pending Approval' : 'Menunggu Izin';
    case 'running': return isEn ? 'Running...' : 'Menjalankan...';
    case 'completed': return isEn ? 'Completed' : 'Selesai';
    case 'failed': return isEn ? 'Failed' : 'Gagal';
    case 'rejected': return isEn ? 'Cancelled' : 'Dibatalkan';
    default: return status;
  }
}

const promptInput = ref('');
const chatFeedRef = ref<HTMLElement | null>(null);
const isHistoryOpen = ref(false);
const isMemoryOpen = ref(false);
const memoryQuickInput = ref('');
const isUserScrolledUp = ref(false);

const DEFAULT_WIDTH = 430;
const MIN_WIDTH = 340;
const drawerWidth = ref<number>(DEFAULT_WIDTH);
const isResizing = ref(false);

function initWidth() {
  if (typeof window === 'undefined') return;
  const saved = localStorage.getItem('boba_ai_drawer_width');
  if (saved) {
    const parsed = parseInt(saved, 10);
    if (!isNaN(parsed) && parsed >= MIN_WIDTH) {
      drawerWidth.value = parsed;
    }
  }
}

function startResize(e: MouseEvent) {
  e.preventDefault();
  isResizing.value = true;
  const startX = e.clientX;
  const startWidth = drawerWidth.value;

  function onMouseMove(moveEvent: MouseEvent) {
    const deltaX = startX - moveEvent.clientX; // geser ke kiri memperlebar panel
    const maxWidth = Math.min(window.innerWidth * 0.85, 1200);
    const newWidth = Math.max(MIN_WIDTH, Math.min(maxWidth, startWidth + deltaX));
    drawerWidth.value = Math.round(newWidth);
  }

  function onMouseUp() {
    isResizing.value = false;
    safeSetItem('boba_ai_drawer_width', String(drawerWidth.value));
    window.removeEventListener('mousemove', onMouseMove);
    window.removeEventListener('mouseup', onMouseUp);
  }

  window.addEventListener('mousemove', onMouseMove);
  window.addEventListener('mouseup', onMouseUp);
}

function toggleExpandWidth() {
  const expandedWidth = Math.min(window.innerWidth * 0.7, 850);
  if (drawerWidth.value > 550) {
    drawerWidth.value = DEFAULT_WIDTH;
  } else {
    drawerWidth.value = Math.round(expandedWidth);
  }
  safeSetItem('boba_ai_drawer_width', String(drawerWidth.value));
}

function toggleCopilotMode() {
  const next = aiStore.copilotMode === 'plan' ? 'build' : 'plan';
  aiStore.setCopilotMode(next);
  dialogStore.showToast(
    next === 'plan' ? 'Mode Plan Aktif: Read-Only & Diagnosa' : 'Mode Build Aktif: Eksekusi Penuh & Perbaikan',
    'info',
    2000
  );
}

function toggleExecutionMode() {
  const next = aiStore.executionMode === 'confirm' ? 'auto' : 'confirm';
  aiStore.setExecutionMode(next);
  dialogStore.showToast(
    next === 'auto' ? 'Mode Otomatis Aktif (Auto-Execution)' : 'Mode Konfirmasi Aktif (Manual Approval)',
    'info',
    2000
  );
}

function toggleLanguage() {
  const next = aiStore.aiLanguage === 'id' ? 'en' : 'id';
  aiStore.setAiLanguage(next);
  dialogStore.showToast(
    next === 'id' ? 'Bahasa Respon AI: Bahasa Indonesia' : 'AI Response Language: English',
    'info',
    2000
  );
}

onMounted(() => {
  initWidth();
  syncActiveTarget();
});

const hasConfiguredProvider = computed(() => {
  const p = aiStore.activeProvider;
  if (!p) return false;
  if (p.type === 'ollama' || p.type === 'opencode' || p.type === 'antigravity') return true;
  return Boolean(p.apiKey && p.apiKey.trim().length > 0);
});

const currentSelectedModel = computed(() => {
  return aiStore.activeProvider?.model || '';
});

const modelOptions = computed(() => {
  const p = aiStore.activeProvider;
  if (!p) return [];
  const list = p.availableModels && p.availableModels.length > 0
    ? [...p.availableModels]
    : [p.model].filter(Boolean);
  if (p.model && !list.includes(p.model)) {
    list.unshift(p.model);
  }
  return list;
});

function handleModelChange(e: Event) {
  const target = e.target as HTMLSelectElement;
  if (target && target.value) {
    aiStore.setActiveModel(target.value);
  }
}

function getDbTargetId(id?: string): string {
  if (!id) return '';
  return id.startsWith('db_') ? id : `db_${id}`;
}

function syncActiveTarget() {
  const tab = activeTab.value;
  if (tab?.type === 'dbms' && tab.dbConnection) {
    aiStore.selectedSessionId = getDbTargetId(tab.dbConnection.id);
  } else if (tab?.type === 'terminal' && tab.sessionConfig) {
    aiStore.selectedSessionId = tab.sessionConfig.id;
  } else if (!aiStore.selectedSessionId) {
    const [firstDatabase] = availableDatabases.value;
    const [firstSession] = availableSessions.value;
    if (firstDatabase) {
      aiStore.selectedSessionId = getDbTargetId(firstDatabase.id);
    } else if (firstSession) {
      aiStore.selectedSessionId = firstSession.id;
    }
  }
}

const availableSessions = computed(() => {
  return vaultStore.vault.sessions || [];
});

const availableDatabases = computed(() => {
  return vaultStore.vault.databases || [];
});

const isDbTarget = computed(() => {
  return Boolean(
    aiStore.selectedSessionId?.startsWith('db_') ||
    (!aiStore.selectedSessionId && activeTab.value?.type === 'dbms')
  );
});

const currentTargetLabel = computed(() => {
  if (isDbTarget.value) {
    const rawId = aiStore.selectedSessionId?.replace(/^db_/, '');
    const db = availableDatabases.value.find(d => getDbTargetId(d.id) === aiStore.selectedSessionId || d.id === rawId) || activeTab.value?.dbConnection;
    return db ? `${db.name} (${db.engine.toUpperCase()})` : 'Database Aktif';
  }
  const s = availableSessions.value.find(sess => sess.id === aiStore.selectedSessionId);
  return s ? `${s.name} (${s.username}@${s.host})` : 'Server';
});

const starterChips = computed(() => {
  const isEn = aiStore.aiLanguage === 'en';
  if (isDbTarget.value) {
    return isEn
      ? [
          '📊 Inspect all tables & column schema in database',
          '🔍 Search user data & explain account details',
          '📈 Count rows & summary for each table',
          '⚡ Check foreign key relations & schema design',
          '🛡️ Check database health & slow queries',
        ]
      : [
          '📊 Inspeksi seluruh tabel & skema kolom database',
          '🔍 Cari data user & jelaskan rincian akunnya',
          '📈 Hitung jumlah baris & ringkasan tiap tabel',
          '⚡ Cek relasi foreign key & keterkaitan tabel',
          '🛡️ Cek kesehatan server & performa query database',
        ];
  }
  return isEn
    ? [
        '🛡️ Server Security Audit (SSH, Ports, Firewall, Cron, Users)',
        '🚨 Check Failed Login Attempts (SSH Brute-Force)',
        'Check Nginx status and latest error logs',
        'Check CPU, RAM usage, and Disk space',
        'Diagnose open ports and firewall rules (UFW)',
        'Check installed versions of Node.js, PHP, Python, and Docker',
      ]
    : [
        '🛡️ Audit Keamanan Server (SSH, Port, Firewall, Cron, Users)',
        '🚨 Cek Percobaan Login Ilegal (Brute-Force SSH Attacks)',
        'Cek status Nginx dan error log terakhir',
        'Cek penggunaan CPU, RAM, dan kapasitas Disk',
        'Diagnosa port terbuka dan aturan firewall (UFW)',
        'Cek versi Node.js, PHP, Python, dan Docker yang terpasang',
      ];
});

watch(
  () => [sessionStore.activeTabId, sessionStore.tabs.length, aiStore.isDrawerOpen],
  () => {
    syncActiveTarget();
  },
  { immediate: true }
);

const currentMessages = computed(() => {
  const sid = aiStore.selectedSessionId || 'default';
  const thread = aiStore.activeThread;
  // Akses thread?.updatedAt agar computed selalu re-trigger jika ada event streaming token atau tool execution
  void thread?.updatedAt;
  const rawList = aiStore.getSessionMessages(sid);
  // Saring pesan teknis internal tool role dan pesan assistant kosong tanpa konten/tool calls
  const msgs = rawList.filter(m => {
    if (m.role === 'tool') return false;
    if (m.role === 'assistant') {
      return (m.content && m.content.trim().length > 0) || (m.toolCalls && m.toolCalls.length > 0);
    }
    return true;
  });
  // Pastikan urutan selalu terurut secara kronologis dari waktu paling awal ke paling akhir
  return [...msgs].sort((a, b) => (a.createdAt || 0) - (b.createdAt || 0));
});

function formatMessageText(text: string): string {
  if (!text) return '';
  const stripped = stripToolCallsFromText(text);
  return stripped
    .replace(/<think>[\s\S]*?<\/think>/gi, '')
    .replace(/<think>[\s\S]*$/gi, '') // Bersihkan buffer reasoning yang masih aktif streaming
    .replace(/^[\s\S]*?<\/think>\s*/i, '') // Bersihkan jika ada penutup tanpa pembuka di awal
    .replace(/<\/think>/gi, '')
    .trim();
}

const isCompactionSummaryExpanded = ref(false);

const activeContextTokens = computed(() => {
  const sid = aiStore.selectedSessionId || 'default';
  const thread = aiStore.activeThread;
  void thread?.updatedAt;
  return aiStore.getActiveContextTokens(sid);
});

const formattedActiveTokens = computed(() => formatTokenCount(activeContextTokens.value));

const hostMemorySummary = computed(() => {
  const sid = aiStore.selectedSessionId || 'default';
  void aiStore.lastMemoryPromptStats.hostKey;
  return aiStore.getHostMemorySummary(sid);
});

const hostMemoryTotal = computed(() => {
  const s = hostMemorySummary.value;
  return s.factsCount + s.playbooksCount + s.incidentsCount;
});

const activeMemoryHitLabel = computed(() => {
  const stats = aiStore.lastMemoryPromptStats;
  const currentHost = hostMemorySummary.value.hostKey;
  if (!currentHost || stats.hostKey !== currentHost) return '';
  const parts: string[] = [];
  if (stats.matchedIncidents > 0) parts.push(`🛡️ ${stats.matchedIncidents} insiden`);
  if (stats.matchedPlaybooks > 0) parts.push(`⚡ ${stats.matchedPlaybooks} step`);
  return parts.join(' • ');
});

function toggleMemoryPanel() {
  if (!hostMemorySummary.value.hostKey) {
    dialogStore.showToast('Pilih sesi/host terlebih dahulu untuk melihat memori.', 'info', 2500);
    return;
  }
  isMemoryOpen.value = !isMemoryOpen.value;
  if (isMemoryOpen.value) {
    isHistoryOpen.value = false;
  }
}

function handleQuickRemember() {
  const note = memoryQuickInput.value.trim();
  if (!note) return;
  const res = aiStore.rememberHostNote(note, aiStore.selectedSessionId || undefined);
  if (!res.ok) {
    dialogStore.showToast('Pilih target host terlebih dahulu sebelum menyimpan memori.', 'warning', 2500);
    return;
  }
  memoryQuickInput.value = '';
  dialogStore.showToast(
    res.kind === 'incident'
      ? `Riwayat insiden keamanan disimpan untuk host ${res.hostKey}.`
      : `Catatan memori disimpan untuk host ${res.hostKey}.`,
    'success',
    2500
  );
}

function handleDeleteMemoryItem(kind: 'fact' | 'playbook' | 'incident', itemId: string) {
  const ok = aiStore.deleteHostMemoryEntry(kind, itemId, aiStore.selectedSessionId || undefined);
  if (ok) {
    dialogStore.showToast('Item memori berhasil dihapus.', 'info', 1800);
  }
}

function handleClearHostMemory() {
  const cleared = aiStore.clearHostMemory(aiStore.selectedSessionId || undefined);
  dialogStore.showToast(
    cleared ? 'Seluruh memori & step cache host ini berhasil dihapus.' : 'Belum ada memori tersimpan untuk host ini.',
    'info',
    2500
  );
}

const compactDividerAfterMessageId = computed(() => {
  const sid = aiStore.selectedSessionId || 'default';
  const thread = aiStore.activeThread;
  void thread?.updatedAt;
  const rawList = aiStore.getSessionMessages(sid);
  return findCompactionDividerMessageId(rawList, currentMessages.value, thread?.compaction);
});

const compactionSavedPercent = computed(() => {
  const comp = aiStore.activeThread?.compaction;
  if (!comp || !comp.tokensBefore || comp.tokensBefore <= 0) return 0;
  return Math.max(0, Math.round((1 - comp.tokensAfter / comp.tokensBefore) * 100));
});

const canCompactNow = computed(() => {
  return !aiStore.isThinking && !aiStore.isCompacting && currentMessages.value.length >= 2;
});

async function handleCompactChat(focus?: string) {
  if (aiStore.isThinking || aiStore.isCompacting) return;
  const sid = aiStore.activeThread?.sessionId || aiStore.selectedSessionId;
  await aiStore.compactThread(sid, focus);
}

const hasRunningOrPendingTool = computed(() => {
  return currentMessages.value.some(m =>
    Boolean(m.toolCalls?.some(tc => tc.status === 'running' || tc.status === 'pending_approval'))
  );
});

const isPausedAtStepLimit = computed(() => {
  return !aiStore.isThinking && Boolean(aiStore.activeThread && aiStore.pausedAtStepLimitThreadId === aiStore.activeThread.id);
});

const hasUnansweredToolResult = computed(() => {
  if (aiStore.isThinking || hasRunningOrPendingTool.value) return false;
  const sid = aiStore.selectedSessionId || 'default';
  const thread = aiStore.activeThread;
  void thread?.updatedAt;
  return hasPendingToolResult(aiStore.getSessionMessages(sid));
});

function handleResumeAutoSteps() {
  if (aiStore.isThinking) return;
  const sid = aiStore.activeThread?.sessionId || aiStore.selectedSessionId;
  if (!sid) return;
  void aiStore.continueAgentLoop(sid, 0);
}

const canContinueAnalysis = computed(() => {
  if (currentMessages.value.length === 0) return false;
  if (aiStore.isThinking) return false;
  const last = currentMessages.value[currentMessages.value.length - 1];
  if (!last || last.role !== 'assistant') return false;

  // Jangan tampilkan jika masih ada tool yang sedang dieksekusi
  const hasRunningTool = Boolean(last.toolCalls?.some(tc => tc.status === 'running' || tc.status === 'pending_approval'));
  if (hasRunningTool) return false;

  // Hanya tampilkan jika perintah sebelumnya gagal/error ATAU asisten sama sekali belum memberikan respon teks
  const hasFailedTool = Boolean(last.toolCalls?.some(tc => tc.status === 'failed'));
  const hasWarningNotice = Boolean(
    last.content?.includes('⚠️ Perintah terminal sebelumnya menghasilkan kendala') ||
    last.content?.includes('⚠️ The previous terminal command encountered an issue')
  );
  const hasNoContent = !last.content || last.content.trim().length === 0;

  return hasFailedTool || hasWarningNotice || hasNoContent;
});

function handleContinueAnalysis() {
  if (aiStore.isThinking || !aiStore.selectedSessionId) return;
  const prompt = aiStore.aiLanguage === 'id'
    ? 'Lanjutkan analisis kendala di atas, cari akar penyebab dari output perintah tadi dan temukan solusi perbaikan di server.'
    : 'Continue the analysis above, find the root cause from the previous command output, and recommend a clear solution.';
  aiStore.sendMessage(prompt);
}

function handleNewChat() {
  if (!aiStore.selectedSessionId) {
    dialogStore.showToast('Silakan pilih Target Server terlebih dahulu', 'warning', 2500);
    return;
  }
  aiStore.createNewThread(aiStore.selectedSessionId);
  isHistoryOpen.value = false;
  isMemoryOpen.value = false;
  dialogStore.showToast('Percakapan baru dibuat', 'info', 1500);
  scrollToBottom();
}

function handleSelectThread(threadId: string) {
  isCompactionSummaryExpanded.value = false;
  aiStore.switchThread(threadId);
  isHistoryOpen.value = false;
  isMemoryOpen.value = false;
  scrollToBottom();
}

async function handleDeleteThread(threadId: string) {
  const isConfirmed = await dialogStore.confirm({
    title: 'Hapus Percakapan',
    description: 'Apakah Anda yakin ingin menghapus percakapan ini dari riwayat?',
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (isConfirmed) {
    aiStore.deleteThread(threadId);
    dialogStore.showToast('Percakapan berhasil dihapus', 'info', 1500);
  }
}

function getThreadSnippet(thread: any): string {
  const visible = (thread.messages || []).filter((m: any) => m.role !== 'tool');
  if (visible.length === 0) return 'Belum ada pesan.';
  const last = visible[visible.length - 1];
  if (!last) return 'Belum ada pesan.';
  const prefix = last.role === 'user' ? 'Anda: ' : 'AI: ';
  const content = last.content || (last.toolCalls?.[0]?.name ? `[${last.toolCalls[0].name}]` : '...');
  return prefix + (content.length > 55 ? content.slice(0, 55) + '...' : content);
}

function formatDateTime(ts: number): string {
  if (!ts) return '';
  const d = new Date(ts);
  const now = new Date();
  const isToday = d.toDateString() === now.toDateString();
  const timeStr = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  if (isToday) return `Hari ini, ${timeStr}`;
  return `${d.toLocaleDateString([], { month: 'short', day: 'numeric' })}, ${timeStr}`;
}

function copyCommand(text: string) {
  if (navigator.clipboard) {
    navigator.clipboard.writeText(text);
    dialogStore.showToast('Berhasil disalin ke clipboard', 'success', 2000);
  }
}

async function retryConnection() {
  if (aiStore.isThinking || !aiStore.selectedSessionId) return;
  const thread = aiStore.activeThread;
  if (!thread) return;

  // Reset status running yang tertinggal akibat pemutusan koneksi
  for (const m of thread.messages) {
    if (m.toolCalls) {
      for (const tc of m.toolCalls) {
        if (tc.status === 'running') {
          tc.status = 'failed';
        }
      }
    }
  }

  // Bersihkan pesan error terakhir atau pesan assistant kosong dari thread
  while (thread.messages.length > 0) {
    const last = thread.messages[thread.messages.length - 1];
    const lastContent = last?.content || '';
    if (last?.role === 'assistant' && (!lastContent || lastContent.includes('⚠️ Connection Error') || lastContent.includes('⚠️ Error'))) {
      if (last.toolCalls && last.toolCalls.length > 0) {
        last.content = lastContent.replace(/\n*⚠️ (Connection Error|Error):[\s\S]*$/, '').trim();
        break;
      } else {
        const popped = thread.messages.pop();
        if (popped && thread.compaction?.compactedUpToMessageId === popped.id) {
          thread.compaction = undefined;
        }
      }
    } else {
      break;
    }
  }
  thread.updatedAt = Date.now();
  aiStore.saveState();

  await aiStore.continueAgentLoop(thread.sessionId || aiStore.selectedSessionId);
}

function handleChatScroll() {
  const el = chatFeedRef.value;
  if (!el) return;
  const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
  isUserScrolledUp.value = distanceFromBottom > 80;
}

function scrollToBottom(force = false) {
  if (!force && isUserScrolledUp.value) return;
  nextTick(() => {
    if (chatFeedRef.value) {
      chatFeedRef.value.scrollTop = chatFeedRef.value.scrollHeight;
      isUserScrolledUp.value = false;
    }
  });
}

watch(
  () => currentMessages.value.length,
  () => scrollToBottom(false)
);

watch(
  () => currentMessages.value[currentMessages.value.length - 1]?.content,
  () => scrollToBottom(false)
);

watch(
  () => aiStore.isDrawerOpen,
  (open) => {
    if (open) scrollToBottom(true);
  },
  { immediate: true }
);

watch(
  () => [aiStore.selectedSessionId, aiStore.activeThread?.id],
  () => {
    if (aiStore.isDrawerOpen) scrollToBottom(true);
  }
);

function formatTime(timestamp: number): string {
  if (!timestamp) return '';
  const d = new Date(timestamp);
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

function handleSend() {
  const text = promptInput.value.trim();
  if (!text || aiStore.isThinking || aiStore.isCompacting) return;

  const compactMatch = text.match(/^\/compact(?:\s+([\s\S]*))?$/i);
  if (compactMatch) {
    promptInput.value = '';
    void handleCompactChat(compactMatch[1]?.trim() || undefined);
    return;
  }

  const memoryMatch = text.match(/^\/memory(?:\s+(clear|reset))?$/i);
  if (memoryMatch) {
    promptInput.value = '';
    const sub = memoryMatch[1]?.toLowerCase();
    if (sub === 'clear' || sub === 'reset') {
      handleClearHostMemory();
    } else {
      isHistoryOpen.value = false;
      isMemoryOpen.value = true;
    }
    return;
  }

  const rememberMatch = text.match(/^\/remember(?:\s+([\s\S]+))?$/i);
  if (rememberMatch) {
    const note = rememberMatch[1]?.trim();
    if (!note) {
      dialogStore.showToast('Contoh: /remember server pernah kena hack cryptominer di /tmp/.x', 'info', 3000);
      return;
    }
    promptInput.value = '';
    const res = aiStore.rememberHostNote(note, aiStore.selectedSessionId || undefined);
    if (!res.ok) {
      dialogStore.showToast('Pilih target host terlebih dahulu sebelum menyimpan memori.', 'warning', 2500);
    } else {
      dialogStore.showToast(
        res.kind === 'incident'
          ? `Riwayat insiden keamanan disimpan untuk host ${res.hostKey}.`
          : `Catatan memori disimpan untuk host ${res.hostKey}.`,
        'success',
        2800
      );
    }
    return;
  }

  if (!hasConfiguredProvider.value) {
    dialogStore.alert({
      title: 'Provider AI Belum Dikonfigurasi',
      description: 'Harap masukkan API Key AI (DeepSeek, OpenAI, Gemini, Claude, atau jalankan Ollama lokal) di menu pengaturan provider.',
      variant: 'warning',
    });
    aiStore.openProviderModal();
    return;
  }

  if (!aiStore.selectedSessionId) {
    const tab = activeTab.value;
    const [firstDatabase] = availableDatabases.value;
    const [firstSession] = availableSessions.value;
    if (tab?.type === 'dbms' && tab.dbConnection) {
      aiStore.selectedSessionId = getDbTargetId(tab.dbConnection.id);
    } else if (tab?.type === 'terminal' && tab.sessionConfig) {
      aiStore.selectedSessionId = tab.sessionConfig.id;
    } else if (firstDatabase) {
      aiStore.selectedSessionId = getDbTargetId(firstDatabase.id);
    } else if (firstSession) {
      aiStore.selectedSessionId = firstSession.id;
    } else {
      dialogStore.showToast('Silakan pilih Target SSH Server atau Database terlebih dahulu', 'warning', 2500);
      return;
    }
  }
  promptInput.value = '';
  isMemoryOpen.value = false;
  isHistoryOpen.value = false;
  aiStore.sendMessage(text);
  scrollToBottom(true);
  scrollToBottom();
}

function handleSendChip(chip: string) {
  if (!aiStore.selectedSessionId) {
    dialogStore.showToast('Silakan pilih Target Server terlebih dahulu', 'warning', 2500);
    return;
  }
  aiStore.sendMessage(chip);
  scrollToBottom();
}

function handleExportRunbook() {
  const thread = aiStore.activeThread;
  if (!thread || !thread.messages || thread.messages.length === 0) {
    dialogStore.showToast('Belum ada pesan untuk diekspor', 'warning', 2000);
    return;
  }

  // Generate Markdown SOP & Shell commands
  const lines: string[] = [
    `# Runbook: ${thread.title || 'AI Server Session'}`,
    `Generated on: ${new Date().toISOString()}`,
    `Session ID: ${thread.sessionId}`,
    '',
    '## Step-by-Step Executed Log',
    '',
  ];

  const shCommands: string[] = [
    '#!/usr/bin/env bash',
    '# Generated by BOBA AI Copilot',
    `# Runbook: ${thread.title || 'AI Session'}`,
    'set -e',
    '',
  ];

  for (const m of thread.messages) {
    if (m.role === 'user') {
      lines.push(`### 👤 User:\n${m.content}\n`);
    } else if (m.role === 'assistant') {
      if (m.content) {
        lines.push(`### 🤖 Copilot:\n${m.content}\n`);
      }
      if (m.toolCalls && m.toolCalls.length > 0) {
        for (const tc of m.toolCalls) {
          lines.push(`#### ⚡ Action: \`${tc.name}\` (Status: ${tc.status})`);
          if (tc.name === 'exec_command' && tc.args?.command) {
            lines.push('```bash', tc.args.command, '```');
            if (tc.status === 'completed') {
              shCommands.push(`# ${tc.args.description || tc.args.command}`);
              shCommands.push(tc.args.command);
            }
          } else {
            lines.push('```json', JSON.stringify(tc.args, null, 2), '```');
          }
          if (tc.result) {
            lines.push('**Output:**', '```text', String(tc.result).slice(0, 1000), '```\n');
          }
        }
      }
    }
  }

  const markdownBlob = new Blob([lines.join('\n')], { type: 'text/markdown;charset=utf-8' });
  const mdUrl = URL.createObjectURL(markdownBlob);
  const a = document.createElement('a');
  a.href = mdUrl;
  a.download = `runbook-${thread.id || 'boba'}.md`;
  a.click();
  URL.revokeObjectURL(mdUrl);

  dialogStore.showToast('Runbook Markdown (.md) berhasil diunduh', 'success', 2500);
}

async function handleClearChat() {
  const isConfirmed = await dialogStore.confirm({
    title: 'Bersihkan Percakapan',
    description: 'Apakah Anda yakin ingin membersihkan seluruh percakapan pada sesi ini?',
    confirmText: 'Bersihkan',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (isConfirmed) {
    aiStore.clearMessages(aiStore.selectedSessionId);
  }
}
</script>
