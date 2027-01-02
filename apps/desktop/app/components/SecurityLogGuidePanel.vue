<template>
  <div class="bg-[#0e1320] border-b border-rose-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3 shrink-0">
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-white">1. Cara Pakai (Langkah Cepat)</div>
      <p class="text-slate-400 leading-relaxed">
        Pilih rentang waktu (<code class="font-mono text-slate-200">1j</code> / <code class="font-mono text-slate-200">24j</code> / <code class="font-mono text-slate-200">7h</code>), centang <strong>sudo</strong> bila bukan login root, lalu klik <strong>Pindai</strong>. Cek tab <strong>Top Penyerang</strong> dan <strong>Timeline</strong>, lalu blokir IP berbahaya atau klik <strong>Analisa AI</strong>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-emerald-300">2. Cara Membaca Skor Ancaman (0-100)</div>
      <p class="text-slate-400 leading-relaxed">
        Skor tinggi berarti IP tersebut sering gagal login SSH, mencoba username acak (<code class="font-mono text-slate-200">admin</code>, <code class="font-mono text-slate-200">ubuntu</code>), atau memindai file rahasia seperti <code class="font-mono text-amber-300">/.env</code> dan <code class="font-mono text-amber-300">/wp-login.php</code>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-amber-300">3. Hindari Salah Blokir IP Sendiri</div>
      <p class="text-slate-400 leading-relaxed">
        BOBA otomatis mendeteksi IP koneksi SSH Anda (<code class="font-mono text-slate-200">$SSH_CLIENT</code>), IP loopback, dan daftar <code class="font-mono text-slate-200">ignoreip</code> Fail2ban agar tombol Ban/UFW terkunci dan Anda tidak terputus dari server.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-cyan-300">4. Fail2ban vs Blokir UFW</div>
      <p class="text-slate-400 leading-relaxed">
        <strong>Ban Fail2ban</strong> bersifat sementara (sesuai <code class="font-mono text-slate-200">bantime</code> jail) dan cocok untuk serangan harian. <strong>Blokir UFW</strong> memutus akses permanen sampai rule dihapus di menu Firewall &amp; Ports.
      </p>
    </div>
  </div>
</template>
