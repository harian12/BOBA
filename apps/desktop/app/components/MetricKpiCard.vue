<template>
  <div
    :class="[
      'rounded-xl px-3.5 py-3 flex flex-col gap-2 transition-colors border',
      alerting ? alertCard[level as 'warn' | 'high' | 'critical'] : 'bg-[#0f131d] border-[#1d2536]'
    ]"
  >
    <div class="flex items-start justify-between gap-2">
      <div class="min-w-0">
        <div class="flex items-center gap-1.5 text-[11px] font-medium text-slate-400">
          <span class="w-2 h-2 rounded-full shrink-0" :class="tones.dot"></span>
          <span class="truncate">{{ label }}</span>
        </div>
        <div class="flex items-baseline gap-2 mt-1">
          <span
            class="text-[22px] leading-none font-semibold font-mono tabular-nums tracking-tight"
            :class="inactive ? 'text-slate-400' : tones.value"
          >
            {{ value }}
          </span>
          <span
            v-if="badge"
            class="px-1.5 py-0.5 rounded text-[10px] font-medium border leading-none shrink-0"
            :class="alerting ? levelChip : 'bg-slate-800/70 text-slate-400 border-slate-700/60'"
          >
            {{ badge }}
          </span>
        </div>
      </div>

      <div class="w-8 h-8 rounded-lg border flex items-center justify-center shrink-0" :class="tones.chip">
        <Icon :icon="alerting ? levelIcon : icon" class="w-4 h-4" />
      </div>
    </div>

    <!-- Compact Saturation Bar -->
    <div class="h-1.5 w-full rounded-full bg-[#192131] overflow-hidden" role="presentation">
      <div
        class="h-full rounded-full transition-all duration-300 ease-out"
        :class="tones.bar"
        :style="{ width: `${clampedPercent}%` }"
      ></div>
    </div>

    <div class="flex items-center justify-between gap-2 text-[11px] font-mono tabular-nums text-slate-400 min-h-[16px]">
      <span class="truncate" :title="sub">{{ sub }}</span>
      <span v-if="meta" class="text-slate-500 shrink-0 truncate" :title="meta">{{ meta }}</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { Icon } from '@iconify/vue';
import { LEVEL_CLASS, LEVEL_ICON, type ThresholdLevel } from '../utils/monitoringThresholds';

const props = withDefaults(
  defineProps<{
    label: string;
    value: string;
    percent?: number;
    sub?: string;
    meta?: string;
    badge?: string;
    icon: string;
    accent?: 'sky' | 'violet' | 'amber' | 'emerald';
    level?: ThresholdLevel;
    inactive?: boolean;
  }>(),
  {
    percent: 0,
    sub: '',
    meta: '',
    badge: '',
    accent: 'sky',
    level: undefined,
    inactive: false
  }
);

const TONES = {
  sky: {
    dot: 'bg-sky-400',
    value: 'text-slate-100',
    bar: 'bg-sky-400',
    chip: 'bg-sky-950/50 border-sky-700/35 text-sky-400'
  },
  violet: {
    dot: 'bg-violet-400',
    value: 'text-slate-100',
    bar: 'bg-violet-400',
    chip: 'bg-violet-950/50 border-violet-700/35 text-violet-400'
  },
  amber: {
    dot: 'bg-amber-400',
    value: 'text-slate-100',
    bar: 'bg-amber-400',
    chip: 'bg-amber-950/50 border-amber-700/35 text-amber-400'
  },
  emerald: {
    dot: 'bg-emerald-400',
    value: 'text-slate-100',
    bar: 'bg-emerald-400',
    chip: 'bg-emerald-950/50 border-emerald-700/35 text-emerald-400'
  }
} as const;

const ALERT_TONES = {
  warn: {
    dot: 'bg-amber-400',
    value: 'text-amber-300',
    bar: 'bg-amber-400',
    chip: 'bg-amber-950/50 border-amber-600/45 text-amber-400'
  },
  high: {
    dot: 'bg-orange-400',
    value: 'text-orange-300',
    bar: 'bg-orange-400',
    chip: 'bg-orange-950/50 border-orange-600/45 text-orange-400'
  },
  critical: {
    dot: 'bg-red-500',
    value: 'text-red-300',
    bar: 'bg-red-500',
    chip: 'bg-red-950/60 border-red-700/55 text-red-400'
  }
} as const;

const alertCard = {
  warn: 'bg-amber-950/15 border-amber-700/45',
  high: 'bg-orange-950/15 border-orange-700/45',
  critical: 'bg-red-950/20 border-red-700/55'
} as const;

const alerting = computed(() => !props.inactive && props.level !== undefined && props.level !== 'ok');
const tones = computed(() => {
  if (props.inactive) {
    return {
      dot: 'bg-slate-600',
      value: 'text-slate-400',
      bar: 'bg-slate-700',
      chip: 'bg-slate-900/60 border-slate-700/50 text-slate-500'
    };
  }
  return alerting.value
    ? ALERT_TONES[props.level as 'warn' | 'high' | 'critical']
    : TONES[props.accent];
});
const levelIcon = computed(() => LEVEL_ICON[props.level ?? 'ok']);
const levelChip = computed(() => LEVEL_CLASS[props.level ?? 'ok'].chip);
const clampedPercent = computed(() => {
  if (props.inactive || !Number.isFinite(props.percent)) return 0;
  return Math.min(100, Math.max(0, props.percent));
});
</script>
