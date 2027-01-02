<template>
  <div class="bg-[#0e121b] border-b border-cyan-900/40 px-4 sm:px-5 py-4 text-xs text-slate-300 space-y-3 shrink-0 max-h-[42vh] overflow-y-auto">
    <div class="flex items-start justify-between gap-3">
      <div class="flex items-center gap-2">
        <div class="w-7 h-7 rounded-lg bg-cyan-950/70 border border-cyan-700/50 flex items-center justify-center shrink-0">
          <Icon icon="lucide:book-open" class="w-4 h-4 text-cyan-400" />
        </div>
        <div>
          <h3 class="text-xs font-bold text-cyan-300">Panduan Penggunaan Reverse Proxy & SSL Manager</h3>
          <p class="text-[11px] text-slate-400">Ringkasan praktis agar aman mengelola domain, upstream aplikasi, dan HTTPS Let's Encrypt.</p>
        </div>
      </div>
      <button
        @click="$emit('close')"
        class="h-7 px-2.5 rounded-lg bg-[#1a2030] hover:bg-[#242c42] border border-[#2d364d] text-slate-300 text-[11px] transition cursor-pointer shrink-0"
      >
        Tutup
      </button>
    </div>

    <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
      <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-1">
        <div class="flex items-center gap-1.5 font-semibold text-cyan-300 text-[11px]">
          <Icon icon="lucide:route" class="w-3.5 h-3.5" />
          <span>1. Apa itu Reverse Proxy?</span>
        </div>
        <p class="text-[11px] text-slate-400 leading-relaxed">
          Reverse proxy menerima trafik domain di port <code class="text-slate-200">80/443</code> lalu meneruskannya ke aplikasi lokal (misal PM2 atau Docker di <code class="text-slate-200">127.0.0.1:3000</code>), file statis, atau PHP-FPM tanpa membuka port aplikasi ke publik.
        </p>
      </div>
      <div class="bg-[#121622] border border-emerald-800/40 rounded-lg p-3 space-y-1">
        <div class="flex items-center gap-1.5 font-semibold text-emerald-300 text-[11px]">
          <Icon icon="lucide:shield-check" class="w-3.5 h-3.5" />
          <span>2. Zero-Broken-Reload</span>
        </div>
        <p class="text-[11px] text-slate-400 leading-relaxed">
          Setiap simpan, nonaktif, hapus, atau restore otomatis membuat cadangan, menguji konfigurasi dengan <code class="text-slate-200">nginx -t</code> / <code class="text-slate-200">caddy validate</code>, dan <strong class="text-slate-200">langsung rollback</strong> jika ditemukan error sintaks.
        </p>
      </div>
      <div class="bg-[#121622] border border-amber-800/40 rounded-lg p-3 space-y-1">
        <div class="flex items-center gap-1.5 font-semibold text-amber-300 text-[11px]">
          <Icon icon="lucide:lock" class="w-3.5 h-3.5" />
          <span>3. Syarat SSL Let's Encrypt</span>
        </div>
        <p class="text-[11px] text-slate-400 leading-relaxed">
          Sebelum menekan <strong class="text-slate-200">Terbitkan SSL</strong> di Certbot, pastikan record DNS <code class="text-slate-200">A/AAAA</code> domain sudah mengarah ke IP server ini dan port <code class="text-slate-200">80 &amp; 443</code> terbuka di firewall. Gunakan opsi <strong class="text-slate-200">Staging</strong> untuk uji coba agar tidak terkena limit.
        </p>
      </div>
    </div>

    <div class="bg-[#121622] border border-[#262c3d] rounded-lg p-3 space-y-2">
      <div class="text-[11px] font-semibold text-slate-200 flex items-center gap-1.5">
        <Icon icon="lucide:sliders" class="w-3.5 h-3.5 text-cyan-400" />
        <span>Arti Opsi &amp; Perbedaan Engine</span>
      </div>
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-x-4 gap-y-2 text-[11px]">
        <div>
          <code class="text-cyan-300 font-semibold">Nginx vs Caddy</code>
          <p class="text-slate-400">Nginx paling umum dan fleksibel (SSL lewat Certbot). Caddy lebih ringkas dan menerbitkan/memperbarui HTTPS secara otomatis.</p>
        </div>
        <div>
          <code class="text-cyan-300 font-semibold">WebSocket</code>
          <p class="text-slate-400">Aktifkan untuk aplikasi real-time (Socket.io, Vite HMR, n8n, panel admin live log). Caddy mendukungnya otomatis.</p>
        </div>
        <div>
          <code class="text-cyan-300 font-semibold">client_max_body_size</code>
          <p class="text-slate-400">Batas ukuran upload HTTP (mis. <code class="text-slate-300">50m</code> atau <code class="text-slate-300">100m</code>). Naikkan jika upload file sering gagal error <code class="text-slate-300">413</code>.</p>
        </div>
        <div>
          <code class="text-cyan-300 font-semibold">Security Headers</code>
          <p class="text-slate-400">Menambah <code class="text-slate-300">X-Frame-Options</code>, <code class="text-slate-300">X-Content-Type-Options</code>, dan <code class="text-slate-300">Referrer-Policy</code> untuk proteksi dasar browser.</p>
        </div>
        <div>
          <code class="text-cyan-300 font-semibold">Wildcard (*.domain)</code>
          <p class="text-slate-400">Certbot HTTP-01 tidak mendukung wildcard. Gunakan DNS-01 secara manual atau Caddy dengan plugin DNS provider.</p>
        </div>
        <div>
          <code class="text-cyan-300 font-semibold">Mode sudo</code>
          <p class="text-slate-400">Bila login non-root, aktifkan centang <code class="text-slate-300">sudo</code>. Password dikirim aman lewat stdin SSH, tidak ditulis ke argumen perintah.</p>
        </div>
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
