<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4 animate-fade-in"
    @click.self="$emit('close')"
  >
    <div
      class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-4xl flex flex-col max-h-[92vh] overflow-hidden text-slate-200 select-none"
    >
      <!-- Modal Header -->
      <header
        class="h-14 bg-[#141824] border-b border-[#262c3d] flex items-center justify-between px-4 sm:px-5 shrink-0"
      >
        <div class="flex items-center space-x-3">
          <div class="p-1.5 rounded-lg bg-blue-950/60 border border-blue-600/40 text-blue-400">
            <Icon icon="lucide:shield-check" class="w-5 h-5" />
          </div>
          <div>
            <div class="flex items-center space-x-2">
              <h2 class="text-sm font-bold text-slate-100">WireGuard VPN Manager</h2>
              <!-- Status Badge -->
              <span
                v-if="!serverStatus.isInstalled"
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-rose-950/70 text-rose-300 border border-rose-700/50"
              >
                Belum Terpasang
              </span>
              <span
                v-else-if="serverStatus.configAccessDenied"
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-amber-950/70 text-amber-300 border border-amber-700/50"
              >
                Butuh Sudo
              </span>
              <span
                v-else-if="serverStatus.hasConfig === false"
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-amber-950/70 text-amber-300 border border-amber-700/50"
              >
                Belum Dikonfigurasi
              </span>
              <span
                v-else-if="serverStatus.isActive"
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-950/70 text-emerald-300 border border-emerald-700/50 flex items-center space-x-1"
              >
                <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                <span>Aktif ({{ serverStatus.interfaceName }})</span>
              </span>
              <span
                v-else
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-amber-950/70 text-amber-300 border border-amber-700/50"
              >
                Berhenti ({{ activeInterface }})
              </span>
              <span
                v-if="serverStatus.isInstalled && !needsSetup && !serverStatus.configAccessDenied && serverStatus.mode === 'client'"
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-violet-950/70 text-violet-300 border border-violet-700/50"
                title="Interface ini terdeteksi sebagai WireGuard client (terhubung ke server VPN lain)"
              >
                Client
              </span>
              <span
                v-else-if="serverStatus.isInstalled && !needsSetup && !serverStatus.configAccessDenied && serverStatus.mode === 'server'"
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-blue-950/70 text-blue-300 border border-blue-700/50"
                title="Interface ini aktif sebagai WireGuard server"
              >
                Server
              </span>
            </div>
            <p class="text-[11px] text-slate-400 font-mono">
              {{ hostTitle }}
            </p>
          </div>
        </div>

        <div class="flex items-center space-x-2">
          <!-- Sudo Controls -->
          <div class="flex items-center space-x-1.5 sm:space-x-2 bg-[#0d1017] border border-[#262c3d] rounded-lg px-2 sm:px-2.5 py-1 text-xs">
            <label class="flex items-center space-x-1.5 text-slate-300 cursor-pointer">
              <input type="checkbox" v-model="useSudo" class="rounded bg-slate-800 border-slate-700 text-blue-500" />
              <span>sudo</span>
            </label>
            <input
              v-if="useSudo"
              v-model="sudoPassword"
              type="password"
              placeholder="Pass sudo (opsional)"
              class="w-20 sm:w-32 bg-transparent text-slate-200 border-none focus:outline-none text-[11px] placeholder:text-slate-500"
            />
          </div>

          <!-- Refresh Button -->
          <button
            @click="refreshStatus()"
            :disabled="isLoading"
            class="px-2.5 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-xs transition flex items-center space-x-1.5 disabled:opacity-50 cursor-pointer"
            title="Segarkan data"
          >
            <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin text-blue-400' : '']" />
            <span class="hidden sm:inline">Refresh</span>
          </button>

          <!-- Close Button -->
          <button
            @click="$emit('close')"
            class="p-1.5 text-slate-400 hover:text-white hover:bg-slate-800 rounded-lg transition"
            title="Tutup (Esc)"
          >
            <Icon icon="lucide:x" class="w-4 h-4" />
          </button>
        </div>
      </header>

      <!-- Modal Body -->
      <div class="flex-1 overflow-y-auto p-4 sm:p-5 space-y-4">
        <!-- Notification / Alert Banner -->
        <div
          v-if="alertMessage"
          :class="[
            'px-3.5 py-2.5 rounded-lg border text-xs flex items-center justify-between',
            alertMessage.type === 'error' ? 'bg-rose-950/50 border-rose-600/40 text-rose-300' : 'bg-emerald-950/50 border-emerald-600/40 text-emerald-300'
          ]"
        >
          <div class="flex items-center space-x-2">
            <Icon :icon="alertMessage.type === 'error' ? 'lucide:alert-circle' : 'lucide:check-circle'" class="w-4 h-4 shrink-0" />
            <span>{{ alertMessage.text }}</span>
          </div>
          <button @click="alertMessage = null" class="text-slate-400 hover:text-white">✕</button>
        </div>

        <!-- Permission Denied Banner when /etc/wireguard requires sudo -->
        <div
          v-if="serverStatus.configAccessDenied"
          class="px-3.5 py-3 rounded-lg border border-amber-600/40 bg-amber-950/40 text-amber-200 text-xs flex items-start space-x-2.5"
        >
          <Icon icon="lucide:lock" class="w-4 h-4 shrink-0 mt-0.5 text-amber-400" />
          <div class="space-y-1">
            <p class="font-semibold">Akses ke <code class="font-mono">/etc/wireguard</code> ditolak</p>
            <p class="text-[11px] text-amber-200/80">
              Folder konfigurasi sudah ada tetapi tidak bisa dibaca tanpa hak root. Centang <span class="font-mono font-semibold">sudo</span> dan isi password sudo di kanan atas, lalu klik <strong>Refresh</strong> agar konfigurasi lama tidak tertimpa.
            </p>
          </div>
        </div>

        <!-- Interface Switcher Bar -->
        <div
          v-if="serverStatus.isInstalled && !serverStatus.configAccessDenied && (availableInterfaces.length > 0 || isCreatingInterface)"
          class="flex flex-wrap items-center justify-between gap-2 bg-[#141824] border border-[#262c3d] rounded-xl px-3.5 py-2.5 text-xs"
        >
          <div class="flex flex-wrap items-center gap-1.5">
            <span class="text-[11px] text-slate-400 mr-1 flex items-center space-x-1">
              <Icon icon="lucide:network" class="w-3.5 h-3.5 text-blue-400" />
              <span>Interface:</span>
            </span>
            <button
              v-for="iface in availableInterfaces"
              :key="iface"
              @click="selectInterface(iface)"
              :class="[
                'px-2.5 py-1 rounded-lg font-mono text-[11px] font-medium transition cursor-pointer border',
                !isCreatingInterface && activeInterface === iface
                  ? 'bg-blue-600/20 text-blue-300 border-blue-500/60'
                  : 'bg-[#0d1017] text-slate-400 border-[#262c3d] hover:text-slate-200 hover:border-[#34405c]'
              ]"
            >
              {{ iface }}
            </button>
          </div>
          <button
            v-if="!isCreatingInterface"
            @click="openCreateInterfaceForm"
            class="px-2.5 py-1 bg-blue-600/20 hover:bg-blue-600/30 border border-blue-500/50 text-blue-300 rounded-lg text-[11px] font-semibold transition flex items-center space-x-1 cursor-pointer"
          >
            <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            <span>Interface Server Baru</span>
          </button>
          <button
            v-else
            @click="cancelCreateInterface"
            class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-[11px] transition cursor-pointer"
          >
            Kembali ke {{ activeInterface }}
          </button>
        </div>

        <!-- Client Mode Info Banner -->
        <div
          v-if="serverStatus.isInstalled && !needsSetup && !isCreatingInterface && !serverStatus.configAccessDenied && serverStatus.mode === 'client'"
          class="px-3.5 py-3 rounded-lg border border-violet-600/40 bg-violet-950/30 text-violet-200 text-xs flex flex-wrap items-center justify-between gap-2.5"
        >
          <div class="flex items-start space-x-2.5 min-w-0 flex-1">
            <Icon icon="lucide:info" class="w-4 h-4 shrink-0 mt-0.5 text-violet-400" />
            <div class="space-y-0.5">
              <p class="font-semibold">
                Interface <code class="font-mono text-violet-300">{{ activeInterface }}</code> terdeteksi sebagai WireGuard Client
              </p>
              <p class="text-[11px] text-violet-200/80">
                Config ini memiliki <code class="font-mono">Endpoint</code> tanpa <code class="font-mono">ListenPort</code>. Untuk menjadikan server ini juga sebagai WireGuard Server agar bisa menambah client baru tanpa mengganggu koneksi lama, buat interface terpisah dengan subnet &amp; port UDP berbeda.
              </p>
            </div>
          </div>
          <button
            @click="openCreateInterfaceForm"
            class="px-3 py-1.5 bg-violet-600 hover:bg-violet-500 text-white rounded-lg text-[11px] font-semibold transition flex items-center space-x-1.5 shrink-0 cursor-pointer"
          >
            <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            <span>Buat Server ({{ nextSuggestedInterface }})</span>
          </button>
        </div>

        <!-- 1. State: WireGuard Belum Terpasang / Belum Dikonfigurasi / Buat Interface Baru -->
        <div v-if="needsSetup || isCreatingInterface" class="bg-[#141824] border border-[#262c3d] rounded-xl p-5 space-y-4">
          <div class="flex items-start space-x-3.5">
            <div class="p-2.5 rounded-xl bg-blue-950/60 border border-blue-600/40 text-blue-400 shrink-0">
              <Icon icon="lucide:shield-alert" class="w-6 h-6" />
            </div>
            <div>
              <h3 class="text-sm font-bold text-slate-100">
                {{ isCreatingInterface ? 'Buat Interface WireGuard Server Baru' : (serverStatus.isInstalled ? `Konfigurasi Awal WireGuard (${activeInterface})` : 'Setup & Instalasi WireGuard') }}
              </h3>
              <p class="text-xs text-slate-400 mt-1">
                <template v-if="isCreatingInterface">
                  Membuat konfigurasi server terpisah di <code class="text-blue-400 font-mono">/etc/wireguard/{{ installForm.interfaceName || 'wg1' }}.conf</code> dengan subnet dan port UDP sendiri tanpa mengganggu interface yang sudah aktif.
                </template>
                <template v-else-if="serverStatus.isInstalled">
                  Paket WireGuard sudah terpasang, tetapi <code class="text-blue-400 font-mono">/etc/wireguard/{{ activeInterface }}.conf</code> belum ditemukan. Boba dapat membuat konfigurasi server, mengaktifkan IP forwarding, firewall NAT, dan service <code class="text-blue-400 font-mono">wg-quick@{{ activeInterface }}</code>.
                </template>
                <template v-else>
                  WireGuard belum terpasang atau belum dikonfigurasi di server ini. Boba dapat menginstalnya secara otomatis (paket kernel, IP forwarding, firewall NAT, dan service <code class="text-blue-400 font-mono">wg-quick@{{ activeInterface }}</code>).
                </template>
              </p>
            </div>
          </div>

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-3.5 pt-2 text-xs">
            <div v-if="isCreatingInterface || !serverStatus.isInstalled">
              <label class="block text-slate-300 font-medium mb-1.5">Nama Interface</label>
              <input
                v-model="installForm.interfaceName"
                type="text"
                maxlength="15"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                :placeholder="nextSuggestedInterface"
              />
              <p class="text-[10px] text-slate-500 mt-1">Maks. 15 karakter: huruf, angka, <code class="font-mono">-</code> atau <code class="font-mono">_</code> (mis. wg0, wg1, wg-srv)</p>
            </div>

            <div>
              <label class="block text-slate-300 font-medium mb-1.5">Alamat IP Server (Gateway Subnet)</label>
              <input
                v-model="installForm.serverAddress"
                type="text"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="10.99.0.1/24"
              />
              <p class="text-[10px] text-slate-500 mt-1">Default: 10.99.0.1/24 (atau dual-stack: 10.99.0.1/24, fd42::1/64)</p>
            </div>

            <div>
              <label class="block text-slate-300 font-medium mb-1.5">Port Dengar WireGuard (UDP)</label>
              <input
                v-model.number="installForm.listenPort"
                type="number"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="51820"
              />
              <p class="text-[10px] text-slate-500 mt-1">Port standar UDP: 51820</p>
            </div>

            <div>
              <label class="block text-slate-300 font-medium mb-1.5">IP Publik / Domain Server (Endpoint)</label>
              <input
                v-model="installForm.publicIpOrDomain"
                type="text"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="103.150.227.17"
              />
              <p class="text-[10px] text-slate-500 mt-1">Alamat publik agar client laptop/HP dapat terhubung</p>
            </div>

            <div>
              <label class="block text-slate-300 font-medium mb-1.5">DNS Server untuk Client</label>
              <input
                v-model="installForm.dns"
                type="text"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="1.1.1.1, 8.8.8.8"
              />
              <p class="text-[10px] text-slate-500 mt-1">DNS resolver (Cloudflare / Google)</p>
            </div>
          </div>

          <div class="pt-2 flex items-center justify-between">
            <span class="text-[11px] text-slate-400">
              * Memerlukan hak akses <span class="text-amber-400 font-mono">sudo</span> atau akun root.
            </span>
            <button
              @click="installWireguard"
              :disabled="isInstalling"
              class="px-4 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-lg text-xs font-semibold transition flex items-center space-x-2 disabled:opacity-50 cursor-pointer shadow-lg shadow-blue-600/20"
            >
              <Icon :icon="isInstalling ? 'lucide:refresh-cw' : 'lucide:download-cloud'" :class="['w-4 h-4', isInstalling ? 'animate-spin' : '']" />
              <span>
                {{ isInstalling ? 'Sedang Memproses...' : (isCreatingInterface ? `Buat & Aktifkan ${installForm.interfaceName || 'wg1'}` : (serverStatus.isInstalled ? 'Buat Konfigurasi & Aktifkan' : 'Pasang & Aktifkan WireGuard')) }}
              </span>
            </button>
          </div>

          <!-- Installation Log Output -->
          <div v-if="installLogs" class="mt-3">
            <div class="flex items-center justify-between mb-1 text-[11px] text-slate-400">
              <span>Log Instalasi:</span>
              <button @click="installLogs = ''" class="hover:text-slate-200">Bersihkan</button>
            </div>
            <pre class="p-3 bg-[#090b10] border border-[#262c3d] rounded-lg text-[10px] font-mono text-slate-300 overflow-x-auto max-h-48 leading-relaxed whitespace-pre-wrap">{{ installLogs }}</pre>
          </div>
        </div>

        <!-- 2. State: WireGuard Sudah Terpasang -->
        <template v-else-if="!serverStatus.configAccessDenied">
          <!-- Server Overview Card -->
          <div class="bg-[#141824] border border-[#262c3d] rounded-xl p-4 text-xs space-y-3">
            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[#262c3d] pb-3">
              <div class="flex items-center space-x-4">
                <div>
                  <span class="text-slate-500 block text-[10px]">Endpoint Server</span>
                  <span class="font-mono text-slate-200 font-semibold">{{ currentEndpoint }}</span>
                </div>
                <div>
                  <span class="text-slate-500 block text-[10px]">Subnet Server</span>
                  <span class="font-mono text-slate-200 font-semibold">{{ serverStatus.serverAddress }}</span>
                </div>
                <div>
                  <span class="text-slate-500 block text-[10px]">Port UDP</span>
                  <span class="font-mono text-slate-200 font-semibold">{{ serverStatus.listenPort }}</span>
                </div>
              </div>

              <!-- Service Controls -->
              <div class="flex items-center space-x-2">
                <button
                  v-if="serverStatus.isActive"
                  @click="toggleService('stop')"
                  :disabled="isActionLoading"
                  class="px-2.5 py-1 bg-amber-950/40 hover:bg-amber-900/60 text-amber-300 border border-amber-600/40 rounded text-xs transition flex items-center space-x-1 cursor-pointer disabled:opacity-50"
                  title="Hentikan service WireGuard"
                >
                  <Icon icon="lucide:square" class="w-3 h-3 text-amber-400" />
                  <span>Stop</span>
                </button>
                <button
                  v-else
                  @click="toggleService('start')"
                  :disabled="isActionLoading"
                  class="px-2.5 py-1 bg-emerald-950/40 hover:bg-emerald-900/60 text-emerald-300 border border-emerald-600/40 rounded text-xs transition flex items-center space-x-1 cursor-pointer disabled:opacity-50"
                  title="Jalankan service WireGuard"
                >
                  <Icon icon="lucide:play" class="w-3 h-3 text-emerald-400" />
                  <span>Start</span>
                </button>
                <button
                  @click="toggleService('restart')"
                  :disabled="isActionLoading"
                  class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded text-xs transition flex items-center space-x-1 cursor-pointer disabled:opacity-50"
                  title="Muat ulang service WireGuard"
                >
                  <Icon icon="lucide:rotate-cw" class="w-3 h-3 text-blue-400" />
                  <span>Restart</span>
                </button>
                <button
                  @click="openLogsModal"
                  :disabled="isLoadingLogs"
                  class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-cyan-300 rounded text-xs transition flex items-center space-x-1 cursor-pointer disabled:opacity-50"
                  title="Lihat log service WireGuard (journalctl, dmesg, wg show)"
                >
                  <Icon icon="lucide:file-text" class="w-3 h-3 text-cyan-400" />
                  <span>Log Service</span>
                </button>
                <button
                  @click="uninstallWireguard"
                  :disabled="isActionLoading"
                  class="px-2 py-1 bg-rose-950/30 hover:bg-rose-900/50 text-rose-400 border border-rose-800/40 rounded text-xs transition cursor-pointer disabled:opacity-50"
                  title="Hapus konfigurasi WireGuard dari server"
                >
                  <Icon icon="lucide:trash-2" class="w-3 h-3" />
                </button>
              </div>
            </div>

            <!-- Server Public Key -->
            <div class="flex items-center justify-between bg-[#0d1017] px-3 py-2 rounded-lg border border-[#262c3d]">
              <div class="flex items-center space-x-2 truncate">
                <Icon icon="lucide:key" class="w-3.5 h-3.5 text-blue-400 shrink-0" />
                <span class="text-slate-400 text-[11px] shrink-0">Server Public Key:</span>
                <span class="font-mono text-slate-200 text-[11px] truncate select-all">
                  {{ serverStatus.serverPublicKey || 'Belum terbaca (wg show)' }}
                </span>
              </div>
              <button
                v-if="serverStatus.serverPublicKey"
                @click="copyText(serverStatus.serverPublicKey, 'Server Public Key disalin')"
                class="text-[11px] text-blue-400 hover:text-blue-300 transition flex items-center space-x-1 shrink-0 ml-2"
              >
                <Icon icon="lucide:copy" class="w-3 h-3" />
                <span>Salin</span>
              </button>
            </div>
          </div>

          <!-- Registered Users (Peers) Section -->
          <div class="space-y-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex items-center space-x-2">
                <Icon icon="lucide:users" class="w-4 h-4 text-blue-400" />
                <h3 class="text-sm font-bold text-slate-100">Daftar User / Peer Terdaftar</h3>
                <span class="px-2 py-0.2 rounded-full text-[10px] font-mono bg-blue-950/60 text-blue-300 border border-blue-600/40">
                  {{ serverStatus.peers.length }} user
                </span>
              </div>

              <div class="flex items-center space-x-2">
                <!-- Search Filter -->
                <div class="relative">
                  <Icon icon="lucide:search" class="w-3 h-3 text-slate-500 absolute left-2.5 top-2.5" />
                  <input
                    v-model="searchFilter"
                    type="text"
                    placeholder="Cari user atau IP..."
                    class="pl-7 pr-3 py-1 bg-[#141824] border border-[#262c3d] rounded-lg text-slate-200 text-xs w-44 focus:border-blue-500 focus:outline-none"
                  />
                </div>

                <!-- Tambah User Button -->
                <button
                  @click="openAddUserModal"
                  class="px-3 py-1.5 bg-blue-600 hover:bg-blue-500 text-white rounded-lg text-xs font-semibold transition flex items-center space-x-1.5 cursor-pointer shadow-md shadow-blue-600/20"
                >
                  <Icon icon="lucide:user-plus" class="w-3.5 h-3.5" />
                  <span>Tambah User Baru</span>
                </button>
              </div>
            </div>

            <!-- Empty Peers State -->
            <div
              v-if="filteredPeers.length === 0"
              class="bg-[#141824] border border-[#262c3d] border-dashed rounded-xl p-8 text-center space-y-3"
            >
              <div class="w-10 h-10 mx-auto rounded-full bg-slate-800 flex items-center justify-center text-slate-400">
                <Icon icon="lucide:users" class="w-5 h-5" />
              </div>
              <div>
                <p class="text-xs font-semibold text-slate-200">
                  {{ searchFilter ? 'Tidak ada user yang cocok dengan pencarian' : 'Belum Ada User Terdaftar' }}
                </p>
                <p class="text-[11px] text-slate-400 mt-1 max-w-md mx-auto">
                  {{ searchFilter ? 'Coba gunakan kata kunci pencarian yang lain.' : 'Tambahkan user/client pertama Anda untuk mulai menghubungkan perangkat ke VPN WireGuard ini.' }}
                </p>
              </div>
              <button
                v-if="!searchFilter"
                @click="openAddUserModal"
                class="inline-flex items-center space-x-1.5 px-3 py-1.5 bg-blue-600 hover:bg-blue-500 text-white rounded-lg text-xs font-medium transition cursor-pointer"
              >
                <Icon icon="lucide:user-plus" class="w-3.5 h-3.5" />
                <span>Tambah User Pertama</span>
              </button>
            </div>

            <!-- Users List Table / Cards -->
            <div v-else class="space-y-2">
              <div
                v-for="peer in filteredPeers"
                :key="peer.publicKey"
                class="bg-[#141824] hover:bg-[#181d2c] border border-[#262c3d] rounded-xl p-3.5 transition flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
              >
                <div class="flex items-center space-x-3 min-w-0">
                  <!-- Connection Status Dot -->
                  <div
                    :class="[
                      'w-2.5 h-2.5 rounded-full shrink-0',
                      peer.isActive ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]' : 'bg-slate-600'
                    ]"
                    :title="peer.isActive ? 'Online / Aktif baru-baru ini' : 'Offline / Idle'"
                  ></div>

                  <div class="min-w-0">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class="font-bold text-slate-100 text-sm truncate">{{ peer.name }}</span>
                      <span class="px-2 py-0.5 rounded bg-blue-950/70 border border-blue-600/30 text-blue-300 font-mono text-[10px]">
                        {{ peer.allowedIps || 'IP belum diset' }}
                      </span>
                      <span
                        v-if="peer.presharedKey"
                        class="px-1.5 py-0.5 rounded bg-emerald-950/60 border border-emerald-600/30 text-emerald-300 font-mono text-[9px] font-semibold"
                        title="Dilindungi PresharedKey (PSK)"
                      >
                        PSK
                      </span>
                    </div>

                    <div class="flex flex-wrap items-center gap-x-3 gap-y-1 mt-1 text-[11px] text-slate-400">
                      <!-- Public Key -->
                      <span class="font-mono text-slate-500 truncate" :title="peer.publicKey">
                        Key: {{ peer.publicKey.substring(0, 10) }}...{{ peer.publicKey.substring(peer.publicKey.length - 6) }}
                      </span>
                      <!-- Handshake -->
                      <span v-if="peer.latestHandshake" class="flex items-center space-x-1 text-slate-400">
                        <Icon icon="lucide:activity" class="w-3 h-3 text-slate-500" />
                        <span>{{ peer.latestHandshake }}</span>
                      </span>
                      <span v-else class="text-slate-500">Belum pernah konek</span>

                      <!-- Data Transfer -->
                      <span v-if="peer.transferRx || peer.transferTx" class="flex items-center space-x-1 text-slate-400 font-mono text-[10px]">
                        <Icon icon="lucide:arrow-down-up" class="w-3 h-3 text-teal-400" />
                        <span>↓ {{ peer.transferRx || '0 B' }} / ↑ {{ peer.transferTx || '0 B' }}</span>
                      </span>
                    </div>
                  </div>
                </div>

                <!-- Peer Action Buttons -->
                <div class="flex items-center space-x-2 shrink-0 self-end sm:self-center">
                  <button
                    @click="openPeerLogsModal(peer)"
                    class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-cyan-300 rounded text-xs transition flex items-center space-x-1 cursor-pointer"
                    title="Lihat riwayat handshake, endpoint, dan log aktivitas user ini"
                  >
                    <Icon icon="lucide:activity" class="w-3 h-3 text-cyan-400" />
                    <span>Log User</span>
                  </button>

                  <button
                    @click="viewPeerConfig(peer)"
                    class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded text-xs transition flex items-center space-x-1 cursor-pointer"
                    title="Lihat atau salin file konfigurasi .conf"
                  >
                    <Icon icon="lucide:file-code" class="w-3 h-3 text-blue-400" />
                    <span>Lihat Config</span>
                  </button>

                  <button
                    @click="downloadPeerConfig(peer)"
                    class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded text-xs transition flex items-center space-x-1 cursor-pointer"
                    title="Download file .conf ke komputer"
                  >
                    <Icon icon="lucide:download" class="w-3 h-3 text-emerald-400" />
                    <span>Download</span>
                  </button>

                  <button
                    @click="confirmDeletePeer(peer)"
                    :disabled="isActionLoading"
                    class="p-1.5 bg-rose-950/30 hover:bg-rose-900/50 text-rose-400 border border-rose-800/40 rounded transition cursor-pointer disabled:opacity-50"
                    title="Hapus user ini"
                  >
                    <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </div>
        </template>
      </div>

      <!-- Footer Info -->
      <footer class="h-10 bg-[#0f121a] border-t border-[#262c3d] px-4 sm:px-5 flex items-center justify-between text-[11px] text-slate-500 shrink-0">
        <div class="flex items-center space-x-2">
          <span>WireGuard L3 Kernel Protocol</span>
          <span>·</span>
          <span>Port {{ serverStatus.listenPort || 51820 }} UDP</span>
        </div>
        <div class="flex items-center space-x-2">
          <button @click="refreshStatus()" class="hover:text-slate-300">Segarkan Ulang</button>
        </div>
      </footer>
    </div>

    <!-- Sub-Modal: Tambah User Baru -->
    <div
      v-if="isAddUserModalOpen"
      class="fixed inset-0 z-60 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="isAddUserModalOpen = false"
    >
      <form
        class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-md p-5 text-slate-200 text-xs space-y-4"
        @submit.prevent="submitAddUser"
      >
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:user-plus" class="w-4 h-4 text-blue-400" />
            <h3 class="text-sm font-bold text-slate-100">Tambah User / Client Baru</h3>
          </div>
          <button type="button" @click="isAddUserModalOpen = false" class="text-slate-400 hover:text-white">✕</button>
        </div>

        <div
          v-if="addUserError"
          class="px-3 py-2 rounded-lg border border-rose-600/40 bg-rose-950/50 text-rose-300 text-[11px] flex items-center space-x-2"
        >
          <Icon icon="lucide:alert-circle" class="w-3.5 h-3.5 shrink-0" />
          <span>{{ addUserError }}</span>
        </div>

        <div class="space-y-3.5">
          <div>
            <label class="block text-slate-300 font-medium mb-1">Nama Perangkat / User</label>
            <input
              v-model="newUserForm.name"
              type="text"
              placeholder="Contoh: laptop-kerja, iphone-budi"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 focus:border-blue-500 focus:outline-none"
              autofocus
            />
          </div>

          <div>
            <label class="block text-slate-300 font-medium mb-1">IP Client (VPN Subnet)</label>
            <input
              v-model="newUserForm.clientIp"
              type="text"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
              :placeholder="exampleClientAddress"
            />
            <p class="text-[10px] text-slate-500 mt-1">
              Otomatis dipilih dari subnet server <span class="font-mono text-slate-400">{{ serverSubnets.splitAllowedIps }}</span>
            </p>
          </div>

          <div>
            <label class="block text-slate-300 font-medium mb-1">Mode Rute (Routing / AllowedIPs)</label>
            <select
              v-model="newUserForm.allowedIpsRouting"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 focus:border-blue-500 focus:outline-none"
            >
              <option value="split">Akses Jaringan Server Saja ({{ serverSubnets.splitAllowedIps }} - Split Tunnel)</option>
              <option value="full">Seluruh Trafik Internet ({{ serverSubnets.fullAllowedIps }} - Full Tunnel VPN)</option>
            </select>
          </div>

          <div>
            <label class="block text-slate-300 font-medium mb-1">DNS Server</label>
            <input
              v-model="newUserForm.dns"
              type="text"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
              placeholder="1.1.1.1, 8.8.8.8"
            />
          </div>

          <label class="flex items-start space-x-2.5 bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 cursor-pointer hover:border-[#34405c] transition">
            <input
              type="checkbox"
              v-model="newUserForm.usePresharedKey"
              class="mt-0.5 rounded bg-slate-800 border-slate-700 text-blue-500"
            />
            <span>
              <span class="block text-slate-200 font-medium">Gunakan PresharedKey (PSK)</span>
              <span class="block text-[10px] text-slate-500 mt-0.5">Menambahkan lapisan enkripsi simetris ekstra (standar angristan/PiVPN).</span>
            </span>
          </label>
        </div>

        <div class="flex items-center justify-end space-x-2 pt-2 border-t border-[#262c3d]">
          <button
            type="button"
            @click="isAddUserModalOpen = false"
            class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Batal
          </button>
          <button
            type="submit"
            :disabled="isSubmittingUser"
            class="px-4 py-1.5 bg-blue-600 hover:bg-blue-500 text-white rounded-lg font-semibold transition flex items-center space-x-1.5 disabled:opacity-50 cursor-pointer shadow-md shadow-blue-600/20"
          >
            <Icon :icon="isSubmittingUser ? 'lucide:refresh-cw' : 'lucide:check'" :class="['w-3.5 h-3.5', isSubmittingUser ? 'animate-spin' : '']" />
            <span>{{ isSubmittingUser ? 'Mendaftarkan...' : 'Daftarkan User' }}</span>
          </button>
        </div>
      </form>
    </div>

    <!-- Sub-Modal: Config Viewer / Download Client Config -->
    <div
      v-if="isConfigModalOpen"
      class="fixed inset-0 z-60 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closeConfigModal"
    >
      <div class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-lg p-5 text-slate-200 text-xs space-y-4">
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:file-text" class="w-4 h-4 text-emerald-400" />
            <h3 class="text-sm font-bold text-slate-100">Konfigurasi WireGuard: {{ activeConfigTitle }}</h3>
          </div>
          <button @click="closeConfigModal" class="text-slate-400 hover:text-white">✕</button>
        </div>

        <p class="text-[11px] text-slate-400">
          Import file konfigurasi atau scan QR Code dari aplikasi WireGuard di Android, iOS, Windows, atau macOS untuk terhubung ke VPN.
        </p>

        <!-- View Switch Tabs: Text vs QR Code -->
        <div class="flex items-center space-x-1 bg-[#0d1017] border border-[#262c3d] rounded-lg p-1">
          <button
            @click="activeConfigView = 'text'"
            :class="[
              'flex-1 px-3 py-1.5 rounded-md text-xs font-medium transition flex items-center justify-center space-x-1.5 cursor-pointer',
              activeConfigView === 'text' ? 'bg-[#1e2333] text-slate-100 shadow' : 'text-slate-400 hover:text-slate-200'
            ]"
          >
            <Icon icon="lucide:file-code" class="w-3.5 h-3.5 text-blue-400" />
            <span>Teks .conf</span>
          </button>
          <button
            @click="activeConfigView = 'qr'"
            :class="[
              'flex-1 px-3 py-1.5 rounded-md text-xs font-medium transition flex items-center justify-center space-x-1.5 cursor-pointer',
              activeConfigView === 'qr' ? 'bg-[#1e2333] text-slate-100 shadow' : 'text-slate-400 hover:text-slate-200'
            ]"
          >
            <Icon icon="lucide:qr-code" class="w-3.5 h-3.5 text-emerald-400" />
            <span>QR Code</span>
          </button>
        </div>

        <!-- Monospace Config Display -->
        <div v-if="activeConfigView === 'text'" class="space-y-2">
          <div
            v-if="isConfigMissingPrivateKey"
            class="px-3 py-2 rounded-lg border border-amber-600/40 bg-amber-950/40 text-amber-200 text-[11px] flex items-start space-x-2"
          >
            <Icon icon="lucide:alert-triangle" class="w-3.5 h-3.5 text-amber-400 shrink-0 mt-0.5" />
            <span>Private Key client tidak ditemukan di server. Ganti <code class="font-mono">&lt;MASUKKAN_PRIVATE_KEY_CLIENT_ANDA&gt;</code> dengan private key asli sebelum mengimport.</span>
          </div>
          <pre
            class="p-3 bg-[#090b10] border border-[#262c3d] rounded-lg text-[11px] font-mono text-emerald-300 overflow-x-auto max-h-60 leading-relaxed whitespace-pre select-all"
          >{{ activeConfigContent }}</pre>
        </div>

        <!-- QR Code Display -->
        <div v-else class="flex flex-col items-center justify-center bg-[#090b10] border border-[#262c3d] rounded-lg p-4 min-h-[240px]">
          <div v-if="isConfigMissingPrivateKey" class="text-center space-y-2 max-w-xs">
            <Icon icon="lucide:alert-triangle" class="w-7 h-7 text-amber-400 mx-auto" />
            <p class="text-amber-300 font-medium text-xs">QR Code tidak tersedia</p>
            <p class="text-[11px] text-slate-400">
              Private Key client tidak ditemukan di server. Gunakan file <code class="font-mono text-slate-300">.conf</code> asli milik user atau tambahkan ulang user agar kunci dibuat otomatis.
            </p>
          </div>
          <div v-else-if="qrGenerationError" class="text-center space-y-1.5 text-rose-300 text-[11px]">
            <Icon icon="lucide:alert-circle" class="w-6 h-6 mx-auto" />
            <p>{{ qrGenerationError }}</p>
          </div>
          <div v-else-if="activeConfigQrDataUrl" class="flex flex-col items-center space-y-3">
            <div class="bg-white p-3 rounded-xl shadow-lg">
              <img :src="activeConfigQrDataUrl" :alt="`QR Code ${activeConfigTitle}`" class="w-52 h-52 block" />
            </div>
            <button
              @click="downloadActiveQr"
              class="px-3 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 rounded-lg text-[11px] transition flex items-center space-x-1.5 cursor-pointer"
            >
              <Icon icon="lucide:image-down" class="w-3.5 h-3.5 text-emerald-400" />
              <span>Simpan QR (PNG)</span>
            </button>
          </div>
          <p v-else class="text-slate-500 text-[11px]">Membuat QR Code...</p>
        </div>

        <div class="flex items-center justify-between pt-2 border-t border-[#262c3d]">
          <button
            @click="copyText(activeConfigContent, 'Konfigurasi berhasil disalin ke clipboard')"
            class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 rounded-lg transition flex items-center space-x-1.5 cursor-pointer"
          >
            <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-blue-400" />
            <span>Salin Konfigurasi</span>
          </button>

          <div class="flex items-center space-x-2">
            <button
              @click="downloadActiveConfig"
              class="px-3.5 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-lg font-semibold transition flex items-center space-x-1.5 cursor-pointer shadow-md shadow-emerald-600/20"
            >
              <Icon icon="lucide:download" class="w-3.5 h-3.5" />
              <span>Download .conf</span>
            </button>
            <button
              @click="closeConfigModal"
              class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] text-slate-300 rounded-lg transition cursor-pointer"
            >
              Tutup
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Sub-Modal: Log Viewer (journalctl, dmesg, wg show) -->
    <div
      v-if="isLogsModalOpen"
      class="fixed inset-0 z-60 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closeLogsModal"
    >
      <div class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-3xl flex flex-col max-h-[85vh] p-5 text-slate-200 text-xs space-y-3">
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3 shrink-0">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:terminal" class="w-4 h-4 text-cyan-400" />
            <h3 class="text-sm font-bold text-slate-100">Log Service WireGuard (wg-quick@{{ activeInterface }})</h3>
            <span
              v-if="isServiceStreaming"
              class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-950/80 text-emerald-300 border border-emerald-500 flex items-center space-x-1"
            >
              <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
              <span>LIVE</span>
            </span>
          </div>
          <div class="flex items-center space-x-2">
            <!-- Live Stream Toggle -->
            <button
              @click="toggleServiceLiveStream"
              :class="[
                'px-2.5 py-1 rounded text-[11px] font-semibold transition flex items-center space-x-1.5 cursor-pointer',
                isServiceStreaming
                  ? 'bg-emerald-950/80 text-emerald-300 border border-emerald-500 shadow-[0_0_10px_rgba(16,185,129,0.3)]'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-cyan-300'
              ]"
              :title="isServiceStreaming ? 'Klik untuk menghentikan live stream' : 'Mulai streaming log secara live realtime'"
            >
              <Icon :icon="isServiceStreaming ? 'lucide:radio' : 'lucide:play'" :class="['w-3.5 h-3.5', isServiceStreaming ? 'text-emerald-400 animate-pulse' : '']" />
              <span>{{ isServiceStreaming ? 'Stop Stream' : 'Live Stream' }}</span>
            </button>

            <!-- Buka di Terminal Tab -->
            <button
              @click="openServiceLogTerminal"
              class="px-2 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] rounded text-[11px] text-slate-300 transition flex items-center space-x-1 cursor-pointer"
              title="Buka live tail di terminal utama (journalctl -fu)"
            >
              <Icon icon="lucide:external-link" class="w-3 h-3 text-slate-400" />
              <span class="hidden sm:inline">Terminal</span>
            </button>

            <select
              v-if="!isServiceStreaming"
              v-model="logsLines"
              @change="fetchLogs"
              class="px-2 py-0.5 bg-[#0d1017] border border-[#2d354b] rounded text-slate-300 text-[11px] focus:outline-none"
            >
              <option :value="50">50 baris</option>
              <option :value="100">100 baris</option>
              <option :value="250">250 baris</option>
            </select>
            <button
              v-if="!isServiceStreaming"
              @click="fetchLogs"
              :disabled="isLoadingLogs"
              class="px-2 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] rounded text-[11px] flex items-center space-x-1 disabled:opacity-50 cursor-pointer"
              title="Refresh snapshot log"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3 h-3', isLoadingLogs ? 'animate-spin text-cyan-400' : '']" />
              <span>Refresh</span>
            </button>
            <button @click="closeLogsModal" class="text-slate-400 hover:text-white p-1">✕</button>
          </div>
        </div>

        <!-- Sudo Password Prompt Banner if requested by remote stream -->
        <div v-if="promptingServiceSudo" class="flex items-center space-x-2 bg-amber-950/80 border border-amber-500/60 p-2.5 rounded-lg text-xs shrink-0 animate-pulse">
          <Icon icon="lucide:key" class="w-4 h-4 text-amber-400 shrink-0" />
          <span class="text-amber-200 shrink-0 font-medium">Server meminta password sudo:</span>
          <input
            v-model="serviceSudoInput"
            type="password"
            placeholder="Ketik password sudo..."
            class="flex-1 px-2.5 py-1 bg-[#0d1017] border border-[#2d354b] rounded text-slate-100 focus:outline-none focus:border-amber-500 font-mono text-xs"
            @keydown.enter="sendServiceSudoPassword"
          />
          <button
            @click="sendServiceSudoPassword"
            class="px-3 py-1 bg-amber-600 hover:bg-amber-500 text-white rounded font-medium cursor-pointer shrink-0"
          >
            Kirim
          </button>
        </div>

        <!-- Log Output Terminal Box -->
        <pre ref="serviceLogBoxRef" class="flex-1 p-3.5 bg-[#090b10] border border-[#262c3d] rounded-lg text-[11px] font-mono text-cyan-300/90 overflow-y-auto max-h-[60vh] leading-relaxed whitespace-pre select-all">{{ logsOutput || 'Belum ada log atau sedang memuat...' }}</pre>

        <div class="flex items-center justify-between pt-2 border-t border-[#262c3d] shrink-0">
          <button
            @click="copyText(logsOutput, 'Log berhasil disalin ke clipboard')"
            class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 rounded-lg transition flex items-center space-x-1.5 cursor-pointer"
          >
            <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-blue-400" />
            <span>Salin Log</span>
          </button>
          <button
            @click="closeLogsModal"
            class="px-3.5 py-1.5 bg-[#1e2333] hover:bg-[#282f45] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>

    <!-- Sub-Modal: Log & Aktivitas Per User -->
    <div
      v-if="isPeerLogsModalOpen && activeLogPeer"
      class="fixed inset-0 z-60 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closePeerLogsModal"
    >
      <div class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-2xl flex flex-col max-h-[85vh] p-5 text-slate-200 text-xs space-y-3">
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3 shrink-0">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:activity" class="w-4 h-4 text-cyan-400" />
            <h3 class="text-sm font-bold text-slate-100">Aktivitas & Log User: {{ activeLogPeer.name }}</h3>
            <span
              v-if="isPeerStreaming"
              class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-950/80 text-emerald-300 border border-emerald-500 flex items-center space-x-1"
            >
              <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
              <span>LIVE</span>
            </span>
          </div>
          <div class="flex items-center space-x-2">
            <!-- Peer Live Stream Toggle -->
            <button
              @click="togglePeerLiveStream"
              :class="[
                'px-2.5 py-1 rounded text-[11px] font-semibold transition flex items-center space-x-1.5 cursor-pointer',
                isPeerStreaming
                  ? 'bg-emerald-950/80 text-emerald-300 border border-emerald-500 shadow-[0_0_10px_rgba(16,185,129,0.3)]'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-cyan-300'
              ]"
              :title="isPeerStreaming ? 'Klik untuk stop live stream' : 'Streaming live packet event dari kernel dmesg'"
            >
              <Icon :icon="isPeerStreaming ? 'lucide:radio' : 'lucide:play'" :class="['w-3.5 h-3.5', isPeerStreaming ? 'text-emerald-400 animate-pulse' : '']" />
              <span>{{ isPeerStreaming ? 'Stop Stream' : 'Live Stream' }}</span>
            </button>

            <button
              v-if="!isPeerStreaming"
              @click="fetchPeerLogs(activeLogPeer)"
              :disabled="isLoadingPeerLogs"
              class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] rounded text-[11px] flex items-center space-x-1 disabled:opacity-50 cursor-pointer"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3 h-3', isLoadingPeerLogs ? 'animate-spin text-cyan-400' : '']" />
              <span>Refresh</span>
            </button>
            <button @click="closePeerLogsModal" class="text-slate-400 hover:text-white p-1">✕</button>
          </div>
        </div>

        <!-- Realtime Peer Snapshot Grid -->
        <div class="grid grid-cols-2 sm:grid-cols-4 gap-2 bg-[#0d1017] p-3 rounded-lg border border-[#262c3d] text-[11px] shrink-0">
          <div>
            <span class="text-slate-500 block text-[10px]">IP VPN</span>
            <span class="font-mono text-blue-300 font-semibold">{{ activeLogPeer.allowedIps }}</span>
          </div>
          <div>
            <span class="text-slate-500 block text-[10px]">Endpoint Asal</span>
            <span class="font-mono text-slate-200 truncate block">{{ activeLogPeer.endpoint || 'Belum konek' }}</span>
          </div>
          <div>
            <span class="text-slate-500 block text-[10px]">Handshake Terakhir</span>
            <span class="text-slate-200 truncate block">{{ activeLogPeer.latestHandshake || 'Belum pernah' }}</span>
          </div>
          <div>
            <span class="text-slate-500 block text-[10px]">Data Transfer</span>
            <span class="font-mono text-teal-300 truncate block">↓ {{ activeLogPeer.transferRx || '0 B' }} / ↑ {{ activeLogPeer.transferTx || '0 B' }}</span>
          </div>
        </div>

        <!-- Dynamic Debug Notice -->
        <div class="flex items-center justify-between bg-blue-950/40 border border-blue-800/40 px-3 py-1.5 rounded-lg text-[11px] shrink-0">
          <span class="text-blue-300">Mau log handshake packet mendalam di kernel dmesg?</span>
          <button
            @click="enableDynamicDebug"
            class="text-blue-400 hover:text-blue-300 underline font-medium cursor-pointer"
          >
            Aktifkan Dynamic Debug
          </button>
        </div>

        <!-- Sudo Password Prompt Banner if requested by remote stream -->
        <div v-if="promptingPeerSudo" class="flex items-center space-x-2 bg-amber-950/80 border border-amber-500/60 p-2.5 rounded-lg text-xs shrink-0 animate-pulse">
          <Icon icon="lucide:key" class="w-4 h-4 text-amber-400 shrink-0" />
          <span class="text-amber-200 shrink-0 font-medium">Server meminta password sudo:</span>
          <input
            v-model="peerSudoInput"
            type="password"
            placeholder="Ketik password sudo..."
            class="flex-1 px-2.5 py-1 bg-[#0d1017] border border-[#2d354b] rounded text-slate-100 focus:outline-none focus:border-amber-500 font-mono text-xs"
            @keydown.enter="sendPeerSudoPassword"
          />
          <button
            @click="sendPeerSudoPassword"
            class="px-3 py-1 bg-amber-600 hover:bg-amber-500 text-white rounded font-medium cursor-pointer shrink-0"
          >
            Kirim
          </button>
        </div>

        <!-- Peer Log Terminal Output -->
        <pre ref="peerLogBoxRef" class="flex-1 p-3.5 bg-[#090b10] border border-[#262c3d] rounded-lg text-[11px] font-mono text-cyan-300/90 overflow-y-auto max-h-[50vh] leading-relaxed whitespace-pre select-all">{{ peerLogsOutput || 'Memuat log aktivitas peer...' }}</pre>

        <div class="flex items-center justify-between pt-2 border-t border-[#262c3d] shrink-0">
          <button
            @click="copyText(peerLogsOutput, 'Log aktivitas user berhasil disalin')"
            class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 rounded-lg transition flex items-center space-x-1.5 cursor-pointer"
          >
            <Icon icon="lucide:copy" class="w-3.5 h-3.5 text-blue-400" />
            <span>Salin Log</span>
          </button>
          <button
            @click="closePeerLogsModal"
            class="px-3.5 py-1.5 bg-[#1e2333] hover:bg-[#282f45] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onUnmounted, nextTick } from 'vue';
import { Icon } from '@iconify/vue';
import QRCode from 'qrcode';
import { tauriBridge } from '../services/tauriBridge.js';
import { useDialogStore } from '../stores/dialogStore.js';
import type { SshSessionConfig } from '../types/index.js';
import {
  parseWireguardStatus,
  parseServerSubnets,
  canonicalizeIpHost,
  suggestNextInterfaceName,
  suggestUnusedSubnet,
  getNextAvailableClientAddress,
  generateClientConfigFile,
  parseAddPeerOutput,
  buildWireguardStatusCheckCommand,
  buildInstallWireguardScript,
  buildAddPeerCommand,
  buildResolvePeerConfigCommand,
  buildDeletePeerCommand,
  buildServiceControlCommand,
  buildUninstallWireguardScript,
  buildWireguardLogsCommand,
  buildPeerLogsCommand,
  buildEnableDynamicDebugCommand,
  buildWireguardLiveStreamCommand,
  buildPeerLiveStreamCommand,
  type WireguardServerStatus,
  type WireguardPeer,
} from '../utils/wireguardManager.js';
import { isValidPeerName, isValidPortNumber, isValidWgCidr, isValidWgInterfaceName } from '../utils/shellSafe';

const props = defineProps<{
  isOpen: boolean;
  sessionId: string;
  hostTitle?: string;
  initialUseSudo?: boolean;
  sessionConfig?: SshSessionConfig;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
}>();

const dialogStore = useDialogStore();

// Sudo state
const useSudo = ref(props.initialUseSudo ?? (props.sessionConfig?.username !== 'root'));
const sudoPassword = ref(props.sessionConfig?.password || '');

// Status & UI State
const isLoading = ref(false);
const isActionLoading = ref(false);
const isInstalling = ref(false);
const installLogs = ref('');
const searchFilter = ref('');
const alertMessage = ref<{ type: 'success' | 'error'; text: string } | null>(null);

const activeInterface = ref('wg0');
const availableInterfaces = ref<string[]>([]);
const isCreatingInterface = ref(false);

const serverStatus = ref<WireguardServerStatus>({
  isInstalled: false,
  isActive: false,
  interfaceName: 'wg0',
  serverAddress: '10.99.0.1/24',
  listenPort: 51820,
  peers: [],
});

// Installation Form
const installForm = ref({
  interfaceName: 'wg0',
  serverAddress: '10.99.0.1/24',
  listenPort: 51820,
  publicIpOrDomain: props.sessionConfig?.host || '',
  dns: '1.1.1.1, 8.8.8.8',
});

// Add User Modal State
const isAddUserModalOpen = ref(false);
const isSubmittingUser = ref(false);
const addUserError = ref('');
const newUserForm = ref({
  name: '',
  clientIp: '10.99.0.2/32',
  allowedIpsRouting: 'split' as 'split' | 'full',
  dns: '1.1.1.1, 8.8.8.8',
  usePresharedKey: true,
});

// Config Viewer State
const isConfigModalOpen = ref(false);
const activeConfigView = ref<'text' | 'qr'>('text');
const activeConfigTitle = ref('');
const activeConfigContent = ref('');
const activeConfigFilename = ref('');
const activeConfigQrDataUrl = ref('');
const qrGenerationError = ref('');

const isConfigMissingPrivateKey = computed(() =>
  activeConfigContent.value.includes('<MASUKKAN_PRIVATE_KEY_CLIENT_ANDA>')
);

// Logs Viewer State
const isLogsModalOpen = ref(false);
const isLoadingLogs = ref(false);
const logsOutput = ref('');
const logsLines = ref(100);
const serviceLogBoxRef = ref<HTMLPreElement | null>(null);
const isServiceStreaming = ref(false);
const promptingServiceSudo = ref(false);
const serviceSudoInput = ref('');
let serviceStreamId: string | null = null;
let unlistenServiceChunk: (() => void) | null = null;
let unlistenServiceEnded: (() => void) | null = null;

// Peer Logs Viewer State
const isPeerLogsModalOpen = ref(false);
const isLoadingPeerLogs = ref(false);
const activeLogPeer = ref<WireguardPeer | null>(null);
const peerLogsOutput = ref('');
const peerLogBoxRef = ref<HTMLPreElement | null>(null);
const isPeerStreaming = ref(false);
const promptingPeerSudo = ref(false);
const peerSudoInput = ref('');
let peerStreamId: string | null = null;
let unlistenPeerChunk: (() => void) | null = null;
let unlistenPeerEnded: (() => void) | null = null;

const needsSetup = computed(
  () => !serverStatus.value.configAccessDenied && (!serverStatus.value.isInstalled || serverStatus.value.hasConfig === false)
);

const nextSuggestedInterface = computed(() => suggestNextInterfaceName(availableInterfaces.value));

// Computed server subnet info (IPv4 + optional IPv6 dual-stack)
const serverSubnets = computed(() => parseServerSubnets(serverStatus.value.serverAddress));
const exampleClientAddress = computed(() => {
  const { ipv4, ipv6 } = serverSubnets.value;
  return ipv6 ? `${ipv4.exampleClientIp}, ${ipv6.exampleClientIp}` : ipv4.exampleClientIp;
});

// Computed endpoint
const currentEndpoint = computed(() => {
  const host = installForm.value.publicIpOrDomain || props.sessionConfig?.host || 'SERVER_IP';
  return `${host}:${serverStatus.value.listenPort || 51820}`;
});

// Filtered peers list
const filteredPeers = computed(() => {
  const list = serverStatus.value.peers;
  if (!searchFilter.value.trim()) return list;
  const q = searchFilter.value.toLowerCase();
  return list.filter(p =>
    p.name.toLowerCase().includes(q) ||
    p.allowedIps.toLowerCase().includes(q) ||
    p.publicKey.toLowerCase().includes(q)
  );
});

function selectInterface(iface: string) {
  if (!isValidWgInterfaceName(iface)) return;
  stopServiceLiveStream();
  stopPeerLiveStream();
  isCreatingInterface.value = false;
  activeInterface.value = iface;
  searchFilter.value = '';
  installLogs.value = '';
  refreshStatus();
}

function openCreateInterfaceForm() {
  const suggestedIface = suggestNextInterfaceName(availableInterfaces.value);
  const suggestedSubnet = suggestUnusedSubnet(serverStatus.value.serverAddress);
  const currentPort = Number(serverStatus.value.listenPort) || 51820;
  const suggestedPort = currentPort >= 65535 ? 51820 : (currentPort === 51820 ? 51821 : currentPort + 1);
  installForm.value.interfaceName = suggestedIface;
  installForm.value.serverAddress = suggestedSubnet;
  installForm.value.listenPort = suggestedPort;
  installLogs.value = '';
  alertMessage.value = null;
  isCreatingInterface.value = true;
}

function cancelCreateInterface() {
  isCreatingInterface.value = false;
  installForm.value.interfaceName = activeInterface.value;
  installLogs.value = '';
}

// Fetch & refresh WireGuard status from server
async function refreshStatus(allowAutoSelect = true) {
  if (!props.isOpen || !props.sessionId) return;
  isLoading.value = true;
  alertMessage.value = null;

  try {
    const cmd = buildWireguardStatusCheckCommand(useSudo.value, sudoPassword.value, activeInterface.value);
    const out = await tauriBridge.sshExecCommand(props.sessionId, cmd);
    const parsed = parseWireguardStatus(out);
    serverStatus.value = parsed;

    if (parsed.availableInterfaces) {
      availableInterfaces.value = parsed.availableInterfaces;
      // If active interface doesn't exist yet on this server, auto-select the first discovered one once
      if (
        allowAutoSelect &&
        parsed.hasConfig === false &&
        parsed.availableInterfaces.length > 0 &&
        !parsed.availableInterfaces.includes(activeInterface.value)
      ) {
        activeInterface.value = parsed.availableInterfaces[0]!;
        await refreshStatus(false);
        return;
      }
    }

    if (!isCreatingInterface.value) {
      installForm.value.interfaceName = activeInterface.value;
      if (parsed.listenPort) {
        installForm.value.listenPort = parsed.listenPort;
      }
      if (parsed.serverAddress) {
        installForm.value.serverAddress = parsed.serverAddress;
      }
    }
  } catch (err: any) {
    alertMessage.value = {
      type: 'error',
      text: `Gagal membaca status: ${err?.message || err}`,
    };
  } finally {
    isLoading.value = false;
  }
}

// Install WireGuard on server
async function installWireguard() {
  alertMessage.value = null;
  const targetIface = (isCreatingInterface.value || !serverStatus.value.isInstalled)
    ? (installForm.value.interfaceName.trim() || 'wg0')
    : activeInterface.value;

  if (!isValidWgInterfaceName(targetIface)) {
    alertMessage.value = {
      type: 'error',
      text: `Nama interface tidak valid: "${targetIface}". Gunakan maks. 15 karakter (huruf, angka, - atau _).`,
    };
    return;
  }
  if (isCreatingInterface.value && availableInterfaces.value.includes(targetIface)) {
    alertMessage.value = {
      type: 'error',
      text: `Interface "${targetIface}" sudah ada di server. Pilih nama lain (mis. ${nextSuggestedInterface.value}) agar tidak menimpa konfigurasi lama.`,
    };
    return;
  }

  const trimmedAddr = installForm.value.serverAddress.trim();
  if (!isValidWgCidr(trimmedAddr)) {
    alertMessage.value = {
      type: 'error',
      text: `Format Subnet Server tidak valid: "${trimmedAddr}". Contoh: 10.99.0.1/24 atau 10.99.0.1/24, fd42::1/64`,
    };
    return;
  }
  if (!isValidPortNumber(installForm.value.listenPort)) {
    alertMessage.value = {
      type: 'error',
      text: `Port UDP tidak valid: "${installForm.value.listenPort}". Masukkan angka antara 1–65535.`,
    };
    return;
  }

  isInstalling.value = true;
  installLogs.value = `Memulai proses setup WireGuard (${targetIface})...\n`;

  try {
    const script = buildInstallWireguardScript({
      interfaceName: targetIface,
      serverAddress: trimmedAddr,
      listenPort: installForm.value.listenPort,
      publicIpOrDomain: installForm.value.publicIpOrDomain.trim() || props.sessionConfig?.host || '127.0.0.1',
      dns: installForm.value.dns.trim(),
    }, useSudo.value, sudoPassword.value);

    const out = await tauriBridge.sshExecCommand(props.sessionId, script);
    installLogs.value += out;

    if (out.includes('WG_INSTALL_SUCCESS')) {
      activeInterface.value = targetIface;
      isCreatingInterface.value = false;
      alertMessage.value = {
        type: 'success',
        text: `WireGuard (${targetIface}) berhasil dipasang dan diaktifkan!`,
      };
      await refreshStatus(false);
    } else {
      alertMessage.value = {
        type: 'error',
        text: 'Instalasi selesai dengan peringatan, silakan periksa log di bawah.',
      };
      await refreshStatus(false);
    }
  } catch (err: any) {
    installLogs.value += `\nError: ${err?.message || err}`;
    alertMessage.value = {
      type: 'error',
      text: `Gagal menginstal: ${err?.message || err}`,
    };
  } finally {
    isInstalling.value = false;
  }
}

// Service Controls (Start, Stop, Restart)
async function toggleService(action: 'start' | 'stop' | 'restart') {
  isActionLoading.value = true;
  try {
    const cmd = buildServiceControlCommand(action, useSudo.value, sudoPassword.value, activeInterface.value);
    await tauriBridge.sshExecCommand(props.sessionId, cmd);
    dialogStore.showToast(`Service WireGuard (${activeInterface.value}) berhasil di-${action}`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal ${action} service: ${err?.message || err}`, 'error');
  } finally {
    isActionLoading.value = false;
  }
}

// Open Add User Modal with auto-calculated next IP (IPv4 or dual-stack IPv4+IPv6)
function openAddUserModal() {
  addUserError.value = '';
  const nextAddress = getNextAvailableClientAddress(serverStatus.value.peers, serverStatus.value.serverAddress);
  newUserForm.value = {
    name: '',
    clientIp: nextAddress,
    allowedIpsRouting: 'split',
    dns: installForm.value.dns || '1.1.1.1, 8.8.8.8',
    usePresharedKey: true,
  };
  isAddUserModalOpen.value = true;
}

// Submit Add User
async function submitAddUser() {
  addUserError.value = '';
  const trimmedName = newUserForm.value.name.trim();
  if (!trimmedName) {
    addUserError.value = 'Nama user / perangkat wajib diisi.';
    return;
  }

  const ipParts = newUserForm.value.clientIp
    .split(',')
    .map(part => part.trim())
    .filter(Boolean)
    .map(part => (part.includes('/') ? part : (part.includes(':') ? `${part}/128` : `${part}/32`)));
  const normalizedIp = ipParts.join(', ');

  if (!normalizedIp || !isValidWgCidr(normalizedIp)) {
    addUserError.value = `Format IP client tidak valid: "${newUserForm.value.clientIp}". Gunakan format CIDR seperti ${exampleClientAddress.value}.`;
    return;
  }

  const gatewayHosts = new Set<string>([
    canonicalizeIpHost(serverSubnets.value.ipv4.gatewayIp),
    ...(serverSubnets.value.ipv6 ? [canonicalizeIpHost(serverSubnets.value.ipv6.gatewayIp)] : []),
  ]);

  for (const part of ipParts) {
    const candidateHost = canonicalizeIpHost(part);
    if (gatewayHosts.has(candidateHost)) {
      addUserError.value = `IP ${candidateHost} adalah alamat gateway server. Pilih IP host lain di subnet ${serverSubnets.value.splitAllowedIps}.`;
      return;
    }
    const conflictingPeer = serverStatus.value.peers.find(p =>
      p.allowedIps
        .split(',')
        .map(ip => canonicalizeIpHost(ip))
        .includes(candidateHost)
    );
    if (conflictingPeer) {
      addUserError.value = `IP ${candidateHost} sudah dipakai oleh user "${conflictingPeer.name}". Pilih IP lain yang tersedia.`;
      return;
    }
  }

  isSubmittingUser.value = true;
  try {
    const cmd = buildAddPeerCommand({
      interfaceName: activeInterface.value,
      name: trimmedName,
      clientIp: normalizedIp,
      dns: newUserForm.value.dns,
      allowedIpsRouting: newUserForm.value.allowedIpsRouting,
      usePresharedKey: newUserForm.value.usePresharedKey,
    }, useSudo.value, sudoPassword.value);

    const out = await tauriBridge.sshExecCommand(props.sessionId, cmd);
    const parsed = parseAddPeerOutput(out);

    if (parsed) {
      isAddUserModalOpen.value = false;
      await refreshStatus();

      // Show generated config viewer
      const serverPubKey = serverStatus.value.serverPublicKey || 'SERVER_PUB_KEY';
      const endpoint = currentEndpoint.value;
      const allowedIps = newUserForm.value.allowedIpsRouting === 'full'
        ? serverSubnets.value.fullAllowedIps
        : serverSubnets.value.splitAllowedIps;

      const configContent = generateClientConfigFile({
        name: parsed.name,
        clientPrivateKey: parsed.clientPrivateKey,
        clientAddress: parsed.clientIp,
        dns: newUserForm.value.dns,
        serverPublicKey: serverPubKey,
        presharedKey: parsed.presharedKey,
        serverEndpoint: endpoint,
        allowedIps,
      });

      await openConfigModal(parsed.name, configContent);

      dialogStore.showToast(`User "${parsed.name}" berhasil didaftarkan!`, 'success');
    } else {
      throw new Error(`Output server tidak sesuai: ${out}`);
    }
  } catch (err: any) {
    const msg = `Gagal menambahkan user: ${err?.message || err}`;
    addUserError.value = msg;
    dialogStore.showToast(msg, 'error');
  } finally {
    isSubmittingUser.value = false;
  }
}

// Resolve complete client config from server if available (e.g. angristan / pivpn / custom), or generate fallback
async function resolvePeerConfigFile(peer: WireguardPeer): Promise<string> {
  const name = peer.name;
  if (name && !name.startsWith('User-') && isValidPeerName(name)) {
    try {
      const checkCmd = buildResolvePeerConfigCommand(name, useSudo.value, sudoPassword.value);
      const out = await tauriBridge.sshExecCommand(props.sessionId, checkCmd);
      if (out && out.includes('[Interface]') && (out.includes('PrivateKey') || out.includes('Address'))) {
        return out.trim() + '\n';
      }
    } catch {}
  }

  // Fallback to template generator using actual server subnet and PSK if present in wg0.conf
  const serverPubKey = serverStatus.value.serverPublicKey || 'SERVER_PUB_KEY';
  const endpoint = currentEndpoint.value;
  return generateClientConfigFile({
    name: peer.name,
    clientPrivateKey: peer.clientPrivateKey || '<MASUKKAN_PRIVATE_KEY_CLIENT_ANDA>',
    clientAddress: peer.allowedIps,
    dns: installForm.value.dns || '1.1.1.1, 8.8.8.8',
    serverPublicKey: serverPubKey,
    presharedKey: peer.presharedKey,
    serverEndpoint: endpoint,
    allowedIps: serverSubnets.value.splitAllowedIps,
  });
}

function sanitizeConfigFilename(name: string): string {
  const safe = name.replace(/[^a-zA-Z0-9_.\-]/g, '_').replace(/^\.+/, '');
  return `${safe || 'wireguard-client'}.conf`;
}

async function generateQrForConfig(content: string) {
  activeConfigQrDataUrl.value = '';
  qrGenerationError.value = '';
  if (!content || content.includes('<MASUKKAN_PRIVATE_KEY_CLIENT_ANDA>')) return;
  try {
    activeConfigQrDataUrl.value = await QRCode.toDataURL(content, {
      width: 280,
      margin: 2,
      errorCorrectionLevel: 'M',
      color: {
        dark: '#0f172a',
        light: '#ffffff',
      },
    });
  } catch (err: any) {
    qrGenerationError.value = `Gagal membuat QR Code: ${err?.message || err}`;
  }
}

async function openConfigModal(title: string, content: string) {
  activeConfigTitle.value = title;
  activeConfigFilename.value = sanitizeConfigFilename(title);
  activeConfigContent.value = content;
  activeConfigView.value = 'text';
  isConfigModalOpen.value = true;
  await generateQrForConfig(content);
}

function closeConfigModal() {
  isConfigModalOpen.value = false;
  activeConfigQrDataUrl.value = '';
  qrGenerationError.value = '';
}

function downloadActiveQr() {
  if (!activeConfigQrDataUrl.value) return;
  const link = document.createElement('a');
  link.href = activeConfigQrDataUrl.value;
  link.download = `${(activeConfigFilename.value || 'wireguard.conf').replace(/\.conf$/i, '')}-qr.png`;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  dialogStore.showToast('QR Code berhasil disimpan sebagai PNG', 'success');
}

// View Peer Config
async function viewPeerConfig(peer: WireguardPeer) {
  const configContent = await resolvePeerConfigFile(peer);
  await openConfigModal(peer.name, configContent);
}

// Download Peer Config Directly
async function downloadPeerConfig(peer: WireguardPeer) {
  const configContent = await resolvePeerConfigFile(peer);
  const filename = sanitizeConfigFilename(peer.name);

  downloadFile(filename, configContent);
  dialogStore.showToast(`File ${filename} berhasil didownload`, 'success');
}

// Download Active Config from Modal
function downloadActiveConfig() {
  downloadFile(activeConfigFilename.value || 'wireguard.conf', activeConfigContent.value);
  dialogStore.showToast(`File ${activeConfigFilename.value} berhasil didownload`, 'success');
}

// Delete Peer with confirmation
async function confirmDeletePeer(peer: WireguardPeer) {
  const confirmed = await dialogStore.confirm({
    title: 'Hapus User WireGuard?',
    description: `Apakah Anda yakin ingin menghapus user "${peer.name}" (${peer.allowedIps})? Kunci publik user ini akan dicabut dari server.`,
    confirmText: 'Ya, Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });

  if (!confirmed) return;

  isActionLoading.value = true;
  try {
    const cmd = buildDeletePeerCommand(peer.publicKey, peer.name, useSudo.value, sudoPassword.value, activeInterface.value);
    await tauriBridge.sshExecCommand(props.sessionId, cmd);
    dialogStore.showToast(`User "${peer.name}" berhasil dihapus`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus user: ${err?.message || err}`, 'error');
  } finally {
    isActionLoading.value = false;
  }
}

// Uninstall WireGuard with confirmation
async function uninstallWireguard() {
  const confirmed = await dialogStore.confirm({
    title: `Hapus Interface ${activeInterface.value}?`,
    description: `Ini akan menghentikan interface ${activeInterface.value} dan menghapus konfigurasi /etc/wireguard/${activeInterface.value}.conf. Seluruh peer di interface ini akan terputus.`,
    confirmText: `Ya, Hapus ${activeInterface.value}`,
    cancelText: 'Batal',
    isDestructive: true,
  });

  if (!confirmed) return;

  isActionLoading.value = true;
  try {
    const cmd = buildUninstallWireguardScript(useSudo.value, sudoPassword.value, activeInterface.value);
    await tauriBridge.sshExecCommand(props.sessionId, cmd);
    dialogStore.showToast(`Interface ${activeInterface.value} berhasil dihapus`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus: ${err?.message || err}`, 'error');
  } finally {
    isActionLoading.value = false;
  }
}

// General WireGuard Service Logs
async function openLogsModal() {
  isLogsModalOpen.value = true;
  await fetchLogs();
}

async function fetchLogs() {
  isLoadingLogs.value = true;
  try {
    const cmd = buildWireguardLogsCommand(logsLines.value, useSudo.value, sudoPassword.value, activeInterface.value);
    const out = await tauriBridge.sshExecCommand(props.sessionId, cmd);
    logsOutput.value = out || '(Log kosong)';
  } catch (err: any) {
    logsOutput.value = `Gagal membaca log: ${err?.message || err}`;
  } finally {
    isLoadingLogs.value = false;
  }
}

async function toggleServiceLiveStream() {
  if (isServiceStreaming.value) {
    stopServiceLiveStream();
    return;
  }

  promptingServiceSudo.value = false;
  serviceSudoInput.value = '';
  logsOutput.value = `=== MEMULAI LIVE STREAM SERVICE (journalctl -fu wg-quick@${activeInterface.value}) ===\n`;
  try {
    const cmd = buildWireguardLiveStreamCommand(useSudo.value, sudoPassword.value, activeInterface.value);
    const streamId = await tauriBridge.sshStartLogStream(props.sessionId, cmd, 'wireguard:service');
    serviceStreamId = streamId;
    isServiceStreaming.value = true;

    unlistenServiceChunk = await tauriBridge.onLogStreamChunk(streamId, (chunk: string) => {
      logsOutput.value += chunk;

      if (chunk.includes('[sudo] password for') || (chunk.toLowerCase().includes('password:') && chunk.toLowerCase().includes('sudo'))) {
        if (sudoPassword.value && sudoPassword.value.trim()) {
          tauriBridge.sshWriteLogStream(streamId, `${sudoPassword.value.trim()}\n`).catch(() => {});
        } else {
          promptingServiceSudo.value = true;
        }
      } else if (promptingServiceSudo.value && !chunk.toLowerCase().includes('try again') && !chunk.toLowerCase().includes('incorrect')) {
        promptingServiceSudo.value = false;
      }

      nextTick(() => {
        if (serviceLogBoxRef.value) {
          serviceLogBoxRef.value.scrollTop = serviceLogBoxRef.value.scrollHeight;
        }
      });
    });

    unlistenServiceEnded = await tauriBridge.onLogStreamEnded(streamId, () => {
      stopServiceLiveStream();
    });
  } catch (err: any) {
    dialogStore.showToast(`Gagal memulai live stream: ${err?.message || err}`, 'error');
    stopServiceLiveStream();
  }
}

async function sendServiceSudoPassword() {
  if (!serviceStreamId || !serviceSudoInput.value) return;
  sudoPassword.value = serviceSudoInput.value;
  await tauriBridge.sshWriteLogStream(serviceStreamId, `${serviceSudoInput.value}\n`);
  serviceSudoInput.value = '';
  promptingServiceSudo.value = false;
}

function stopServiceLiveStream() {
  if (serviceStreamId) {
    tauriBridge.sshStopLogStream(serviceStreamId).catch(() => {});
    serviceStreamId = null;
  }
  if (unlistenServiceChunk) {
    unlistenServiceChunk();
    unlistenServiceChunk = null;
  }
  if (unlistenServiceEnded) {
    unlistenServiceEnded();
    unlistenServiceEnded = null;
  }
  isServiceStreaming.value = false;
  promptingServiceSudo.value = false;
}

function closeLogsModal() {
  stopServiceLiveStream();
  isLogsModalOpen.value = false;
}

async function openServiceLogTerminal() {
  const sudo = useSudo.value ? 'sudo ' : '';
  const cmd = `${sudo}journalctl -fu wg-quick@${activeInterface.value}`;
  await tauriBridge.sshWrite(props.sessionId, `${cmd}\n`);
  closeLogsModal();
  emit('close');
}

// Peer-Specific Activity & Kernel Logs
async function openPeerLogsModal(peer: WireguardPeer) {
  activeLogPeer.value = peer;
  isPeerLogsModalOpen.value = true;
  await fetchPeerLogs(peer);
}

async function fetchPeerLogs(peer: WireguardPeer) {
  isLoadingPeerLogs.value = true;
  try {
    const cmd = buildPeerLogsCommand(
      peer.publicKey,
      useSudo.value,
      sudoPassword.value,
      serverStatus.value.listenPort || 51820,
      activeInterface.value
    );
    const out = await tauriBridge.sshExecCommand(props.sessionId, cmd);
    peerLogsOutput.value = out || '(Log aktivitas kosong)';
  } catch (err: any) {
    peerLogsOutput.value = `Gagal membaca log: ${err?.message || err}`;
  } finally {
    isLoadingPeerLogs.value = false;
  }
}

async function togglePeerLiveStream() {
  if (!activeLogPeer.value) return;

  if (isPeerStreaming.value) {
    stopPeerLiveStream();
    return;
  }

  promptingPeerSudo.value = false;
  peerSudoInput.value = '';
  peerLogsOutput.value = `=== MEMULAI LIVE STREAM KERNEL PEER: ${activeLogPeer.value.name} ===\n`;
  try {
    const cmd = buildPeerLiveStreamCommand(activeLogPeer.value.publicKey, useSudo.value, sudoPassword.value, activeInterface.value);
    const streamId = await tauriBridge.sshStartLogStream(props.sessionId, cmd, `wireguard:peer:${activeLogPeer.value.name}`);
    peerStreamId = streamId;
    isPeerStreaming.value = true;

    unlistenPeerChunk = await tauriBridge.onLogStreamChunk(streamId, (chunk: string) => {
      peerLogsOutput.value += chunk;

      if (chunk.includes('[sudo] password for') || (chunk.toLowerCase().includes('password:') && chunk.toLowerCase().includes('sudo'))) {
        if (sudoPassword.value && sudoPassword.value.trim()) {
          tauriBridge.sshWriteLogStream(streamId, `${sudoPassword.value.trim()}\n`).catch(() => {});
        } else {
          promptingPeerSudo.value = true;
        }
      } else if (promptingPeerSudo.value && !chunk.toLowerCase().includes('try again') && !chunk.toLowerCase().includes('incorrect')) {
        promptingPeerSudo.value = false;
      }

      nextTick(() => {
        if (peerLogBoxRef.value) {
          peerLogBoxRef.value.scrollTop = peerLogBoxRef.value.scrollHeight;
        }
      });
    });

    unlistenPeerEnded = await tauriBridge.onLogStreamEnded(streamId, () => {
      stopPeerLiveStream();
    });
  } catch (err: any) {
    dialogStore.showToast(`Gagal memulai live stream peer: ${err?.message || err}`, 'error');
    stopPeerLiveStream();
  }
}

async function sendPeerSudoPassword() {
  if (!peerStreamId || !peerSudoInput.value) return;
  sudoPassword.value = peerSudoInput.value;
  await tauriBridge.sshWriteLogStream(peerStreamId, `${peerSudoInput.value}\n`);
  peerSudoInput.value = '';
  promptingPeerSudo.value = false;
}

function stopPeerLiveStream() {
  if (peerStreamId) {
    tauriBridge.sshStopLogStream(peerStreamId).catch(() => {});
    peerStreamId = null;
  }
  if (unlistenPeerChunk) {
    unlistenPeerChunk();
    unlistenPeerChunk = null;
  }
  if (unlistenPeerEnded) {
    unlistenPeerEnded();
    unlistenPeerEnded = null;
  }
  isPeerStreaming.value = false;
  promptingPeerSudo.value = false;
}

function closePeerLogsModal() {
  stopPeerLiveStream();
  isPeerLogsModalOpen.value = false;
}

// Enable Dynamic Debug for In-Depth Kernel WireGuard Logs
async function enableDynamicDebug() {
  try {
    const cmd = buildEnableDynamicDebugCommand(useSudo.value, sudoPassword.value);
    await tauriBridge.sshExecCommand(props.sessionId, cmd);
    dialogStore.showToast('Dynamic debug WireGuard kernel berhasil diaktifkan', 'success');
    if (activeLogPeer.value) {
      await fetchPeerLogs(activeLogPeer.value);
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal mengaktifkan dynamic debug: ${err?.message || err}`, 'error');
  }
}

// Helper: Download text file
function downloadFile(filename: string, content: string) {
  const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
  URL.revokeObjectURL(url);
}

// Helper: Copy text to clipboard
async function copyText(text: string, successMsg = 'Berhasil disalin') {
  try {
    await navigator.clipboard.writeText(text);
    dialogStore.showToast(successMsg, 'success');
  } catch {
    dialogStore.showToast('Gagal menyalin ke clipboard', 'error');
  }
}

// Escape key handler (closes topmost sub-modal first, then main modal)
function handleKeydown(e: KeyboardEvent) {
  if (!props.isOpen || e.key !== 'Escape') return;
  if (isConfigModalOpen.value) {
    closeConfigModal();
  } else if (isPeerLogsModalOpen.value) {
    closePeerLogsModal();
  } else if (isLogsModalOpen.value) {
    closeLogsModal();
  } else if (isAddUserModalOpen.value) {
    isAddUserModalOpen.value = false;
  } else {
    emit('close');
  }
}

// Watchers & Lifecycle
watch(
  [() => props.isOpen, () => props.sessionId],
  ([val, newSessionId], [, oldSessionId]) => {
    if (val) {
      window.addEventListener('keydown', handleKeydown);
      if (newSessionId !== oldSessionId) {
        stopServiceLiveStream();
        stopPeerLiveStream();
        activeInterface.value = 'wg0';
        availableInterfaces.value = [];
        isCreatingInterface.value = false;
        useSudo.value = props.initialUseSudo ?? (props.sessionConfig?.username !== 'root');
        sudoPassword.value = props.sessionConfig?.password || '';
        installForm.value.interfaceName = 'wg0';
        installForm.value.publicIpOrDomain = props.sessionConfig?.host || '';
        installLogs.value = '';
        searchFilter.value = '';
        addUserError.value = '';
      } else if (props.sessionConfig?.host && !installForm.value.publicIpOrDomain) {
        installForm.value.publicIpOrDomain = props.sessionConfig.host;
      }
      refreshStatus();
    } else {
      window.removeEventListener('keydown', handleKeydown);
      stopServiceLiveStream();
      stopPeerLiveStream();
    }
  },
  { immediate: true }
);

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  stopServiceLiveStream();
  stopPeerLiveStream();
});
</script>
