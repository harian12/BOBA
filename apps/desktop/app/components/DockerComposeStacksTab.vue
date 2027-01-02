<template>
  <div class="space-y-3">
    <!-- Beginner Info Banner -->
    <div class="p-2.5 bg-[#161c2b]/70 border border-sky-900/40 rounded-lg flex items-start space-x-2.5 text-[11px] text-slate-300">
      <Icon icon="lucide:info" class="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
      <div class="leading-relaxed">
        <span class="font-semibold text-sky-300">Apa itu Docker Compose / Stack?</span>
        Stack adalah sekumpulan container yang didefinisikan bersama dalam satu file <code class="text-sky-300">compose.yaml</code> (misalnya web app + database + Redis). Anda bisa menjalankan <strong>Up</strong>, menarik image terbaru (<strong>Pull</strong>), memeriksa update image, mengedit YAML secara aman, atau melihat log gabungan seluruh layanan dari satu tempat.
      </div>
    </div>

    <!-- Toolbar -->
    <div class="flex flex-wrap items-center justify-between gap-2 bg-[#131620] border border-[#222838] rounded-lg px-3 py-2">
      <div class="flex flex-wrap items-center gap-2">
        <!-- Compose Version Badge -->
        <span
          :class="[
            'px-2 py-1 rounded-md text-[11px] font-mono border inline-flex items-center gap-1.5',
            composeStatus.composeMode === 'plugin_v2'
              ? 'bg-emerald-950/50 border-emerald-700/50 text-emerald-300'
              : composeStatus.composeMode === 'standalone_v1'
              ? 'bg-amber-950/50 border-amber-700/50 text-amber-300'
              : 'bg-rose-950/50 border-rose-700/50 text-rose-300'
          ]"
        >
          <span
            :class="[
              'w-1.5 h-1.5 rounded-full',
              composeStatus.composeMode === 'plugin_v2'
                ? 'bg-emerald-400'
                : composeStatus.composeMode === 'standalone_v1'
                ? 'bg-amber-400'
                : 'bg-rose-400'
            ]"
          ></span>
          <template v-if="composeStatus.composeMode === 'plugin_v2'">
            Compose v2 {{ composeStatus.composeVersion || '' }}
          </template>
          <template v-else-if="composeStatus.composeMode === 'standalone_v1'">
            Compose v1 {{ composeStatus.composeVersion || '' }}
          </template>
          <template v-else>Compose Belum Terpasang</template>
        </span>

        <!-- Scan Disk Toggle -->
        <button
          type="button"
          @click="toggleScanDisk"
          :class="[
            'px-2.5 py-1 rounded-md text-[11px] font-medium border transition inline-flex items-center gap-1.5 cursor-pointer',
            scanDisk
              ? 'bg-sky-950/60 border-sky-600/50 text-sky-300'
              : 'bg-[#1b202e] border-[#2d364a] text-slate-400 hover:text-slate-200'
          ]"
          title="Cari file compose.yaml yang sedang berhenti di /opt, /srv, /var/www, /root, /home"
        >
          <Icon icon="lucide:folder-search" class="w-3.5 h-3.5" />
          <span>Scan Disk: {{ scanDisk ? 'ON' : 'OFF' }}</span>
        </button>

        <!-- Custom Path Button -->
        <button
          type="button"
          @click="showCustomPathInput = !showCustomPathInput"
          class="px-2.5 py-1 rounded-md text-[11px] font-medium bg-[#1b202e] hover:bg-[#252c40] border border-[#2d364a] text-slate-300 transition inline-flex items-center gap-1.5 cursor-pointer"
        >
          <Icon icon="lucide:folder-plus" class="w-3.5 h-3.5 text-sky-400" />
          <span>Custom Path</span>
        </button>
      </div>

      <div class="flex items-center gap-2">
        <button
          v-if="composeStatus.composeMode === 'none' && !composeStatus.sudoRequired && !composeStatus.permissionDenied"
          type="button"
          @click="installCompose"
          :disabled="Boolean(actionStreamId)"
          class="px-2.5 py-1 rounded-md bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-semibold text-[11px] transition inline-flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
        >
          <Icon icon="lucide:download" class="w-3.5 h-3.5" />
          <span>Install Compose</span>
        </button>

        <button
          type="button"
          @click="openCreateStack"
          :disabled="composeStatus.composeMode === 'none'"
          class="px-2.5 py-1 rounded-md bg-sky-500 hover:bg-sky-400 text-slate-950 font-semibold text-[11px] transition inline-flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
        >
          <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
          <span>Stack Baru</span>
        </button>

        <button
          type="button"
          @click="fetchStacks()"
          :disabled="isLoading"
          class="p-1.5 rounded-md bg-[#1b202e] hover:bg-[#252c40] border border-[#2d364a] text-slate-300 transition disabled:opacity-50 cursor-pointer"
          title="Muat Ulang Stacks"
        >
          <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin text-sky-400' : '']" />
        </button>
      </div>
    </div>

    <!-- Custom Path Manager Bar -->
    <div v-if="showCustomPathInput" class="p-3 bg-[#131620] border border-[#2a3247] rounded-lg space-y-2">
      <div class="flex flex-col sm:flex-row gap-2">
        <input
          v-model="newCustomPath"
          type="text"
          placeholder="/data/stacks atau /home/deploy/app/compose.yaml"
          @keydown.enter.prevent="addCustomPath"
          class="flex-1 px-2.5 py-1.5 rounded-md bg-[#0b0e15] border border-[#2a3247] text-xs font-mono text-slate-100 placeholder-slate-500 focus:outline-none focus:border-sky-500"
        />
        <button
          type="button"
          @click="addCustomPath"
          class="px-3 py-1.5 rounded-md bg-sky-500 hover:bg-sky-400 text-slate-950 text-xs font-semibold transition cursor-pointer"
        >
          Tambahkan Path
        </button>
      </div>
      <div v-if="customPaths.length > 0" class="flex flex-wrap gap-1.5">
        <span
          v-for="cp in customPaths"
          :key="cp"
          class="inline-flex items-center gap-1.5 px-2 py-0.5 rounded bg-[#1c2233] border border-[#2e374d] text-[11px] font-mono text-slate-300"
        >
          <span>{{ cp }}</span>
          <button
            type="button"
            @click="removeCustomPath(cp)"
            class="text-slate-500 hover:text-rose-400 cursor-pointer"
            title="Hapus path"
          >
            ✕
          </button>
        </span>
      </div>
    </div>

    <!-- Auth / Error Banner -->
    <div v-if="composeStatus.sudoRequired" class="p-2.5 rounded-lg bg-amber-950/40 border border-amber-700/50 text-amber-200 text-xs flex items-center gap-2">
      <Icon icon="lucide:lock" class="w-4 h-4 text-amber-400 shrink-0" />
      <span>Sudo membutuhkan password. Isi password sudo di header lalu tekan Enter atau klik Refresh.</span>
    </div>
    <div v-else-if="errorBanner" class="p-2.5 rounded-lg bg-rose-950/40 border border-rose-700/50 text-rose-200 text-xs flex items-center gap-2">
      <Icon icon="lucide:alert-triangle" class="w-4 h-4 text-rose-400 shrink-0" />
      <span class="break-words">{{ errorBanner }}</span>
    </div>

    <!-- Empty / Loading State -->
    <div v-if="isLoading && composeStatus.stacks.length === 0" class="py-14 text-center text-slate-400 text-xs">
      <Icon icon="lucide:loader-2" class="w-7 h-7 animate-spin text-sky-400 mx-auto mb-2" />
      <p>Memindai Docker Compose stack di server...</p>
    </div>
    <div v-else-if="!isLoading && filteredStacks.length === 0" class="py-14 text-center text-slate-500 space-y-2">
      <Icon icon="lucide:layers" class="w-10 h-10 mx-auto opacity-40" />
      <p class="text-xs">Tidak ada Docker Compose stack yang ditemukan.</p>
      <p class="text-[11px] text-slate-600">
        Aktifkan <strong>Scan Disk</strong>, tambahkan <strong>Custom Path</strong>, atau buat stack baru dari template.
      </p>
    </div>

    <!-- Stack Accordion Cards -->
    <div v-else class="space-y-2.5">
      <div
        v-for="stack in filteredStacks"
        :key="getComposeStackKey(stack)"
        class="bg-[#131620] border border-[#222838] rounded-xl overflow-hidden transition hover:border-[#323d58]"
      >
        <div class="p-3.5 flex flex-col lg:flex-row lg:items-center justify-between gap-3">
          <button
            type="button"
            @click="toggleExpand(stack)"
            class="flex items-start gap-2.5 text-left min-w-0 flex-1 cursor-pointer"
          >
            <Icon
              :icon="expandedKeys.has(getComposeStackKey(stack)) ? 'lucide:chevron-down' : 'lucide:chevron-right'"
              class="w-4 h-4 text-slate-400 shrink-0 mt-0.5"
            />
            <span
              :class="[
                'w-2 h-2 rounded-full shrink-0 mt-1.5',
                stack.runningCount > 0 && stack.runningCount === stack.totalCount
                  ? 'bg-emerald-400'
                  : stack.runningCount > 0
                  ? 'bg-amber-400'
                  : 'bg-slate-500'
              ]"
            ></span>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-1.5">
                <span class="font-bold text-xs text-white break-all">{{ stack.name }}</span>
                <span
                  :class="[
                    'px-1.5 py-0.5 rounded-full text-[10px] font-mono border',
                    stack.totalCount === 0
                      ? 'bg-slate-800 border-slate-700 text-slate-400'
                      : stack.runningCount === stack.totalCount
                      ? 'bg-emerald-950/60 border-emerald-700/50 text-emerald-300'
                      : stack.runningCount > 0
                      ? 'bg-amber-950/60 border-amber-700/50 text-amber-300'
                      : 'bg-slate-800 border-slate-700 text-slate-300'
                  ]"
                >
                  {{ stack.totalCount === 0 ? 'Disk Only' : `${stack.runningCount}/${stack.totalCount} Running` }}
                </span>
                <span class="px-1.5 py-0.5 rounded text-[10px] bg-[#1c2233] border border-[#2c364f] text-slate-400">
                  {{ stack.source === 'both' ? 'Runtime + Disk' : stack.source === 'disk' ? 'Disk' : 'Runtime' }}
                </span>
              </div>
              <div class="flex items-center gap-1.5 mt-1 text-[11px] font-mono text-slate-400 min-w-0">
                <span class="truncate" :title="stack.configFiles.join(', ')">
                  {{ stack.configFiles[0] || stack.workingDir || 'File compose tidak diketahui' }}
                </span>
                <span v-if="stack.configFiles.length > 1" class="text-[10px] text-sky-400 shrink-0">
                  +{{ stack.configFiles.length - 1 }} override
                </span>
                <button
                  v-if="stack.configFiles[0]"
                  type="button"
                  @click.stop="copyText(stack.configFiles[0], 'Path compose disalin')"
                  class="text-slate-500 hover:text-sky-400 shrink-0 cursor-pointer"
                  title="Salin path file compose"
                >
                  <Icon icon="lucide:copy" class="w-3 h-3" />
                </button>
              </div>
            </div>
          </button>

          <!-- Action Buttons -->
          <div class="flex flex-wrap items-center gap-1 shrink-0 pl-6 lg:pl-0">
            <button
              type="button"
              @click="runStackAction(stack, 'up')"
              :disabled="stack.configFiles.length === 0 || Boolean(actionStreamId)"
              class="px-2 py-1 rounded bg-emerald-950/70 hover:bg-emerald-900 border border-emerald-700/60 text-emerald-300 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-40 cursor-pointer"
              title="docker compose up -d --remove-orphans"
            >
              <Icon icon="lucide:play" class="w-3 h-3" />
              <span>Up</span>
            </button>
            <button
              type="button"
              @click="runStackAction(stack, 'up_build')"
              :disabled="stack.configFiles.length === 0 || Boolean(actionStreamId)"
              class="px-2 py-1 rounded bg-teal-950/70 hover:bg-teal-900 border border-teal-700/60 text-teal-300 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-40 cursor-pointer"
              title="docker compose up -d --build --remove-orphans"
            >
              <Icon icon="lucide:hammer" class="w-3 h-3" />
              <span class="hidden sm:inline">Build</span>
            </button>
            <button
              type="button"
              @click="runStackAction(stack, 'pull')"
              :disabled="stack.configFiles.length === 0 || Boolean(actionStreamId)"
              class="px-2 py-1 rounded bg-sky-950/70 hover:bg-sky-900 border border-sky-700/60 text-sky-300 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-40 cursor-pointer"
              title="Tarik image terbaru (docker compose pull)"
            >
              <Icon icon="lucide:download" class="w-3 h-3" />
              <span class="hidden sm:inline">Pull</span>
            </button>
            <button
              type="button"
              @click="confirmRestartStack(stack)"
              :disabled="stack.configFiles.length === 0 || Boolean(actionStreamId)"
              class="p-1.5 rounded bg-[#1d2334] hover:bg-[#273047] border border-[#2f3952] text-slate-300 transition disabled:opacity-40 cursor-pointer"
              title="Restart Stack"
            >
              <Icon icon="lucide:rotate-cw" class="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              @click="confirmStopStack(stack)"
              :disabled="stack.configFiles.length === 0 || stack.runningCount === 0 || Boolean(actionStreamId)"
              class="p-1.5 rounded bg-amber-950/60 hover:bg-amber-900 border border-amber-700/60 text-amber-300 transition disabled:opacity-40 cursor-pointer"
              title="Stop Stack"
            >
              <Icon icon="lucide:square" class="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              @click="openDownModal(stack)"
              :disabled="stack.configFiles.length === 0 || Boolean(actionStreamId)"
              class="px-2 py-1 rounded bg-rose-950/70 hover:bg-rose-900 border border-rose-700/60 text-rose-300 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-40 cursor-pointer"
              title="docker compose down"
            >
              <Icon icon="lucide:power-off" class="w-3 h-3" />
              <span class="hidden sm:inline">Down</span>
            </button>
            <button
              type="button"
              @click="openStackLogs(stack)"
              :disabled="stack.configFiles.length === 0"
              class="px-2 py-1 rounded bg-[#1d2334] hover:bg-[#273047] border border-[#2f3952] text-sky-300 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-40 cursor-pointer"
              title="Lihat Log Gabungan Stack"
            >
              <Icon icon="lucide:file-text" class="w-3 h-3" />
              <span class="hidden md:inline">Log</span>
            </button>
            <button
              type="button"
              @click="openEditStack(stack)"
              :disabled="!stack.configFiles[0]"
              class="px-2 py-1 rounded bg-[#1d2334] hover:bg-[#273047] border border-[#2f3952] text-slate-200 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-40 cursor-pointer"
              title="Edit compose.yaml & .env"
            >
              <Icon icon="lucide:pencil" class="w-3 h-3" />
              <span class="hidden md:inline">Edit</span>
            </button>
            <button
              type="button"
              @click="checkUpdatesForStack(stack)"
              :disabled="checkingStackKeys.has(getComposeStackKey(stack))"
              class="px-2 py-1 rounded bg-indigo-950/70 hover:bg-indigo-900 border border-indigo-700/60 text-indigo-300 text-[11px] font-medium transition inline-flex items-center gap-1 disabled:opacity-50 cursor-pointer"
              title="Bandingkan digest image lokal vs registry (tanpa auto-pull)"
            >
              <Icon
                :icon="checkingStackKeys.has(getComposeStackKey(stack)) ? 'lucide:loader-2' : 'lucide:refresh-ccw'"
                :class="['w-3 h-3', checkingStackKeys.has(getComposeStackKey(stack)) ? 'animate-spin' : '']"
              />
              <span class="hidden xl:inline">Cek Update</span>
            </button>
          </div>
        </div>

        <!-- Expanded Stack Services Table -->
        <div v-if="expandedKeys.has(getComposeStackKey(stack))" class="border-t border-[#1e2436] bg-[#0e1119] p-3">
          <div v-if="loadingServicesKey.has(getComposeStackKey(stack))" class="py-4 text-center text-xs text-slate-400">
            <Icon icon="lucide:loader-2" class="w-4 h-4 animate-spin inline mr-1.5 text-sky-400" />
            Memuat daftar service...
          </div>
          <div v-else-if="(servicesByStack[getComposeStackKey(stack)] ?? []).length === 0" class="py-4 text-center text-[11px] text-slate-500">
            Belum ada container yang berjalan untuk stack ini. Klik <strong>Up</strong> untuk menjalankan.
          </div>
          <div v-else class="overflow-x-auto">
            <table class="w-full text-left text-[11px] border-collapse min-w-[680px]">
              <thead>
                <tr class="text-slate-400 border-b border-[#1f2537] font-mono">
                  <th class="py-1.5 px-2">SERVICE</th>
                  <th class="py-1.5 px-2">CONTAINER</th>
                  <th class="py-1.5 px-2">IMAGE</th>
                  <th class="py-1.5 px-2">STATE</th>
                  <th class="py-1.5 px-2">PORTS</th>
                  <th class="py-1.5 px-2 text-right">AKSI</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[#181d2c] font-mono">
                <tr
                  v-for="svc in servicesByStack[getComposeStackKey(stack)]"
                  :key="`${getComposeStackKey(stack)}:${svc.service}:${svc.containerName}`"
                  class="hover:bg-[#141926]"
                >
                  <td class="py-2 px-2 font-semibold text-sky-300">{{ svc.service }}</td>
                  <td class="py-2 px-2 text-slate-200">{{ svc.containerName }}</td>
                  <td class="py-2 px-2 text-slate-300">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class="break-all">{{ svc.image }}</span>
                      <span
                        v-if="imageCheckResults[svc.image]"
                        :class="[
                          'px-1.5 py-0.5 rounded text-[9px] font-sans font-semibold border whitespace-nowrap',
                          imageCheckResults[svc.image]?.status === 'up_to_date'
                            ? 'bg-emerald-950/70 border-emerald-700/50 text-emerald-300'
                            : imageCheckResults[svc.image]?.status === 'update_available'
                            ? 'bg-amber-950/70 border-amber-600/60 text-amber-300'
                            : imageCheckResults[svc.image]?.status === 'local_only'
                            ? 'bg-slate-800 border-slate-700 text-slate-400'
                            : imageCheckResults[svc.image]?.status === 'checking'
                            ? 'bg-indigo-950/70 border-indigo-700/50 text-indigo-300'
                            : 'bg-rose-950/70 border-rose-700/50 text-rose-300'
                        ]"
                        :title="imageCheckResults[svc.image]?.error || ''"
                      >
                        {{ formatImageStatusLabel(imageCheckResults[svc.image]!.status) }}
                      </span>
                    </div>
                  </td>
                  <td class="py-2 px-2">
                    <span
                      :class="[
                        'px-1.5 py-0.5 rounded-full text-[10px] font-sans font-medium border',
                        svc.state === 'running'
                          ? 'bg-emerald-500/10 border-emerald-500/20 text-emerald-400'
                          : 'bg-slate-800 border-slate-700 text-slate-400'
                      ]"
                    >
                      {{ svc.state.toUpperCase() }}
                    </span>
                  </td>
                  <td class="py-2 px-2 text-slate-400 break-all max-w-[180px]">{{ svc.ports || '-' }}</td>
                  <td class="py-2 px-2 text-right whitespace-nowrap">
                    <div class="inline-flex items-center gap-1">
                      <button
                        type="button"
                        @click="openStackLogs(stack, svc.service)"
                        class="px-1.5 py-0.5 rounded bg-sky-950/60 hover:bg-sky-900 border border-sky-800 text-sky-300 text-[10px] font-sans cursor-pointer"
                        title="Lihat log service ini"
                      >
                        Log
                      </button>
                      <button
                        v-if="svc.state === 'running' && svc.containerName && svc.containerName !== '-'"
                        type="button"
                        @click="$emit('exec-container', svc.containerName)"
                        class="px-1.5 py-0.5 rounded bg-indigo-950/60 hover:bg-indigo-900 border border-indigo-700/60 text-indigo-300 text-[10px] font-sans cursor-pointer"
                        title="Masuk ke shell container"
                      >
                        Shell
                      </button>
                    </div>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>

    <!-- Live Action Output Drawer -->
    <div v-if="actionOutputTitle" class="bg-[#090b10] border border-[#2a3247] rounded-xl overflow-hidden">
      <div class="px-3 py-2 bg-[#151926] border-b border-[#23293a] flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 min-w-0">
          <Icon
            :icon="actionStreamId ? 'lucide:loader-2' : actionExitCode === 0 || actionExitCode === null ? 'lucide:terminal' : 'lucide:alert-circle'"
            :class="['w-3.5 h-3.5 shrink-0', actionStreamId ? 'animate-spin text-sky-400' : actionExitCode && actionExitCode !== 0 ? 'text-rose-400' : 'text-emerald-400']"
          />
          <span class="text-xs font-mono text-slate-200 truncate">{{ actionOutputTitle }}</span>
        </div>
        <div class="flex items-center gap-1.5 shrink-0">
          <button
            v-if="actionStreamId"
            type="button"
            @click="confirmStopActionStream"
            class="px-2 py-0.5 rounded bg-rose-950 hover:bg-rose-900 border border-rose-700 text-rose-300 text-[11px] cursor-pointer"
          >
            Hentikan
          </button>
          <button
            type="button"
            @click="closeActionDrawer"
            class="px-2 py-0.5 rounded bg-[#1f2537] hover:bg-[#2a324a] text-slate-300 text-[11px] cursor-pointer"
          >
            Tutup
          </button>
        </div>
      </div>
      <form
        v-if="promptingActionSudo"
        @submit.prevent="submitActionSudo"
        class="px-3 py-2 bg-amber-950/40 border-b border-amber-700/50 flex items-center gap-2"
      >
        <span class="text-[11px] text-amber-200">Masukkan password sudo:</span>
        <input
          v-model="actionSudoInput"
          type="password"
          autocomplete="off"
          class="px-2 py-1 rounded bg-[#0d1017] border border-amber-600/60 text-xs text-slate-100 focus:outline-none"
        />
        <button type="submit" class="px-2.5 py-1 rounded bg-amber-500 text-slate-950 text-[11px] font-semibold cursor-pointer">
          Kirim
        </button>
      </form>
      <pre
        ref="actionOutputRef"
        class="p-3 text-[11px] font-mono text-slate-300 leading-relaxed max-h-56 overflow-auto whitespace-pre-wrap break-all select-text"
      >{{ actionOutput || 'Menunggu output...' }}</pre>
    </div>

    <!-- Down Confirmation Sub-Modal (Teleported to avoid z-50 backdrop trap) -->
    <Teleport to="body">
      <div
        v-if="stackForDown"
        class="fixed inset-0 z-[80] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        @click.self="stackForDown = null"
        @click.stop
      >
        <div class="bg-[#12151e] border border-[#2a3247] rounded-xl shadow-2xl w-full max-w-md p-4 space-y-3 text-slate-200" @click.stop>
          <div class="flex items-start gap-2.5">
            <div class="w-8 h-8 rounded-lg bg-rose-500/20 border border-rose-500/40 text-rose-400 flex items-center justify-center shrink-0">
              <Icon icon="lucide:power-off" class="w-4 h-4" />
            </div>
            <div>
              <h4 class="text-sm font-bold text-white">Turunkan Stack (docker compose down)</h4>
              <p class="text-xs text-slate-400 mt-0.5">
                Container dan network default untuk stack <strong class="text-white">{{ stackForDown.name }}</strong> akan dihentikan dan dihapus.
              </p>
            </div>
          </div>

          <label class="flex items-start gap-2 p-2.5 rounded-lg border border-[#2c354c] bg-[#161a26] cursor-pointer">
            <input
              type="checkbox"
              v-model="downRemoveVolumes"
              class="mt-0.5 rounded bg-[#0d1017] border-slate-600 text-rose-500 focus:ring-0"
            />
            <span class="text-xs text-slate-300">
              Hapus juga semua <strong>Named Volumes (--volumes)</strong>
            </span>
          </label>

          <div
            v-if="downRemoveVolumes"
            class="p-2.5 rounded-lg bg-rose-950/60 border border-rose-600/70 text-rose-200 text-xs font-semibold leading-relaxed"
          >
            PERINGATAN KERAS: Opsi --volumes akan MENGHAPUS PERMANEN seluruh data database, file upload, dan storage persisten milik stack ini. Tidak bisa dibatalkan!
          </div>

          <div class="flex items-center justify-end gap-2 pt-1">
            <button
              type="button"
              @click="stackForDown = null"
              class="px-3 py-1.5 rounded-lg bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-xs text-slate-300 cursor-pointer"
            >
              Batal
            </button>
            <button
              type="button"
              @click="executeDownStack"
              class="px-3 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold cursor-pointer"
            >
              {{ downRemoveVolumes ? 'Down + Hapus Volumes' : 'Jalankan Down' }}
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <!-- Stack Log Viewer Sub-Modal (Teleported to avoid z-50 backdrop trap) -->
    <Teleport to="body">
      <div
        v-if="stackForLogs"
        class="fixed inset-0 z-[75] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 sm:p-6"
        @click.self="closeStackLogs"
        @click.stop
      >
        <div class="bg-[#0f1118] border border-[#272e42] rounded-xl shadow-2xl w-full max-w-5xl h-[80vh] flex flex-col overflow-hidden text-slate-200" @click.stop>
          <div class="px-4 py-2.5 bg-[#151926] border-b border-[#23293a] flex flex-wrap items-center justify-between gap-2 shrink-0">
            <div class="flex items-center gap-2 min-w-0">
              <Icon icon="lucide:terminal" class="w-4 h-4 text-sky-400 shrink-0" />
              <span class="font-mono text-xs font-semibold text-white truncate">
                Logs Stack: {{ stackForLogs.name }} {{ selectedLogService ? `(${selectedLogService})` : '(Semua Service)' }}
              </span>
            </div>

            <div class="flex flex-wrap items-center gap-1.5">
              <div class="flex items-center bg-[#1b202e] border border-[#2d364a] rounded-md p-0.5 text-[10px] font-mono">
                <button
                  v-for="lines in [100, 200, 500]"
                  :key="lines"
                  type="button"
                  @click="changeStackLogTail(lines)"
                  :class="[
                    'px-2 py-0.5 rounded transition cursor-pointer',
                    stackLogTail === lines ? 'bg-sky-500 text-slate-950 font-bold' : 'text-slate-400 hover:text-slate-200'
                  ]"
                >
                  {{ lines }}L
                </button>
              </div>

              <button
                type="button"
                @click="toggleStackLogFollow"
                :class="[
                  'px-2.5 py-1 rounded text-[11px] font-medium border inline-flex items-center gap-1.5 cursor-pointer',
                  isLogFollowing
                    ? 'bg-emerald-950/70 border-emerald-600/60 text-emerald-300'
                    : 'bg-[#1b202e] border-[#2d364a] text-slate-300'
                ]"
              >
                <span :class="['w-1.5 h-1.5 rounded-full', isLogFollowing ? 'bg-emerald-400 animate-pulse' : 'bg-slate-500']"></span>
                <span>{{ isLogFollowing ? 'Live ON' : 'Follow Live' }}</span>
              </button>

              <button
                type="button"
                @click="analyzeStackLogsWithAi"
                class="px-2.5 py-1 rounded bg-purple-950/60 hover:bg-purple-900 border border-purple-700/60 text-purple-300 text-[11px] font-medium inline-flex items-center gap-1 cursor-pointer"
              >
                <Icon icon="lucide:sparkles" class="w-3.5 h-3.5" />
                <span>Copilot</span>
              </button>

              <button
                type="button"
                @click="copyText(stackLogContent, 'Log stack disalin')"
                class="px-2 py-1 rounded bg-[#202638] hover:bg-[#2c344c] border border-[#303a52] text-slate-300 text-[11px] inline-flex items-center gap-1 cursor-pointer"
              >
                <Icon icon="lucide:copy" class="w-3 h-3" />
                <span>Copy</span>
              </button>

              <button
                type="button"
                @click="closeStackLogs"
                class="w-6 h-6 flex items-center justify-center rounded text-slate-400 hover:text-white cursor-pointer"
              >
                <Icon icon="lucide:x" class="w-4 h-4" />
              </button>
            </div>
          </div>

          <div class="px-3 py-2 bg-[#121520] border-b border-[#1f2537] flex flex-wrap items-center gap-2 shrink-0">
            <button
              type="button"
              @click="selectLogService('')"
              :class="[
                'px-2 py-0.5 rounded text-[10px] font-mono border cursor-pointer',
                !selectedLogService ? 'bg-sky-500/20 border-sky-500/50 text-sky-300' : 'bg-[#1a1f2d] border-[#2b344b] text-slate-400'
              ]"
            >
              Semua
            </button>
            <button
              v-for="svc in servicesByStack[getComposeStackKey(stackForLogs)] ?? []"
              :key="svc.service"
              type="button"
              @click="selectLogService(svc.service)"
              :class="[
                'px-2 py-0.5 rounded text-[10px] font-mono border cursor-pointer',
                selectedLogService === svc.service
                  ? 'bg-sky-500/20 border-sky-500/50 text-sky-300'
                  : 'bg-[#1a1f2d] border-[#2b344b] text-slate-400'
              ]"
            >
              {{ svc.service }}
            </button>
            <input
              v-model="stackLogFilter"
              type="text"
              placeholder="Filter log..."
              class="ml-auto px-2 py-0.5 rounded bg-[#090b10] border border-[#283046] text-[11px] font-mono text-slate-200 placeholder-slate-600 focus:outline-none focus:border-sky-500 w-48"
            />
          </div>

          <form
            v-if="promptingLogSudo"
            @submit.prevent="submitLogSudo"
            class="px-3 py-2 bg-amber-950/40 border-b border-amber-700/50 flex items-center gap-2 shrink-0"
          >
            <span class="text-[11px] text-amber-200">Masukkan password sudo untuk live log:</span>
            <input
              v-model="logSudoInput"
              type="password"
              autocomplete="off"
              class="px-2 py-1 rounded bg-[#0d1017] border border-amber-600/60 text-xs text-slate-100 focus:outline-none"
            />
            <button type="submit" class="px-2.5 py-1 rounded bg-amber-500 text-slate-950 text-[11px] font-semibold cursor-pointer">
              Kirim
            </button>
          </form>

          <div
            ref="stackLogRef"
            class="flex-1 bg-[#090b10] p-3 overflow-auto font-mono text-[11px] leading-relaxed select-text space-y-0.5"
          >
            <div v-if="isStackLogLoading" class="text-slate-500 italic">Memuat log stack...</div>
            <div v-else-if="!stackLogContent" class="text-slate-600 italic">Tidak ada log output.</div>
            <template v-else>
              <div
                v-for="(line, idx) in renderedStackLogLines"
                :key="idx"
                :class="[
                  'whitespace-pre-wrap break-all',
                  line.cls
                ]"
              >
                {{ line.text }}
              </div>
            </template>
          </div>
        </div>
      </div>
    </Teleport>

    <!-- Compose YAML / .env Editor Modal -->
    <DockerComposeEditorModal
      :isOpen="isEditorOpen"
      :sessionId="sessionId"
      :useSudo="useSudo"
      :sudoPass="sudoPass"
      :mode="editorMode"
      :initialComposePath="editorComposePath"
      :initialProjectName="editorProjectName"
      :initialConfigFiles="editorConfigFiles"
      @close="isEditorOpen = false"
      @saved="handleEditorSaved"
    />
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { Icon } from '@iconify/vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { tauriBridge } from '../services/tauriBridge';
import { useDialogStore } from '../stores/dialogStore';
import { useAiAgentStore } from '../stores/aiAgentStore';
import DockerComposeEditorModal from './DockerComposeEditorModal.vue';
import {
  appendCappedOutput,
  buildComposeActionStream,
  buildComposeLogCommand,
  buildComposeLogStream,
  buildComposeServicesCommand,
  buildDetectAndListStacksCommand,
  buildImageUpdateCheckCommand,
  buildInstallComposeCommand,
  buildNonceSudoStreamCommand,
  getComposeStackKey,
  isLocalOnlyImageRef,
  parseComposeServices,
  parseComposeStacks,
  parseCustomPaths,
  parseImageUpdateResult,
  stripAnsi,
  type ComposeAction,
  type ComposeImageCheckResult,
  type DockerComposeServiceStatus,
  type DockerComposeStack,
  type DockerComposeStatus,
  type ImageUpdateStatus,
  type NonceStreamCommand,
} from '../utils/dockerCompose';
import { isValidRemoteAbsPath } from '../utils/shellSafe';
import { safeGetItem, safeSetItem } from '../utils/safeStorage';
import { sanitizeLogsForAi } from '../utils/logSanitizer';

const MAX_RENDERED_LOG_LINES = 1000;

const props = defineProps<{
  sessionId: string;
  hostTitle: string;
  useSudo: boolean;
  sudoPass: string;
  searchQuery: string;
  refreshSignal?: number;
}>();

const emit = defineEmits<{
  (e: 'count-change', count: number): void;
  (e: 'exec-container', containerName: string): void;
  (e: 'close-parent'): void;
  (e: 'submodal-change', open: boolean): void;
}>();

const dialogStore = useDialogStore();
const aiAgentStore = useAiAgentStore();

const storageKey = computed(() => `boba_compose_custom_paths:${props.hostTitle || props.sessionId}`);
const effSudoPrefix = computed(() => props.useSudo && !props.sudoPass);

const isLoading = ref(false);
const errorBanner = ref('');
const scanDisk = ref(true);
const showCustomPathInput = ref(false);
const newCustomPath = ref('');
const customPaths = ref<string[]>([]);

const composeStatus = ref<DockerComposeStatus>({
  dockerBin: '',
  composeMode: 'none',
  composeVersion: '',
  pkgManager: 'unknown',
  sudoRequired: false,
  permissionDenied: false,
  stacks: [],
});

const expandedKeys = ref<Set<string>>(new Set());
const loadingServicesKey = ref<Set<string>>(new Set());
const servicesByStack = ref<Record<string, DockerComposeServiceStatus[]>>({});
const imageCheckResults = ref<Record<string, ComposeImageCheckResult>>({});
const checkingStackKeys = ref<Set<string>>(new Set());

// Editor modal state
const isEditorOpen = ref(false);
const editorMode = ref<'create' | 'edit'>('create');
const editorComposePath = ref('');
const editorProjectName = ref('');
const editorConfigFiles = ref<string[]>([]);

// Down modal state
const stackForDown = ref<DockerComposeStack | null>(null);
const downRemoveVolumes = ref(false);

// Live action drawer state
const actionOutputTitle = ref('');
const actionOutput = ref('');
const actionStreamId = ref<string | null>(null);
const actionExitCode = ref<number | null>(null);
const actionOutputRef = ref<HTMLPreElement | null>(null);
const promptingActionSudo = ref(false);
const actionSudoInput = ref('');
let unlistenActionChunk: UnlistenFn | null = null;
let unlistenActionEnded: UnlistenFn | null = null;
let actionFlushTimer: ReturnType<typeof setTimeout> | null = null;
let pendingActionBuf = '';

// Stack log viewer state
const stackForLogs = ref<DockerComposeStack | null>(null);
const selectedLogService = ref('');
const stackLogTail = ref(100);
const stackLogFilter = ref('');
const stackLogContent = ref('');
const isStackLogLoading = ref(false);
const isLogFollowing = ref(false);
const stackLogRef = ref<HTMLDivElement | null>(null);
const promptingLogSudo = ref(false);
const logSudoInput = ref('');
let logStreamId: string | null = null;
let unlistenLogChunk: UnlistenFn | null = null;
let unlistenLogEnded: UnlistenFn | null = null;
let logFlushTimer: ReturnType<typeof setTimeout> | null = null;
let pendingLogBuf = '';

// Monotonic guards against overlapping async races
let stacksFetchGen = 0;
let actionStreamGen = 0;
let logStreamGen = 0;
let logsFetchGen = 0;

const filteredStacks = computed(() => {
  const q = props.searchQuery.trim().toLowerCase();
  if (!q) return composeStatus.value.stacks;
  return composeStatus.value.stacks.filter(
    (s) =>
      s.name.toLowerCase().includes(q) ||
      s.workingDir.toLowerCase().includes(q) ||
      s.configFiles.some((f) => f.toLowerCase().includes(q)),
  );
});

const renderedStackLogLines = computed(() => {
  if (!stackLogContent.value) return [];
  const all = stackLogContent.value.split('\n');
  const q = stackLogFilter.value.trim().toLowerCase();
  const filtered = q ? all.filter((l) => l.toLowerCase().includes(q)) : all;
  const sliced = filtered.length > MAX_RENDERED_LOG_LINES ? filtered.slice(-MAX_RENDERED_LOG_LINES) : filtered;
  return sliced.map((text) => {
    const low = text.toLowerCase();
    const cls =
      low.includes('error') || low.includes('fatal') || low.includes('exception')
        ? 'text-rose-400 font-semibold'
        : low.includes('warn')
        ? 'text-amber-300'
        : 'text-slate-300';
    return { text, cls };
  });
});

watch([isEditorOpen, stackForDown, stackForLogs], ([ed, dn, lg]) => {
  emit('submodal-change', Boolean(ed || dn || lg));
});

function formatImageStatusLabel(status: ImageUpdateStatus): string {
  switch (status) {
    case 'checking':
      return 'Cek...';
    case 'up_to_date':
      return 'Terbaru';
    case 'update_available':
      return 'Ada Update';
    case 'local_only':
      return 'Lokal/Custom';
    case 'error':
      return 'Gagal Cek';
    default:
      return '';
  }
}

async function copyText(text: string, msg: string) {
  try {
    await navigator.clipboard.writeText(text);
    dialogStore.showToast(msg, 'success', 2000);
  } catch {
    dialogStore.showToast('Gagal menyalin ke clipboard.', 'error');
  }
}

function loadCustomPaths() {
  customPaths.value = parseCustomPaths(safeGetItem(storageKey.value));
}

function addCustomPath() {
  const cleaned = newCustomPath.value.trim();
  if (!isValidRemoteAbsPath(cleaned)) {
    dialogStore.showToast('Path harus absolut (diawali "/"), tanpa "..", "//", atau karakter spesial.', 'error');
    return;
  }
  if (!customPaths.value.includes(cleaned)) {
    customPaths.value = [...customPaths.value, cleaned].slice(0, 30);
    safeSetItem(storageKey.value, JSON.stringify(customPaths.value));
  }
  newCustomPath.value = '';
  void fetchStacks();
}

function removeCustomPath(path: string) {
  customPaths.value = customPaths.value.filter((p) => p !== path);
  safeSetItem(storageKey.value, JSON.stringify(customPaths.value));
  void fetchStacks();
}

function toggleScanDisk() {
  scanDisk.value = !scanDisk.value;
  void fetchStacks();
}

async function fetchStacks() {
  if (!props.sessionId) return;
  const gen = ++stacksFetchGen;
  isLoading.value = true;
  errorBanner.value = '';
  try {
    const cmd = buildDetectAndListStacksCommand({
      useSudo: effSudoPrefix.value,
      scanDisk: scanDisk.value,
      customPaths: customPaths.value,
    });
    const out = await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, props.useSudo, props.sudoPass);
    if (gen !== stacksFetchGen) return;
    const parsed = parseComposeStacks(out);
    if (parsed.permissionDenied) {
      errorBanner.value = 'Akses ke Docker daemon ditolak. Aktifkan mode sudo atau cek keanggotaan grup docker.';
    }
    composeStatus.value = parsed;
    emit('count-change', parsed.stacks.length);

    for (const s of parsed.stacks) {
      if (expandedKeys.value.has(getComposeStackKey(s))) {
        void fetchStackServices(s);
      }
    }
  } catch (err: any) {
    if (gen !== stacksFetchGen) return;
    errorBanner.value = `Gagal memuat Docker Compose stack: ${err?.message || err}`;
  } finally {
    if (gen === stacksFetchGen) isLoading.value = false;
  }
}

async function fetchStackServices(stack: DockerComposeStack) {
  const key = getComposeStackKey(stack);
  const nextLoad = new Set(loadingServicesKey.value);
  nextLoad.add(key);
  loadingServicesKey.value = nextLoad;
  try {
    const cmd = buildComposeServicesCommand(composeStatus.value.composeMode, stack, effSudoPrefix.value);
    const out = await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, props.useSudo, props.sudoPass);
    servicesByStack.value = {
      ...servicesByStack.value,
      [key]: parseComposeServices(out),
    };
  } catch {
    servicesByStack.value = {
      ...servicesByStack.value,
      [key]: [],
    };
  } finally {
    const done = new Set(loadingServicesKey.value);
    done.delete(key);
    loadingServicesKey.value = done;
  }
}

async function toggleExpand(stack: DockerComposeStack) {
  const key = getComposeStackKey(stack);
  const next = new Set(expandedKeys.value);
  if (next.has(key)) {
    next.delete(key);
    expandedKeys.value = next;
    return;
  }
  next.add(key);
  expandedKeys.value = next;
  await fetchStackServices(stack);
}

function openCreateStack() {
  editorMode.value = 'create';
  editorComposePath.value = '';
  editorProjectName.value = '';
  editorConfigFiles.value = [];
  isEditorOpen.value = true;
}

function openEditStack(stack: DockerComposeStack) {
  const firstFile = stack.configFiles[0];
  if (!firstFile) return;
  editorMode.value = 'edit';
  editorComposePath.value = firstFile;
  editorProjectName.value = stack.name;
  editorConfigFiles.value = [...stack.configFiles];
  isEditorOpen.value = true;
}

function handleEditorSaved(payload: { composePath: string; projectName: string; configFiles: string[]; upAfterSave: boolean }) {
  if (payload.upAfterSave) {
    const pseudoStack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'> = {
      name: payload.projectName,
      configFiles: payload.configFiles.length > 0 ? payload.configFiles : [payload.composePath],
      workingDir: payload.composePath.slice(0, payload.composePath.lastIndexOf('/')) || '/',
    };
    runStackAction(pseudoStack, 'up');
    return;
  }
  void fetchStacks();
}

function stripNonceMarkersAndExtractExit(
  rawChunk: string,
  spec: NonceStreamCommand,
): { text: string; sawPrompt: boolean; sawAuthOk: boolean; exitCode: number | null } {
  let text = stripAnsi(rawChunk);
  const sawPrompt = text.includes(spec.sudoPromptTag);
  const sawAuthOk = text.includes(spec.authOkMarker);
  let exitCode: number | null = null;

  if (sawPrompt) {
    text = text.split(`${spec.sudoPromptTag}: `).join('').split(spec.sudoPromptTag).join('');
  }
  if (sawAuthOk) {
    text = text.split(`${spec.authOkMarker}\n`).join('').split(spec.authOkMarker).join('');
  }
  const exitIdx = text.indexOf(spec.exitPrefix);
  if (exitIdx !== -1) {
    const endIdx = text.indexOf('__', exitIdx + spec.exitPrefix.length);
    if (endIdx !== -1) {
      const numStr = text.slice(exitIdx + spec.exitPrefix.length, endIdx).trim();
      const parsed = Number(numStr);
      if (Number.isInteger(parsed)) exitCode = parsed;
      text = text.slice(0, exitIdx) + text.slice(endIdx + 2);
    }
  }
  return { text, sawPrompt, sawAuthOk, exitCode };
}

function invalidateImageChecksForStack(stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>) {
  const key = getComposeStackKey(stack);
  const svcs = servicesByStack.value[key] ?? [];
  if (svcs.length === 0) return;
  const next = { ...imageCheckResults.value };
  for (const s of svcs) {
    delete next[s.image];
  }
  imageCheckResults.value = next;
}

function flushActionBuf() {
  actionFlushTimer = null;
  if (!pendingActionBuf) return;
  actionOutput.value = appendCappedOutput(actionOutput.value, pendingActionBuf);
  pendingActionBuf = '';
  nextTick(() => {
    if (actionOutputRef.value) actionOutputRef.value.scrollTop = actionOutputRef.value.scrollHeight;
  });
}

async function confirmStopActionStream() {
  const ok = await dialogStore.confirm({
    title: 'Hentikan Stream Log / Aksi?',
    description: 'Aliran output di UI akan dihentikan. Perintah Docker Compose yang sudah dikirim ke server mungkin masih berjalan sebentar.',
    confirmText: 'Hentikan',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!ok) return;
  await stopActionStream();
}

async function stopActionStream() {
  actionStreamGen++;
  const id = actionStreamId.value;
  actionStreamId.value = null;
  promptingActionSudo.value = false;
  actionSudoInput.value = '';
  if (actionFlushTimer) {
    clearTimeout(actionFlushTimer);
    actionFlushTimer = null;
  }
  flushActionBuf();
  if (unlistenActionChunk) {
    unlistenActionChunk();
    unlistenActionChunk = null;
  }
  if (unlistenActionEnded) {
    unlistenActionEnded();
    unlistenActionEnded = null;
  }
  if (id) {
    await tauriBridge.sshStopLogStream(id).catch(() => {});
  }
}

function closeActionDrawer() {
  void stopActionStream();
  actionOutputTitle.value = '';
  actionOutput.value = '';
  actionExitCode.value = null;
}

function submitActionSudo() {
  if (!actionStreamId.value || !actionSudoInput.value) return;
  const pwd = actionSudoInput.value;
  actionSudoInput.value = '';
  promptingActionSudo.value = false;
  tauriBridge.sshWriteLogStream(actionStreamId.value, `${pwd}\n`).catch(() => {});
}

async function startActionStream(
  title: string,
  spec: NonceStreamCommand,
  onDone?: () => void,
) {
  await stopActionStream();
  const gen = actionStreamGen;
  actionOutputTitle.value = title;
  actionOutput.value = '';
  actionExitCode.value = null;
  pendingActionBuf = '';
  promptingActionSudo.value = false;

  // Strict nonce-based state machine: untrusted output after authOkMarker can NEVER trigger sudo write
  let sudoState: 'waiting_prompt' | 'sent' | 'authenticated' = props.useSudo ? 'waiting_prompt' : 'authenticated';

  try {
    const streamId = await tauriBridge.sshStartLogStream(props.sessionId, spec.command, 'compose:action');
    if (gen !== actionStreamGen) {
      await tauriBridge.sshStopLogStream(streamId).catch(() => {});
      return;
    }
    actionStreamId.value = streamId;

    const unChunk = await tauriBridge.onLogStreamChunk(streamId, (chunk: string) => {
      if (gen !== actionStreamGen) return;
      const parsed = stripNonceMarkersAndExtractExit(chunk, spec);
      if (parsed.sawAuthOk) {
        sudoState = 'authenticated';
        promptingActionSudo.value = false;
      } else if (sudoState === 'waiting_prompt' && props.useSudo && parsed.sawPrompt) {
        if (props.sudoPass.length > 0) {
          sudoState = 'sent';
          tauriBridge.sshWriteLogStream(streamId, `${props.sudoPass}\n`).catch(() => {});
        } else {
          promptingActionSudo.value = true;
        }
      }
      if (parsed.exitCode !== null) {
        actionExitCode.value = parsed.exitCode;
      }
      if (parsed.text) {
        pendingActionBuf += parsed.text;
        if (!actionFlushTimer) {
          actionFlushTimer = setTimeout(flushActionBuf, 80);
        }
      }
    });
    if (gen !== actionStreamGen || actionStreamId.value !== streamId) {
      unChunk();
      return;
    }
    unlistenActionChunk = unChunk;

    const unEnd = await tauriBridge.onLogStreamEnded(streamId, () => {
      if (gen !== actionStreamGen) return;
      flushActionBuf();
      actionStreamId.value = null;
      promptingActionSudo.value = false;
      const code = actionExitCode.value;
      const suffix =
        code === null ? '\n--- Selesai ---\n' : code === 0 ? '\n--- Selesai (exit 0) ---\n' : `\n--- Gagal (exit ${code}) ---\n`;
      actionOutput.value = appendCappedOutput(actionOutput.value, suffix);
      if (unlistenActionChunk) {
        unlistenActionChunk();
        unlistenActionChunk = null;
      }
      if (unlistenActionEnded) {
        unlistenActionEnded();
        unlistenActionEnded = null;
      }
      if (onDone) onDone();
      void fetchStacks();
    });
    if (gen !== actionStreamGen || actionStreamId.value !== streamId) {
      unEnd();
      return;
    }
    unlistenActionEnded = unEnd;
  } catch (err: any) {
    if (gen !== actionStreamGen) return;
    actionOutput.value = `Gagal menjalankan perintah: ${err?.message || err}`;
    actionStreamId.value = null;
  }
}

function runStackAction(
  stack: Pick<DockerComposeStack, 'name' | 'configFiles' | 'workingDir'>,
  action: ComposeAction,
) {
  try {
    const spec = buildComposeActionStream(stack, action, props.useSudo);
    const labels: Record<ComposeAction, string> = {
      up: 'Up (-d)',
      up_build: 'Up (--build)',
      pull: 'Pull Images',
      restart: 'Restart',
      stop: 'Stop',
      down: 'Down',
      down_volumes: 'Down (--volumes)',
      config_test: 'Validasi Config',
    };
    const shouldClearCache = action === 'pull' || action === 'up' || action === 'up_build';
    void startActionStream(
      `${stack.name} - ${labels[action]}`,
      spec,
      shouldClearCache ? () => invalidateImageChecksForStack(stack) : undefined,
    );
  } catch (err: any) {
    dialogStore.showToast(`Perintah tidak valid: ${err?.message || err}`, 'error');
  }
}

async function confirmRestartStack(stack: DockerComposeStack) {
  const ok = await dialogStore.confirm({
    title: 'Restart Stack Docker Compose',
    description: `Semua service pada stack "${stack.name}" akan di-restart. Koneksi aktif akan terputus sesaat.`,
    confirmText: 'Restart Stack',
    isDestructive: false,
  });
  if (!ok) return;
  runStackAction(stack, 'restart');
}

async function confirmStopStack(stack: DockerComposeStack) {
  const ok = await dialogStore.confirm({
    title: 'Hentikan Stack Docker Compose',
    description: `Seluruh container pada stack "${stack.name}" akan dihentikan (data volume tetap aman).`,
    confirmText: 'Stop Stack',
    isDestructive: true,
  });
  if (!ok) return;
  runStackAction(stack, 'stop');
}

function openDownModal(stack: DockerComposeStack) {
  stackForDown.value = stack;
  downRemoveVolumes.value = false;
}

function executeDownStack() {
  const target = stackForDown.value;
  if (!target) return;
  const action: ComposeAction = downRemoveVolumes.value ? 'down_volumes' : 'down';
  stackForDown.value = null;
  downRemoveVolumes.value = false;
  runStackAction(target, action);
}

async function installCompose() {
  const ok = await dialogStore.confirm({
    title: 'Install Docker Compose Plugin',
    description: 'BOBA akan menjalankan perintah package manager server untuk memasang docker-compose-plugin. Lanjutkan?',
    confirmText: 'Install Sekarang',
    isDestructive: false,
  });
  if (!ok) return;
  const inner = buildInstallComposeCommand(false);
  const spec = buildNonceSudoStreamCommand(inner, props.useSudo);
  void startActionStream('Install Docker Compose Plugin', spec);
}

async function checkUpdatesForStack(stack: DockerComposeStack) {
  const key = getComposeStackKey(stack);
  const nextChk = new Set(checkingStackKeys.value);
  nextChk.add(key);
  checkingStackKeys.value = nextChk;

  try {
    const nextExp = new Set(expandedKeys.value);
    nextExp.add(key);
    expandedKeys.value = nextExp;

    if (!servicesByStack.value[key]) {
      await fetchStackServices(stack);
    }

    const services = servicesByStack.value[key] ?? [];
    const uniqueImages = Array.from(new Set(services.map((s) => s.image).filter((img) => img && img !== '-')));
    if (uniqueImages.length === 0) {
      dialogStore.showToast('Tidak ada image container aktif untuk diperiksa pada stack ini.', 'info', 2500);
      return;
    }

    const checkingMap: Record<string, ComposeImageCheckResult> = { ...imageCheckResults.value };
    for (const img of uniqueImages) {
      checkingMap[img] = { image: img, status: 'checking' };
    }
    imageCheckResults.value = checkingMap;

    const queue = [...uniqueImages];
    const worker = async () => {
      while (queue.length > 0) {
        const img = queue.shift();
        if (!img) break;
        if (isLocalOnlyImageRef(img)) {
          imageCheckResults.value = {
            ...imageCheckResults.value,
            [img]: { image: img, status: 'local_only' },
          };
          continue;
        }
        try {
          const cmd = buildImageUpdateCheckCommand(img, effSudoPrefix.value);
          const out = await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, props.useSudo, props.sudoPass);
          const result = parseImageUpdateResult(img, out);
          imageCheckResults.value = { ...imageCheckResults.value, [img]: result };
        } catch (err: any) {
          imageCheckResults.value = {
            ...imageCheckResults.value,
            [img]: { image: img, status: 'error', error: String(err?.message || err) },
          };
        }
      }
    };
    await Promise.all([worker(), worker()]);

    const outdatedCount = uniqueImages.filter((i) => imageCheckResults.value[i]?.status === 'update_available').length;
    dialogStore.showToast(
      outdatedCount > 0
        ? `${outdatedCount} image memiliki update baru di registry (klik Pull jika ingin memperbarui).`
        : 'Pemeriksaan selesai. Semua image yang dicek sudah terbaru atau lokal.',
      outdatedCount > 0 ? 'info' : 'success',
      3500,
    );
  } finally {
    const done = new Set(checkingStackKeys.value);
    done.delete(key);
    checkingStackKeys.value = done;
  }
}

// ==================== STACK LOG VIEWER ====================

function flushLogBuf() {
  logFlushTimer = null;
  if (!pendingLogBuf) return;
  stackLogContent.value = appendCappedOutput(stackLogContent.value, pendingLogBuf);
  pendingLogBuf = '';
  nextTick(() => {
    if (stackLogRef.value) stackLogRef.value.scrollTop = stackLogRef.value.scrollHeight;
  });
}

async function stopStackLogStream() {
  logStreamGen++;
  const id = logStreamId;
  logStreamId = null;
  isLogFollowing.value = false;
  promptingLogSudo.value = false;
  logSudoInput.value = '';
  if (logFlushTimer) {
    clearTimeout(logFlushTimer);
    logFlushTimer = null;
  }
  flushLogBuf();
  if (unlistenLogChunk) {
    unlistenLogChunk();
    unlistenLogChunk = null;
  }
  if (unlistenLogEnded) {
    unlistenLogEnded();
    unlistenLogEnded = null;
  }
  if (id) {
    await tauriBridge.sshStopLogStream(id).catch(() => {});
  }
}

async function openStackLogs(stack: DockerComposeStack, service = '') {
  await stopStackLogStream();
  stackForLogs.value = stack;
  selectedLogService.value = service;
  stackLogFilter.value = '';
  if (!servicesByStack.value[getComposeStackKey(stack)]) {
    void fetchStackServices(stack);
  }
  await fetchStackLogsOnce();
}

async function closeStackLogs() {
  logsFetchGen++;
  await stopStackLogStream();
  stackForLogs.value = null;
  stackLogContent.value = '';
}

async function fetchStackLogsOnce() {
  const stack = stackForLogs.value;
  if (!stack) return;
  await stopStackLogStream();
  const gen = ++logsFetchGen;
  isStackLogLoading.value = true;
  try {
    const cmd = buildComposeLogCommand({
      mode: composeStatus.value.composeMode,
      stack,
      service: selectedLogService.value || undefined,
      tailLines: stackLogTail.value,
      follow: false,
      useSudo: effSudoPrefix.value,
    });
    const out = await tauriBridge.sshExecSudoCommand(props.sessionId, cmd, props.useSudo, props.sudoPass);
    if (gen !== logsFetchGen) return;
    stackLogContent.value = stripAnsi(out);
    await nextTick();
    if (stackLogRef.value) stackLogRef.value.scrollTop = stackLogRef.value.scrollHeight;
  } catch (err: any) {
    if (gen !== logsFetchGen) return;
    stackLogContent.value = `Gagal mengambil log stack: ${err?.message || err}`;
  } finally {
    if (gen === logsFetchGen) isStackLogLoading.value = false;
  }
}

function submitLogSudo() {
  if (!logStreamId || !logSudoInput.value) return;
  const pwd = logSudoInput.value;
  logSudoInput.value = '';
  promptingLogSudo.value = false;
  tauriBridge.sshWriteLogStream(logStreamId, `${pwd}\n`).catch(() => {});
}

async function toggleStackLogFollow() {
  if (isLogFollowing.value) {
    await stopStackLogStream();
    return;
  }
  const stack = stackForLogs.value;
  if (!stack) return;
  await stopStackLogStream();
  const gen = logStreamGen;
  stackLogContent.value = '';
  pendingLogBuf = '';
  promptingLogSudo.value = false;

  // Strict nonce-based state machine: untrusted container logs can NEVER trigger sudo password send
  let sudoState: 'waiting_prompt' | 'sent' | 'authenticated' = props.useSudo ? 'waiting_prompt' : 'authenticated';

  try {
    const spec = buildComposeLogStream({
      stack,
      service: selectedLogService.value || undefined,
      tailLines: stackLogTail.value,
      useSudo: props.useSudo,
    });
    const streamId = await tauriBridge.sshStartLogStream(props.sessionId, spec.command, `compose:logs:${stack.name}`);
    if (gen !== logStreamGen) {
      await tauriBridge.sshStopLogStream(streamId).catch(() => {});
      return;
    }
    logStreamId = streamId;
    isLogFollowing.value = true;

    const unChunk = await tauriBridge.onLogStreamChunk(streamId, (chunk: string) => {
      if (gen !== logStreamGen) return;
      const parsed = stripNonceMarkersAndExtractExit(chunk, spec);
      if (parsed.sawAuthOk) {
        sudoState = 'authenticated';
        promptingLogSudo.value = false;
      } else if (sudoState === 'waiting_prompt' && props.useSudo && parsed.sawPrompt) {
        if (props.sudoPass.length > 0) {
          sudoState = 'sent';
          tauriBridge.sshWriteLogStream(streamId, `${props.sudoPass}\n`).catch(() => {});
        } else {
          promptingLogSudo.value = true;
        }
      }
      if (parsed.text) {
        pendingLogBuf += parsed.text;
        if (!logFlushTimer) {
          logFlushTimer = setTimeout(flushLogBuf, 80);
        }
      }
    });
    if (gen !== logStreamGen || logStreamId !== streamId) {
      unChunk();
      return;
    }
    unlistenLogChunk = unChunk;

    const unEnd = await tauriBridge.onLogStreamEnded(streamId, () => {
      if (gen !== logStreamGen) return;
      flushLogBuf();
      logStreamId = null;
      isLogFollowing.value = false;
      if (unlistenLogChunk) {
        unlistenLogChunk();
        unlistenLogChunk = null;
      }
      if (unlistenLogEnded) {
        unlistenLogEnded();
        unlistenLogEnded = null;
      }
    });
    if (gen !== logStreamGen || logStreamId !== streamId) {
      unEnd();
      return;
    }
    unlistenLogEnded = unEnd;
  } catch (err: any) {
    if (gen !== logStreamGen) return;
    stackLogContent.value = `Gagal memulai live log: ${err?.message || err}`;
    logStreamId = null;
    isLogFollowing.value = false;
  }
}

function selectLogService(svc: string) {
  selectedLogService.value = svc;
  if (isLogFollowing.value) {
    isLogFollowing.value = false;
    void toggleStackLogFollow();
  } else {
    void fetchStackLogsOnce();
  }
}

function changeStackLogTail(lines: number) {
  stackLogTail.value = lines;
  if (isLogFollowing.value) {
    isLogFollowing.value = false;
    void toggleStackLogFollow();
  } else {
    void fetchStackLogsOnce();
  }
}

function analyzeStackLogsWithAi() {
  if (!stackForLogs.value || !stackLogContent.value) return;
  const tail = stackLogContent.value.split('\n').slice(-80).join('\n');
  const sanitized = sanitizeLogsForAi(tail);
  const prompt = `Tolong analisa log Docker Compose stack berikut:\nStack: ${stackForLogs.value.name}${selectedLogService.value ? ` (service: ${selectedLogService.value})` : ''}\n\nLog:\n\`\`\`\n${sanitized}\n\`\`\`\nJelaskan penyebab masalah dan langkah perbaikannya secara ringkas.`;
  aiAgentStore.sendPromptWithContext(prompt, props.sessionId);
  void closeStackLogs();
  emit('close-parent');
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key !== 'Escape' || dialogStore.isOpen || isEditorOpen.value) return;
  if (stackForDown.value) {
    e.stopPropagation();
    stackForDown.value = null;
  } else if (stackForLogs.value) {
    e.stopPropagation();
    void closeStackLogs();
  }
}

function handleBeforeUnload() {
  if (actionStreamId.value) {
    tauriBridge.sshStopLogStream(actionStreamId.value).catch(() => {});
  }
  if (logStreamId) {
    tauriBridge.sshStopLogStream(logStreamId).catch(() => {});
  }
}

watch(storageKey, () => {
  loadCustomPaths();
});

watch(
  () => props.refreshSignal,
  () => {
    void fetchStacks();
  },
);

onMounted(() => {
  loadCustomPaths();
  void fetchStacks();
  window.addEventListener('beforeunload', handleBeforeUnload);
  window.addEventListener('keydown', handleKeydown);
});

onUnmounted(() => {
  window.removeEventListener('beforeunload', handleBeforeUnload);
  window.removeEventListener('keydown', handleKeydown);
  void stopActionStream();
  void stopStackLogStream();
});
</script>
