# Panduan Alur Push, Build Bundle, & Auto-Updater Release BOBA

Dokumen ini berisi SOP dan alur lengkap untuk menaikkan versi, mem-build bundle desktop, menandatangani binary (*signing*), membuat Git tag, dan mempublikasikan release ke GitHub agar fitur **Cek Pembaruan (Auto-Updater)** di aplikasi dapat memverifikasi *signature minisign* dan memasang update.

---

## 1. Naikkan Versi (Version Bump)
Ubah versi di 3 file konfigurasi utama secara seragam:
1. `apps/desktop/package.json` -> `"version": "x.y.z"`
2. `apps/desktop/src-tauri/Cargo.toml` -> `version = "x.y.z"`
3. `apps/desktop/src-tauri/tauri.conf.json` -> `"version": "x.y.z"`

---

## 2. Verifikasi Kualitas Kode
Sebelum melakukan build, jalankan pemeriksaan tipe data dan pengujian:
```bash
bun run typecheck:desktop
bun run test:desktop
```

---

## 3. Kompilasi & Build Bundle Installer
Bangun binary installer produksi Windows:
```bash
bun run build:desktop
```
File installer `.exe` yang dihasilkan akan berada di:
`apps/desktop/src-tauri/target/release/bundle/nsis/BOBA_<version>_x64-setup.exe`

---

## 4. Tandatangani Binary (*Signing Minisign Signature*)
Tauri updater **wajib** memverifikasi tanda tangan digital (*minisign signature*). Konfigurasi private key dan password diambil dari file `apps/desktop/src-tauri/.env`:

```powershell
# Baca konfigurasi dari .env
$envContent = Get-Content "D:\MYP\BOBA\apps\desktop\src-tauri\.env"
$keyPath = ($envContent | Where-Object { $_ -match "^TAURI_SIGNING_PRIVATE_KEY=(.*)$" } | ForEach-Object { $matches[1].Trim() })
$password = ($envContent | Where-Object { $_ -match "^TAURI_SIGNING_PRIVATE_KEY_PASSWORD=(.*)$" } | ForEach-Object { $matches[1].Trim() })

$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -Raw $keyPath).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $password

bun run --cwd apps/desktop tauri signer sign "D:\MYP\BOBA\apps\desktop\src-tauri\target\release\bundle\nsis\BOBA_<version>_x64-setup.exe"
```
Perintah ini akan menghasilkan file signature di:
`apps/desktop/src-tauri/target/release/bundle/nsis/BOBA_<version>_x64-setup.exe.sig`

---

## 5. Commit, Push ke Main, & Buat Git Tag
Commit perubahan versi, push ke branch `main`, dan buat tag rilis:
```bash
git add apps/desktop/package.json apps/desktop/src-tauri/Cargo.lock apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/tauri.conf.json
git commit -m "chore(release): bump version to vx.y.z"
git push origin main
git tag -a vx.y.z -m "Release vx.y.z"
git push origin vx.y.z
```

---

## 6. Publikasikan GitHub Release & Auto-Updater Manifest (`latest.json`)
Auto-updater Tauri mengecek pembaruan dari URL:
`https://github.com/harian12/BOBA/releases/latest/download/latest.json`

Gunakan script PowerShell berikut untuk membuat Release dan mengunggah binary serta `latest.json` yang berisi signature valid:

```powershell
$version = "x.y.z"
$tag = "vx.y.z"
$repo = "harian12/BOBA"
$installerPath = "apps/desktop/src-tauri/target/release/bundle/nsis/BOBA_${version}_x64-setup.exe"
$sigPath = "$installerPath.sig"

# 1. Ambil token GitHub dari credential manager lokal
$gitCred = "protocol=https`nhost=github.com`n" | git credential fill
$tokenLine = ($gitCred -split "`n") | Where-Object { $_ -like "password=*" }
$token = $tokenLine.Substring(9).Trim()

$headers = @{
    "Authorization" = "token $token"
    "User-Agent" = "BOBA-Release-Script"
    "Accept" = "application/vnd.github.v3+json"
}

# 2. Buat GitHub Release
$body = @{
    tag_name = $tag
    name = "BOBA $tag"
    body = "Release $tag"
    draft = $false
    prerelease = $false
} | ConvertTo-Json

$release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases" -Method Post -Headers $headers -Body $body -ContentType "application/json"

# 3. Upload Binary Installer (.exe)
$uploadUrl = $release.upload_url.Replace("{?name,label}", "?name=BOBA_${version}_x64-setup.exe")
$fileBytes = [System.IO.File]::ReadAllBytes((Resolve-Path $installerPath))
$uploadHeaders = @{
    "Authorization" = "token $token"
    "User-Agent" = "BOBA-Release-Script"
    "Content-Type" = "application/octet-stream"
}
Invoke-RestMethod -Uri $uploadUrl -Method Post -Headers $uploadHeaders -Body $fileBytes

# 4. Upload latest.json Manifest untuk Auto-Updater (dengan minisign signature)
$signature = (Get-Content -Raw (Resolve-Path $sigPath)).Trim()
$latestJson = @{
    version = $version
    notes = "Release $tag"
    pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = @{
        "windows-x86_64" = @{
            signature = $signature
            url = "https://github.com/$repo/releases/download/$tag/BOBA_${version}_x64-setup.exe"
        }
    }
} | ConvertTo-Json -Depth 5

$uploadManifestUrl = $release.upload_url.Replace("{?name,label}", "?name=latest.json")
$jsonBytes = [System.Text.Encoding]::UTF8.GetBytes($latestJson)
$manifestHeaders = @{
    "Authorization" = "token $token"
    "User-Agent" = "BOBA-Release-Script"
    "Content-Type" = "application/json"
}
Invoke-RestMethod -Uri $uploadManifestUrl -Method Post -Headers $manifestHeaders -Body $jsonBytes

# 5. Hapus Folder Target (Hemat Disk Setelah Berhasil Diunggah)
Remove-Item -Recurse -Force "apps\desktop\src-tauri\target"
```

### Pembersihan Otomatis Folder Target
Setelah installer `.exe` dan `latest.json` selesai diunggah ke GitHub Release, **wajib langsung hapus folder `apps/desktop/src-tauri/target`**. Cache kompilasi Rust berukuran sangat besar (mencapai puluhan GB) dan tidak diperlukan lagi setelah rilis berhasil dipublikasikan.

### WAJIB: Kirim Body sebagai Byte UTF-8

Windows PowerShell 5.1 mengirim body `Invoke-RestMethod` yang berupa **string** memakai code page ANSI warisan, bukan UTF-8. Akibatnya setiap karakter non-ASCII rusak, dan GitHub menolak payload dengan `400 Problems parsing JSON`.

Bukan masalah pada `ConvertTo-Json`; JSON-nya sendiri valid. Gejalanya mudah salah didiagnosis karena error-nya menyebut JSON, padahal yang rusak adalah encoding-nya.

Karena itu **body apa pun yang bisa memuat teks non-ASCII harus dikirim sebagai byte**, sama seperti `latest.json` di atas:

```powershell
# SALAH: string body, karakter non-ASCII akan rusak
Invoke-RestMethod -Uri $uri -Method Post -Headers $headers -Body $json -ContentType "application/json"

# BENAR: byte UTF-8 eksplisit
$bytes = [System.Text.Encoding]::UTF8.GetBytes($json)
Invoke-RestMethod -Uri $uri -Method Post -Headers $headers -Body $bytes -ContentType "application/json; charset=utf-8"
```

Berlaku untuk:
- `body` saat membuat GitHub Release (`POST /releases`)
- `body` saat memperbaiki release yang sudah ada (`PATCH /releases/{id}`)
- `latest.json`

### WAJIB: `latest.json` Harus UTF-8 Tanpa BOM (`no BOM`)
`tauri-plugin-updater` mem-parsing `latest.json` memakai `serde_json`, yang akan gagal (`expected value at line 1 column 1`) jika ada byte UTF-8 BOM (`EF BB BF`) di awal file. Akibatnya updater native gagal dan UI hanya menampilkan fallback *"Pembaruan otomatis tidak tersedia"*.

Selalu tulis dan verifikasi `latest.json` tanpa BOM (misal di PowerShell pakai `New-Object System.Text.UTF8Encoding($false)`, dan pastikan byte pertama adalah `7B` / `{`):

```powershell
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText("latest.json", $jsonText, $utf8NoBom)
```

### Memo: Hindari Em-Dash pada File Commit

Untuk-notes yang dibaca manusia, pakai `-` (hyphen) dan bukan em-dash. Em-dash (`—`) sering tersaji sebagai mojibake (`â€"`) ketika file commit ditulis lewat `Set-Content` atau `Add-Content` dari PowerShell, karena encoding file yang diasumsikan berbeda dengan encoding yang sebenarnya.

Kalau karakter rusak sudah telanjur ter-push ke commit yang sudah ditag, memperbaikinya butuh `git commit --amend` plus `git tag -f` dan `git push --force-with-lease`. Itu menimpa riwayat publik, jadi **tanyakan dulu** sebelum dilakukan.

Setelah menulis pesan commit, periksa sekilas:

```powershell
$notes = [System.IO.File]::ReadAllText("path\commit-msg.txt")
if ($notes -match "[^\x00-\x7E]") { "ADA karakter non-ASCII, periksa" }
```

---

## 7. Bahasa Dokumentasi Releases

Dokumentasi yang dilihat pengguna **wajib ditulis dalam Bahasa Indonesia**. Ini mencakup:

| Dokumen | Bahasa | Lokasi |
| --- | --- | --- |
| **Release Notes GitHub** | Bahasa Indonesia | Body dari GitHub Release |
| **README** | Bahasa Indonesia | `README.md` |
| **Pesan commit** | English | `git log` (konvensi repo yang sudah berjalan) |

### Release Notes
- Tulis dalam Bahasa Indonesia, dengan sub-heading per area fitur bila rilisnya besar.
- Jelaskan **masalah yang diperbaiki dan penyebabnya**, bukan hanya daftar file yang berubah. Nilsainya ada pada alasan di balik perubahan, bukan pada diff-nya.
- Sebutkan risiko atau hal yang perlu dicek pengguna setelah memasang, terutama bila ada migrasi data.
- Nada: lugas dan teknis. Hindari pujian diri sendiri dan marketing.
- Jangan menyebutkan hal yang belum diverifikasi. Bila suatu fitur hanya lolos uji statis (typecheck, unit test, build) dan belum pernah dijalankan di binary sungguhan, nyatakan demikian secara terbuka.

### README
- Struktur README memakai heading bernomor. Saat menambah fitur baru, tambahkan sebagai section bernomor **di akhir** daftar agar penomoran section yang sudah ada tidak berubah.
- SEBELUM menulis deskripsi fitur, **verifikasi dulu ke kode sumbernya** (tab, aksi, dan capability yang benar-benar ada). Jangan menulis Marketing dari asumsi.
- Jika sebuah rilis sebelumnya pernah terbit tanpa masuk README, tambahkan sekaligus.
- Perbarui juga README bila ada perilaku yang berubah atau tidak lagi berlaku (misal: state yang dulu disimpan antar restart, lalu dihapus).
- README memakai `npm run` pada contoh perintah, sementara repo ini memakai `bun`. Ini ketidaksesuaian yang sudah lama ada dan belum pernah dibereskan.

### Verifikasi Pra-Release
Sebelum PUBLISH, jalankan pengecekan berikut agar tidak ada yang tertinggal:

```bash
# 1. Tidak ada nomor versi hardcoded di UI
grep -rnE "0\.[0-9]+\.[0-9]+" apps/desktop/app --include=*.vue --include=*.ts
# Hanya boleh menyisakan IP address (127.0.0.1) dan komentar historis.

# 2. Kualitas kode
bun run typecheck:desktop
bun run test:desktop
```

Versi yang tampil di antarmuka **tidak boleh ditulis manual**. Bacanya dari satu sumber:

- `apps/desktop/package.json` → nilai fallback, diimpor sebagai `pkg.version`
- `getVersion()` dari Tauri runtime → nilai sebenarnya saat aplikasi berjalan

Pengguna/updater bisa membuat nomor versi yang tertulis manual tertinggal beberapa rilis tanpa terlihat. Header aplikasi pernah tertahan di `v0.2.5` selama empat rilis karena ditulis manual.

---

## 8. Aturan Teknis & Pencegahan Bug (Guardrails Audit)

Aturan berikut wajib dipatuhi pada setiap perubahan kode di `apps/desktop` dan `apps/server` untuk mencegah crash, UI freeze, resource leak, dan flow cacat:

### A. Rust & Tauri Backend (`apps/desktop/src-tauri`)
1. **Jangan blokir async runtime**: Operasi CPU-bound atau I/O sinkron (Argon2id, `std::fs`, baca/tulis vault lokal, baca log) wajib dibungkus `tokio::task::spawn_blocking`.
2. **Validasi bounds & aritmetika aman pada parser binary**: Saat memparsing key/protokol (mis. `ppk.rs`), selalu cek panjang minimum sebelum slicing/pengurangan dan gunakan `checked_add`/`checked_sub` agar input korup tidak memicu integer underflow/panic.
3. **Traversal direktori & SFTP wajib aman dari loop dan path traversal**:
   - Skip symlink (cek `symlink_metadata` / track canonical path) dan batasi kedalaman rekursi (maks 64).
   - Cegah copy folder ke dalam dirinya sendiri.
   - Sanitasi komponen path remote sebelum join ke path lokal pada download rekursif.
   - Jangan gunakan bounded channel untuk antrean rekursif yang menulis ke channel yang sama (gunakan `unbounded_channel` untuk `dir_tx` agar bebas deadlock), dan selalu `abort()` background ticker/task saat selesai atau error.
4. **Cegah race condition sesi SSH/PTY**: Setiap koneksi SSH aktif wajib memiliki `conn_id` unik; handler exit/disconnect hanya boleh membersihkan state jika `conn_id` masih cocok dengan koneksi aktif saat ini, dan selalu tutup `log_streams` yang aktif saat cleanup.
5. **Batasi ukuran baca file & buffer streaming**:
   - File teks untuk editor dibatasi maksimal 10 MB; pembacaan file oleh AI Agent maksimal 200 KB.
   - Log aplikasi wajib dirotasi (5 MB) dan dibaca dari ekor/tail (200 KB).
   - Streaming HTTP (`ai_http_stream`) wajib mem-buffer byte UTF-8 lintas chunk sebelum decode dan meng-emit event error yang jelas jika stream gagal.
6. **Koneksi & query DBMS harus bounded dan jujur**:
   - Wajib pakai `acquire_timeout` dan `timeout` per query, serta memanggil `pool.close().await` saat gagal.
   - Jalankan konfigurasi `ssl` dan SSH tunnel secara terpusat di backend (`resolve_db_config_with_tunnel`), jangan di-bypass.
   - Klasifikasi query read-only (`is_select_like`) harus melewati komentar SQL dan CTE (`WITH ...`).
   - Engine yang belum didukung penuh (mis. MongoDB) wajib mengembalikan error eksplisit, bukan berpura-pura sukses lewat TCP ping.
7. **Persistensi Vault Lokal wajib atomik di disk**: Simpan vault terenkripsi di `app_data_dir` (`save_local_vault` / `load_local_vault` / `reset_local_vault`), jangan bergantung pada `localStorage` saja. Untuk auto-save rutin, gunakan key/salt yang sudah diderivasi (`encrypt_with_key_and_salt`) agar tidak memicu re-hash Argon2id berulang kali.

### B. Frontend Vue/Nuxt & Pinia Stores (`apps/desktop/app`)
1. **Keamanan & siklus hidup Vault**:
   - `lock()` wajib membersihkan data sensitif vault dari state memori.
   - `resetLocal()` wajib menghapus file vault di disk, local storage, dan state sync sekaligus.
   - Auto-lock harus mem-flush `persist(false)` sebelum mengunci.
   - Global keyboard shortcut tidak boleh mencuri fokus ketika modal/dialog atau elemen input/editable sedang aktif.
2. **Sinkronisasi Cloud & Conflict Detection**:
   - Selalu kirim `vaultStore.vault.vault_version` lokal sebagai `expected_version` (bukan `remoteVersion`), gunakan guard reentrancy `isSyncing`, dan tangani status `401`.
3. **Transfer Queue & SFTP**:
   - Jangan pasang timeout total singkat (`Promise.race`) pada transfer file aktif karena akan memutus status di UI sementara backend Rust masih menulis.
   - Gunakan helper slot antrean (`waitForSlot`) yang membersihkan resolver-nya; jangan tinggalkan resolver menggantung.
   - Perbaiki edge case root path `/` pada perhitungan parent directory, bersihkan `backgroundConnectedSessions` saat unmount, dan evict session ID stale saat koneksi putus.
4. **AI Agent Loop**:
   - Gunakan token/epoch (`loopEpoch`) agar `stopThinking()` benar-benar menghentikan kelanjutan tool call yang sedang berjalan.
   - Batasi iterasi otomatis (`MAX_AUTO_STEPS`), reset `isThinking` & `activeAbortController` di `onError`, hindari duplicate error banner, dan validasi argumen tool (`inspect_service`, dll.).
5. **Editor, UI & Cleanup Lifecycle**:
   - Batasi file editor maksimal 10 MB dan gunakan virtualisasi untuk daftar baris besar (`EditorTab.vue`).
   - Komponen/window dengan stream, interval polling, atau global listener (`AppLogViewer`, `ServerMonitoringView`, `ServerInstallerModal`, `Sidebar`) wajib membersihkan resource pada `onUnmounted`, `beforeunload`, dan `pagehide` (serta `pointercancel` dan `blur` untuk pointer drag).
   - Cek tab editor yang `isDirty` sebelum menjalankan `closeOtherTabs`.
   - Nonaktifkan pilihan engine/fitur di UI jika backend belum mendukungnya ("Soon").

### C. Sync Server (`apps/server`)
1. **Atomic Optimistic Locking**: Pembaruan versi vault (`PUT /api/vault`) wajib mengecek dan menaikkan `version` secara atomik dalam satu klausa `WHERE userId = ? AND version = ?`, bukan read-then-update terpisah.

### D. Remote SSH Shell Scripts, Sudo & Atomic File Ops (Hasil Audit Plan 1 & 2)
1. **Wajib `sudo -n` pada perintah non-interactive**: Jangan pakai `sudo ` polos di `sshExecCommand` / `sshExecSudoCommand` ketika `sudoPass` kosong; tanpa `-n`, host non-root dengan password sudo akan hang 120 detik menunggu stdin. Deteksi dan tampilkan flag `SUDO_REQUIRED=1` agar UI gagal cepat (*fail fast*) dan meminta password. Khusus perintah terminal PTY interaktif, gunakan `sudo ` biasa.
2. **Jangan pernah auto-reply password sudo dari output PTY tidak tepercaya**: Pada `sshStartLogStream` (live log/build), dilarang mencocokkan substring generik `[sudo] password for` dari log container atau script build untuk mengirim `sudoPass` (risiko password bocor ke log echo atau container). Gunakan prompt nonce acak (`sudo -p '[BOBA_SUDO_<nonce>]: '`), kirim password maksimal 1x hanya sebelum marker `__BOBA_AUTH_OK_<nonce>__` muncul, dan tangkap exit code asli lewat marker `__BOBA_EXIT_<nonce>:<rc>__`. (Follow-up ideal: kirim `sudo_pass` via stdin langsung di Rust `ssh_start_log_stream`.)
3. **Jangan embed password di argv**: Dilarang membuat helper `echo '<pass>' | sudo -S ...`. Semua password sudo hanya dikirim lewat stdin (`sshExecSudoCommand`).
4. **Cegah pipeline masking `base64 -d` & `MAX_ARG_STRLEN` (128 KiB)**:
   - Di POSIX `sh`/`dash`/BusyBox `ash` (tidak ada `pipefail`), `printf '%s' ... | base64 -d | tee file` menyembunyikan kegagalan `base64 -d` dan bisa menimpa file produksi/`.env` menjadi **0 byte**. Selalu cek `command -v base64`, tulis base64 ke file staging dulu, lalu jalankan `$SUDO sh -c 'base64 -d "$1" > "$2"' _ "$src" "$dst"` agar exit code terverifikasi dan redirection berjalan dengan hak sudo (jangan `sudo cmd > "$root_file"`).
   - Payload > 48 KiB base64 wajib dipecah ke *chunked staging* (via `splitBase64Chunks` di `shellSafe.ts`) agar tidak gagal `E2BIG: Argument list too long` pada `sh -c '<script>'`.
5. **Temp file aman (`umask 077` + `mktemp`) & commit atomik**:
   - Hindari nama temp file yang dapat ditebak (`.boba.tmp`, `/tmp/.boba-validate-$$`) karena `$SUDO tee` mengikuti symlink di folder writable. Gunakan `umask 077` sejak awal dan alokasikan temp/backup file dengan `mktemp`.
   - Saat mengganti file config lama, salin ulang permission & owner (`chmod/chown --reference` dengan fallback `stat -c`). Untuk `.env` (beserta backup `.boba.bak`-nya), paksa `chmod 600`.
   - Jika menyimpan pasangan file (`compose.yaml` + `.env`), rollback file pertama apabila `mv` file kedua gagal. Buat direktori baru (`mkdir -p`) **setelah** validasi lolos.
   - Jangan pakai `|| true` untuk menelan kegagalan `reload` service setelah save: emit marker terpisah (mis. `PROXY_RELOAD_FAILED`) agar UI jujur membedakan "tersimpan" vs "aktif/reloaded".
6. **Semua `test`/`wc -c`/`find` pada path privileged harus memakai prefix sudo**: Jangan menulis `[ -f /etc/caddy/Caddyfile ]` atau `${s}wc -c < "$f"` (redirection `<` dieksekusi shell unprivileged!). Gunakan `${s}test -f`, `${s}wc -c "$f" | awk '{print $1}'`, serta `while IFS= read -r f` (bukan `for f in $(find ...)`).
7. **Validasi arsip `tar` harus mengizinkan symlink sah yang terverifikasi**: Pada backup `/etc/nginx` Debian/Ubuntu, `/etc/nginx/sites-enabled/*` dan `modules-enabled/*` berisi symlink sah. Jangan memblokir semua entry `l` secara membabi-buta; blokir `h/c/b/p/s` dan validasi entry `l` dengan `awk` agar path & targetnya tidak keluar dari allowlist (dan **uji filter `awk` secara runtime** di unit test agar tidak ada bug mutasi `$0`).
8. **Kompatibilitas distro & BusyBox**:
   - Dukung 3 layout Nginx: `debian` (`sites-available`), `confd` (`conf.d`), dan Alpine 3.14+ `http.d` (`/etc/nginx/http.d/`). Tambah `epel-release` pada `dnf`/`yum`, `rc-update add` & `rc-service caddy reload` pada Alpine, serta cek `/proc/net/if_inet6` sebelum menulis `listen [::]:80;`.
   - Hindari `grep -m1` (gunakan `| head -n 1`), cek dukungan `timeout 1 true` vs BusyBox `timeout -t 15`, dan pakai `LC_ALL=C ls -lh` sebelum memparsing kolom tanggal.
   - Pada `systemctl` wrapper, cek `[ -d /run/systemd/system ]` agar kegagalan nyata tidak jatuh ke fallback `service`/`rc-service` yang menghasilkan error membingungkan.
   - Untuk cek update image Docker: jangan jalankan `manifest inspect` setelah error registry `buildx` (memperparah rate limit 429), dan pada output JSON array multi-arch pilih digest sesuai arsitektur host (`uname -m`).
9. **Validator & parser harus ketat**:
   - Validator string (`isValidDomainName`, `isValidRemoteAbsPath`, `isValidComposeProjectName`, dll.) harus menolak whitespace di awal/akhir dan `\r`/`\n`/`\0` (jangan diam-diam `.trim()`), tolak TLD serba angka (`999.999.999.999`), tolak akhiran `.boba-bak`/`.boba-tmp`, dan tolak `//` atau `/./`.
   - Gunakan delimiter **nonce acak + base64** saat membaca file bebas (YAML/`.env`) supaya isi file tidak bentrok dengan marker dan whitespace/indentasi tidak rusak oleh `.trim()`. Tandai bila pembacaan terpotong batas ukuran dan blokir save.
   - Anchor marker blok dengan batas baris penuh (`^...$`, flag `m`) agar ID `app` tidak menimpa/menghapus `app-api`. Untuk stack Docker Compose, gunakan key gabungan `project::workingDir` (jangan `workingDir` saja) dan sertakan seluruh `configFiles` override saat menjalankan `up -d`.
   - Pada parser Nginx/Caddy: tangani escaped backslash ganda (`"foo\\"`), reset header saat bertemu `;` top-level, strip komentar `#` sebelum parsing `server_name`/`listen`, dan pastikan round-trip mode `redirect` (`$request_uri` / `{uri}`) tetap lolos validasi saat diedit ulang.
   - Di Nginx static mode, gunakan `location ~ /\.(?!well-known).*` agar challenge Certbot HTTP-01 tidak diblokir 403; gunakan `$boba_conn` (bukan `Connection "upgrade"` permanen) untuk WebSocket; tambahkan `proxy_ssl_server_name on;` untuk upstream HTTPS.
   - Pada `dockerParser.ts` / test: hindari menguji atau mempertahankan cabang password-in-argv; selalu verifikasi `bash -n` pada semua script shell yang dihasilkan.

### E. Modal UI, Concurrency, Sanitasi AI & Kompatibilitas Build (Hasil Audit Plan 1 & 2)
1. **Stacking context & Tailwind v3**:
   - Repo memakai Tailwind v3 (`^3.4.17`): **jangan gunakan `z-60`** (tidak menghasilkan CSS); gunakan bracket arbitrary `z-[60]`/`z-[70]`/`z-[75]`/`z-[80]`.
   - Sub-modal di dalam parent yang memiliki `backdrop-blur-sm` wajib di-`<Teleport to="body">` agar tidak terperangkap di stacking context `z-50`.
   - Tampilkan error save server langsung di dalam sub-modal form (jangan hanya di banner parent yang tertutup overlay).
   - Handler tombol `Escape` wajib mengecek `!dialogStore.isOpen` dan menutup sub-modal paling atas terlebih dahulu.
2. **Aturan Vue template & target TypeScript**:
   - **Dilarang menulis `if (...)` inline di event attribute Vue** (`@change="if (...) fn()"` lolos `nuxt typecheck` tetapi merusak build produksi Vite/Rolldown). Gunakan ekspresi ternary atau panggil method. Scan komponen `*.vue` setelah perubahan.
   - **Hindari `String.prototype.replaceAll`** karena target `lib` TS repo ini di bawah `es2021` (error TS2550). Gunakan `split(a).join(b)` atau regex `/g`.
3. **Race condition, stream lifecycle & efisiensi SSH**:
   - Semua fetch/read/stream asinkron (`refreshStatus`, `loadRawFile`, `fetchLogs`, `loadExistingFiles`, `startActionStream`, `toggleStackLogFollow`) wajib memakai counter monotonik (`seq`/`gen`) untuk mengabaikan respons lama dan segera menutup stream/listener yang terlanjur resolve setelah dibatalkan.
   - Gunakan `Set<string>` untuk state loading per item (mis. `checkingStackKeys`), bukan satu `string | null` global.
   - Gunakan `v-show` (dengan gate `hasVisited`) untuk tab yang bisa menjalankan live stream agar berpindah tab tidak meng-unmount komponen dan membunuh stream aktif.
   - Batch beberapa query inventaris independen ke 1 perintah SSH bermarker (seperti 5 query Docker di `DockerManagerModal.vue`) dan lewati operasi berat (seperti `certbot plugins`/`certificates`) pada auto-refresh silent.
   - Pisahkan proses simpan config (`sshExecSudoCommand`) dari aksi tarik image/build lama (`up -d` via `sshStartLogStream`) agar tidak terkena timeout 120s setelah file sudah tertulis.
   - Throttle append chunk log (~80ms) dan batasi jumlah baris DOM yang dirender (`MAX_RENDERED_LOG_LINES`).
4. **Data-loss guards & UX form**:
   - Blokir tombol Save pada editor apabila pembacaan file gagal atau terpotong (`yamlTruncated`/`envTruncated`), dan cegah menimpa `.env` yang ada dengan string kosong tanpa toggle/edit eksplisit.
   - Selalu konfirmasi sebelum menutup modal/pindah tab/ganti preset saat editor `isDirty`, dan reset `el.value = selectedPath` pada `<select>` ketika user membatalkan konfirmasi.
   - Jadikan pemanggilan `navigator.clipboard.writeText` `async` dengan `try/catch` sebelum menampilkan toast sukses.
5. **Sanitasi rahasia sebelum dikirim ke AI Copilot**:
   - Jangan memakai masker `.env` sederhana (`line.indexOf('=')`) untuk log bebas. Gunakan `sanitizeLogsForAi()` dari `apps/desktop/app/utils/logSanitizer.ts` untuk semua fitur "Analisa AI / Copilot" log (menyamarkan kredensial URL/DB URI, `Bearer`/`Basic`, `Cookie`, JSON secrets, inline `KEY=VALUE`, CLI `-a`/`--password`, token API, JWT, dan blok PEM).
   - Untuk preview `.env`, tangani nilai multiline bertanda kutip (`PRIVATE_KEY="...\n..."`) serta nama key umum seperti `PASS`, `PWD`, `APP_KEY`, `JWT`, dan URI berkredensial.



