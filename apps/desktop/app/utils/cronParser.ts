export interface CronJobItem {
  id: string;
  raw: string;
  schedule: string;
  minute: string;
  hour: string;
  dayOfMonth: string;
  month: string;
  dayOfWeek: string;
  command: string;
  comment?: string;
  enabled: boolean;
  humanDescription: string;
  source: 'user' | 'system' | 'custom';
}

export interface CronDocument {
  envLines: string[];
  headerComments: string[];
  jobs: CronJobItem[];
}

function isValidCronField(field: string, min: number, max: number, names?: string[]): boolean {
  if (!field) return false;
  const upper = field.toUpperCase();
  const segments = upper.split(',');
  for (const seg of segments) {
    if (!seg) return false;
    const stepParts = seg.split('/');
    if (stepParts.length > 2) return false;
    const range = stepParts[0] || '';
    const step = stepParts[1];
    if (step !== undefined && (!/^\d+$/.test(step) || parseInt(step, 10) < 1)) return false;

    if (range === '*') continue;
    const rangeParts = range.split('-');
    if (rangeParts.length > 2) return false;

    const parseAtom = (atom: string): number | null => {
      if (/^\d+$/.test(atom)) {
        const n = parseInt(atom, 10);
        return n >= min && n <= max ? n : null;
      }
      if (names) {
        const idx = names.indexOf(atom);
        if (idx !== -1) return min + idx;
      }
      return null;
    };

    const start = parseAtom(rangeParts[0] || '');
    if (start === null) return false;
    if (rangeParts.length === 2) {
      const end = parseAtom(rangeParts[1] || '');
      if (end === null || end < start) return false;
    }
  }
  return true;
}

const MONTH_NAMES = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
const DOW_NAMES = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'];

export function isValidCronSchedule(schedule: string): boolean {
  const s = schedule.trim();
  if (s.startsWith('@')) {
    return ['@reboot', '@yearly', '@annually', '@monthly', '@weekly', '@daily', '@midnight', '@hourly'].includes(s.toLowerCase());
  }
  const parts = s.split(/\s+/);
  if (parts.length !== 5) return false;
  return (
    isValidCronField(parts[0] || '', 0, 59) &&
    isValidCronField(parts[1] || '', 0, 23) &&
    isValidCronField(parts[2] || '', 1, 31) &&
    isValidCronField(parts[3] || '', 1, 12, MONTH_NAMES) &&
    isValidCronField(parts[4] || '', 0, 7, DOW_NAMES)
  );
}

export function describeCronSchedule(schedule: string): string {
  if (!isValidCronSchedule(schedule)) return 'Jadwal tidak valid';
  const s = schedule.toLowerCase();
  if (s === '@reboot') return 'Saat sistem dinyalakan (boot)';
  if (s === '@daily' || s === '@midnight') return 'Setiap hari pukul 00:00';
  if (s === '@hourly') return 'Setiap jam';
  if (s === '@weekly') return 'Setiap minggu';
  if (s === '@monthly') return 'Setiap bulan';
  if (s === '@yearly' || s === '@annually') return 'Setiap tahun';

  const parts = schedule.split(/\s+/);
  if (parts.length < 5) return `Jadwal kustom: ${schedule}`;
  const m = parts[0] || '';
  const h = parts[1] || '';
  const dom = parts[2] || '';
  const mon = parts[3] || '';
  const dow = parts[4] || '';

  if (schedule === '* * * * *') return 'Setiap menit';
  if (m.startsWith('*/') && h === '*' && dom === '*' && mon === '*' && dow === '*') {
    return `Setiap ${m.replace('*/', '')} menit`;
  }
  if (m === '0' && h === '*' && dom === '*' && mon === '*' && dow === '*') {
    return 'Setiap jam (menit ke-0)';
  }

  const pad = (n: string) => n.padStart(2, '0');

  if (/^\d+$/.test(m) && /^\d+$/.test(h) && dom === '*' && mon === '*' && dow === '*') {
    return `Setiap hari pukul ${pad(h)}:${pad(m)}`;
  }

  const hari = ['Minggu', 'Senin', 'Selasa', 'Rabu', 'Kamis', 'Jumat', 'Sabtu', 'Minggu'];
  if (/^\d+$/.test(m) && /^\d+$/.test(h) && dom === '*' && mon === '*' && /^[0-7]$/.test(dow)) {
    return `Setiap hari ${hari[parseInt(dow, 10)]} pukul ${pad(h)}:${pad(m)}`;
  }

  if (/^\d+$/.test(m) && /^\d+$/.test(h) && /^\d+$/.test(dom) && mon === '*' && dow === '*') {
    return `Setiap tanggal ${dom} pukul ${pad(h)}:${pad(m)}`;
  }

  return `Jadwal kustom: ${schedule}`;
}

export function parseCrontabDocument(rawText: string, source: 'user' | 'system' = 'user'): CronDocument {
  const lines = rawText.split(/\r?\n/);
  const results: CronJobItem[] = [];
  const envLines: string[] = [];
  const headerComments: string[] = [];
  let currentComment = '';
  let seenJobOrEnv = false;

  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) {
      if (!seenJobOrEnv && currentComment) {
        headerComments.push(...currentComment.split('\n').map((c) => `# ${c}`));
      }
      currentComment = '';
      continue;
    }

    // Preserve environment assignments (SHELL=, PATH=, MAILTO=, CRON_TZ=, etc.)
    if (/^[A-Za-z_][A-Za-z0-9_]*\s*=/.test(trimmed)) {
      if (!seenJobOrEnv && currentComment) {
        headerComments.push(...currentComment.split('\n').map((c) => `# ${c}`));
        currentComment = '';
      }
      envLines.push(trimmed);
      seenJobOrEnv = true;
      continue;
    }

    let isEnabled = true;
    let parseStr = trimmed;

    if (trimmed.startsWith('#')) {
      const stripped = trimmed.substring(1).trim();
      const tokens = stripped.split(/\s+/);
      const firstToken = tokens[0] || '';
      const firstFiveTokens = tokens.slice(0, 5).join(' ');

      if (tokens.length >= 2 && isValidCronSchedule(firstToken)) {
        isEnabled = false;
        parseStr = stripped;
      } else if (tokens.length >= 6 && isValidCronSchedule(firstFiveTokens)) {
        isEnabled = false;
        parseStr = stripped;
      } else {
        currentComment = currentComment ? `${currentComment}\n${stripped}` : stripped;
        continue;
      }
    }

    const parts = parseStr.split(/\s+/);
    let schedule = '';
    let commandStartIdx = 0;
    const firstPart = parts[0] || '';

    if (firstPart.startsWith('@')) {
      schedule = firstPart;
      commandStartIdx = 1;
    } else {
      schedule = parts.slice(0, 5).join(' ');
      commandStartIdx = 5;
    }

    if (!isValidCronSchedule(schedule)) {
      currentComment = '';
      continue;
    }

    const command = parts.slice(commandStartIdx).join(' ');
    const scheduleParts = schedule.split(/\s+/);
    const isAlias = schedule.startsWith('@');
    seenJobOrEnv = true;

    results.push({
      id: Math.random().toString(36).slice(2, 11),
      raw: line,
      schedule,
      minute: isAlias ? '' : (scheduleParts[0] || ''),
      hour: isAlias ? '' : (scheduleParts[1] || ''),
      dayOfMonth: isAlias ? '' : (scheduleParts[2] || ''),
      month: isAlias ? '' : (scheduleParts[3] || ''),
      dayOfWeek: isAlias ? '' : (scheduleParts[4] || ''),
      command,
      comment: currentComment || undefined,
      enabled: isEnabled,
      humanDescription: describeCronSchedule(schedule),
      source
    });

    currentComment = '';
  }

  return { envLines, headerComments, jobs: results };
}

export function parseCrontab(rawText: string, source: 'user' | 'system' = 'user'): CronJobItem[] {
  return parseCrontabDocument(rawText, source).jobs;
}

export function serializeCrontab(
  items: CronJobItem[],
  envLines: string[] = [],
  headerComments: string[] = []
): string {
  const blocks: string[] = [];
  if (headerComments.length > 0) {
    blocks.push(headerComments.join('\n'));
  }
  if (envLines.length > 0) {
    blocks.push(envLines.join('\n'));
  }
  const jobBlocks = items.map(item => {
    let out = '';
    if (item.comment) {
      out += item.comment.split(/\r?\n/).map(c => `# ${c}`).join('\n') + '\n';
    }
    let line = '';
    if (!item.enabled) line += '# ';
    const cleanCmd = item.command.replace(/[\r\n]+/g, ' ').trim();
    line += `${item.schedule} ${cleanCmd}`;
    out += line;
    return out;
  });
  if (jobBlocks.length > 0) {
    blocks.push(jobBlocks.join('\n'));
  }
  return blocks.join('\n\n') + '\n';
}

export function buildCronSchedule(minute: string, hour: string, dom: string, month: string, dow: string): string {
  return [minute, hour, dom, month, dow].join(' ');
}
