<template>
  <div class="bg-[#0e1320] border-b border-teal-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-3 gap-3 shrink-0">
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-teal-300">1. Safe Masking &amp; Verifikasi Vault</div>
      <p class="text-slate-400 leading-relaxed">
        Secara default semua nilai rahasia disamarkan (<code class="font-mono text-slate-200">••••••••</code>) agar aman saat berbagi layar. Klik <strong>Buka Nilai</strong> dan verifikasi Master Password Vault untuk melihat atau mengedit isi asli.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-cyan-300">2. Snapshot Terenkripsi (E2EE)</div>
      <p class="text-slate-400 leading-relaxed">
        Snapshot <code class="font-mono text-slate-200">.env</code> disimpan di dalam Vault terenkripsi (AES-256-GCM), otomatis ikut Cloud Sync tanpa pernah terbaca server sync, dengan batas ukuran 128 KB.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-amber-300">3. Push Atomik &amp; Permission Aman</div>
      <p class="text-slate-400 leading-relaxed">
        Saat push ke server, BOBA otomatis membuat backup <code class="font-mono text-slate-200">.boba.bak.*</code> mode <code class="font-mono text-emerald-300">0600</code> dan mempertahankan permission/owner asli file <code class="font-mono text-slate-200">.env</code>.
      </p>
    </div>
  </div>
</template>
