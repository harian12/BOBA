<template>
  <div class="bg-[#0e1320] border-b border-teal-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3 shrink-0">
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-white">1. Cara Pakai (Langkah Cepat)</div>
      <p class="text-slate-400 leading-relaxed">
        Klik <strong>Scan</strong> (ikut memindai folder yang diketik di input kiri atas) atau ketik path lengkap file (mis. <code class="font-mono text-slate-200">/var/www/app/.env</code>) lalu klik <strong>Baca</strong>. Setelah termuat, cek tab <strong>Diff</strong>, <strong>Linter</strong>, dan <strong>Edit &amp; Push</strong>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-teal-300">2. Safe Masking &amp; Verifikasi Vault</div>
      <p class="text-slate-400 leading-relaxed">
        Secara default semua nilai rahasia disamarkan (<code class="font-mono text-slate-200">••••••••</code>) agar aman saat berbagi layar. Klik <strong>Buka Nilai</strong> dan verifikasi Master Password Vault untuk melihat atau mengedit isi asli.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-cyan-300">3. Snapshot Terenkripsi (E2EE)</div>
      <p class="text-slate-400 leading-relaxed">
        Snapshot <code class="font-mono text-slate-200">.env</code> disimpan di dalam Vault terenkripsi (AES-256-GCM), otomatis ikut Cloud Sync tanpa pernah terbaca server sync, dengan batas ukuran 128 KB.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-amber-300">4. Push Atomik &amp; Permission Aman</div>
      <p class="text-slate-400 leading-relaxed">
        Saat push ke server, BOBA otomatis membuat backup <code class="font-mono text-slate-200">.boba.bak.*</code> mode <code class="font-mono text-emerald-300">0600</code> dan mempertahankan permission/owner asli file <code class="font-mono text-slate-200">.env</code>.
      </p>
    </div>
  </div>
</template>
