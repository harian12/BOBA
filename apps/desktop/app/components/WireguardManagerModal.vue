<template>
  <div
    v-if="isOpen"
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-2 sm:p-4 animate-fade-in"
    @click.self="$emit('close')"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-label="WireGuard VPN Manager"
      class="bg-[#12151e] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-5xl flex flex-col max-h-[92vh] overflow-hidden text-slate-200"
    >
      <!-- Modal Header -->
      <header class="bg-[#141824] border-b border-[#262c3d] shrink-0">
        <!-- Row 1: Title, status pills, and utility actions -->
        <div class="flex items-center justify-between gap-3 px-4 sm:px-5 py-3">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-blue-950/60 border border-blue-600/40 text-blue-400 flex items-center justify-center shrink-0">
              <Icon icon="lucide:shield-check" class="w-5 h-5" />
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2 flex-wrap">
                <h2 class="text-sm font-bold text-slate-100 whitespace-nowrap leading-tight">WireGuard VPN Manager</h2>
                <!-- Status Badge -->
                <span
                  v-if="!serverStatus.isInstalled"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-rose-950/70 text-rose-300 border border-rose-700/50"
                >
                  Belum Terpasang
                </span>
                <span
                  v-else-if="serverStatus.configAccessDenied"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-amber-950/70 text-amber-300 border border-amber-700/50"
                >
                  Butuh Sudo
                </span>
                <span
                  v-else-if="serverStatus.hasConfig === false"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-amber-950/70 text-amber-300 border border-amber-700/50"
                >
                  Belum Dikonfigurasi
                </span>
                <span
                  v-else-if="serverStatus.isActive"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-emerald-950/70 text-emerald-300 border border-emerald-700/50 inline-flex items-center gap-1.5"
                >
                  <span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
                  <span>Aktif ({{ serverStatus.interfaceName }})</span>
                </span>
                <span
                  v-else
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-amber-950/70 text-amber-300 border border-amber-700/50"
                >
                  Berhenti ({{ activeInterface }})
                </span>
                <span
                  v-if="serverStatus.isInstalled && !needsSetup && !serverStatus.configAccessDenied && serverStatus.mode === 'client'"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-violet-950/70 text-violet-300 border border-violet-700/50"
                  title="Interface ini terdeteksi sebagai WireGuard client (terhubung ke server VPN lain)"
                >
                  Client
                </span>
                <span
                  v-else-if="serverStatus.isInstalled && !needsSetup && !serverStatus.configAccessDenied && serverStatus.mode === 'server'"
                  class="px-2 py-0.5 rounded-full text-[10px] font-semibold whitespace-nowrap shrink-0 bg-blue-950/70 text-blue-300 border border-blue-700/50"
                  title="Interface ini aktif sebagai WireGuard server"
                >
                  Server
                </span>
              </div>
              <p class="text-[11px] text-slate-400 font-mono truncate mt-0.5">
                {{ hostTitle }}
              </p>
            </div>
          </div>

          <div class="flex items-center gap-2 shrink-0">
            <!-- Guide Toggle Button -->
            <button
              @click="isGuideOpen = !isGuideOpen"
              :class="[
                'h-8 px-2.5 border rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer',
                isGuideOpen
                  ? 'bg-blue-600/20 border-blue-500/60 text-blue-300'
                  : 'bg-[#1e2333] hover:bg-[#282f45] border-[#2e374d] text-slate-300'
              ]"
              title="Panduan penggunaan WireGuard untuk pemula"
            >
              <Icon icon="lucide:book-open" class="w-3.5 h-3.5" />
              <span class="hidden sm:inline">Panduan</span>
            </button>

            <!-- Refresh Button -->
            <button
              @click="refreshStatus()"
              :disabled="isLoading"
              class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 whitespace-nowrap disabled:opacity-50 cursor-pointer"
              title="Segarkan data"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3.5 h-3.5', isLoading ? 'animate-spin text-blue-400' : '']" />
              <span class="hidden sm:inline">Refresh</span>
            </button>

            <!-- Close Button -->
            <button
              @click="$emit('close')"
              class="w-8 h-8 flex items-center justify-center text-slate-400 hover:text-white hover:bg-slate-800 rounded-lg transition cursor-pointer"
              title="Tutup (Esc)"
            >
              <Icon icon="lucide:x" class="w-4 h-4" />
            </button>
          </div>
        </div>

        <!-- Row 2: Compact Control Strip (sudo & auto-refresh) -->
        <div class="flex flex-wrap items-center justify-between gap-2 bg-[#10131d] border-t border-[#1e2433] px-4 sm:px-5 py-2 text-xs">
          <!-- Sudo Controls -->
          <div class="flex items-center gap-2 bg-[#0b0e15] border border-[#262c3d] rounded-lg px-2.5 h-7 focus-within:border-blue-500/50 transition">
            <label class="flex items-center gap-1.5 text-slate-300 cursor-pointer whitespace-nowrap text-[11px] font-medium">
              <input type="checkbox" v-model="useSudo" class="rounded bg-slate-800 border-slate-700 text-blue-500" />
              <span>sudo</span>
            </label>
            <template v-if="useSudo">
              <span class="w-px h-3.5 bg-[#262c3d]"></span>
              <input
                v-model="sudoPassword"
                type="password"
                placeholder="Password sudo (opsional)"
                class="w-36 sm:w-44 bg-transparent text-slate-200 border-none focus:outline-none text-[11px] placeholder:text-slate-500"
              />
            </template>
          </div>

          <!-- Auto-Refresh Selector -->
          <div
            v-if="serverStatus.isInstalled && !needsSetup && !serverStatus.configAccessDenied"
            class="flex items-center gap-1.5 bg-[#0b0e15] border border-[#262c3d] rounded-lg px-2.5 h-7 text-[11px]"
            title="Auto-refresh status & trafik peer"
          >
            <span
              :class="['w-1.5 h-1.5 rounded-full shrink-0', autoRefreshSec > 0 ? 'bg-emerald-400 animate-pulse' : 'bg-slate-600']"
            ></span>
            <select
              v-model.number="autoRefreshSec"
              class="bg-transparent text-slate-300 focus:outline-none cursor-pointer"
            >
              <option :value="0" class="bg-[#141824]">Auto-Refresh: Off</option>
              <option :value="5" class="bg-[#141824]">Auto-Refresh: 5 detik</option>
              <option :value="10" class="bg-[#141824]">Auto-Refresh: 10 detik</option>
            </select>
          </div>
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

        <!-- Collapsible Beginner Usage Guide -->
        <div
          v-if="isGuideOpen"
          class="bg-[#141824] border border-blue-500/30 rounded-xl p-4 text-xs space-y-3"
        >
          <div class="flex items-start justify-between gap-2 border-b border-[#262c3d] pb-2.5">
            <div class="flex items-center space-x-2">
              <div class="p-1.5 rounded-lg bg-blue-950/60 border border-blue-600/40 text-blue-400">
                <Icon icon="lucide:help-circle" class="w-4 h-4" />
              </div>
              <div>
                <h3 class="text-xs font-bold text-slate-100">Panduan Singkat Penggunaan WireGuard</h3>
                <p class="text-[11px] text-slate-400">Penjelasan sederhana agar mudah dipahami tanpa perlu menghafal perintah Linux.</p>
              </div>
            </div>
            <button
              @click="isGuideOpen = false"
              class="text-slate-400 hover:text-white px-1.5 py-0.5 rounded hover:bg-slate-800 transition cursor-pointer"
              title="Tutup panduan"
            >
              ✕
            </button>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-[11px] text-slate-300 leading-relaxed">
            <div class="bg-[#0d1017] border border-[#262c3d] rounded-lg p-3 space-y-1.5">
              <p class="font-semibold text-blue-300">1. Langkah Awal (Menambah Perangkat)</p>
              <ol class="list-decimal list-inside space-y-1 text-slate-400">
                <li>Pastikan status di atas bertuliskan <span class="text-emerald-300 font-semibold">Aktif</span>. Jika <span class="text-amber-300 font-semibold">Berhenti</span>, klik tombol <strong>Start</strong>.</li>
                <li>Klik <strong>Tambah User Baru</strong>, lalu isi nama perangkat (misal: <code class="font-mono text-slate-300">hp-budi</code> atau <code class="font-mono text-slate-300">laptop-kerja</code>).</li>
                <li>Biarkan <strong>IP Client</strong> terisi otomatis supaya tidak bentrok dengan perangkat lain.</li>
                <li>Setelah tersimpan, klik <strong>Download .conf</strong> (untuk laptop/PC) atau <strong>Scan QR Code</strong> di aplikasi resmi WireGuard (untuk HP Android/iOS).</li>
              </ol>
            </div>

            <div class="bg-[#0d1017] border border-[#262c3d] rounded-lg p-3 space-y-1.5">
              <p class="font-semibold text-blue-300">2. Memilih Mode Rute (Split vs Full Tunnel)</p>
              <ul class="space-y-1 text-slate-400">
                <li><strong class="text-slate-200">Split Tunnel (Disarankan):</strong> Hanya koneksi ke jaringan VPN/server yang lewat terowongan. Internet harian tetap cepat &amp; tidak membebani server.</li>
                <li><strong class="text-slate-200">Full Tunnel:</strong> Seluruh trafik internet perangkat diarahkan lewat IP server VPN. Cocok saat memakai WiFi publik.</li>
                <li><strong class="text-slate-200">Custom AllowedIPs:</strong> Untuk kebutuhan lanjutan (menentukan daftar IP/subnet tertentu secara manual).</li>
              </ul>
            </div>

            <div class="bg-[#0d1017] border border-[#262c3d] rounded-lg p-3 space-y-1.5">
              <p class="font-semibold text-emerald-300">3. Arti Tombol di Kartu Server</p>
              <ul class="space-y-1 text-slate-400">
                <li><strong class="text-slate-200">Start / Stop / Restart:</strong> Menyalakan, mematikan, atau memuat ulang layanan VPN.</li>
                <li><strong class="text-slate-200">Optimasi:</strong> Menyesuaikan buffer UDP, MTU, TCP MSS clamping, dan BBR agar koneksi stabil dan tidak mudah putus.</li>
                <li><strong class="text-slate-200">Diagnostik:</strong> Mengecek apakah IP forwarding, firewall port UDP, NAT, dan MTU di server sudah sehat.</li>
                <li><strong class="text-slate-200">Backup:</strong> Menyimpan atau mengembalikan salinan folder <code class="font-mono text-slate-300">/etc/wireguard</code> (bisa juga diunduh ke komputer).</li>
              </ul>
            </div>

            <div class="bg-[#0d1017] border border-[#262c3d] rounded-lg p-3 space-y-1.5">
              <p class="font-semibold text-violet-300">4. Arti Tombol di Tiap User / Peer</p>
              <ul class="space-y-1 text-slate-400">
                <li><strong class="text-slate-200">Edit:</strong> Mengganti nama atau IP/AllowedIPs user tanpa menghapusnya.</li>
                <li><strong class="text-slate-200">Pause / Play:</strong> Memutus akses user sementara (muncul label <span class="text-amber-300">Nonaktif</span>) tanpa menghapus konfigurasi.</li>
                <li><strong class="text-slate-200">Rotate Key:</strong> Mengganti kunci keamanan jika perangkat hilang/bocor. Config lama akan berhenti bekerja dan wajib di-scan ulang.</li>
                <li><strong class="text-slate-200">Multi-Interface:</strong> Jika interface ditandai <span class="text-violet-300">Client</span>, klik <strong>Interface Server Baru</strong> untuk membuat VPN server terpisah tanpa mengganggu koneksi lama.</li>
              </ul>
            </div>
          </div>

          <div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-slate-400 pt-1 border-t border-[#262c3d]">
            <span><strong class="text-slate-200">Tips MTU:</strong> <code class="font-mono">1380</code> direkomendasikan untuk koneksi PPPoE, 4G/5G, atau WiFi rumah.</span>
            <span><strong class="text-slate-200">Keepalive:</strong> <code class="font-mono">25</code> detik menjaga koneksi tetap hidup di balik router/NAT.</span>
            <span><strong class="text-slate-200">Akses Sudo:</strong> Centang <code class="font-mono">sudo</code> hanya jika Anda login bukan sebagai <code class="font-mono">root</code>.</span>
          </div>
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
          class="flex flex-wrap items-center justify-between gap-2 bg-[#141824] border border-[#262c3d] rounded-xl px-4 py-2 text-xs"
        >
          <div class="flex flex-wrap items-center gap-1.5">
            <span class="text-[11px] text-slate-400 mr-1 inline-flex items-center gap-1.5">
              <Icon icon="lucide:network" class="w-3.5 h-3.5 text-blue-400" />
              <span>Interface:</span>
            </span>
            <button
              v-for="iface in availableInterfaces"
              :key="iface"
              @click="selectInterface(iface)"
              :class="[
                'h-7 px-2.5 rounded-lg font-mono text-[11px] font-medium transition cursor-pointer border',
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
            class="h-7 px-2.5 bg-blue-600/20 hover:bg-blue-600/30 border border-blue-500/50 text-blue-300 rounded-lg text-[11px] font-semibold transition inline-flex items-center gap-1 whitespace-nowrap cursor-pointer"
          >
            <Icon icon="lucide:plus" class="w-3.5 h-3.5" />
            <span>Interface Server Baru</span>
          </button>
          <button
            v-else
            @click="cancelCreateInterface"
            class="h-7 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-[11px] transition whitespace-nowrap cursor-pointer"
          >
            Kembali ke {{ activeInterface }}
          </button>
        </div>

        <!-- Client Mode Info Banner -->
        <div
          v-if="serverStatus.isInstalled && !needsSetup && !isCreatingInterface && !serverStatus.configAccessDenied && serverStatus.mode === 'client'"
          class="px-4 py-3 rounded-xl border border-violet-500/35 bg-violet-950/25 text-violet-200 text-xs flex flex-col sm:flex-row sm:items-center justify-between gap-3"
        >
          <div class="flex items-start gap-2.5 min-w-0 flex-1">
            <Icon icon="lucide:info" class="w-4 h-4 shrink-0 mt-0.5 text-violet-400" />
            <div class="space-y-0.5">
              <p class="font-semibold leading-snug">
                Interface <code class="font-mono text-violet-300">{{ activeInterface }}</code> terdeteksi sebagai WireGuard Client
              </p>
              <p class="text-[11px] text-violet-200/75 leading-relaxed">
                Config ini memiliki <code class="font-mono">Endpoint</code> tanpa <code class="font-mono">ListenPort</code>. Untuk menjadikan server ini juga sebagai WireGuard Server agar bisa menambah client baru tanpa mengganggu koneksi lama, buat interface terpisah dengan subnet &amp; port UDP berbeda.
              </p>
            </div>
          </div>
          <button
            @click="openCreateInterfaceForm"
            class="h-8 px-3 bg-violet-600 hover:bg-violet-500 text-white rounded-lg text-xs font-semibold transition inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 self-start sm:self-center cursor-pointer"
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

            <div>
              <div class="flex items-center justify-between mb-1.5">
                <label class="block text-slate-300 font-medium">MTU Interface (Opsional)</label>
                <div class="flex items-center space-x-1">
                  <button
                    v-for="preset in [1420, 1380, 1280]"
                    :key="preset"
                    type="button"
                    @click="installForm.mtu = preset"
                    :class="[
                      'px-1.5 py-0.5 rounded text-[10px] font-mono border transition cursor-pointer',
                      Number(installForm.mtu) === preset
                        ? 'bg-blue-600/20 text-blue-300 border-blue-500/60'
                        : 'bg-[#0d1017] text-slate-400 border-[#262c3d] hover:text-slate-200'
                    ]"
                  >
                    {{ preset }}
                  </button>
                  <button
                    type="button"
                    @click="installForm.mtu = ''"
                    :class="[
                      'px-1.5 py-0.5 rounded text-[10px] border transition cursor-pointer',
                      installForm.mtu === '' || installForm.mtu === null
                        ? 'bg-blue-600/20 text-blue-300 border-blue-500/60'
                        : 'bg-[#0d1017] text-slate-400 border-[#262c3d] hover:text-slate-200'
                    ]"
                  >
                    Auto
                  </button>
                </div>
              </div>
              <input
                v-model="installForm.mtu"
                type="number"
                min="1280"
                max="1500"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="1380 (1280–1500)"
              />
              <p class="text-[10px] text-slate-500 mt-1">1380 direkomendasikan agar stabil di PPPoE, 4G/5G, &amp; CGNAT</p>
            </div>
          </div>

          <label class="flex items-start space-x-2.5 bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 text-xs cursor-pointer hover:border-[#34405c] transition">
            <input
              type="checkbox"
              v-model="installForm.optimizeNetwork"
              class="mt-0.5 rounded bg-slate-800 border-slate-700 text-blue-500"
            />
            <span>
              <span class="block text-slate-200 font-medium">Aktifkan optimasi kestabilan jaringan</span>
              <span class="block text-[10px] text-slate-500 mt-0.5">
                Menambahkan buffer UDP 25 MB, <code class="font-mono">tcp_mtu_probing</code>, loose <code class="font-mono">rp_filter</code>, TCP MSS clamping (<code class="font-mono">TCPMSS</code>), dan BBR otomatis jika didukung kernel.
              </span>
            </span>
          </label>

          <label class="flex items-start space-x-2.5 bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 text-xs cursor-pointer hover:border-[#34405c] transition">
            <input
              type="checkbox"
              v-model="installForm.isolateClients"
              class="mt-0.5 rounded bg-slate-800 border-slate-700 text-amber-500"
            />
            <span>
              <span class="block text-slate-200 font-medium">Isolasi antar client (opsional)</span>
              <span class="block text-[10px] text-slate-500 mt-0.5">
                Blokir akses langsung antar peer VPN (<code class="font-mono">FORWARD -i iface -o iface -j DROP</code>). Cocok untuk VPN multi-user yang tidak saling percaya.
              </span>
            </span>
          </label>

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
          <div class="bg-[#141824] border border-[#262c3d] rounded-xl overflow-hidden text-xs">
            <!-- Metrics Grid -->
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-4 px-4 py-3.5 border-b border-[#222838]">
              <div class="min-w-0">
                <span class="text-slate-500 block text-[10px] uppercase tracking-wider font-medium mb-1">
                  {{ serverStatus.mode === 'client' ? 'Alamat Lokal' : 'Endpoint Server' }}
                </span>
                <span class="font-mono text-slate-100 text-[13px] font-semibold tabular-nums truncate block">{{ currentEndpoint }}</span>
              </div>
              <div class="min-w-0">
                <span class="text-slate-500 block text-[10px] uppercase tracking-wider font-medium mb-1">
                  {{ serverStatus.mode === 'client' ? 'Subnet Interface' : 'Subnet Server' }}
                </span>
                <span class="font-mono text-slate-100 text-[13px] font-semibold tabular-nums truncate block">{{ serverStatus.serverAddress }}</span>
              </div>
              <div class="min-w-0">
                <span class="text-slate-500 block text-[10px] uppercase tracking-wider font-medium mb-1">
                  {{ serverStatus.mode === 'client' ? 'Port Lokal (UDP)' : 'Port UDP' }}
                </span>
                <span class="font-mono text-slate-100 text-[13px] font-semibold tabular-nums block">{{ serverStatus.listenPort }}</span>
              </div>
              <div class="min-w-0">
                <span class="text-slate-500 block text-[10px] uppercase tracking-wider font-medium mb-1">MTU</span>
                <span class="font-mono text-slate-100 text-[13px] font-semibold tabular-nums block">{{ serverStatus.mtu || 'Auto' }}</span>
              </div>
            </div>

            <!-- Action Toolbar (Grouped: Lifecycle left, Tools & Delete right) -->
            <div class="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 bg-[#121622] border-b border-[#222838]">
              <div class="flex items-center gap-2">
                <button
                  v-if="serverStatus.isActive"
                  @click="toggleService('stop')"
                  :disabled="isActionLoading"
                  class="h-8 px-3 bg-amber-950/40 hover:bg-amber-900/60 text-amber-300 border border-amber-600/40 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  title="Hentikan service WireGuard"
                >
                  <Icon icon="lucide:square" class="w-3 h-3 text-amber-400" />
                  <span>Stop</span>
                </button>
                <button
                  v-else
                  @click="toggleService('start')"
                  :disabled="isActionLoading"
                  class="h-8 px-3 bg-emerald-950/40 hover:bg-emerald-900/60 text-emerald-300 border border-emerald-600/40 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  title="Jalankan service WireGuard"
                >
                  <Icon icon="lucide:play" class="w-3 h-3 text-emerald-400" />
                  <span>Start</span>
                </button>
                <button
                  @click="toggleService('restart')"
                  :disabled="isActionLoading"
                  class="h-8 px-3 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  title="Muat ulang service WireGuard"
                >
                  <Icon icon="lucide:rotate-cw" class="w-3.5 h-3.5 text-blue-400" />
                  <span>Restart</span>
                </button>
              </div>

              <div class="flex flex-wrap items-center gap-2">
                <button
                  @click="openOptimizeModal"
                  :disabled="isActionLoading || isOptimizing"
                  class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-emerald-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  title="Terapkan optimasi jaringan (MTU, UDP buffer, TCP MSS clamping, BBR, isolasi client)"
                >
                  <Icon icon="lucide:zap" class="w-3.5 h-3.5 text-emerald-400" />
                  <span>Optimasi</span>
                </button>
                <button
                  @click="openHealthCheckModal"
                  :disabled="isCheckingHealth"
                  class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-sky-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  title="Diagnostik cepat: forwarding, firewall, NAT, TCPMSS, MTU, BBR"
                >
                  <Icon icon="lucide:stethoscope" class="w-3.5 h-3.5 text-sky-400" />
                  <span>Diagnostik</span>
                </button>
                <button
                  @click="openBackupModal"
                  class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-amber-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer"
                  title="Backup & Restore konfigurasi /etc/wireguard/"
                >
                  <Icon icon="lucide:archive" class="w-3.5 h-3.5 text-amber-400" />
                  <span>Backup</span>
                </button>
                <button
                  @click="openLogsModal"
                  :disabled="isLoadingLogs"
                  class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-cyan-300 rounded-lg text-xs font-medium transition inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                  title="Lihat log service WireGuard (journalctl, dmesg, wg show)"
                >
                  <Icon icon="lucide:file-text" class="w-3.5 h-3.5 text-cyan-400" />
                  <span>Log Service</span>
                </button>
                <span class="hidden sm:block w-px h-5 bg-[#262c3d] mx-0.5"></span>
                <button
                  @click="uninstallWireguard"
                  :disabled="isActionLoading"
                  class="w-8 h-8 flex items-center justify-center bg-rose-950/30 hover:bg-rose-900/50 text-rose-400 border border-rose-800/40 rounded-lg transition cursor-pointer disabled:opacity-50"
                  title="Hapus konfigurasi WireGuard dari server"
                >
                  <Icon icon="lucide:trash-2" class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            <!-- Public Key & Traffic Unified Strip -->
            <div class="bg-[#0d1017] divide-y divide-[#1d2332]">
              <div class="flex items-center justify-between gap-3 px-4 py-2.5">
                <div class="flex items-center gap-2 min-w-0">
                  <Icon icon="lucide:key" class="w-3.5 h-3.5 text-blue-400 shrink-0" />
                  <span class="text-slate-400 text-[11px] shrink-0">
                    {{ serverStatus.mode === 'client' ? 'Public Key:' : 'Server Public Key:' }}
                  </span>
                  <span class="font-mono text-slate-200 text-[11px] truncate select-all">
                    {{ serverStatus.serverPublicKey || 'Belum terbaca (wg show)' }}
                  </span>
                </div>
                <button
                  v-if="serverStatus.serverPublicKey"
                  @click="copyText(serverStatus.serverPublicKey, 'Public Key disalin')"
                  class="text-[11px] text-blue-400 hover:text-blue-300 transition inline-flex items-center gap-1 shrink-0 cursor-pointer"
                >
                  <Icon icon="lucide:copy" class="w-3 h-3" />
                  <span>Salin</span>
                </button>
              </div>

              <!-- Lightweight Total Tunnel Throughput Sparkline -->
              <div
                v-if="serverStatus.isActive && (totalTrafficSummary.rx > 0 || totalTrafficSummary.tx > 0 || trafficHistory.length >= 2)"
                class="flex flex-wrap items-center justify-between gap-3 px-4 py-2 text-[11px]"
              >
                <div class="flex items-center gap-3 font-mono tabular-nums">
                  <span class="text-slate-400 font-sans inline-flex items-center gap-1.5">
                    <Icon icon="lucide:arrow-down-up" class="w-3.5 h-3.5 text-slate-500" />
                    <span>Total Trafik:</span>
                  </span>
                  <span class="text-emerald-300">↓ {{ formatBytes(totalTrafficSummary.rx) }}</span>
                  <span class="text-sky-300">↑ {{ formatBytes(totalTrafficSummary.tx) }}</span>
                  <span v-if="latestRates" class="text-slate-400 text-[10px]">
                    ({{ formatBytes(latestRates.rxBps) }}/s · {{ formatBytes(latestRates.txBps) }}/s)
                  </span>
                </div>
                <div v-if="sparklinePaths" class="flex items-center gap-2">
                  <svg viewBox="0 0 140 26" class="w-36 h-6 overflow-visible">
                    <polyline
                      :points="sparklinePaths.rx"
                      fill="none"
                      stroke="#34d399"
                      stroke-width="1.5"
                      stroke-linejoin="round"
                      stroke-linecap="round"
                    />
                    <polyline
                      :points="sparklinePaths.tx"
                      fill="none"
                      stroke="#38bdf8"
                      stroke-width="1.5"
                      stroke-linejoin="round"
                      stroke-linecap="round"
                    />
                  </svg>
                  <span class="text-[10px] text-slate-500">{{ trafficHistory.length }} sampel</span>
                </div>
                <span v-else class="text-[10px] text-slate-500">Aktifkan Auto-Refresh untuk grafik laju</span>
              </div>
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

              <div class="flex items-center gap-2">
                <!-- Search Filter -->
                <div class="relative">
                  <Icon icon="lucide:search" class="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
                  <input
                    v-model="searchFilter"
                    type="text"
                    placeholder="Cari user atau IP..."
                    class="h-8 pl-8 pr-3 bg-[#141824] border border-[#262c3d] rounded-lg text-slate-200 text-xs w-44 sm:w-52 focus:border-blue-500 focus:outline-none"
                  />
                </div>

                <!-- Tambah User Button -->
                <button
                  @click="openAddUserModal"
                  class="h-8 px-3 bg-blue-600 hover:bg-blue-500 text-white rounded-lg text-xs font-semibold transition inline-flex items-center gap-1.5 whitespace-nowrap cursor-pointer shadow-md shadow-blue-600/20"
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
                :class="[
                  'bg-[#141824] hover:bg-[#181d2c] border border-[#262c3d] rounded-xl p-3.5 transition flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs',
                  peer.isDisabled ? 'opacity-65' : ''
                ]"
              >
                <div class="flex items-center space-x-3 min-w-0">
                  <!-- Connection Status Dot -->
                  <div
                    :class="[
                      'w-2.5 h-2.5 rounded-full shrink-0',
                      peer.isDisabled
                        ? 'bg-amber-500/70'
                        : peer.isActive
                          ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.8)]'
                          : 'bg-slate-600'
                    ]"
                    :title="peer.isDisabled ? 'Dinonaktifkan sementara' : (peer.isActive ? 'Online / Aktif baru-baru ini' : 'Offline / Idle')"
                  ></div>

                  <div class="min-w-0">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class="font-bold text-slate-100 text-sm truncate">{{ peer.name }}</span>
                      <span
                        v-if="peer.isDisabled"
                        class="px-1.5 py-0.5 rounded bg-amber-950/70 border border-amber-600/40 text-amber-300 font-mono text-[9px] font-semibold"
                        title="Peer ini dinonaktifkan sementara tanpa dihapus"
                      >
                        Nonaktif
                      </span>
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

                    <div class="flex flex-wrap items-center gap-x-2 gap-y-1 mt-1 text-[11px] text-slate-400 tabular-nums">
                      <!-- Public Key -->
                      <span class="font-mono text-slate-500 truncate" :title="peer.publicKey">
                        Key: {{ peer.publicKey.substring(0, 10) }}...{{ peer.publicKey.substring(peer.publicKey.length - 6) }}
                      </span>
                      <span class="text-slate-600">·</span>
                      <!-- Handshake -->
                      <span v-if="peer.latestHandshake" class="inline-flex items-center gap-1 text-slate-400">
                        <Icon icon="lucide:activity" class="w-3 h-3 text-slate-500" />
                        <span>{{ peer.latestHandshake }}</span>
                      </span>
                      <span v-else class="text-slate-500">{{ peer.isDisabled ? 'Di-pause sementara' : 'Belum pernah konek' }}</span>

                      <!-- Data Transfer -->
                      <template v-if="peer.transferRx || peer.transferTx">
                        <span class="text-slate-600">·</span>
                        <span class="inline-flex items-center gap-1 font-mono text-[10px]">
                          <Icon icon="lucide:arrow-down-up" class="w-3 h-3 text-teal-400" />
                          <span class="text-emerald-300/90">↓ {{ (peer.transferRx || '0 B').replace(/\s+received$/i, '') }}</span>
                          <span class="text-slate-600">/</span>
                          <span class="text-sky-300/90">↑ {{ (peer.transferTx || '0 B').replace(/\s+sent$/i, '') }}</span>
                        </span>
                      </template>
                    </div>
                  </div>
                </div>

                <!-- Peer Action Buttons -->
                <div class="flex flex-wrap items-center gap-1.5 shrink-0 self-end sm:self-center">
                  <button
                    @click="openPeerLogsModal(peer)"
                    class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-cyan-300 rounded-lg text-[11px] font-medium transition inline-flex items-center gap-1 cursor-pointer"
                    title="Lihat riwayat handshake, endpoint, dan log aktivitas user ini"
                  >
                    <Icon icon="lucide:activity" class="w-3.5 h-3.5 text-cyan-400" />
                    <span class="hidden md:inline">Log</span>
                  </button>

                  <button
                    @click="viewPeerConfig(peer)"
                    class="h-8 px-2.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg text-[11px] font-medium transition inline-flex items-center gap-1 cursor-pointer"
                    title="Lihat atau salin file konfigurasi .conf / QR Code"
                  >
                    <Icon icon="lucide:file-code" class="w-3.5 h-3.5 text-blue-400" />
                    <span class="hidden md:inline">Config</span>
                  </button>

                  <button
                    @click="downloadPeerConfig(peer)"
                    class="w-8 h-8 flex items-center justify-center bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-emerald-400 rounded-lg transition cursor-pointer"
                    title="Download file .conf ke komputer"
                  >
                    <Icon icon="lucide:download" class="w-3.5 h-3.5" />
                  </button>

                  <span class="hidden sm:block w-px h-5 bg-[#262c3d] mx-0.5"></span>

                  <button
                    @click="openEditPeerModal(peer)"
                    :disabled="isActionLoading"
                    class="w-8 h-8 flex items-center justify-center bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg transition cursor-pointer disabled:opacity-50"
                    title="Edit nama atau AllowedIPs peer ini"
                  >
                    <Icon icon="lucide:pencil" class="w-3.5 h-3.5" />
                  </button>

                  <button
                    @click="togglePeerEnabled(peer)"
                    :disabled="isActionLoading"
                    :class="[
                      'w-8 h-8 flex items-center justify-center rounded-lg border transition cursor-pointer disabled:opacity-50',
                      peer.isDisabled
                        ? 'bg-emerald-950/40 hover:bg-emerald-900/60 text-emerald-300 border-emerald-700/40'
                        : 'bg-amber-950/30 hover:bg-amber-900/50 text-amber-300 border-amber-700/40'
                    ]"
                    :title="peer.isDisabled ? 'Aktifkan kembali peer ini' : 'Nonaktifkan (pause) sementara tanpa menghapus'"
                  >
                    <Icon :icon="peer.isDisabled ? 'lucide:play' : 'lucide:pause'" class="w-3.5 h-3.5" />
                  </button>

                  <button
                    @click="rotatePeerKey(peer)"
                    :disabled="isActionLoading"
                    class="w-8 h-8 flex items-center justify-center bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-violet-300 rounded-lg transition cursor-pointer disabled:opacity-50"
                    title="Rotate kunci (buat keypair & QR baru tanpa hapus user)"
                  >
                    <Icon icon="lucide:refresh-ccw" class="w-3.5 h-3.5" />
                  </button>

                  <button
                    @click="confirmDeletePeer(peer)"
                    :disabled="isActionLoading"
                    class="w-8 h-8 flex items-center justify-center bg-rose-950/30 hover:bg-rose-900/50 text-rose-400 border border-rose-800/40 rounded-lg transition cursor-pointer disabled:opacity-50"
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
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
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
              <option value="custom">Custom AllowedIPs (subnet LAN / antar server)</option>
            </select>
            <input
              v-if="newUserForm.allowedIpsRouting === 'custom'"
              v-model="newUserForm.customAllowedIps"
              type="text"
              class="w-full mt-2 px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
              :placeholder="`${serverSubnets.ipv4.networkCidr}, 192.168.1.0/24`"
            />
            <p v-if="newUserForm.allowedIpsRouting === 'custom'" class="text-[10px] text-slate-500 mt-1">
              Pisahkan beberapa subnet CIDR dengan koma.
            </p>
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

          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="block text-slate-300 font-medium mb-1">MTU Client</label>
              <input
                v-model="newUserForm.mtu"
                type="number"
                min="1280"
                max="1500"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="1380 (Auto)"
              />
              <p class="text-[10px] text-slate-500 mt-1">1380/1360 stabil di 4G &amp; PPPoE</p>
            </div>
            <div>
              <label class="block text-slate-300 font-medium mb-1">Keepalive (detik)</label>
              <input
                v-model="newUserForm.persistentKeepalive"
                type="number"
                min="0"
                max="65535"
                class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
                placeholder="25"
              />
              <p class="text-[10px] text-slate-500 mt-1">15 = CGNAT ketat, 0 = mati</p>
            </div>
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
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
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

    <!-- Sub-Modal: Optimasi Jaringan Server -->
    <div
      v-if="isOptimizeModalOpen"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closeOptimizeModal"
    >
      <div class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-lg p-5 text-slate-200 text-xs space-y-4">
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:zap" class="w-4 h-4 text-emerald-400" />
            <h3 class="text-sm font-bold text-slate-100">Optimasi Jaringan ({{ activeInterface }})</h3>
          </div>
          <button @click="closeOptimizeModal" class="text-slate-400 hover:text-white">✕</button>
        </div>

        <p class="text-[11px] text-slate-400 leading-relaxed">
          Terapkan konfigurasi kestabilan jaringan ke server yang sudah berjalan agar koneksi tidak mudah terputus atau macet. Tidak menghapus atau memutus daftar peer yang ada.
        </p>

        <div
          v-if="optimizeError"
          class="px-3 py-2 rounded-lg border border-rose-600/40 bg-rose-950/50 text-rose-300 text-[11px] flex items-center space-x-2"
        >
          <Icon icon="lucide:alert-circle" class="w-3.5 h-3.5 shrink-0" />
          <span>{{ optimizeError }}</span>
        </div>

        <div class="space-y-3">
          <div>
            <div class="flex items-center justify-between mb-1.5">
              <label class="block text-slate-300 font-medium">MTU Interface ({{ activeInterface }})</label>
              <div class="flex items-center space-x-1">
                <button
                  v-for="preset in [1420, 1380, 1360, 1280]"
                  :key="preset"
                  type="button"
                  @click="optimizeForm.mtu = preset"
                  :class="[
                    'px-1.5 py-0.5 rounded text-[10px] font-mono border transition cursor-pointer',
                    Number(optimizeForm.mtu) === preset
                      ? 'bg-emerald-600/20 text-emerald-300 border-emerald-500/60'
                      : 'bg-[#0d1017] text-slate-400 border-[#262c3d] hover:text-slate-200'
                  ]"
                >
                  {{ preset }}
                </button>
                <button
                  type="button"
                  @click="optimizeForm.mtu = ''"
                  :class="[
                    'px-1.5 py-0.5 rounded text-[10px] border transition cursor-pointer',
                    optimizeForm.mtu === '' || optimizeForm.mtu === null
                      ? 'bg-emerald-600/20 text-emerald-300 border-emerald-500/60'
                      : 'bg-[#0d1017] text-slate-400 border-[#262c3d] hover:text-slate-200'
                  ]"
                >
                  Biarkan
                </button>
              </div>
            </div>
            <input
              v-model="optimizeForm.mtu"
              type="number"
              min="1280"
              max="1500"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-emerald-500 focus:outline-none"
              placeholder="Kosongkan untuk biarkan tetap"
            />
            <p class="text-[10px] text-slate-500 mt-1">
              Disimpan ke <code class="font-mono">/etc/wireguard/{{ activeInterface }}.conf</code> dan diterapkan langsung via <code class="font-mono">ip link set</code>.
            </p>
          </div>

          <label class="flex items-start space-x-2.5 bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 cursor-pointer hover:border-[#34405c] transition">
            <input
              type="checkbox"
              v-model="optimizeForm.applySysctl"
              class="mt-0.5 rounded bg-slate-800 border-slate-700 text-emerald-500"
            />
            <span>
              <span class="block text-slate-200 font-medium">Tuning Kernel (sysctl)</span>
              <span class="block text-[10px] text-slate-500 mt-0.5">
                Menulis <code class="font-mono">/etc/sysctl.d/99-wireguard.conf</code>: buffer UDP 25 MB, <code class="font-mono">tcp_mtu_probing=1</code>, loose <code class="font-mono">rp_filter=2</code>, backlog 5000, &amp; BBR otomatis jika didukung kernel.
              </span>
            </span>
          </label>

          <label class="flex items-start space-x-2.5 bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 cursor-pointer hover:border-[#34405c] transition">
            <input
              type="checkbox"
              v-model="optimizeForm.applyMssClamping"
              class="mt-0.5 rounded bg-slate-800 border-slate-700 text-emerald-500"
            />
            <span>
              <span class="block text-slate-200 font-medium">TCP MSS Clamping (<code class="font-mono">iptables mangle</code>)</span>
              <span class="block text-[10px] text-slate-500 mt-0.5">
                Mencegah koneksi HTTPS/SSH macet atau putus akibat fragmentasi PMTU. Bersifat idempoten &amp; langsung aktif (terapkan ulang setelah reboot jika belum ada di <code class="font-mono">PostUp</code>).
              </span>
            </span>
          </label>

          <div class="bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 space-y-1.5">
            <label class="block text-slate-200 font-medium">Isolasi Antar Client (Firewall)</label>
            <select
              v-model="optimizeForm.isolateClients"
              class="w-full px-2.5 py-1.5 bg-[#141824] border border-[#2d354b] rounded text-slate-200 text-[11px] focus:border-emerald-500 focus:outline-none"
            >
              <option value="unchanged">Biarkan seperti sekarang</option>
              <option value="enable">Aktifkan (blokir akses antar peer VPN)</option>
              <option value="disable">Nonaktifkan (izinkan peer saling akses)</option>
            </select>
            <p class="text-[10px] text-slate-500">
              Mengatur aturan <code class="font-mono">FORWARD -i {{ activeInterface }} -o {{ activeInterface }} -j DROP</code>.
            </p>
          </div>

          <div class="px-3 py-2 rounded-lg border border-blue-800/40 bg-blue-950/30 text-[11px] text-blue-200/90 flex items-start space-x-2">
            <Icon icon="lucide:info" class="w-3.5 h-3.5 text-blue-400 shrink-0 mt-0.5" />
            <span>
              Untuk hasil maksimal di sisi client (terutama 4G/CGNAT), gunakan <code class="font-mono">PersistentKeepalive = 15</code>–<code class="font-mono">25</code> dan samakan nilai <code class="font-mono">MTU</code> dengan server.
            </span>
          </div>
        </div>

        <div v-if="optimizeLogs" class="space-y-1">
          <span class="text-[10px] text-slate-400 block">Output Server:</span>
          <pre class="p-2.5 bg-[#090b10] border border-[#262c3d] rounded-lg text-[10px] font-mono text-emerald-300/90 overflow-x-auto max-h-40 whitespace-pre-wrap">{{ optimizeLogs }}</pre>
        </div>

        <div class="flex items-center justify-end space-x-2 pt-2 border-t border-[#262c3d]">
          <button
            type="button"
            @click="closeOptimizeModal"
            class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Tutup
          </button>
          <button
            type="button"
            @click="submitOptimizeNetwork"
            :disabled="isOptimizing"
            class="px-4 py-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-lg font-semibold transition flex items-center space-x-1.5 disabled:opacity-50 cursor-pointer shadow-md shadow-emerald-600/20"
          >
            <Icon :icon="isOptimizing ? 'lucide:refresh-cw' : 'lucide:zap'" :class="['w-3.5 h-3.5', isOptimizing ? 'animate-spin' : '']" />
            <span>{{ isOptimizing ? 'Menerapkan...' : 'Terapkan Optimasi' }}</span>
          </button>
        </div>
      </div>
    </div>

    <!-- Sub-Modal: Edit Peer -->
    <div
      v-if="isEditPeerModalOpen && editingPeer"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closeEditPeerModal"
    >
      <form
        class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-md p-5 text-slate-200 text-xs space-y-4"
        @submit.prevent="submitEditPeer"
      >
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:pencil" class="w-4 h-4 text-blue-400" />
            <h3 class="text-sm font-bold text-slate-100">Edit User / Peer</h3>
          </div>
          <button type="button" @click="closeEditPeerModal" class="text-slate-400 hover:text-white">✕</button>
        </div>

        <div
          v-if="editPeerError"
          class="px-3 py-2 rounded-lg border border-rose-600/40 bg-rose-950/50 text-rose-300 text-[11px] flex items-center space-x-2"
        >
          <Icon icon="lucide:alert-circle" class="w-3.5 h-3.5 shrink-0" />
          <span>{{ editPeerError }}</span>
        </div>

        <div class="space-y-3">
          <div>
            <label class="block text-slate-300 font-medium mb-1">Nama Perangkat / User</label>
            <input
              v-model="editPeerForm.name"
              type="text"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 focus:border-blue-500 focus:outline-none"
            />
          </div>

          <div>
            <label class="block text-slate-300 font-medium mb-1">AllowedIPs di Server (CIDR)</label>
            <input
              v-model="editPeerForm.allowedIps"
              type="text"
              class="w-full px-3 py-2 bg-[#0d1017] border border-[#2d354b] rounded-lg text-slate-200 font-mono focus:border-blue-500 focus:outline-none"
              placeholder="10.7.0.2/32, 192.168.10.0/24"
            />
            <p class="text-[10px] text-slate-500 mt-1">
              Pisahkan beberapa CIDR dengan koma (berguna untuk IP client + subnet LAN di belakang peer).
            </p>
          </div>

          <div class="px-3 py-2 rounded-lg bg-[#0d1017] border border-[#262c3d] text-[10px] text-slate-400 font-mono truncate">
            PublicKey: {{ editingPeer.publicKey }}
          </div>
        </div>

        <div class="flex items-center justify-end space-x-2 pt-2 border-t border-[#262c3d]">
          <button
            type="button"
            @click="closeEditPeerModal"
            class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Batal
          </button>
          <button
            type="submit"
            :disabled="isActionLoading"
            class="px-4 py-1.5 bg-blue-600 hover:bg-blue-500 text-white rounded-lg font-semibold transition flex items-center space-x-1.5 disabled:opacity-50 cursor-pointer"
          >
            <Icon :icon="isActionLoading ? 'lucide:refresh-cw' : 'lucide:check'" :class="['w-3.5 h-3.5', isActionLoading ? 'animate-spin' : '']" />
            <span>Simpan Perubahan</span>
          </button>
        </div>
      </form>
    </div>

    <!-- Sub-Modal: Health Check / Diagnostik Koneksi -->
    <div
      v-if="isHealthModalOpen"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closeHealthModal"
    >
      <div class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-2xl flex flex-col max-h-[85vh] p-5 text-slate-200 text-xs space-y-4">
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3 shrink-0">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:stethoscope" class="w-4 h-4 text-sky-400" />
            <h3 class="text-sm font-bold text-slate-100">Diagnostik Jaringan ({{ activeInterface }})</h3>
          </div>
          <div class="flex items-center space-x-2">
            <button
              @click="runHealthCheck"
              :disabled="isCheckingHealth"
              class="px-2.5 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] rounded text-[11px] flex items-center space-x-1 disabled:opacity-50 cursor-pointer"
            >
              <Icon icon="lucide:refresh-cw" :class="['w-3 h-3', isCheckingHealth ? 'animate-spin text-sky-400' : '']" />
              <span>Cek Ulang</span>
            </button>
            <button @click="closeHealthModal" class="text-slate-400 hover:text-white p-1">✕</button>
          </div>
        </div>

        <div v-if="healthResult" class="flex items-center space-x-2 shrink-0 text-[11px]">
          <span class="px-2 py-0.5 rounded-full bg-emerald-950/70 border border-emerald-700/40 text-emerald-300 font-semibold">
            OK: {{ healthResult.summary.ok }}
          </span>
          <span class="px-2 py-0.5 rounded-full bg-amber-950/70 border border-amber-700/40 text-amber-300 font-semibold">
            Peringatan: {{ healthResult.summary.warn }}
          </span>
          <span class="px-2 py-0.5 rounded-full bg-rose-950/70 border border-rose-700/40 text-rose-300 font-semibold">
            Gagal: {{ healthResult.summary.fail }}
          </span>
        </div>

        <div class="flex-1 overflow-y-auto space-y-2 pr-1">
          <div v-if="isCheckingHealth && !healthResult" class="text-center py-8 text-slate-400">
            Menjalankan pemeriksaan jaringan server...
          </div>
          <div
            v-for="item in healthResult?.items || []"
            :key="item.id"
            class="bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 flex items-start justify-between gap-3"
          >
            <div class="min-w-0">
              <div class="flex items-center space-x-2">
                <Icon
                  :icon="item.status === 'ok' ? 'lucide:check-circle-2' : (item.status === 'fail' ? 'lucide:x-circle' : (item.status === 'warn' ? 'lucide:alert-triangle' : 'lucide:info'))"
                  :class="[
                    'w-4 h-4 shrink-0',
                    item.status === 'ok' ? 'text-emerald-400' : (item.status === 'fail' ? 'text-rose-400' : (item.status === 'warn' ? 'text-amber-400' : 'text-sky-400'))
                  ]"
                />
                <span class="font-semibold text-slate-200">{{ item.label }}</span>
              </div>
              <p v-if="item.hint" class="text-[10px] text-slate-400 mt-1 ml-6">{{ item.hint }}</p>
            </div>
            <span class="font-mono text-[11px] text-slate-200 shrink-0">{{ item.value }}</span>
          </div>
        </div>

        <div class="flex items-center justify-between pt-2 border-t border-[#262c3d] shrink-0">
          <button
            @click="closeHealthModal(); openOptimizeModal();"
            class="px-3 py-1.5 bg-emerald-600/20 hover:bg-emerald-600/30 border border-emerald-500/50 text-emerald-300 rounded-lg transition flex items-center space-x-1.5 cursor-pointer"
          >
            <Icon icon="lucide:zap" class="w-3.5 h-3.5" />
            <span>Buka Optimasi Jaringan</span>
          </button>
          <button
            @click="closeHealthModal"
            class="px-3.5 py-1.5 bg-[#1e2333] hover:bg-[#282f45] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>

    <!-- Sub-Modal: Backup & Restore -->
    <div
      v-if="isBackupModalOpen"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
      @click.self="closeBackupModal"
    >
      <div class="bg-[#141824] border border-[#262c3d] rounded-xl shadow-2xl w-full max-w-2xl flex flex-col max-h-[85vh] p-5 text-slate-200 text-xs space-y-4">
        <div class="flex items-center justify-between border-b border-[#262c3d] pb-3 shrink-0">
          <div class="flex items-center space-x-2">
            <Icon icon="lucide:archive" class="w-4 h-4 text-amber-400" />
            <h3 class="text-sm font-bold text-slate-100">Backup &amp; Restore (/etc/wireguard)</h3>
          </div>
          <button @click="closeBackupModal" class="text-slate-400 hover:text-white p-1">✕</button>
        </div>

        <!-- Create & Upload Controls -->
        <div class="flex flex-wrap items-center gap-2 bg-[#0d1017] border border-[#262c3d] rounded-lg p-3 shrink-0">
          <input
            v-model="backupLabel"
            type="text"
            placeholder="Label opsional (mis. sebelum-update)"
            class="flex-1 min-w-[160px] px-2.5 py-1.5 bg-[#141824] border border-[#2d354b] rounded text-slate-200 text-[11px] focus:border-amber-500 focus:outline-none"
          />
          <button
            @click="createBackup"
            :disabled="isBackupBusy"
            class="px-3 py-1.5 bg-amber-600 hover:bg-amber-500 text-white rounded font-semibold text-[11px] transition flex items-center space-x-1.5 disabled:opacity-50 cursor-pointer"
          >
            <Icon :icon="isBackupBusy ? 'lucide:refresh-cw' : 'lucide:plus'" :class="['w-3.5 h-3.5', isBackupBusy ? 'animate-spin' : '']" />
            <span>Buat Backup</span>
          </button>
          <label class="px-3 py-1.5 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-slate-200 rounded text-[11px] transition flex items-center space-x-1.5 cursor-pointer">
            <Icon icon="lucide:upload" class="w-3.5 h-3.5 text-sky-400" />
            <span>Restore File .tar.gz</span>
            <input type="file" accept=".tar.gz,.tgz" class="hidden" @change="handleBackupFileUpload" />
          </label>
        </div>

        <!-- Backup List -->
        <div class="flex-1 overflow-y-auto space-y-2 pr-1">
          <div v-if="isBackupBusy && backupsList.length === 0" class="text-center py-6 text-slate-400">
            Memuat daftar backup...
          </div>
          <div v-else-if="backupsList.length === 0" class="text-center py-8 bg-[#0d1017] border border-[#262c3d] border-dashed rounded-lg text-slate-400 space-y-1">
            <p class="font-medium text-slate-300">Belum ada backup di server</p>
            <p class="text-[11px]">Klik <strong>Buat Backup</strong> untuk menyimpan snapshot <code class="font-mono">/etc/wireguard</code>.</p>
          </div>
          <div
            v-for="b in backupsList"
            :key="b.filename"
            class="bg-[#0d1017] border border-[#262c3d] rounded-lg px-3 py-2.5 flex flex-wrap items-center justify-between gap-2"
          >
            <div class="min-w-0">
              <p class="font-mono text-slate-200 font-medium truncate">{{ b.filename }}</p>
              <p class="text-[10px] text-slate-500">
                {{ formatBytes(b.sizeBytes) }}
                <span v-if="b.modifiedAt"> · {{ new Date(b.modifiedAt).toLocaleString('id-ID') }}</span>
              </p>
            </div>
            <div class="flex items-center space-x-1.5 shrink-0">
              <button
                @click="downloadBackup(b)"
                :disabled="isBackupBusy"
                class="px-2 py-1 bg-[#1e2333] hover:bg-[#282f45] border border-[#2e374d] text-emerald-300 rounded text-[11px] transition flex items-center space-x-1 cursor-pointer disabled:opacity-50"
              >
                <Icon icon="lucide:download" class="w-3 h-3" />
                <span>Unduh</span>
              </button>
              <button
                @click="restoreBackup(b)"
                :disabled="isBackupBusy"
                class="px-2 py-1 bg-sky-950/50 hover:bg-sky-900/60 border border-sky-700/40 text-sky-300 rounded text-[11px] transition flex items-center space-x-1 cursor-pointer disabled:opacity-50"
              >
                <Icon icon="lucide:rotate-ccw" class="w-3 h-3" />
                <span>Restore</span>
              </button>
              <button
                @click="deleteBackup(b)"
                :disabled="isBackupBusy"
                class="p-1 bg-rose-950/30 hover:bg-rose-900/50 border border-rose-800/40 text-rose-400 rounded transition cursor-pointer disabled:opacity-50"
                title="Hapus backup ini"
              >
                <Icon icon="lucide:trash-2" class="w-3 h-3" />
              </button>
            </div>
          </div>
        </div>

        <p class="text-[10px] text-slate-500 shrink-0">
          * Saat restore dijalankan, Boba otomatis membuat snapshot <code class="font-mono">wg-pre-restore-*</code> terlebih dahulu sebagai pengaman.
        </p>

        <div class="flex items-center justify-end pt-2 border-t border-[#262c3d] shrink-0">
          <button
            @click="closeBackupModal"
            class="px-3.5 py-1.5 bg-[#1e2333] hover:bg-[#282f45] text-slate-300 rounded-lg transition cursor-pointer"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>

    <!-- Sub-Modal: Log Viewer (journalctl, dmesg, wg show) -->
    <div
      v-if="isLogsModalOpen"
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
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
      class="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4 animate-fade-in"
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
  normalizeMtu,
  normalizeKeepalive,
  getNextAvailableClientAddress,
  generateClientConfigFile,
  parseAddPeerOutput,
  parseRotatePeerOutput,
  parseBackupList,
  parseBackupBase64,
  parseHealthCheckOutput,
  parseTransferBytes,
  formatBytes,
  buildWireguardStatusCheckCommand,
  buildInstallWireguardScript,
  buildOptimizeWireguardNetworkScript,
  buildAddPeerCommand,
  buildTogglePeerEnabledCommand,
  buildUpdatePeerCommand,
  buildRotatePeerKeyCommand,
  buildListBackupsCommand,
  buildCreateBackupCommand,
  buildDownloadBackupCommand,
  buildDeleteBackupCommand,
  buildRestoreBackupCommand,
  buildRestoreFromFileCommand,
  buildRestoreFromBase64Command,
  buildHealthCheckCommand,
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
  type WireguardBackupItem,
  type WireguardHealthCheckResult,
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
const isGuideOpen = ref(false);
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
  mtu: 1380 as number | string | null,
  optimizeNetwork: true,
  isolateClients: false,
});

// Network Optimization Modal State
const isOptimizeModalOpen = ref(false);
const isOptimizing = ref(false);
const optimizeError = ref('');
const optimizeLogs = ref('');
const optimizeForm = ref({
  mtu: 1380 as number | string | null,
  applySysctl: true,
  applyMssClamping: true,
  isolateClients: 'unchanged' as 'unchanged' | 'enable' | 'disable',
});

// Auto-refresh & lightweight traffic sparkline
const autoRefreshSec = ref(0);
let autoRefreshTimer: ReturnType<typeof setInterval> | null = null;
let isSilentRefreshing = false;
let wgStatusRequestSeq = 0;
const MAX_LOG_CHARS = 200_000;
const effSudo = computed(() => useSudo.value && sudoPassword.value.length === 0);

async function execWg(cmd: string): Promise<string> {
  return tauriBridge.sshExecSudoCommand(props.sessionId, cmd, useSudo.value, sudoPassword.value);
}

function appendCappedLog(current: string, chunk: string): string {
  const combined = current + chunk;
  if (combined.length <= MAX_LOG_CHARS) return combined;
  return `...(log lama dipangkas)\n${combined.slice(-MAX_LOG_CHARS)}`;
}

// Track user-chosen AllowedIPs/keepalive per peer publicKey within the session so Rotate/View preserves Full Tunnel
const peerRoutingPrefs = ref<Record<string, { allowedIps: string; keepalive?: number; dns?: string }>>({});

const trafficHistory = ref<Array<{ ts: number; rxTotal: number; txTotal: number; rxBps: number; txBps: number }>>([]);

// Edit Peer Modal State
const isEditPeerModalOpen = ref(false);
const editingPeer = ref<WireguardPeer | null>(null);
const editPeerError = ref('');
const editPeerForm = ref({
  name: '',
  allowedIps: '',
});

// Health Check Modal State
const isHealthModalOpen = ref(false);
const isCheckingHealth = ref(false);
const healthResult = ref<WireguardHealthCheckResult | null>(null);

// Backup & Restore Modal State
const isBackupModalOpen = ref(false);
const isBackupBusy = ref(false);
const backupLabel = ref('');
const backupsList = ref<WireguardBackupItem[]>([]);

// Add User Modal State
const isAddUserModalOpen = ref(false);
const isSubmittingUser = ref(false);
const addUserError = ref('');
const newUserForm = ref({
  name: '',
  clientIp: '10.99.0.2/32',
  allowedIpsRouting: 'split' as 'split' | 'full' | 'custom',
  customAllowedIps: '',
  dns: '1.1.1.1, 8.8.8.8',
  usePresharedKey: true,
  mtu: 1380 as number | string | null,
  persistentKeepalive: 25 as number | string | null,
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

// Computed endpoint (brackets bare IPv6 hosts)
const currentEndpoint = computed(() => {
  const rawHost = (installForm.value.publicIpOrDomain || props.sessionConfig?.host || 'SERVER_IP').trim();
  const host = rawHost.includes(':') && !rawHost.startsWith('[') ? `[${rawHost}]` : rawHost;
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

// Computed traffic totals & SVG sparkline
const totalTrafficSummary = computed(() => {
  let rx = 0;
  let tx = 0;
  for (const p of serverStatus.value.peers) {
    rx += parseTransferBytes(p.transferRx);
    tx += parseTransferBytes(p.transferTx);
  }
  return { rx, tx };
});

const latestRates = computed(() => {
  const list = trafficHistory.value;
  if (list.length < 2) return null;
  const last = list[list.length - 1]!;
  return { rxBps: last.rxBps, txBps: last.txBps };
});

const sparklinePaths = computed(() => {
  const list = trafficHistory.value;
  if (list.length < 2) return null;
  const w = 140;
  const h = 24;
  const maxRate = Math.max(
    1,
    ...list.map(d => Math.max(d.rxBps, d.txBps))
  );
  const toPoints = (key: 'rxBps' | 'txBps') =>
    list
      .map((d, idx) => {
        const x = ((idx / Math.max(1, list.length - 1)) * w).toFixed(1);
        const y = (h - (d[key] / maxRate) * (h - 2) - 1).toFixed(1);
        return `${x},${y}`;
      })
      .join(' ');
  return { rx: toPoints('rxBps'), tx: toPoints('txBps') };
});

function recordTrafficSample(status: WireguardServerStatus) {
  if (!status.isActive) return;
  let rxTotal = 0;
  let txTotal = 0;
  for (const p of status.peers) {
    rxTotal += parseTransferBytes(p.transferRx);
    txTotal += parseTransferBytes(p.transferTx);
  }
  const now = Date.now();
  const prev = trafficHistory.value[trafficHistory.value.length - 1];
  let rxBps = 0;
  let txBps = 0;
  if (prev && now > prev.ts) {
    const dtSec = (now - prev.ts) / 1000;
    rxBps = Math.max(0, (rxTotal - prev.rxTotal) / dtSec);
    txBps = Math.max(0, (txTotal - prev.txTotal) / dtSec);
  }
  trafficHistory.value.push({ ts: now, rxTotal, txTotal, rxBps, txBps });
  if (trafficHistory.value.length > 20) {
    trafficHistory.value.shift();
  }
}

function stopAutoRefresh() {
  if (autoRefreshTimer) {
    clearInterval(autoRefreshTimer);
    autoRefreshTimer = null;
  }
}

function restartAutoRefresh() {
  stopAutoRefresh();
  if (!props.isOpen || autoRefreshSec.value <= 0) return;
  autoRefreshTimer = setInterval(() => {
    if (
      !props.isOpen ||
      (typeof document !== 'undefined' && document.hidden) ||
      isLoading.value ||
      isSilentRefreshing ||
      isInstalling.value ||
      isOptimizing.value ||
      isActionLoading.value
    ) return;
    refreshStatus(false, true);
  }, autoRefreshSec.value * 1000);
}

watch(autoRefreshSec, () => {
  restartAutoRefresh();
});

function selectInterface(iface: string) {
  if (!isValidWgInterfaceName(iface)) return;
  stopServiceLiveStream();
  stopPeerLiveStream();
  isCreatingInterface.value = false;
  activeInterface.value = iface;
  searchFilter.value = '';
  installLogs.value = '';
  trafficHistory.value = [];
  healthResult.value = null;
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
async function refreshStatus(allowAutoSelect = true, silent = false) {
  if (!props.isOpen || !props.sessionId) return;
  if (silent && isSilentRefreshing) return;
  const reqSeq = ++wgStatusRequestSeq;
  const reqIface = activeInterface.value;
  const reqSession = props.sessionId;
  if (silent) {
    isSilentRefreshing = true;
  } else {
    isLoading.value = true;
    alertMessage.value = null;
  }

  try {
    const cmd = buildWireguardStatusCheckCommand(effSudo.value, undefined, reqIface);
    const out = await execWg(cmd);
    // Drop stale responses if user switched interface or session while in-flight
    if (reqSeq !== wgStatusRequestSeq || reqIface !== activeInterface.value || reqSession !== props.sessionId) {
      return;
    }
    const parsed = parseWireguardStatus(out);
    serverStatus.value = parsed;
    recordTrafficSample(parsed);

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
        if (silent) isSilentRefreshing = false;
        await refreshStatus(false, silent);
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
      if (parsed.mtu) {
        installForm.value.mtu = parsed.mtu;
      }
    }
  } catch (err: any) {
    if (reqSeq !== wgStatusRequestSeq) return;
    if (!silent) {
      alertMessage.value = {
        type: 'error',
        text: `Gagal membaca status: ${err?.message || err}`,
      };
    }
  } finally {
    if (silent) {
      isSilentRefreshing = false;
    } else {
      isLoading.value = false;
    }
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

  let parsedMtu: number | undefined;
  try {
    parsedMtu = normalizeMtu(installForm.value.mtu);
  } catch (err: any) {
    alertMessage.value = {
      type: 'error',
      text: `MTU tidak valid: "${installForm.value.mtu}". Gunakan angka antara 1280–1500 atau kosongkan untuk Auto.`,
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
      mtu: parsedMtu,
      optimizeNetwork: installForm.value.optimizeNetwork,
      isolateClients: installForm.value.isolateClients,
    }, effSudo.value);

    const out = await execWg(script);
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
  if (action === 'stop') {
    const ok = await dialogStore.confirm({
      title: `Hentikan WireGuard (${activeInterface.value})?`,
      description: `Semua koneksi VPN dan peer pada interface ${activeInterface.value} akan terputus sampai service dijalankan kembali.`,
      confirmText: 'Hentikan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  } else if (action === 'restart') {
    const ok = await dialogStore.confirm({
      title: `Restart WireGuard (${activeInterface.value})?`,
      description: `Tunnel VPN pada interface ${activeInterface.value} akan terputus sesaat selama service dimulai ulang.`,
      confirmText: 'Restart',
      cancelText: 'Batal',
      isDestructive: false,
    });
    if (!ok) return;
  }
  isActionLoading.value = true;
  try {
    const cmd = buildServiceControlCommand(action, effSudo.value, undefined, activeInterface.value);
    const out = await execWg(cmd);
    const expected = action === 'start' ? 'WG_STARTED' : action === 'stop' ? 'WG_STOPPED' : 'WG_RESTARTED';
    if (!out.includes(expected)) {
      throw new Error(out.trim() || `Perintah ${action} gagal tanpa konfirmasi.`);
    }
    dialogStore.showToast(`Service WireGuard (${activeInterface.value}) berhasil di-${action}`, 'success');
    await refreshStatus();
  } catch (err: any) {
    dialogStore.showToast(`Gagal ${action} service: ${err?.message || err}`, 'error');
  } finally {
    isActionLoading.value = false;
  }
}

// Open Optimize Network Modal for existing server
function openOptimizeModal() {
  optimizeError.value = '';
  optimizeLogs.value = '';
  optimizeForm.value = {
    mtu: serverStatus.value.mtu ?? 1380,
    applySysctl: true,
    applyMssClamping: true,
    isolateClients: healthResult.value
      ? (healthResult.value.clientIsolationActive ? 'enable' : 'disable')
      : 'unchanged',
  };
  isOptimizeModalOpen.value = true;
}

function closeOptimizeModal() {
  isOptimizeModalOpen.value = false;
}

async function submitOptimizeNetwork() {
  optimizeError.value = '';
  let parsedMtu: number | undefined;
  try {
    parsedMtu = normalizeMtu(optimizeForm.value.mtu);
  } catch {
    optimizeError.value = `MTU tidak valid: "${optimizeForm.value.mtu}". Gunakan angka 1280–1500 atau pilih Biarkan.`;
    return;
  }

  const isolateOpt = optimizeForm.value.isolateClients === 'enable'
    ? true
    : optimizeForm.value.isolateClients === 'disable'
      ? false
      : undefined;

  if (!optimizeForm.value.applySysctl && !optimizeForm.value.applyMssClamping && parsedMtu === undefined && isolateOpt === undefined) {
    optimizeError.value = 'Pilih minimal satu opsi optimasi atau isi nilai MTU.';
    return;
  }

  const confirmed = await dialogStore.confirm({
    title: `Terapkan Optimasi Jaringan (${activeInterface.value})?`,
    description: 'Pengaturan MTU, sysctl (99-wireguard.conf), dan aturan iptables akan diperbarui langsung di server.',
    confirmText: 'Terapkan',
    cancelText: 'Batal',
    isDestructive: false,
  });
  if (!confirmed) return;

  isOptimizing.value = true;
  optimizeLogs.value = `Menerapkan optimasi jaringan pada ${activeInterface.value}...\n`;
  try {
    const script = buildOptimizeWireguardNetworkScript({
      interfaceName: activeInterface.value,
      mtu: parsedMtu,
      hasIpv6: Boolean(serverSubnets.value.ipv6),
      applySysctl: optimizeForm.value.applySysctl,
      applyMssClamping: optimizeForm.value.applyMssClamping,
      isolateClients: isolateOpt,
    }, effSudo.value);

    const out = await execWg(script);
    optimizeLogs.value += out;

    if (out.includes('WG_OPTIMIZE_SUCCESS')) {
      dialogStore.showToast(`Optimasi jaringan (${activeInterface.value}) berhasil diterapkan`, 'success');
      await refreshStatus(false);
    } else {
      optimizeError.value = 'Optimasi selesai dengan peringatan, periksa output server di bawah.';
    }
  } catch (err: any) {
    const msg = `Gagal menerapkan optimasi: ${err?.message || err}`;
    optimizeError.value = msg;
    optimizeLogs.value += `\nError: ${err?.message || err}`;
  } finally {
    isOptimizing.value = false;
  }
}

// Health Check / Diagnostik Koneksi
async function openHealthCheckModal() {
  isHealthModalOpen.value = true;
  await runHealthCheck();
}

function closeHealthModal() {
  isHealthModalOpen.value = false;
}

async function runHealthCheck() {
  isCheckingHealth.value = true;
  try {
    const cmd = buildHealthCheckCommand(
      effSudo.value,
      undefined,
      activeInterface.value,
      serverStatus.value.listenPort || 51820,
      Boolean(serverSubnets.value.ipv6)
    );
    const out = await execWg(cmd);
    healthResult.value = parseHealthCheckOutput(out);
  } catch (err: any) {
    dialogStore.showToast(`Gagal menjalankan diagnostik: ${err?.message || err}`, 'error');
  } finally {
    isCheckingHealth.value = false;
  }
}

// Backup & Restore /etc/wireguard/
async function openBackupModal() {
  isBackupModalOpen.value = true;
  await loadBackups();
}

function closeBackupModal() {
  isBackupModalOpen.value = false;
}

async function loadBackups() {
  isBackupBusy.value = true;
  try {
    const cmd = buildListBackupsCommand(effSudo.value);
    const out = await execWg(cmd);
    backupsList.value = parseBackupList(out);
  } catch (err: any) {
    dialogStore.showToast(`Gagal memuat daftar backup: ${err?.message || err}`, 'error');
  } finally {
    isBackupBusy.value = false;
  }
}

async function createBackup() {
  isBackupBusy.value = true;
  try {
    const cmd = buildCreateBackupCommand(effSudo.value, undefined, backupLabel.value.trim());
    const out = await execWg(cmd);
    if (out.includes('WG_BACKUP_CREATED:')) {
      backupLabel.value = '';
      dialogStore.showToast('Backup /etc/wireguard berhasil dibuat', 'success');
      await loadBackups();
    } else {
      throw new Error(out || 'Output tidak dikenali');
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal membuat backup: ${err?.message || err}`, 'error');
  } finally {
    isBackupBusy.value = false;
  }
}

async function downloadBackup(item: WireguardBackupItem) {
  isBackupBusy.value = true;
  try {
    const cmd = buildDownloadBackupCommand(item.filename, effSudo.value);
    const out = await execWg(cmd);
    const b64 = parseBackupBase64(out);
    if (!b64) throw new Error('Data arsip kosong');
    const binary = atob(b64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    const blob = new Blob([bytes], { type: 'application/gzip' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = item.filename;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
    dialogStore.showToast(`Backup ${item.filename} berhasil diunduh`, 'success');
  } catch (err: any) {
    dialogStore.showToast(`Gagal mengunduh backup: ${err?.message || err}`, 'error');
  } finally {
    isBackupBusy.value = false;
  }
}

async function restoreBackup(item: WireguardBackupItem) {
  const confirmed = await dialogStore.confirm({
    title: 'Restore Backup WireGuard?',
    description: `Mengembalikan /etc/wireguard dari "${item.filename}". Boba otomatis membuat backup pengaman sebelum menimpa konfigurasi dan me-restart ${activeInterface.value}.`,
    confirmText: 'Ya, Restore',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!confirmed) return;

  isBackupBusy.value = true;
  try {
    const cmd = buildRestoreBackupCommand(item.filename, effSudo.value, undefined, activeInterface.value);
    const out = await execWg(cmd);
    if (out.includes('WG_RESTORE_SUCCESS')) {
      dialogStore.showToast(`Restore dari ${item.filename} berhasil`, 'success');
      await loadBackups();
      await refreshStatus(false);
    } else {
      throw new Error(out || 'Restore gagal');
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal restore: ${err?.message || err}`, 'error');
  } finally {
    isBackupBusy.value = false;
  }
}

async function deleteBackup(item: WireguardBackupItem) {
  const confirmed = await dialogStore.confirm({
    title: 'Hapus Backup?',
    description: `Hapus file backup "${item.filename}" dari server?`,
    confirmText: 'Hapus',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!confirmed) return;

  isBackupBusy.value = true;
  try {
    const cmd = buildDeleteBackupCommand(item.filename, effSudo.value);
    const out = await execWg(cmd);
    if (!out.includes('WG_BACKUP_DELETED')) {
      throw new Error(out.trim() || 'Penghapusan backup tidak terkonfirmasi.');
    }
    dialogStore.showToast(`Backup ${item.filename} dihapus`, 'success');
    await loadBackups();
  } catch (err: any) {
    dialogStore.showToast(`Gagal menghapus backup: ${err?.message || err}`, 'error');
  } finally {
    isBackupBusy.value = false;
  }
}

async function handleBackupFileUpload(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = '';
  if (!file) return;
  if (file.size > 5 * 1024 * 1024) {
    dialogStore.showToast('Ukuran arsip terlalu besar (maks. 5 MB)', 'error');
    return;
  }
  const confirmed = await dialogStore.confirm({
    title: 'Restore dari File Lokal?',
    description: `Unggah dan restore "${file.name}" ke /etc/wireguard? Snapshot pengaman akan dibuat otomatis.`,
    confirmText: 'Ya, Restore',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!confirmed) return;

  isBackupBusy.value = true;
  try {
    const buf = new Uint8Array(await file.arrayBuffer());
    let bin = '';
    for (let i = 0; i < buf.length; i++) {
      bin += String.fromCharCode(buf[i]!);
    }
    const b64 = btoa(bin);
    // Upload via SFTP to avoid Linux MAX_ARG_STRLEN (128 KiB) limit on inline base64 commands
    const remoteTmp = `/tmp/boba-wg-restore-${Date.now()}-${Math.random().toString(36).slice(2, 8)}.tar.gz`;
    let out = '';
    let uploadedViaSftp = false;
    try {
      await tauriBridge.sftpUploadBinary(props.sessionId, remoteTmp, b64);
      uploadedViaSftp = true;
    } catch {
      uploadedViaSftp = false;
    }
    if (uploadedViaSftp) {
      const cmd = buildRestoreFromFileCommand(remoteTmp, effSudo.value, undefined, activeInterface.value);
      try {
        out = await execWg(cmd);
      } catch (restoreErr) {
        // Best-effort cleanup if sudo auth failed before remote trap registered
        await tauriBridge.sshExecCommand(props.sessionId, `rm -f '${remoteTmp}'`).catch(() => {});
        throw restoreErr;
      }
    } else {
      // Fallback to inline base64 only for small archives (<= 64 KiB) when SFTP upload is unavailable
      if (buf.length > 64 * 1024) {
        throw new Error('Upload SFTP gagal dan arsip terlalu besar (> 64 KB) untuk fallback inline.');
      }
      const cmd = buildRestoreFromBase64Command(b64, effSudo.value, undefined, activeInterface.value);
      out = await execWg(cmd);
    }
    if (out.includes('WG_RESTORE_SUCCESS')) {
      dialogStore.showToast(`Restore dari "${file.name}" berhasil`, 'success');
      await loadBackups();
      await refreshStatus(false);
    } else {
      throw new Error(out || 'Restore gagal');
    }
  } catch (err: any) {
    dialogStore.showToast(`Gagal restore file: ${err?.message || err}`, 'error');
  } finally {
    isBackupBusy.value = false;
  }
}

// Edit Peer Modal
function openEditPeerModal(peer: WireguardPeer) {
  editingPeer.value = peer;
  editPeerError.value = '';
  editPeerForm.value = {
    name: peer.name,
    allowedIps: peer.allowedIps,
  };
  isEditPeerModalOpen.value = true;
}

function closeEditPeerModal() {
  isEditPeerModalOpen.value = false;
  editingPeer.value = null;
}

async function submitEditPeer() {
  if (!editingPeer.value) return;
  editPeerError.value = '';
  const trimmedName = editPeerForm.value.name.trim();
  if (!trimmedName) {
    editPeerError.value = 'Nama user wajib diisi.';
    return;
  }
  const normalized = editPeerForm.value.allowedIps
    .split(',')
    .map(p => p.trim())
    .filter(Boolean)
    .map(p => (p.includes('/') ? p : (p.includes(':') ? `${p}/128` : `${p}/32`)))
    .join(', ');
  if (!normalized || !isValidWgCidr(normalized)) {
    editPeerError.value = `Format AllowedIPs tidak valid: "${editPeerForm.value.allowedIps}".`;
    return;
  }

  // Check gateway IP & duplicate peer IP conflicts
  const normTokens = normalized.split(',').map(p => p.trim().split('/')[0] || '');
  const gwTokens = serverStatus.value.serverAddress.split(',').map(p => p.trim().split('/')[0] || '');
  const gwConflict = normTokens.find(ip => ip && gwTokens.includes(ip));
  if (gwConflict) {
    editPeerError.value = `IP ${gwConflict} sudah dipakai oleh server (gateway). Pilih IP lain.`;
    return;
  }
  const otherPeers = serverStatus.value.peers.filter(p => p.publicKey !== editingPeer.value!.publicKey);
  const dupPeer = otherPeers.find(p =>
    p.allowedIps.split(',').some(a => normTokens.includes(a.trim().split('/')[0] || ''))
  );
  if (dupPeer) {
    editPeerError.value = `IP bentrok dengan peer "${dupPeer.name}" (${dupPeer.allowedIps}).`;
    return;
  }

  isActionLoading.value = true;
  try {
    const cmd = buildUpdatePeerCommand({
      interfaceName: activeInterface.value,
      publicKey: editingPeer.value.publicKey,
      name: trimmedName,
      allowedIps: normalized,
      isDisabled: editingPeer.value.isDisabled,
    }, effSudo.value);
    const out = await execWg(cmd);
    if (out.includes('WG_UPDATE_PEER_SUCCESS')) {
      dialogStore.showToast(`Peer "${trimmedName}" berhasil diperbarui`, 'success');
      closeEditPeerModal();
      await refreshStatus(false);
    } else {
      throw new Error(out || 'Gagal memperbarui peer');
    }
  } catch (err: any) {
    editPeerError.value = `Gagal memperbarui peer: ${err?.message || err}`;
  } finally {
    isActionLoading.value = false;
  }
}

// Toggle Peer Enable/Disable (Pause without delete)
async function togglePeerEnabled(peer: WireguardPeer) {
  const enable = Boolean(peer.isDisabled);
  if (!enable) {
    const ok = await dialogStore.confirm({
      title: `Nonaktifkan Peer "${peer.name}"?`,
      description: `Koneksi VPN untuk "${peer.name}" (${peer.allowedIps || peer.publicKey.slice(0, 12)}) akan diputus sementara tanpa menghapus config.`,
      confirmText: 'Nonaktifkan',
      cancelText: 'Batal',
      isDestructive: true,
    });
    if (!ok) return;
  }
  isActionLoading.value = true;
  try {
    const cmd = buildTogglePeerEnabledCommand(
      peer.publicKey,
      enable,
      effSudo.value,
      undefined,
      activeInterface.value
    );
    const out = await execWg(cmd);
    const expected = enable ? 'WG_PEER_ENABLED' : 'WG_PEER_DISABLED';
    if (!out.includes(expected)) {
      throw new Error(out.trim() || 'Perubahan status peer tidak terkonfirmasi.');
    }
    dialogStore.showToast(
      enable ? `Peer "${peer.name}" diaktifkan kembali` : `Peer "${peer.name}" dinonaktifkan sementara`,
      'success'
    );
    await refreshStatus(false);
  } catch (err: any) {
    dialogStore.showToast(`Gagal mengubah status peer: ${err?.message || err}`, 'error');
  } finally {
    isActionLoading.value = false;
  }
}

// Rotate Peer Keypair & Regenerate Config/QR
async function rotatePeerKey(peer: WireguardPeer) {
  const confirmed = await dialogStore.confirm({
    title: `Rotate Kunci "${peer.name}"?`,
    description: `Ini akan membuat PrivateKey/PublicKey baru (serta PSK baru jika sebelumnya memakai PSK) untuk "${peer.name}". Config lama di perangkat user akan berhenti bekerja dan perlu di-import/scan ulang.`,
    confirmText: 'Ya, Rotate Kunci',
    cancelText: 'Batal',
    isDestructive: true,
  });
  if (!confirmed) return;

  isActionLoading.value = true;
  try {
    const usePsk = Boolean(peer.presharedKey);
    const cmd = buildRotatePeerKeyCommand({
      interfaceName: activeInterface.value,
      publicKey: peer.publicKey,
      name: peer.name,
      allowedIps: peer.allowedIps,
      usePresharedKey: usePsk,
      isDisabled: peer.isDisabled,
    }, effSudo.value);
    const out = await execWg(cmd);
    const parsed = parseRotatePeerOutput(out);
    if (!parsed) throw new Error(`Output tidak sesuai: ${out}`);

    // Preserve previous routing preference (Full Tunnel / custom AllowedIPs) instead of downgrading to Split Tunnel
    const prevPref = peerRoutingPrefs.value[peer.publicKey];
    if (prevPref) {
      peerRoutingPrefs.value[parsed.clientPublicKey] = prevPref;
      delete peerRoutingPrefs.value[peer.publicKey];
    }

    await refreshStatus(false);
    const configContent = generateClientConfigFile({
      name: parsed.name,
      clientPrivateKey: parsed.clientPrivateKey,
      clientAddress: parsed.clientIp,
      dns: prevPref?.dns || installForm.value.dns || '1.1.1.1, 8.8.8.8',
      serverPublicKey: serverStatus.value.serverPublicKey || 'SERVER_PUB_KEY',
      presharedKey: parsed.presharedKey,
      serverEndpoint: currentEndpoint.value,
      allowedIps: prevPref?.allowedIps || serverSubnets.value.splitAllowedIps,
      mtu: serverStatus.value.mtu,
      persistentKeepalive: prevPref?.keepalive,
    });
    await openConfigModal(parsed.name, configContent);
    dialogStore.showToast(`Kunci "${parsed.name}" berhasil di-rotate`, 'success');
  } catch (err: any) {
    dialogStore.showToast(`Gagal rotate kunci: ${err?.message || err}`, 'error');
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
    customAllowedIps: serverSubnets.value.splitAllowedIps,
    dns: installForm.value.dns || '1.1.1.1, 8.8.8.8',
    usePresharedKey: true,
    mtu: serverStatus.value.mtu ?? 1380,
    persistentKeepalive: 25,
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

  let clientMtu: number | undefined;
  let clientKeepalive: number;
  try {
    clientMtu = normalizeMtu(newUserForm.value.mtu);
  } catch {
    addUserError.value = `MTU client tidak valid: "${newUserForm.value.mtu}". Gunakan angka 1280–1500 atau kosongkan.`;
    return;
  }
  try {
    clientKeepalive = normalizeKeepalive(newUserForm.value.persistentKeepalive, 25);
  } catch {
    addUserError.value = `Keepalive tidak valid: "${newUserForm.value.persistentKeepalive}". Gunakan angka 0–65535.`;
    return;
  }

  let resolvedCustomAllowedIps = '';
  if (newUserForm.value.allowedIpsRouting === 'custom') {
    resolvedCustomAllowedIps = newUserForm.value.customAllowedIps
      .split(',')
      .map(s => s.trim())
      .filter(Boolean)
      .join(', ');
    if (!resolvedCustomAllowedIps || !isValidWgCidr(resolvedCustomAllowedIps)) {
      addUserError.value = `Custom AllowedIPs tidak valid: "${newUserForm.value.customAllowedIps}". Contoh: ${serverSubnets.value.ipv4.networkCidr}, 192.168.1.0/24`;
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
      customAllowedIps: resolvedCustomAllowedIps || undefined,
      usePresharedKey: newUserForm.value.usePresharedKey,
      mtu: clientMtu,
      persistentKeepalive: clientKeepalive,
    }, effSudo.value);

    const out = await execWg(cmd);
    const parsed = parseAddPeerOutput(out);

    if (parsed) {
      isAddUserModalOpen.value = false;
      await refreshStatus();

      // Show generated config viewer
      const serverPubKey = serverStatus.value.serverPublicKey || 'SERVER_PUB_KEY';
      const endpoint = currentEndpoint.value;
      const allowedIps = newUserForm.value.allowedIpsRouting === 'full'
        ? serverSubnets.value.fullAllowedIps
        : newUserForm.value.allowedIpsRouting === 'custom'
          ? resolvedCustomAllowedIps
          : serverSubnets.value.splitAllowedIps;

      peerRoutingPrefs.value[parsed.clientPublicKey] = {
        allowedIps,
        keepalive: clientKeepalive,
        dns: newUserForm.value.dns,
      };

      const configContent = generateClientConfigFile({
        name: parsed.name,
        clientPrivateKey: parsed.clientPrivateKey,
        clientAddress: parsed.clientIp,
        dns: newUserForm.value.dns,
        serverPublicKey: serverPubKey,
        presharedKey: parsed.presharedKey,
        serverEndpoint: endpoint,
        allowedIps,
        mtu: clientMtu,
        persistentKeepalive: clientKeepalive,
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
      const checkCmd = buildResolvePeerConfigCommand(name, effSudo.value);
      const out = await execWg(checkCmd);
      if (out && out.includes('[Interface]') && (out.includes('PrivateKey') || out.includes('Address'))) {
        return out.trim() + '\n';
      }
    } catch {}
  }

  // Fallback to template generator preserving known routing prefs, server subnet, and PSK
  const serverPubKey = serverStatus.value.serverPublicKey || 'SERVER_PUB_KEY';
  const endpoint = currentEndpoint.value;
  const pref = peerRoutingPrefs.value[peer.publicKey];
  return generateClientConfigFile({
    name: peer.name,
    clientPrivateKey: peer.clientPrivateKey || '<MASUKKAN_PRIVATE_KEY_CLIENT_ANDA>',
    clientAddress: peer.allowedIps,
    dns: pref?.dns || installForm.value.dns || '1.1.1.1, 8.8.8.8',
    serverPublicKey: serverPubKey,
    presharedKey: peer.presharedKey,
    serverEndpoint: endpoint,
    allowedIps: pref?.allowedIps || serverSubnets.value.splitAllowedIps,
    mtu: serverStatus.value.mtu,
    persistentKeepalive: pref?.keepalive,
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
  if (configContent.includes('<MASUKKAN_PRIVATE_KEY_CLIENT_ANDA>')) {
    dialogStore.showToast(`Template ${filename} diunduh (PrivateKey perlu diisi manual atau Rotate Kunci)`, 'info');
  } else {
    dialogStore.showToast(`File ${filename} berhasil didownload`, 'success');
  }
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
    const cmd = buildDeletePeerCommand(peer.publicKey, peer.name, effSudo.value, undefined, activeInterface.value);
    const out = await execWg(cmd);
    if (!out.includes('WG_DELETE_PEER_SUCCESS')) {
      throw new Error(out.trim() || 'Penghapusan user tidak terkonfirmasi.');
    }
    delete peerRoutingPrefs.value[peer.publicKey];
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
    const cmd = buildUninstallWireguardScript(effSudo.value, undefined, activeInterface.value);
    const out = await execWg(cmd);
    if (!out.includes('WG_UNINSTALLED_OK')) {
      throw new Error(out.trim() || 'Penghapusan interface tidak terkonfirmasi.');
    }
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
    const cmd = buildWireguardLogsCommand(logsLines.value, effSudo.value, undefined, activeInterface.value);
    const out = await execWg(cmd);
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
  let serviceSudoAutoReplies = 0;
  logsOutput.value = `=== MEMULAI LIVE STREAM SERVICE (journalctl -fu wg-quick@${activeInterface.value}) ===\n`;
  try {
    const cmd = buildWireguardLiveStreamCommand(useSudo.value, '', activeInterface.value);
    const streamId = await tauriBridge.sshStartLogStream(props.sessionId, cmd, 'wireguard:service');
    serviceStreamId = streamId;
    isServiceStreaming.value = true;

    const unChunk = await tauriBridge.onLogStreamChunk(streamId, (chunk: string) => {
      logsOutput.value = appendCappedLog(logsOutput.value, chunk);

      // Strict prompt check & max 1 auto-reply to prevent leaking password into logs or lockout loops
      if (chunk.includes('[sudo] password for')) {
        if (sudoPassword.value.length > 0 && serviceSudoAutoReplies === 0) {
          serviceSudoAutoReplies++;
          tauriBridge.sshWriteLogStream(streamId, `${sudoPassword.value}\n`).catch(() => {});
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
    if (serviceStreamId !== streamId) {
      unChunk();
      return;
    }
    unlistenServiceChunk = unChunk;

    const unEnd = await tauriBridge.onLogStreamEnded(streamId, () => {
      stopServiceLiveStream();
    });
    if (serviceStreamId !== streamId) {
      unEnd();
      return;
    }
    unlistenServiceEnded = unEnd;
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
      effSudo.value,
      undefined,
      serverStatus.value.listenPort || 51820,
      activeInterface.value
    );
    const out = await execWg(cmd);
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
  let peerSudoAutoReplies = 0;
  peerLogsOutput.value = `=== MEMULAI LIVE STREAM KERNEL PEER: ${activeLogPeer.value.name} ===\n`;
  try {
    const cmd = buildPeerLiveStreamCommand(activeLogPeer.value.publicKey, useSudo.value, '', activeInterface.value);
    const streamId = await tauriBridge.sshStartLogStream(props.sessionId, cmd, `wireguard:peer:${activeLogPeer.value.name}`);
    peerStreamId = streamId;
    isPeerStreaming.value = true;

    const unChunk = await tauriBridge.onLogStreamChunk(streamId, (chunk: string) => {
      peerLogsOutput.value = appendCappedLog(peerLogsOutput.value, chunk);

      // Strict prompt check & max 1 auto-reply to prevent leaking password into logs or lockout loops
      if (chunk.includes('[sudo] password for')) {
        if (sudoPassword.value.length > 0 && peerSudoAutoReplies === 0) {
          peerSudoAutoReplies++;
          tauriBridge.sshWriteLogStream(streamId, `${sudoPassword.value}\n`).catch(() => {});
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
    if (peerStreamId !== streamId) {
      unChunk();
      return;
    }
    unlistenPeerChunk = unChunk;

    const unEnd = await tauriBridge.onLogStreamEnded(streamId, () => {
      stopPeerLiveStream();
    });
    if (peerStreamId !== streamId) {
      unEnd();
      return;
    }
    unlistenPeerEnded = unEnd;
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
    const cmd = buildEnableDynamicDebugCommand(effSudo.value);
    await execWg(cmd);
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
  } else if (isHealthModalOpen.value) {
    closeHealthModal();
  } else if (isBackupModalOpen.value) {
    closeBackupModal();
  } else if (isEditPeerModalOpen.value) {
    closeEditPeerModal();
  } else if (isOptimizeModalOpen.value) {
    closeOptimizeModal();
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
        stopAutoRefresh();
        activeInterface.value = 'wg0';
        availableInterfaces.value = [];
        isCreatingInterface.value = false;
        autoRefreshSec.value = 0;
        alertMessage.value = null;
        serverStatus.value = {
          isInstalled: false,
          isActive: false,
          interfaceName: 'wg0',
          serverAddress: '10.99.0.1/24',
          listenPort: 51820,
          peers: [],
        };
        peerRoutingPrefs.value = {};
        isConfigModalOpen.value = false;
        isLogsModalOpen.value = false;
        isPeerLogsModalOpen.value = false;
        isAddUserModalOpen.value = false;
        useSudo.value = props.initialUseSudo ?? (props.sessionConfig?.username !== 'root');
        sudoPassword.value = props.sessionConfig?.password || '';
        installForm.value.interfaceName = 'wg0';
        installForm.value.publicIpOrDomain = props.sessionConfig?.host || '';
        installLogs.value = '';
        optimizeLogs.value = '';
        optimizeError.value = '';
        isOptimizeModalOpen.value = false;
        isHealthModalOpen.value = false;
        healthResult.value = null;
        isBackupModalOpen.value = false;
        backupsList.value = [];
        isEditPeerModalOpen.value = false;
        editingPeer.value = null;
        trafficHistory.value = [];
        searchFilter.value = '';
        addUserError.value = '';
      } else if (props.sessionConfig?.host && !installForm.value.publicIpOrDomain) {
        installForm.value.publicIpOrDomain = props.sessionConfig.host;
      }
      refreshStatus();
      restartAutoRefresh();
    } else {
      window.removeEventListener('keydown', handleKeydown);
      stopServiceLiveStream();
      stopPeerLiveStream();
      stopAutoRefresh();
    }
  },
  { immediate: true }
);

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  stopServiceLiveStream();
  stopPeerLiveStream();
  stopAutoRefresh();
});
</script>
