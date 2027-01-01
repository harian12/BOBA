<template>
  <div class="bg-[#0e121b] border-b border-emerald-900/40 px-4 sm:px-5 py-4 text-xs text-slate-300 space-y-3 shrink-0 max-h-[42vh] overflow-y-auto">
    <div class="flex items-start justify-between gap-3">
      <div class="flex items-center gap-2">
        <div class="w-7 h-7 rounded-lg bg-emerald-950/70 border border-emerald-700/50 flex items-center justify-center shrink-0">
          <Icon icon="lucide:book-open" class="w-4 h-4 text-emerald-400" />
        </div>
        <div>
          <h3 class="text-xs font-bold text-emerald-300">Panduan Penggunaan Fail2ban Manager</h3>
          <p class="text-[11px] text-slate-400">Ringkasan cepat agar aman dipakai bahkan jika Anda baru pertama kali mengenal Fail2ban.</p>
        </div>
      </div>
      <button
        @click="$emit('close')"
        class="h-7 px-2.5 rounded-lg bg-[#1a2030] hover:bg-[#242c42] border border-[#2d364d] text-slate-300 text-[11px] transition cursor-pointer shrink-0"
      >
        Tutup
      </button>
    </div>

    <!-- 3 Step Overview -->
    <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
      <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-1">
        <div class="flex items-center gap-1.5 font-semibold text-emerald-300 text-[11px]">
          <Icon icon="lucide:shield-check" class="w-3.5 h-3.5" />
          <span>1. Cara Kerja Fail2ban</span>
        </div>
        <p class="text-[11px] text-slate-400 leading-relaxed">
          Fail2ban memantau log server (SSH, Nginx, Apache, dll). Jika satu IP gagal login atau memicu error mencurigakan melebihi batas <code class="text-slate-200">maxretry</code> dalam rentang <code class="text-slate-200">findtime</code>, IP itu otomatis diblokir selama <code class="text-slate-200">bantime</code>.
        </p>
      </div>
      <div class="bg-[#121622] border border-amber-800/40 rounded-lg p-3 space-y-1">
        <div class="flex items-center gap-1.5 font-semibold text-amber-300 text-[11px]">
          <Icon icon="lucide:alert-triangle" class="w-3.5 h-3.5" />
          <span>2. Langkah Aman Anti-Lockout</span>
        </div>
        <p class="text-[11px] text-slate-400 leading-relaxed">
          Sebelum mengaktifkan jail <code class="text-slate-200">sshd</code>, buka tab <strong class="text-slate-200">Config [DEFAULT]</strong> dan klik <strong class="text-slate-200">Tambahkan IP Saya</strong> ke <code class="text-slate-200">ignoreip</code>. Setiap perubahan dari UI otomatis diuji dengan <code class="text-slate-200">fail2ban-client -t</code> dan di-rollback jika invalid.
        </p>
      </div>
      <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-1">
        <div class="flex items-center gap-1.5 font-semibold text-blue-300 text-[11px]">
          <Icon icon="lucide:layers" class="w-3.5 h-3.5" />
          <span>3. File Konfigurasi Aman</span>
        </div>
        <p class="text-[11px] text-slate-400 leading-relaxed">
          UI tidak pernah menimpa <code class="text-slate-200">jail.conf</code> bawaan distro. Pengaturan global ditulis ke <code class="text-slate-200">jail.local</code> dan tiap jail dari UI ditulis ke <code class="text-slate-200">jail.d/99-boba-*.local</code> agar aman saat update paket Linux.
        </p>
      </div>
    </div>

    <!-- Glossary Table -->
    <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-2">
      <div class="text-[11px] font-semibold text-slate-200 flex items-center gap-1.5">
        <Icon icon="lucide:list-checks" class="w-3.5 h-3.5 text-emerald-400" />
        <span>Arti Parameter Penting</span>
      </div>
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-x-4 gap-y-2 text-[11px]">
        <div>
          <code class="text-emerald-300 font-semibold">bantime</code>
          <p class="text-slate-400">Lama IP diblokir. Contoh: <code class="text-slate-300">10m</code>, <code class="text-slate-300">1h</code>, <code class="text-slate-300">1d</code>, atau <code class="text-slate-300">-1</code> (permanen).</p>
        </div>
        <div>
          <code class="text-emerald-300 font-semibold">findtime</code>
          <p class="text-slate-400">Rentang waktu hitung kesalahan. Jika melebihi maxretry dalam rentang ini, IP diban.</p>
        </div>
        <div>
          <code class="text-emerald-300 font-semibold">maxretry</code>
          <p class="text-slate-400">Jumlah maksimal gagal sebelum diblokir (umumnya 3-5 untuk SSH).</p>
        </div>
        <div>
          <code class="text-emerald-300 font-semibold">ignoreip</code>
          <p class="text-slate-400">Daftar IP/CIDR whitelist yang tidak pernah diblokir (pisahkan dengan spasi).</p>
        </div>
        <div>
          <code class="text-emerald-300 font-semibold">backend</code>
          <p class="text-slate-400">Sumber pembacaan log. Pilih <code class="text-slate-300">systemd</code> di Ubuntu 24+/Debian 12+, atau <code class="text-slate-300">auto</code> untuk file log biasa.</p>
        </div>
        <div>
          <code class="text-emerald-300 font-semibold">banaction</code>
          <p class="text-slate-400">Firewall yang dipakai memblokir IP: <code class="text-slate-300">ufw</code>, <code class="text-slate-300">iptables-nft</code>, <code class="text-slate-300">nftables-multiport</code>, atau <code class="text-slate-300">firewallcmd-rich-rules</code>.</p>
        </div>
      </div>
    </div>

    <!-- Presets & Tips -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-2.5 text-[11px]">
      <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-1.5">
        <div class="font-semibold text-slate-200 flex items-center gap-1.5">
          <Icon icon="lucide:sparkles" class="w-3.5 h-3.5 text-blue-400" />
          <span>Rekomendasi Preset Awal</span>
        </div>
        <ul class="space-y-1 text-slate-400 list-disc list-inside">
          <li><strong class="text-slate-200">Semua server:</strong> aktifkan <code class="text-slate-300">sshd</code> + <code class="text-slate-300">recidive</code> (ban panjang untuk penyerang bandel).</li>
          <li><strong class="text-slate-200">Web Nginx/Apache:</strong> aktifkan <code class="text-slate-300">nginx-botsearch</code> / <code class="text-slate-300">apache-botsearch</code> dan <code class="text-slate-300">http-auth</code> jika memakai login.</li>
          <li><strong class="text-slate-200">Database & Mail:</strong> aktifkan hanya jika service memang terpasang dan lognya ada.</li>
        </ul>
      </div>
      <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-1.5">
        <div class="font-semibold text-slate-200 flex items-center gap-1.5">
          <Icon icon="lucide:wrench" class="w-3.5 h-3.5 text-amber-400" />
          <span>Uji Filter & Troubleshooting</span>
        </div>
        <ul class="space-y-1 text-slate-400 list-disc list-inside">
          <li>Jika jail gagal jalan, cek apakah <strong class="text-slate-200">logpath</strong> benar-benar ada di server (atau pakai <code class="text-slate-300">systemd</code> untuk SSH/Mail).</li>
          <li>Di tab <strong class="text-slate-200">Filters (filter.d)</strong>, klik <strong class="text-slate-200">Uji Regex</strong> (<code class="text-slate-300">fail2ban-regex</code>) untuk memastikan pola cocok dengan log asli.</li>
          <li>Selalu buat <strong class="text-slate-200">Backup</strong> di tab Log & Backup sebelum mengubah Raw Config secara besar-besaran.</li>
        </ul>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { Icon } from '@iconify/vue';

defineEmits<{
  (e: 'close'): void;
}>();
</script>
