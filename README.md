# BOBA - Remote Terminal & Suite SFTP Windows dengan Sinkronisasi Multi-Perangkat

BOBA adalah aplikasi remote terminal & SFTP manager modern untuk Windows dengan sinkronisasi multi-perangkat berbasis **End-to-End Encryption (E2EE Zero-Knowledge)**. Dibangun menggunakan arsitektur desktop Tauri v2 (Rust) dan antarmuka Nuxt 4 / Vue 3.

---

## Daftar Fitur Utama

### 1. BOBA AI Server Copilot & Autonomous Agent (v0.1.4)
- **Multi-Provider AI Terbuka:**
  - Integrasi dengan provider cloud: **OpenAI** (GPT-4o), **Anthropic Claude** (Claude 3.7 / 3.5 Sonnet), **Google Gemini** (Gemini 2.5 Flash), serta **Custom OpenAI-Compatible** (DeepSeek, OpenRouter, Groq, vLLM).
  - Dukungan AI Lokal / Self-Hosted: **Ollama** (`qwen2.5-coder`, `deepseek-r1`, `llama3`).
- **Auto-Fetch Model Dinamis:**
  - Tombol `🔄 Tarik Model` di pengaturan provider otomatis menarik dan menampilkan semua model yang tersedia langsung dari `baseUrl` endpoint.
- **Server Tool-Calling & Security Engine:**
  - `exec_command`: Menjalankan perintah bash di server remote secara aman melalui channel SSH.
  - `read_file`: Membaca konten teks file konfigurasi atau file log server.
  - `write_file`: Menulis / mengubah file konfigurasi dengan preview diff konten & otomatis membuat backup cadangan `<path>.boba.bak`.
  - `list_dir`: Memindai dan menampilkan daftar direktori remote secara terstruktur via SFTP.
  - `inspect_service`: Diagnosa status systemd service & cuplikan journalctl logs secara langsung.
  - `run_security_audit`: Menjalankan audit menyeluruh (konfigurasi SSH, port terbuka, status firewall UFW, cron job persistensi, SUID binaries, dan hak sudoers).
  - `check_auth_failures`: Memindai log otentikasi untuk mendeteksi IP penyerang yang melakukan brute-force SSH.
  - `setup_security_hardening`: Menerapkan baseline keamanan server dengan proteksi anti-lockout SSH, aktivasi firewall UFW, dan fail2ban.
- **Dual Execution & Copilot Mode:**
  - `📋 Mode Plan`: Analisis dan diagnosa read-only (perintah berisiko tinggi dan modifikasi file diblokir).
  - `🔨 Mode Build`: Eksekusi perbaikan, hardening, dan perubahan konfigurasi server.
  - `🛡️ Mode Konfirmasi (Confirm)`: AI meminta persetujuan manual pengguna (`[✓ Jalankan]` / `[✕ Tolak]`) untuk setiap perintah.
  - `⚡ Mode Otomatis (Auto)`: Menjalankan tindakan perbaikan secara otonom (autonomous multi-step loop) dengan SSH lockout safeguard.
- **Runbook Generator (Markdown & Shell Script):**
  - Tombol `📄` pada drawer untuk mengunduh SOP Runbook Markdown (`.md`) dan rangkaian skrip bash yang telah dieksekusi.
- **Background SSH Auto-Connect:**
  - AI dapat mengakses server manapun dari Vault secara otomatis di latar belakang tanpa harus membuka tab terminal terlebih dahulu.
- **Integrasi Konteks & Pintasan:**
  - **Terminal:** Tombol toolbar `✨ Copilot` dan klik kanan context menu: `✨ Ask Copilot (Selection)` / `Diagnose with Copilot`.
  - **SFTP:** Klik kanan file konfigurasi/log: `✨ Analisis dengan AI Copilot`.
  - **Pintasan Global:** Tekan `Ctrl+Shift+A` untuk membuka/menutup drawer samping AI Copilot.

### 2. Terminal SSH Multi-Tab
- **Manajemen Tab**: Buka banyak koneksi SSH secara simultan dalam tab terpisah.
- **Rendering Performa Tinggi**: Menggunakan `@xterm/xterm` dengan akselerasi WebGL dan dynamic canvas sizing (`@xterm/addon-fit`).
- **PTY Rust Backend**: Emulasi terminal penuh via `russh` dengan penanganan resize dinamis dan reconnect otomatis.
- **Clipboard & Pintasan Native**: Mendukung shortcut keyboard `Ctrl+Shift+T` (tab baru), `Ctrl+W` (tutup tab), `Ctrl+Tab` (pindah tab), serta sinkronisasi clipboard native `Ctrl+V` dan copy-on-select.
- **Snippet Runner**: Panel command cepat untuk mengeksekusi snippet script/perintah (misal: cek CPU, disk usage, log tail) langsung ke terminal aktif dengan satu klik.

### 3. Manajer SFTP Dua Panel & Drawer SFTP Khusus
- **Transfer Dua Panel Antar-Sesi**:
  - Transfer dua arah antara **Mesin Lokal ↔ Remote Server**.
  - Transfer langsung antara **Remote Server A ↔ Remote Server B** (Inter-session transfer via buffer memori).
- **Papan Klip Berkas Lengkap (Copy, Cut, Paste)**:
  - Shortcut `Ctrl+C`, `Ctrl+X`, `Ctrl+V`, `Escape`, serta menu konteks dan floating banner.
  - Tampilan visual redup (*opacity-40 italic*) untuk file dalam status dipotong (*Cut*).
  - Pengecekan konflik nama file saat Paste dengan konfirmasi **Timpa (Overwrite)** atau **Lewati (Skip)**.
- **Drag & Drop ke Baris Folder**:
  - Pindahkan file/folder seketika dengan menarik dan melepaskannya langsung ke baris folder tujuan (*Move into folder*).
- **Navigasi Keyboard & Riwayat Folder**:
  - `Enter`: Buka folder yang dipilih atau buka file di editor internal.
  - `Backspace`: Navigasi naik ke folder induk (*Up*).
  - `ArrowUp` / `ArrowDown`: Pindahkan seleksi file aktif di panel yang berfokus.
  - Tombol `◀ Back` dan `▶ Forward` di toolbar serta shortcut `Alt+Left` / `Alt+Right`.
- **Filter Dotfiles & Hitung Ukuran Folder**:
  - Tombol `👁️` di toolbar dan shortcut `Ctrl+H` untuk sembunyikan/tampilkan file berawalan titik (`.env`, `.git`, `.cache`).
  - Klik kanan folder atau klik kolom `<DIR>` untuk menghitung total ukuran folder (`du -sb` via SSH untuk remote, pemindaian rekursif cepat untuk lokal).
- **Dukungan Symlink Direktori**:
  - Direktori symlink di Linux otomatis dikenali sebagai folder dan dapat dinavigasi via klik ganda.
- **Agregat Kecepatan & Auto-Refresh**:
  - Header drawer transfer menampilkan total akumulasi kecepatan (`⚡ X MB/s`) dan perkiraan sisa waktu seluruh antrean (`· ETA`).
  - Auto-refresh otomatis memperbarui daftar file di folder tujuan begitu transfer background selesai.
- **Navigasi Cepat & Markah (Bookmarks)**:
  - Auto-deteksi drive lokal Windows (`C:`, `D:`, `E:`).
  - Shortcut path server cepat (`/var/www`, `/etc`, `/home`, `/root`, `/tmp`, `/var/log`).
  - Fitur **Bookmark Folder (⭐)** untuk menyimpan direktori remote favorit.
- **Editor Teks Terintegrasi**:
  - Edit file remote atau lokal langsung di tab editor tanpa software pihak ketiga.
  - Shortcut penyimpanan `Ctrl+S` dengan sinkronisasi otomatis ke remote SFTP.
- **Operasi Berkas Lengkap**:
  - Upload dan download batch / folder rekursif.
  - Drag and drop transfer file/folder antar panel dan dari Windows File Explorer.
  - Manajemen izin akses (dialog Chmod dengan mode oktal dan simbolik `rwx`).
  - Ekstraksi arsip remote (`.tar.gz`, `.tar.bz2`, `.zip`, `.tar`) dan pembuatan arsip langsung di server.
  - Ubah nama (Rename), buat file/folder baru, dan hapus batch dengan modal konfirmasi.
- **Drawer SFTP Samping**: Drawer SFTP terintegrasi di samping terminal SSH aktif untuk transfer file cepat tanpa membuka tab SFTP terpisah.

### 4. Hierarki Sesi & Folder (Tampilan Pohon)
- **Pengorganisasian Folder**: Kelompokkan sesi SSH ke dalam folder tanpa batas.
- **Drag & Drop Andal**: Pengorganisasian sesi dan pengurutan ulang folder menggunakan pointer-based drag-and-drop yang stabil di Windows WebView2.
- **State Folder Sesi-Saja**: Lipatan folder hanya berlaku selama aplikasi terbuka. Setelah restart semua folder kembali terbuka, dan status lipatan tidak pernah disimpan ke vault maupun ke storage lokal.
- **Menu Konteks Klik Kanan**:
  - Buka terminal SSH atau SFTP Manager langsung dari sesi.
  - Cut / Paste sesi antar folder.
  - Rename dan Delete folder/sesi dengan mudah.
- **Pencarian & Filter Waktu Nyata**: Pencarian cepat sesi berdasarkan nama atau alamat host.

### 5. Proteksi Kunci SSH & Keamanan Kredensial
- **Dukungan Kredensial Fleksibel**: Otentikasi sesi via Password atau SSH Private Key.
- **Impor Kunci Beragam Format**: Mendukung format OpenSSH, PEM, RSA, Ed25519, dan ECDSA baik via file picker maupun paste manual teks kunci.
- **Proteksi Master Password**: Akses melihat private key di proteksi data dilindungi verifikasi master password.

### 6. Sinkronisasi E2EE Zero-Knowledge & Keamanan
- **Derivasi Kunci Argon2id**: Master Password di-hash secara lokal di perangkat menggunakan Argon2id dan salt unik per pengguna.
- **Enkripsi AES-256-GCM / ChaCha20-Poly1305**: Seluruh data (sesi, host, username, kredensial, SSH keys, snippets) dienkripsi sebelum disimpan di disk lokal atau dikirim ke cloud.
- **Sinkronisasi Cloud Zero-Knowledge**: Server sinkronisasi tidak memiliki akses ke master password maupun kunci enkripsi. Server hanya menyimpan ciphertext terenkripsi.
- **Perpanjangan Sesi Otomatis (Refresh Token)**: Login Cloud Sync memakai JWT yang diperpanjang otomatis lewat refresh token rotasi single-use saat token akses kedaluwarsa, sehingga tidak perlu login ulang manual selama refresh token masih berlaku.
- **Resolusi Konflik Multi-Perangkat**: Sinkronisasi otomatis berbasis timestamp versi data saat aplikasi dibuka atau tersambung ke jaringan.
- **Kunci / Buka Proteksi Data**: Fitur kunci manual, tombol `Lock` di top bar, dan pintasan `Ctrl+Shift+L`.
- **Ubah Master Password**: Ubah master password dengan re-enkripsi penuh seluruh payload data secara lokal.

### 7. Manajer Docker & Container (v0.2.7, diperluas di v0.2.80)
- **Lima Tab Inventaris**: `Containers`, `Images`, `Volumes`, `Networks`, dan `Stacks` (Docker Compose), masing-masing lengkap dengan konfirmasi hapus dan penghitung jumlah.
- **Kontrol Siklus Hidup Container**: `Start`, `Stop`, dan `Restart` langsung dari tabel, dengan dialog konfirmasi untuk aksi yang mengganggu.
- **Log Viewer Container**: Buka log tiap container dengan pilihan jumlah baris (`Tail`), aksi salin, dan analisis log langsung oleh AI Copilot (disanitasi otomatis lewat `sanitizeLogsForAi`).
- **Shell Interaktif**: Buka shell di dalam container tanpa harus keluar dari BOBA.
- **Docker Compose & Stack Manager (`Stacks`)**:
  - Deteksi otomatis stack Compose v2/v1 dengan filter path kustom yang tersimpan per host.
  - Aksi lifecycle stack (`Up`, `Up --build`, `Pull`, `Restart`, `Stop`, `Down` dengan opsi `--volumes` default mati) melalui live stream output yang tetap hidup saat berpindah tab (`v-show`).
  - Editor modal `compose.yaml` dan `.env` lengkap dengan 5 preset (`Nginx Static Web`, `PostgreSQL 16`, `Redis 7 Cache`, `WordPress + MariaDB`, `Node.js / Generic App`), validasi sebelum simpan, penulisan bertahap (*chunked staging*), izin `chmod 600` untuk `.env` beserta backup `.boba.bak`, dan rollback otomatis bila penulisan pasangan file gagal.
  - Log viewer per stack atau per service dengan filter, live stream, penyalinan, dan analisa log AI Copilot yang telah disanitasi.
  - Pemeriksaan update image per stack dengan dukungan multi-arch dan pengosongan cache otomatis setelah aksi `pull`/`up`.
- **Deteksi Akses Docker & Mode Sudo**: Pemindaian inventaris (digabung dalam 1 perintah SSH) otomatis mencoba tanpa `sudo` lalu jatuh ke `sudo -n`. Bila Docker hanya dapat diakses sebagai root, aplikasi menawarkan tombol untuk mengaktifkan mode sudo serta input password sudo tersembunyi (dikirim lewat stdin / prompt nonce, tidak pernah lewat argumen command).
- **Dukungan Path Docker Non-Standar**: Pencarian biner di `command -v`, `/usr/bin`, `/usr/local/bin`, dan `/snap/bin` agar instalasi Snap dan instalasi kustom tetap terdeteksi.

### 8. Server Monitoring & Apps & Log Viewer (v0.2.8)
- **Jendela Monitoring Terpisah**: Dibuka sebagai window Tauri tersendiri dari tab terminal, sehingga dashboard yang dibiarkan terbuka tidak ikut terputus oleh idle timeout terminal.
- **Metrik Real-time**: CPU, RAM, Swap, Disk, Uptime, dan Load Average dengan sparkline 60 titik, tooltip hover, label waktu, dan tabel Top 10 proses yang bisa diurutkan berdasarkan CPU atau MEM.
- **Load Average Relatif terhadap Core**: Load dinilai dibanding jumlah core, karena load 2 itu longgar pada server 16 core namun sudah jenuh pada server single-core. Keterkangnya disajikan dalam bahasa alami (Normal, Mulai penuh, Bebani, Kritis) beserta arah trennya, bukan angka mentah saja.
- **Pita Peringatan Per Sumber Daya**: Ambang bertingkat untuk CPU, RAM, Swap, dan Disk membuat kartu KPI berubah warna dan memunculkan banner gabungan. Swap dinilai lebih awal (25% sudah berstatus perlu perhatian) karena swap terpakai menandakan tekanan memori. Disk 95% penuh tidak lagi tampil sebagai angka hijau yang tenang.
- **Notifikasi Eskalasi**: Notifikasi desktop berbunyi hanya saat sebuah sumber daya berpindah pita atau mulai pulih, dengan jeda 90 detik per sumber daya, sehingga tidak membanjir setiap polling.
- **Diagnosa AI Kesehatan Server**: Analisis dilayani AI Copilot dengan data yang sudah dibaca (rata-rata dan puncak CPU, load terhadap jumlah core, seluruh proses, daftar ambang terlampaui) dan hasilnya ditampilkan inline di jendela monitoring.
- **Penemuan Aplikasi Otomatis**: Pendeteksian aplikasi dari **PM2**, **Docker**, **systemd**, dan **document root** (`/var/www`, `/srv/http`, `/usr/share/nginx/html`). Pemindaian document root mengenali Laravel, WordPress, Django, Next.js, Nuxt, Symfony, PHP, dan Node.js. Pemindaian ini penting karena instalasi Laravel atau WordPress tidak memiliki proses PM2 maupun unit systemd, sehingga sebelumnya tidak pernah terlihat.
- **Log Viewer Langsung**: Snapshot awal (pilihan 100/200/500/1000 baris) lalu live tail streaming, pencarian log, penghitung baris baru, jeda, bersihkan, salin, word wrap, auto-follow, dan tombol *Log terbaru*.
- **Reconnect Cerdas**: Koneksi log yang putus mencoba menyambung ulang dengan exponential backoff (1/2/4/8/15 detik, maksimum 5 percobaan) dan menampilkan status `LIVE`, `RECONNECT x/5`, atau `PUTUS`.
- **Dukungan Multi-Format PM2**: Parser menoleransi output array JSON (PM2 3/4) maupun JSON Lines (PM2 5+), kebisingan ANSI dan CRLF, serta memungkinkan pembacaan log PSQL, termasuk mode stdout/stderr.
- **Path Log PM2 yang Akurat**: Path log diambil dari metadata daemon (`pm_out_log_path` / `pm_err_log_path`) alih-alih menebak `~/.pm2/logs/<name>-out.log`, karena file ecosystem bisa menamai log berbeda.
- **Analisa Log dengan AI**: Baris log yang mencurigakan dikirim ke AI Copilot untuk dianalisa, termasuk jumlah error dan warning pada log tersebut.
- **Batas Keamanan Stream**: Maksimal 3 live stream aktif, dan setiap stream memakai channel SSH khusus yang tidak di-*detach*, sehingga otomatis berhenti saat jendela ditutup dan tidak meninggalkan proses `tail` yatim di server.

### 9. WireGuard VPN Manager (v0.2.25, diperluas di v0.2.76–v0.2.77)
- **Instalasi & Konfigurasi Otomatis WireGuard Server**: Pemasangan paket WireGuard (`apt`/`dnf`/`yum`/`pacman`/`zypper`/`apk`), aktivasi IP forwarding (`net.ipv4.ip_forward=1`, dan IPv6 jika dual-stack), konfigurasi NAT iptables, pembukaan port firewall UDP, serta aktivasi service `wg-quick@<interface>`.
- **Dukungan Multi-Interface & Deteksi Mode Client/Server**: Mendeteksi interface yang ada di server (`wg0`, `wg1`, dst.) dan menandai apakah interface bersifat **Server** atau **Client**. Jika server sudah terhubung sebagai client ke VPN lain, pengguna dapat membuat **Interface Server Baru** dengan subnet & port UDP berbeda tanpa mengganggu koneksi lama.
- **Panduan Penggunaan Pemula di UI**: Tombol **Panduan** di header membuka panduan ringkas berbahasa Indonesia yang menjelaskan cara menambah perangkat, perbedaan Split vs Full Tunnel, fungsi tombol server/peer, rekomendasi MTU/Keepalive, dan penggunaan `sudo`.
- **Manajemen User / Peer Lengkap**:
  - Penambahan user/client baru dengan kalkulasi otomatis IP subnet IPv4/IPv6 yang belum terpakai (termasuk PresharedKey/PSK opsional).
  - Pilihan mode rute trafik: **Split Tunnel**, **Full Tunnel**, atau **Custom AllowedIPs (CIDR)**.
  - **Edit** nama/AllowedIPs peer secara langsung, **Pause/Resume** peer tanpa menghapus (`# WG_DISABLED_BEGIN` / `# WG_DISABLED_END`), **Rotate Key** (membuat ulang keypair & QR Code/config), serta **Hapus** peer (termasuk peer yang sedang nonaktif).
- **Generator Config (.conf) & QR Code**: Pratinjau isi konfigurasi client, tombol salin ke clipboard, unduhan file `.conf`, serta tampilan QR Code untuk impor langsung di aplikasi WireGuard Windows, macOS, Android, atau iOS.
- **Optimasi Kestabilan Jaringan & Isolasi Client**:
  - Pengaturan **MTU** (`1280`–`1500`, default preset `1380`) dan **PersistentKeepalive** (`0`–`65535`, default `25` detik).
  - Tuning kernel sysctl (buffer UDP 25 MB, `tcp_mtu_probing=1`, loose `rp_filter=2`, serta BBR+`fq` otomatis jika didukung kernel) dan aturan `TCPMSS --clamp-mss-to-pmtu` idempoten. *(Catatan: pada server yang sudah terpasang sebelumnya, aturan `TCPMSS` lewat tombol **Optimasi** berlaku langsung tetapi tidak otomatis disuntikkan ke blok `PostUp` lama.)*
  - Opsi **Isolasi antar client** (`FORWARD -i <iface> -o <iface> -j DROP`) untuk memblokir komunikasi langsung antar peer.
- **Diagnostik Koneksi (Health Check)**: Memeriksa IPv4/IPv6 forwarding, socket UDP listen, status port firewall (UFW/firewalld), NAT MASQUERADE, aturan FORWARD, TCPMSS, MTU aktif, TCP congestion control, `rmem_max`, `tcp_mtu_probing`, dan status isolasi client.
- **Backup & Restore**: Membuat snapshot `.tar.gz` di `/etc/wireguard/backups`, mengunduh backup ke komputer lokal, menghapus snapshot, serta melakukan restore (dari server maupun unggahan lokal) lengkap dengan validasi path arsip dan snapshot pengaman otomatis sebelum restore.
- **Monitoring, Sparkline & Live Stream Log**:
  - Pemantauan endpoint, handshake terakhir, status online/idle/nonaktif, akumulasi transfer Rx/Tx, pilihan **Auto-Refresh** (Off / 5d / 10d), dan grafik sparkline trafik Rx/Tx.
  - Live streaming log service (`journalctl -fu wg-quick@<interface>`) dan aktivitas handshake/packet per peer dengan opsi aktivasi dynamic debug.

### 10. Direct Database Migration (Server A → Server B) (v0.2.63)
- **Streaming Memori Langsung Tanpa File Dump Sementara**: Memigrasikan database antar koneksi same-engine (**MySQL/MariaDB**, **PostgreSQL**, dan **SQLite**) secara langsung dari server sumber ke server target melalui bounded channel di memori.
- **Jendela Migrasi Terpisah**: Dibuka sebagai window Tauri tersendiri (`DatabaseMigrateWindow`) dari tombol **Migrasi** pada tab DBMS aktif, lengkap dengan pilihan database sumber, koneksi target, pemeriksaan koneksi target level server, serta opsi pembuatan database target otomatis (`createTargetDb`).
- **Objek yang Didukung**: Tabel, data, view (dan materialized view PostgreSQL), trigger, routine/function/procedure, serta event MySQL/MariaDB.
- **Kontrol Mode Data & Konflik**: Mendukung mode data dan strategi konflik (`drop_recreate`, `truncate`, `append`, `append_ignore`, serta `skip_existing` untuk objek yang sudah ada). Pada mode `data_only`, tab non-tabel dan opsi `drop_recreate` dinonaktifkan otomatis.
- **Penanganan Aman Lintas Engine**:
  - **MySQL/MariaDB**: Penghapusan klausa `DEFINER` yang sadar komentar/quote/versioned comment, penulisan ulang referensi skema pada view ke database target, mempertahankan `@@SESSION.sql_mode` eksisting sambil menambahkan `NO_AUTO_VALUE_ON_ZERO`, validasi identifier charset/collation saat `CREATE DATABASE`, serta retry otomatis untuk error transien pada mode `drop_recreate`/`truncate`.
  - **PostgreSQL**: Pembuatan ulang deferred index dan foreign key setelah pemuatan data, reset sequence via `setval` berbasis `MAX()`, dukungan `GENERATED ... VIRTUAL/STORED`, constraint `EXCLUDE`, serta pengecualian tabel partisi (`relkind = 'p'` / `relispartition`) dengan peringatan eksplisit.
  - **SQLite**: Pemuatan data satu transaksi atomik per tabel, penanganan teks berisi byte NUL (`\0`), sinkronisasi `sqlite_sequence`, pengecualian tabel virtual (FTS/R-Tree) dan shadow table dengan peringatan, serta `PRAGMA foreign_key_check` opsional pasca-migrasi.
- **Jeda, Lanjutkan, Batalkan & Riwayat Job**: Mendukung Pause, Resume berbasis state persisten (menyimpan tabel/DDL/deferred index/FK yang selesai), Cancel dengan penjaga epoch/urutan event agar status lama tidak menimpa status baru, serta progress tertimbang real-time dan log ter-throttle.

### 11. Integrasi Antigravity CLI Resmi via ACP pada AI Copilot (v0.2.73)
- **Deteksi Otomatis & Daftar Model Dinamis**: Tombol **Auto-Scan** di Pengaturan Provider memindai binary resmi `agy` secara paralel bersama OpenCode dan Ollama, lalu menarik daftar model aktif dari `agy models` tanpa membaca file kredensial atau token OAuth.
- **Mode Resmi Agent Client Protocol (`agy acp --stdio`)**: Terhubung langsung ke runtime resmi Antigravity menggunakan protokol ACP standar per thread chat (tanpa proxy HTTP/OpenAI-compatible dan tanpa loop tool eksternal).
- **Pembatasan Keamanan Lokal & MCP Server BOBA (v0.2.74)**: Sesi ACP dijalankan di direktori kerja sandbox terisolasi (`boba-antigravity-acp`) dengan kapabilitas `fs` dan `terminal` dinonaktifkan serta setiap izin aksi lokal laptop ditolak otomatis (`cancelled`). Tool server remote/database BOBA (`get_system_metrics`, `exec_command`, `read_file`, `list_dir`, `inspect_service`, `run_security_audit`, `check_auth_failures`, `db_*`, dll.) diekspos lewat server MCP HTTP loopback (`127.0.0.1:0` dengan Bearer token acak) sehingga `agy` dapat menganalisis data server aktual secara langsung sambil tetap melewati guard `Plan/Build`, `Confirm/Auto`, dan kebijakan keamanan BOBA.
- **Pembatalan & Manajemen Sesi**: Mendukung pembatalan stream (`session/cancel`) termasuk pembatalan sebelum prompt dikirim, penutupan sesi otomatis saat thread dihapus/dibersihkan, penutupan sesi ephemeral di background setelah respon selesai, serta batas cache LRU 20 sesi thread aktif.

### 12. Tampilkan Password SSH dengan Verifikasi Vault (v0.2.76)
- **Proteksi Reveal Password di Edit Sesi**: Pada modal tambah/edit sesi SSH (`NewSessionModal.vue`), field password dilengkapi tombol lihat/sembunyikan. Saat mengedit sesi yang sudah memiliki password tersimpan, aplikasi meminta verifikasi **Master Password Vault** terlebih dahulu (`Verifikasi Vault`) sebelum menampilkan password asli atau menyalinnya ke clipboard.
- **Otomatis Disembunyikan Kembali**: Password otomatis kembali tersembunyi saat modal ditutup atau dibuka ulang.

### 13. Fail2ban Manager (v0.2.78)
- **Modal Khusus di Menu Security & Context Menu Terminal**: Dapat diakses dari dropdown **Security -> Fail2ban Manager** atau klik kanan di terminal SSH (`Fail2banManagerModal.vue`). Mendukung mode `sudo` + password dan **Auto-Refresh** (Off / 5 detik / 10 detik).
- **Instalasi & Kontrol Service Lintas Distro**: Deteksi otomatis status instalasi, versi, backend log (`systemd` vs `auto`), pilihan `banaction` (`ufw`, `iptables-nft`, `iptables-multiport`, `nftables-multiport`, `firewallcmd-*`), installer 1-klik (`apt`, `dnf`/`yum`, `apk`, `pacman`), serta kontrol `Start`, `Stop`, `Restart`, `Reload`, dan `Uji Config` (`fail2ban-client -t`).
- **Penyimpanan Hybrid Drop-in Aman & Rollback Otomatis**: Pengaturan `[DEFAULT]` ditulis ke `/etc/fail2ban/jail.local` sambil mempertahankan jail manual di bawahnya, sedangkan jail dari UI ditulis ke `/etc/fail2ban/jail.d/99-boba-<jail>.local`. Setiap penulisan file dikirim lewat base64, diuji dengan `fail2ban-client -t`, dan otomatis di-rollback jika invalid.
- **Katalog 20 Preset Jail & Builder Custom**: Mencakup **SSH & Sistem** (`sshd`, `recidive`), **Web Server** (`nginx-http-auth`, `nginx-botsearch`, `nginx-limit-req`, `nginx-bad-request`, `nginx-forbidden`, `apache-auth`, `apache-badbots`, `apache-noscript`, `apache-overflows`, `apache-nohome`, `apache-botsearch`), **Database** (`mysqld-auth`, `postgresql`), **Mail** (`postfix`, `postfix-sasl`, `dovecot`), dan **FTP** (`vsftpd`, `proftpd`), lengkap dengan deteksi filter/logpath di server dan template filter untuk preset yang belum tersedia bawaan distro.
- **Manajemen Banned IPs & Proteksi Anti-Lockout**: Daftar IP ter-ban lintas jail, ban manual, unban 1-klik, unban semua per jail/global, tombol whitelist ke `ignoreip`, serta deteksi IP koneksi SSH saat ini (`$SSH_CLIENT`) dengan tombol 1-klik **Whitelist IP Saya**.
- **Editor Custom Filter (`filter.d`), Raw Config, Log & Backup**: Editor file `.conf`/`.local` lengkap dengan **Uji Regex Live** (`fail2ban-regex`), editor **Raw Config** untuk `jail.local` dan `jail.d/*`, viewer log Fail2ban, serta backup/restore `tar.gz` (`/var/backups/boba-fail2ban`) dengan path guard ketat.
- **Panduan Penggunaan Pemula**: Tombol **Panduan** di header membuka panduan berbahasa Indonesia berisi alur kerja Fail2ban, langkah aman anti-lockout, arti parameter (`bantime`, `findtime`, `maxretry`, `ignoreip`, `backend`, `banaction`), rekomendasi preset awal, serta tips uji regex dan troubleshooting.

### 14. Reverse Proxy & SSL Manager (v0.2.80)
- **Modal Khusus di Menu Toolbar, Context Menu Terminal & Network/SSL**: Diakses dari **Reverse Proxy & SSL** di tab terminal, klik kanan terminal, atau shortcut dari modal Network & SSL (`ReverseProxyModal.vue`). Mendukung mode `sudo -n`, input password sudo, dan penanda `SUDO_REQUIRED` bila autentikasi diperlukan.
- **Lima Tab Manajemen**: `Sites / Vhost`, `SSL & Certbot`, `Raw Config`, `Logs`, dan `Backup`, lengkap dengan tombol **Panduan** berbahasa Indonesia di header.
- **Dukungan Nginx & Caddy Lintas Distro**: Mengenali 3 layout Nginx (`debian` `sites-available`, `conf.d`, dan Alpine 3.14+ `http.d`) serta blok Caddy terkelola BOBA, dengan filter situs (`Semua`, `Aktif`, `Nonaktif`, `HTTPS`, `BOBA`).
- **Form Visual 4 Mode Site**: `Reverse Proxy`, `Static Site`, `PHP-FPM`, dan `Redirect`, lengkap dengan deteksi saran upstream lokal (termasuk IPv6/IPv4-mapped), `location ~ /\.(?!well-known).*` agar challenge Certbot tidak terblokir, WebSocket `$boba_conn`, serta `proxy_ssl_server_name on;` untuk upstream HTTPS.
- **SSL & Certbot**: Pemasangan paket Certbot saja (*install-only*), penerbitan sertifikat, status masa berlaku/`TEST_CERT`/`Expired`, dan skip otomatis pemeriksaan Certbot saat auto-refresh senyap agar lebih ringan.
- **Editor Raw Config, Penulisan Atomik & Reload Jujur**: Pembacaan dan penyimpanan file konfigurasi memakai *chunked base64 staging* + `umask 077` + `mktemp` + pelestarian izin/owner dan validasi config sebelum reload. Jika validasi lolos tetapi reload service gagal, aplikasi memunculkan penanda kegagalan reload secara jujur (`PROXY_RELOAD_FAILED`).
- **Logs & Analisa AI Tersanitasi**: Viewer log error/akses yang mengirimkan cuplikan log ke AI Copilot setelah disanitasi oleh `sanitizeLogsForAi()`.
- **Backup & Restore Aman**: Snapshot konfigurasi di `/var/backups/boba-proxy` (catatan: direktori `/etc/letsencrypt` tidak termasuk di dalam arsip backup) dengan validasi ketat arsip `tar` yang memblokir file spesial dan mengizinkan hanya symlink sah Nginx (`sites-enabled/` dan `modules-enabled/`).

### 15. ProxyJump, Fleet Overview & Broadcast Command (v0.2.81)
- **ProxyJump / Bastion Host (Maksimal 3 Hop)**: Setiap sesi SSH di `NewSessionModal.vue` dapat memilih jump host dari Vault. Mendukung deteksi siklus/loop, preview rantai koneksi, verifikasi host key di setiap hop, serta resolusi otomatis di terminal, SFTP dua panel, AI background SSH, dan DB tunnel.
- **Tab Fleet Overview (`FleetOverviewTab.vue`)**: Menampilkan status online/offline/auth error, latency, CPU, RAM, Disk, Load, dan sisa hari SSL (dari cache lokal) lintas server dengan pemindaian paralel terbatas (maksimal 4 koneksi, 2 per bastion), opsi auto-scan, filter folder/status, dan ekspor CSV.
- **Broadcast Command Multi-Exec (`BroadcastCommandModal.vue`)**: Menjalankan satu perintah non-interaktif ke banyak server sekaligus melalui channel `exec` terisolasi dengan batas konkurensi (`1-5`), timeout (`10-300` detik), mode sudo lewat stdin (`sudo -S -p ''`), opsi `Stop saat error`, ulangi host yang gagal, deteksi perintah berisiko yang meminta ketik `JALANKAN`, serta salin laporan Markdown.

### 16. Security Log Analyzer & Timeline (v0.2.81)
- **Analisis Log Multi-Sumber (`SecurityLogAnalyzerModal.vue`)**: Memindai log SSH Auth, Web Access, Web Error, Fail2ban, UFW, dan Kernel (OOM Kill) untuk rentang `1 Jam`, `24 Jam`, atau `7 Hari` (`1000`/`2000`/`5000` baris per sumber) dengan normalisasi alamat IPv4-mapped IPv6 (`::ffff:`).
- **Ringkasan Ancaman, Timeline & Audit Login**: Menghitung skor ancaman per IP penyerang, menampilkan timeline kejadian terfilter per sumber/level, daftar login SSH sukses (password vs publickey), serta path web probe/error teratas beserta saran preset Fail2ban.
- **Aksi Cepat & Proteksi Anti-Lockout**: Mendukung ban/unban Fail2ban per IP, ban batch risiko tinggi (skor >= 40, publik, bukan IP Anda/whitelist) dengan progres real-time dan pencegahan klik ganda, blokir UFW, ekspor CSV/Markdown, serta analisa AI.

### 17. Pusat Backup & Restore Terjadwal (v0.2.81)
- **Backup Otomatis 24/7 via Cron Server (`BackupCenterModal.vue`)**: Mendukung sumber `Files / Folder`, `MySQL / MariaDB`, `PostgreSQL`, dan `SQLite` dengan penjadwalan cron server, lock anti-overlap (`flock` atau fallback `mkdir`), serta dukungan path non-root (`$HOME/.boba-backup`) maupun root (`/var/backups/boba-center`).
- **Enkripsi, Target Storage & Secret Aman**: Enkripsi opsional `AES-256-CBC PBKDF2` lewat `openssl`, target penyimpanan lokal atau **S3 / Cloudflare R2** (`rclone` / `aws` CLI), serta penyimpanan password DB/passphrase/`rclone.conf` di file mode `0600` (tidak pernah lewat argumen CLI). Retensi otomatis (`keepLast` / `keepDays`) hanya dijalankan setelah backup dan upload selesai sukses.
- **Arsip, Verifikasi & Restore Staging**: Menampilkan daftar arsip lokal/remote, uji koneksi target, verifikasi integritas arsip (`tar -tvzf` dengan pemblokiran path traversal/symlink/device node), dan restore aman ke folder staging acak di `/tmp/boba-restore-<jobId>-XXXXXX` tanpa menimpa file produksi.

### 18. App Deploy Profiles (v0.2.81)
- **Profil Deploy Terenkripsi di Vault (`DeployProfilesModal.vue`)**: Menyimpan profil deploy per server di Vault E2EE (ikut Cloud Sync) dengan 7 preset stack: `Laravel`, `Next.js`, `Nuxt`, `Node.js / Bun API`, `Django`, `Docker Compose`, dan `Custom`, plus fitur deteksi otomatis dari aplikasi yang berjalan.
- **Pre-flight & Pipeline Live Stream**: Memeriksa keberadaan folder, ruang disk, status repo Git, dan working tree kotor sebelum deploy. Eksekusi script dibungkus *chunked base64 staging* dengan lock per UID + cek symlink, tracker status per step lintas chunk PTY, health check HTTP opsional, peringatan perintah berisiko, dan analisa log error via AI tersanitasi.
- **Riwayat & Rollback Git**: Menyimpan riwayat deploy lokal per sesi dan menyediakan rollback ke commit SHA tertentu (melewati step `git pull` dan `migrate`) dengan konfirmasi eksplisit terkait skema database.

### 19. Encrypted `.env` & Config Diff (v0.2.81)
- **Safe Mode Masked & Verifikasi Vault (`EnvConfigDiffModal.vue`)**: Nilai sensitif `.env` selalu disamarkan secara default. Membuka nilai asli atau editor memerlukan verifikasi Master Password / PIN Vault terlebih dahulu dan otomatis dibersihkan saat modal ditutup atau Vault terkunci.
- **Scan, Diff, Linter & Snapshot Vault**: Memindai file `.env*` di server, membandingkan live `.env` terhadap `.env.example` atau snapshot terenkripsi di Vault, menjalankan audit statis (`WEBROOT_EXPOSURE`, `PROD_DEBUG_ENABLED`, key duplikat, key kurang, dll.), serta mengirim hanya metadata lint ke AI Copilot (tanpa nilai rahasia).
- **Penulisan Atomik Aman**: Batas ukuran file 128 KB dengan peringatan pemotongan, deteksi perubahan belum di-push saat menutup/berpindah file, konfirmasi khusus bila mengosongkan file atau menghapus >5 key, backup `.boba.bak` mode `0600`, dan pelestarian permission/owner file asli.

### 20. Alerting Webhook & Server Watcher 24/7 (v0.2.81)
- **Desktop Relay dengan OS Keyring (`AlertWebhookModal.vue`)**: Mendukung channel `Telegram Bot`, `Discord Webhook`, `Slack Webhook`, dan `Generic JSON Webhook` dengan secret tersimpan di **OS Keyring** (bukan plaintext di disk). Terintegrasi dengan notifikasi eskalasi dan recovery di jendela Server Monitoring dengan cache konfigurasi 15 detik.
- **Server Watcher 24/7 via Cron**: Memasang script `/bin/sh` mandiri (`/usr/local/lib/boba-watcher/watch.sh`) di server yang memantau Disk, RAM, CPU, Load Ratio, lonjakan banned Fail2ban, kegagalan terakhir Backup Center, service systemd, container Docker, dan masa berlaku SSL (dengan dukungan BusyBox `timeout -t 5` dan fallback Python untuk tanggal sertifikat). Token/URL dibaca dari `/etc/boba-watcher/secret.env` mode `0600` dan diteruskan ke `curl -K -` lewat stdin sehingga tidak tampil di `ps aux` maupun crontab.

---

## Arsitektur & Teknologi

| Komponen | Teknologi |
| --- | --- |
| **Desktop Shell** | Tauri v2 (Rust) |
| **SSH & SFTP Engine** | `russh` & `russh-sftp` (Pure Async Rust) |
| **Crypto Core** | `argon2`, `aes-gcm`, `chacha20poly1305` |
| **Frontend Framework** | Nuxt 4 (SPA Mode), Vue 3, TypeScript |
| **State Management** | Pinia (`@pinia/nuxt`) |
| **UI & Styling** | Tailwind CSS, Lucide Icons |
| **Terminal Core** | `@xterm/xterm`, `@xterm/addon-fit`, `@xterm/addon-webgl` |
| **Backend Sync Server** | Hono, SQLite / LibSQL (`@libsql/client`), Drizzle ORM |

---

## Panduan Menjalankan

### Persyaratan Sistem
- Node.js 18+ & npm
- Rust & Cargo (MSRV 1.77+)
- Windows Build Tools (C++ runtime & WiX Toolset v3 untuk build installer MSI)

### 1. Menjalankan Server Sinkronisasi (Opsional)
```bash
npm run dev:server
# Berjalan di http://localhost:8787
```

### 2. Menjalankan Klien Desktop (Mode Pengembangan)
```bash
npm run dev:desktop
```

### 3. Membangun (Build) Installer Produksi Windows
```bash
npm run build:desktop
```
Output file installer `.exe` (NSIS) dan `.msi` (WiX) akan tersedia di:
`apps/desktop/src-tauri/target/release/bundle/`
