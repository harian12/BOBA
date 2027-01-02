<template>
  <div class="bg-[#0e1320] border-b border-indigo-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3 shrink-0">
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-white">1. Cara Pakai (Langkah Cepat)</div>
      <p class="text-slate-400 leading-relaxed">
        Klik <strong>+ Profil Baru</strong> (atau <strong>Deteksi dari Aplikasi</strong>), isi path repo Git &amp; branch, lalu sesuaikan step preset. Klik <strong>Pre-flight</strong> untuk cek kondisi repo/disk, lalu klik <strong>Deploy Sekarang</strong> dan pantau log live.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-indigo-300">2. Working Tree Kotor</div>
      <p class="text-slate-400 leading-relaxed">
        Jika pre-flight mendeteksi perubahan lokal belum di-commit, deploy diblokir secara default supaya file editan server tidak tertimpa atau menimbulkan konflik <code class="font-mono text-slate-200">git pull</code>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-amber-300">3. Hati-hati Rollback &amp; Migrasi DB</div>
      <p class="text-slate-400 leading-relaxed">
        Rollback Git mengembalikan kode ke commit lama, tetapi <strong>tidak</strong> otomatis membatalkan migrasi skema database. Pastikan backup DB dibuat sebelum perubahan skema besar.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-emerald-300">4. Lock Anti Double-Deploy</div>
      <p class="text-slate-400 leading-relaxed">
        Setiap eksekusi memakai <code class="font-mono text-slate-200">flock</code> (fallback <code class="font-mono text-slate-200">mkdir</code>) agar dua klik tidak menumpuk build di folder yang sama. Untuk Laravel, mode maintenance otomatis kembali <em>up</em> bila step gagal.
      </p>
    </div>
  </div>
</template>
