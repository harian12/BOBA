export type Fail2banPresetCategory = 'ssh' | 'web' | 'database' | 'mail' | 'ftp';

export interface Fail2banPresetCategoryMeta {
  id: Fail2banPresetCategory;
  label: string;
  description: string;
  icon: string;
  colorClass: string;
}

export interface Fail2banJailPreset {
  name: string;
  label: string;
  category: Fail2banPresetCategory;
  description: string;
  threatExample: string;
  usageNote: string;
  filter: string;
  port: string;
  protocol?: 'tcp' | 'udp' | 'all';
  logpathCandidates: string[];
  defaultBackend?: 'auto' | 'systemd' | 'polling' | 'pyinotify';
  maxretry: number;
  findtime: string;
  bantime: string;
  action?: string;
  ignorecommand?: string;
  customFilterTemplate?: string;
  recommendedFor?: string;
}

export const FAIL2BAN_PRESET_CATEGORIES: Fail2banPresetCategoryMeta[] = [
  {
    id: 'ssh',
    label: 'SSH & Sistem',
    description: 'Proteksi akses remote server dan pemblokiran penyerang berulang.',
    icon: 'lucide:terminal',
    colorClass: 'text-emerald-400',
  },
  {
    id: 'web',
    label: 'Web Server',
    description: 'Proteksi Nginx dan Apache dari bot scanner, brute-force auth, dan flood request.',
    icon: 'lucide:globe',
    colorClass: 'text-blue-400',
  },
  {
    id: 'database',
    label: 'Database',
    description: 'Cegah tebak password login ke MySQL/MariaDB dan PostgreSQL.',
    icon: 'lucide:database',
    colorClass: 'text-amber-400',
  },
  {
    id: 'mail',
    label: 'Mail Server',
    description: 'Lindungi SMTP/IMAP/POP3 dari penyalahgunaan relay dan brute-force akun email.',
    icon: 'lucide:mail',
    colorClass: 'text-violet-400',
  },
  {
    id: 'ftp',
    label: 'FTP Server',
    description: 'Cegah percobaan login FTP massal pada vsftpd dan ProFTPD.',
    icon: 'lucide:folder-sync',
    colorClass: 'text-cyan-400',
  },
];

export const FAIL2BAN_JAIL_PRESETS: Fail2banJailPreset[] = [
  // SSH & Sistem
  {
    name: 'sshd',
    label: 'SSH Server (sshd)',
    category: 'ssh',
    description: 'Memblokir IP yang berulang kali gagal login SSH via password atau key.',
    threatExample: 'Bot otomatis menebak username/password root di port 22 ribuan kali per jam.',
    usageNote: 'Wajib tambahkan IP Anda sendiri ke ignoreip sebelum mengaktifkan agar tidak terkunci.',
    filter: 'sshd',
    port: 'ssh',
    logpathCandidates: ['/var/log/auth.log', '/var/log/secure', '/var/log/messages'],
    defaultBackend: 'systemd',
    maxretry: 5,
    findtime: '10m',
    bantime: '1h',
    recommendedFor: 'Semua server Linux',
  },
  {
    name: 'recidive',
    label: 'Recidive (Repeat Offender)',
    category: 'ssh',
    description: 'Memblokir semua port selama jangka panjang bagi IP yang berulang kali ter-ban di jail lain.',
    threatExample: 'Penyerang sabar yang menunggu bantime 1 jam habis lalu menyerang lagi berkali-kali.',
    usageNote: 'Memantau log /var/log/fail2ban.log. Pastikan loglevel Fail2ban minimal INFO. Di beberapa distro lama, tambahkan banaction = %(banaction_allports)s agar blokir semua port berjalan mulus.',
    filter: 'recidive',
    port: '0:65535',
    logpathCandidates: ['/var/log/fail2ban.log'],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '1d',
    bantime: '1w',
    recommendedFor: 'Server publik dengan trafik tinggi',
  },

  // Web Server - Nginx
  {
    name: 'nginx-http-auth',
    label: 'Nginx HTTP Auth',
    category: 'web',
    description: 'Memblokir IP yang gagal login HTTP Basic Auth di halaman admin Nginx.',
    threatExample: 'Brute-force ke halaman dashboard atau staging yang dilindungi htpasswd.',
    usageNote: 'Membutuhkan log error Nginx standar (biasanya /var/log/nginx/error.log).',
    filter: 'nginx-http-auth',
    port: 'http,https',
    logpathCandidates: ['/var/log/nginx/error.log', '/var/log/nginx/*error*.log'],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '10m',
    bantime: '1h',
    recommendedFor: 'Nginx dengan Basic Auth',
  },
  {
    name: 'nginx-botsearch',
    label: 'Nginx Bot Search',
    category: 'web',
    description: 'Memblokir bot scanner yang mencari file/path sensitif yang tidak ada (404).',
    threatExample: 'Bot memindai /.env, /wp-login.php, /phpMyAdmin, /.git/config secara massal.',
    usageNote: 'Memantau access.log Nginx (request 404). Pantau false-positive jika web app sering menghasilkan 404.',
    filter: 'nginx-botsearch',
    port: 'http,https',
    logpathCandidates: ['/var/log/nginx/access.log', '/var/log/nginx/*access*.log'],
    defaultBackend: 'auto',
    maxretry: 3,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Website publik di Nginx',
  },
  {
    name: 'nginx-limit-req',
    label: 'Nginx Rate Limit',
    category: 'web',
    description: 'Memblokir IP yang terus melanggar aturan limit_req (flood request) di Nginx.',
    threatExample: 'Scraping agresif atau mini-DDoS yang memicu pesan "limiting requests" di error.log.',
    usageNote: 'Hanya efektif jika konfigurasi Nginx Anda sudah memasang directive limit_req.',
    filter: 'nginx-limit-req',
    port: 'http,https',
    logpathCandidates: ['/var/log/nginx/error.log'],
    defaultBackend: 'auto',
    maxretry: 10,
    findtime: '2m',
    bantime: '1h',
    recommendedFor: 'API / web Nginx dengan limit_req',
  },
  {
    name: 'nginx-bad-request',
    label: 'Nginx Bad Request (400)',
    category: 'web',
    description: 'Memblokir klien yang mengirim request HTTP rusak/malformed berulang kali.',
    threatExample: 'Scanner kerentanan mengirim payload aneh atau header rusak untuk menguji parser.',
    usageNote: 'Beberapa distro lama belum menyertakan filter ini; Anda bisa membuatnya dari template.',
    filter: 'nginx-bad-request',
    port: 'http,https',
    logpathCandidates: ['/var/log/nginx/access.log'],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '5m',
    bantime: '1h',
    customFilterTemplate: `[Definition]
failregex = ^<HOST> -.*"(GET|POST|HEAD|PUT|DELETE|OPTIONS|PATCH)[^"]*" 400 
            ^<HOST> -.*"\\\\x[0-9a-fA-F]{2}.*" 400 
ignoreregex =
`,
    recommendedFor: 'Server Nginx publik',
  },
  {
    name: 'nginx-forbidden',
    label: 'Nginx Forbidden (403)',
    category: 'web',
    description: 'Memblokir IP yang memicu error 403 Forbidden berulang di Nginx.',
    threatExample: 'Bot mencoba menebak folder terlarang atau direktori yang diblokir deny all.',
    usageNote: 'Atur maxretry agak longgar (misal 10) jika ada pengguna sah yang sesekali terkena 403.',
    filter: 'nginx-forbidden',
    port: 'http,https',
    logpathCandidates: ['/var/log/nginx/error.log'],
    defaultBackend: 'auto',
    maxretry: 10,
    findtime: '5m',
    bantime: '1h',
    customFilterTemplate: `[Definition]
failregex = \\[error\\] \\d+#\\d+: \\*\\d+ access forbidden by rule, client: <HOST>,
            \\[error\\] \\d+#\\d+: \\*\\d+ directory index of "[^"]*" is forbidden, client: <HOST>,
ignoreregex =
`,
    recommendedFor: 'Website Nginx dengan pembatasan akses',
  },

  // Web Server - Apache
  {
    name: 'apache-auth',
    label: 'Apache HTTP Auth',
    category: 'web',
    description: 'Memblokir IP yang gagal autentikasi Basic/Digest pada Apache HTTP Server.',
    threatExample: 'Tebak password berulang pada folder yang dilindungi .htaccess/.htpasswd.',
    usageNote: 'Cek path error.log sesuai distro: Debian/Ubuntu (/var/log/apache2), RHEL/CentOS (/var/log/httpd).',
    filter: 'apache-auth',
    port: 'http,https',
    logpathCandidates: ['/var/log/apache2/error.log', '/var/log/httpd/error_log'],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '10m',
    bantime: '1h',
    recommendedFor: 'Apache dengan Basic/Digest Auth',
  },
  {
    name: 'apache-badbots',
    label: 'Apache Bad Bots',
    category: 'web',
    description: 'Memblokir crawler/scraper berbahaya yang dikenali dari User-Agent di Apache.',
    threatExample: 'Scraper pencuri konten atau bot spam email yang menyedot bandwidth server.',
    usageNote: 'Memantau access.log Apache.',
    filter: 'apache-badbots',
    port: 'http,https',
    logpathCandidates: ['/var/log/apache2/access.log', '/var/log/httpd/access_log'],
    defaultBackend: 'auto',
    maxretry: 2,
    findtime: '10m',
    bantime: '1d',
    recommendedFor: 'Website Apache publik',
  },
  {
    name: 'apache-noscript',
    label: 'Apache NoScript',
    category: 'web',
    description: 'Memblokir IP yang mencari file script (.php, .asp, .cgi) yang tidak ada di server.',
    threatExample: 'Scanner otomatis mencari webshell atau plugin CMS lawas yang rentan.',
    usageNote: 'Cocok untuk situs statis maupun dinamis di Apache.',
    filter: 'apache-noscript',
    port: 'http,https',
    logpathCandidates: ['/var/log/apache2/error.log', '/var/log/httpd/error_log'],
    defaultBackend: 'auto',
    maxretry: 6,
    findtime: '10m',
    bantime: '1h',
    recommendedFor: 'Server Apache publik',
  },
  {
    name: 'apache-overflows',
    label: 'Apache Overflows',
    category: 'web',
    description: 'Memblokir upaya eksploitasi dengan URL sangat panjang atau header abnormal.',
    threatExample: 'Serangan buffer overflow atau fuzzing URL terhadap server Apache.',
    usageNote: 'Aman diaktifkan karena pengguna normal jarang memicu error ini.',
    filter: 'apache-overflows',
    port: 'http,https',
    logpathCandidates: ['/var/log/apache2/error.log', '/var/log/httpd/error_log'],
    defaultBackend: 'auto',
    maxretry: 2,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Semua server Apache',
  },
  {
    name: 'apache-nohome',
    label: 'Apache NoHome',
    category: 'web',
    description: 'Memblokir scanning direktori home pengguna (contoh: /~admin, /~root).',
    threatExample: 'Bot enumerasi mencari username Linux lewat fitur mod_userdir Apache.',
    usageNote: 'Memantau error.log Apache.',
    filter: 'apache-nohome',
    port: 'http,https',
    logpathCandidates: ['/var/log/apache2/error.log', '/var/log/httpd/error_log'],
    defaultBackend: 'auto',
    maxretry: 2,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Server Apache',
  },
  {
    name: 'apache-botsearch',
    label: 'Apache Bot Search',
    category: 'web',
    description: 'Memblokir bot yang memindai panel admin dan path sensitif pada Apache.',
    threatExample: 'Permintaan berulang ke /wp-admin, /phpmyadmin, /xmlrpc.php.',
    usageNote: 'Pastikan maxretry tidak terlalu kecil jika tim Anda sering salah ketik URL.',
    filter: 'apache-botsearch',
    port: 'http,https',
    logpathCandidates: ['/var/log/apache2/error.log', '/var/log/httpd/error_log'],
    defaultBackend: 'auto',
    maxretry: 3,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Website Apache & WordPress',
  },

  // Database
  {
    name: 'mysqld-auth',
    label: 'MySQL / MariaDB Auth',
    category: 'database',
    description: 'Memblokir IP yang berulang kali gagal login ke MySQL atau MariaDB.',
    threatExample: 'Brute-force user root database dari jaringan luar atau host lain.',
    usageNote: 'Idealnya port 3306 tidak dibuka ke publik. Pastikan log_warnings / log_error aktif di MySQL.',
    filter: 'mysqld-auth',
    port: '3306',
    logpathCandidates: [
      '/var/log/mysql/error.log',
      '/var/log/mariadb/mariadb.log',
      '/var/log/mysqld.log',
    ],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Server MySQL/MariaDB yang menerima koneksi remote',
  },
  {
    name: 'postgresql',
    label: 'PostgreSQL Auth',
    category: 'database',
    description: 'Memblokir IP yang gagal autentikasi password ke PostgreSQL.',
    threatExample: 'Percobaan login user postgres secara berulang dari IP tidak dikenal.',
    usageNote: 'Filter ini tidak selalu ada bawaan distro. Gunakan tombol Buat Filter dari Template jika belum tersedia.',
    filter: 'postgresql',
    port: '5432',
    logpathCandidates: [
      '/var/log/postgresql/postgresql-*-main.log',
      '/var/log/postgresql/postgresql.log',
      '/var/lib/pgsql/*/data/log/postgresql-*.log',
    ],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    customFilterTemplate: `[Definition]
failregex = ^[^\\n]*host=<HOST>[^\\n]*FATAL:\\s+(?:password|PAM|ident|peer) authentication failed
            ^[^\\n]*client=<HOST>[^\\n]*FATAL:\\s+(?:password|PAM|ident|peer) authentication failed
            ^[^\\n]*connection received: host=<HOST>\\b
ignoreregex =
`,
    recommendedFor: 'Server PostgreSQL dengan akses remote',
  },

  // Mail
  {
    name: 'postfix',
    label: 'Postfix SMTP',
    category: 'mail',
    description: 'Memblokir IP yang melakukan spam relay atau gagal aturan SMTP di Postfix.',
    threatExample: 'Botnet mencoba mengirim spam email lewat SMTP port 25.',
    usageNote: 'Mendukung backend systemd (journald) atau /var/log/mail.log.',
    filter: 'postfix',
    port: 'smtp,465,submission',
    logpathCandidates: ['/var/log/mail.log', '/var/log/maillog'],
    defaultBackend: 'systemd',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Mail server Postfix',
  },
  {
    name: 'postfix-sasl',
    label: 'Postfix SASL Auth',
    category: 'mail',
    description: 'Memblokir brute-force login SMTP SASL pada Postfix.',
    threatExample: 'Penyerang menebak password akun email perusahaan untuk menyebar spam.',
    usageNote: 'Jika memakai journald (Ubuntu 24+/Debian 12+), gunakan backend systemd.',
    filter: 'postfix-sasl',
    port: 'smtp,465,submission,imap,imaps,pop3,pop3s',
    logpathCandidates: ['/var/log/mail.log', '/var/log/maillog'],
    defaultBackend: 'systemd',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Mail server dengan SMTP Auth',
  },
  {
    name: 'dovecot',
    label: 'Dovecot IMAP/POP3',
    category: 'mail',
    description: 'Memblokir percobaan login gagal berulang ke IMAP/POP3 Dovecot.',
    threatExample: 'Bot menebak password kotak masuk email melalui port 143/993/110/995.',
    usageNote: 'Dapat memakai backend systemd atau /var/log/mail.log.',
    filter: 'dovecot',
    port: 'pop3,pop3s,imap,imaps,submission,465,sieve',
    logpathCandidates: ['/var/log/mail.log', '/var/log/dovecot.log', '/var/log/maillog'],
    defaultBackend: 'systemd',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Mail server Dovecot',
  },

  // FTP
  {
    name: 'vsftpd',
    label: 'vsftpd FTP Server',
    category: 'ftp',
    description: 'Memblokir brute-force login pada server FTP vsftpd.',
    threatExample: 'Bot memindai port 21 dan mencoba login anonymous/admin berulang kali.',
    usageNote: 'Pertimbangkan beralih ke SFTP jika memungkinkan agar transfer terenkripsi.',
    filter: 'vsftpd',
    port: 'ftp,ftp-data,ftps,ftps-data',
    logpathCandidates: ['/var/log/vsftpd.log', '/var/log/xferlog'],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Server FTP vsftpd',
  },
  {
    name: 'proftpd',
    label: 'ProFTPD FTP Server',
    category: 'ftp',
    description: 'Memblokir brute-force login pada server FTP ProFTPD.',
    threatExample: 'Serangan dictionary attack ke akun FTP di port 21.',
    usageNote: 'Pastikan log ProFTPD mengarah ke /var/log/proftpd/proftpd.log.',
    filter: 'proftpd',
    port: 'ftp,ftp-data,ftps,ftps-data',
    logpathCandidates: ['/var/log/proftpd/proftpd.log', '/var/log/auth.log'],
    defaultBackend: 'auto',
    maxretry: 5,
    findtime: '10m',
    bantime: '2h',
    recommendedFor: 'Server FTP ProFTPD',
  },
];

export function getFail2banPreset(name: string): Fail2banJailPreset | undefined {
  return FAIL2BAN_JAIL_PRESETS.find((p) => p.name === name);
}

export function getFail2banPresetsByCategory(category: Fail2banPresetCategory): Fail2banJailPreset[] {
  return FAIL2BAN_JAIL_PRESETS.filter((p) => p.category === category);
}
