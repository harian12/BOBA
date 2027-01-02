<template>
  <div class="bg-[#0e1320] border-b border-amber-800/40 px-4 py-3 text-[11px] text-slate-300 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-3 shrink-0">
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-white">1. Cara Pakai (Langkah Cepat)</div>
      <p class="text-slate-400 leading-relaxed">
        Untuk alert saat BOBA terbuka, tambahkan bot/webhook di tab <strong>Channel Desktop</strong> lalu klik <strong>Kirim Uji</strong>. Untuk pemantauan 24/7 walau laptop mati, buka dari tab SSH aktif lalu atur di tab <strong>Watcher Server 24/7</strong>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-sky-300">2. Bot Telegram (@BotFather)</div>
      <p class="text-slate-400 leading-relaxed">
        Chat <code class="font-mono text-slate-200">@BotFather</code> -&gt; ketik <code class="font-mono text-slate-200">/newbot</code> -&gt; salin Bot Token. Kirim 1 pesan ke bot Anda, lalu ambil <code class="font-mono text-slate-200">chat_id</code> lewat <code class="font-mono text-slate-200">@userinfobot</code> atau <code class="font-mono text-slate-200">getUpdates</code>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-indigo-300">3. Discord Webhook</div>
      <p class="text-slate-400 leading-relaxed">
        Buka <em>Server Settings -&gt; Integrations -&gt; Webhooks -&gt; New Webhook</em>, pilih channel alert, lalu salin URL <code class="font-mono text-slate-200">https://discord.com/api/webhooks/...</code>.
      </p>
    </div>
    <div class="bg-[#12192b] border border-[#22304c] rounded-lg p-2.5 space-y-1">
      <div class="font-semibold text-emerald-300">4. Desktop Relay vs Watcher 24/7</div>
      <p class="text-slate-400 leading-relaxed">
        <strong>Channel Desktop</strong> menyimpan token di OS Keyring dan aktif saat BOBA terbuka. <strong>Watcher Server</strong> berjalan 24/7 via cron (secret file <code class="font-mono text-emerald-300">0600</code>, dikirim lewat <code class="font-mono text-slate-200">curl -K -</code> agar aman dari <code class="font-mono text-slate-200">ps aux</code>).
      </p>
    </div>
  </div>
</template>
