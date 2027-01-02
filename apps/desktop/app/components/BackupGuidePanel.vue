<template>
  <div class="bg-[#0e1320] border-b border-amber-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3 shrink-0">
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-white">1. Cara Pakai (Langkah Cepat)</div>
      <p class="text-slate-400 leading-relaxed">
        Opsional: tambahkan S3/R2 di tab <strong>Storage</strong>. Lalu buka tab <strong>Jobs</strong> -&gt; <strong>+ Tambah Job Backup</strong> (file, SQLite, MySQL, atau PostgreSQL) -&gt; uji dengan <strong>Jalankan Sekarang</strong> -&gt; verifikasi hasilnya di tab <strong>Arsip</strong>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-amber-300">2. Aturan Emas Backup 3-2-1</div>
      <p class="text-slate-400 leading-relaxed">
        Simpan minimal <strong>3 salinan</strong> data, pada <strong>2 media</strong> berbeda (disk server + S3/R2), dan <strong>1 salinan di luar server</strong> (off-site). Backup yang hanya di disk VPS akan hilang jika VPS bermasalah.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-cyan-300">3. Cloudflare R2 (Gratis Egress)</div>
      <p class="text-slate-400 leading-relaxed">
        Buat bucket R2 di dashboard Cloudflare, lalu buat API Token (Object Read &amp; Write). Endpoint berformat <code class="font-mono text-slate-200">https://&lt;account&gt;.r2.cloudflarestorage.com</code> dan region <code class="font-mono text-slate-200">auto</code>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-emerald-300">4. Uji Restore &amp; Simpan Passphrase</div>
      <p class="text-slate-400 leading-relaxed">
        Selalu uji tombol <strong>Verifikasi</strong> dan restore ke folder staging secara berkala. Jika enkripsi aktif, simpan salinan passphrase di luar server (password manager/Vault).
      </p>
    </div>
  </div>
</template>
