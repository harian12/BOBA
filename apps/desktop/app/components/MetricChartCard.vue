<template>
  <section class="bg-[#0f131d] border border-[#1d2536] rounded-xl p-3.5 flex flex-col gap-2.5 min-h-[228px]">
    <!-- Card Header -->
    <div class="flex flex-wrap items-start justify-between gap-2 shrink-0">
      <div class="min-w-0">
        <div class="flex items-center gap-2">
          <span v-if="dotColor" class="w-2 h-2 rounded-full shrink-0" :style="{ backgroundColor: dotColor }"></span>
          <h3 class="text-[13px] font-semibold text-slate-100 tracking-tight truncate">{{ title }}</h3>
          <span
            v-if="liveBadge"
            class="px-1.5 py-0.5 rounded-md text-[11px] font-mono tabular-nums font-medium border leading-none shrink-0"
            :class="liveBadge.className"
          >
            {{ liveBadge.text }}
          </span>
        </div>
        <div v-if="series.length > 1 || subtitle" class="flex flex-wrap items-center gap-x-3 gap-y-1 mt-1">
          <span v-if="subtitle" class="text-[11px] text-slate-400">{{ subtitle }}</span>
          <span
            v-for="s in series"
            :key="`leg-${s.key}`"
            class="inline-flex items-center gap-1.5 text-[11px] text-slate-300"
          >
            <span
              class="inline-block w-2.5 rounded-full shrink-0"
              :style="{
                height: s.dashed ? '0px' : '2px',
                borderTop: s.dashed ? `2px dashed ${s.color}` : undefined,
                backgroundColor: s.dashed ? 'transparent' : s.color
              }"
            ></span>
            <span>{{ s.label }}</span>
            <strong
              v-if="latestSeriesValue(s) !== null"
              class="font-mono tabular-nums font-medium text-slate-100"
            >
              {{ formatValueFor(s, latestSeriesValue(s)!) }}
            </strong>
          </span>
        </div>
      </div>

      <div v-if="stats.length" class="flex items-center gap-3 text-[11px] shrink-0">
        <div v-for="st in stats" :key="st.label" class="flex items-baseline gap-1">
          <span class="text-slate-400">{{ st.label }}</span>
          <strong class="font-mono tabular-nums font-medium" :class="st.className || 'text-slate-100'">
            {{ st.value }}
          </strong>
        </div>
      </div>
    </div>

    <!-- Pixel-exact Plot Surface -->
    <div class="flex flex-col h-[188px] shrink-0 bg-[#090c13] border border-[#192131] rounded-lg px-2.5 pt-2.5 pb-1.5 overflow-hidden">
      <div class="flex flex-1 min-h-0 gap-2">
        <!-- Y-Axis Labels -->
        <div
          class="relative w-11 shrink-0 select-none text-[10px] font-mono tabular-nums text-slate-400 text-right"
          aria-hidden="true"
        >
          <template v-if="plotHeight > 0">
            <span
              v-for="(tick, idx) in renderedTicks"
              :key="`yt-${idx}`"
              class="absolute right-0 -translate-y-1/2 leading-none whitespace-nowrap"
              :style="{ top: `${tick.pct}%` }"
            >
              {{ tick.label }}
            </span>
          </template>
        </div>

        <!-- Inner Interactive Plot Area (100% aligned with crosshair math) -->
        <div
          ref="plotRef"
          class="relative flex-1 min-w-0 min-h-0 h-full overflow-hidden cursor-crosshair select-none touch-none"
          @mousemove="handlePointerMove"
          @mouseleave="clearHover"
        >
          <svg
            v-if="plotWidth > 0 && plotHeight > 0"
            :viewBox="`0 0 ${plotWidth} ${plotHeight}`"
            class="absolute inset-0 block w-full h-full"
          >
            <defs>
              <linearGradient
                v-for="s in filledSeries"
                :id="`boba-chart-grad-${uid}-${s.key}`"
                :key="`grad-${s.key}`"
                x1="0"
                y1="0"
                x2="0"
                y2="1"
              >
                <stop offset="0%" :stop-color="s.color" :stop-opacity="s.fillOpacity ?? 0.24" />
                <stop offset="100%" :stop-color="s.color" stop-opacity="0.01" />
              </linearGradient>
              <clipPath :id="`boba-chart-clip-${uid}`">
                <rect x="0" :y="PAD_Y - 2" :width="plotWidth" :height="Math.max(1, plotHeight - PAD_Y * 2 + 4)" />
              </clipPath>
            </defs>

            <!-- Horizontal Grid Lines -->
            <g>
              <line
                v-for="(tick, idx) in renderedTicks"
                :key="`gl-${idx}`"
                x1="0"
                :x2="plotWidth"
                :y1="tick.y"
                :y2="tick.y"
                :stroke="idx === 0 ? '#273248' : '#1b2434'"
                stroke-width="1"
                :stroke-dasharray="idx === 0 ? undefined : '3 4'"
              />
            </g>

            <!-- Optional Threshold / Capacity Reference Lines -->
            <g v-for="(refLine, rIdx) in renderedRefLines" :key="`rl-${rIdx}`">
              <line
                x1="0"
                :x2="plotWidth"
                :y1="refLine.y"
                :y2="refLine.y"
                :stroke="refLine.color"
                stroke-opacity="0.55"
                stroke-width="1"
                stroke-dasharray="4 4"
              />
              <text
                v-if="refLine.label"
                :x="plotWidth - 4"
                :y="Math.max(10, refLine.y - 4)"
                text-anchor="end"
                :fill="refLine.color"
                fill-opacity="0.85"
                font-size="9.5"
                font-family="ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace"
              >
                {{ refLine.label }}
              </text>
            </g>

            <!-- Data Series -->
            <g v-if="hasAnyData" :clip-path="`url(#boba-chart-clip-${uid})`">
              <template v-for="item in renderedSeries" :key="`area-${item.key}`">
                <path
                  v-if="item.areaPath"
                  :d="item.areaPath"
                  :fill="`url(#boba-chart-grad-${uid}-${item.key})`"
                />
              </template>
              <template v-for="item in renderedSeries" :key="`line-${item.key}`">
                <path
                  v-if="item.linePath"
                  :d="item.linePath"
                  fill="none"
                  :stroke="item.color"
                  :stroke-width="item.width"
                  :stroke-dasharray="item.dashed ? '5 4' : undefined"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </template>
            </g>

            <!-- Endpoint dot on newest sample of primary series -->
            <circle
              v-if="primaryLastPoint && activeHoverIdx === null"
              :cx="primaryLastPoint.x"
              :cy="primaryLastPoint.y"
              r="3.2"
              :fill="primaryLastPoint.color"
              stroke="#090c13"
              stroke-width="1.5"
            />

            <!-- Single-sample dot when only 1 point has arrived -->
            <g v-if="sampleCount === 1 && hasAnyData">
              <circle
                v-for="item in renderedSeries"
                v-show="item.lastPoint"
                :key="`single-${item.key}`"
                :cx="item.lastPoint?.x ?? 0"
                :cy="item.lastPoint?.y ?? 0"
                r="3.5"
                :fill="item.color"
                stroke="#090c13"
                stroke-width="1.5"
              />
            </g>

            <!-- Hover Crosshair + All Series Dots -->
            <g v-if="activeHoverIdx !== null && hoverX !== null" pointer-events="none">
              <line
                :x1="hoverX"
                :x2="hoverX"
                :y1="PAD_Y"
                :y2="plotHeight - PAD_Y"
                stroke="#64748b"
                stroke-opacity="0.7"
                stroke-width="1"
                stroke-dasharray="3 3"
              />
              <circle
                v-for="dot in hoverDots"
                :key="`hd-${dot.key}`"
                :cx="hoverX"
                :cy="dot.y"
                r="4"
                :fill="dot.color"
                stroke="#090c13"
                stroke-width="1.75"
              />
            </g>
          </svg>

          <!-- Empty State Overlay -->
          <div
            v-if="!hasAnyData"
            class="absolute inset-0 flex items-center justify-center pointer-events-none"
          >
            <span class="text-[11px] font-mono text-slate-500">{{ emptyLabel }}</span>
          </div>

          <!-- Dark Elevated Hover Tooltip -->
          <div
            v-if="activeHoverIdx !== null && hoverX !== null && hoverRows.length"
            class="absolute top-1.5 z-30 pointer-events-none bg-[#121722]/95 border border-[#2a3448] rounded-lg px-2.5 py-2 shadow-[0_10px_28px_-8px_rgba(0,0,0,0.85)] backdrop-blur-sm min-w-[132px]"
            :style="tooltipStyle"
          >
            <div class="text-[10px] font-mono tabular-nums text-slate-400 pb-1 mb-1 border-b border-[#222c3f]">
              {{ hoverTimestamp }}
            </div>
            <div class="flex flex-col gap-1">
              <div
                v-for="row in hoverRows"
                :key="`hr-${row.key}`"
                class="flex items-center justify-between gap-3 text-[11px]"
              >
                <span class="inline-flex items-center gap-1.5 text-slate-300">
                  <span class="w-2 h-2 rounded-full shrink-0" :style="{ backgroundColor: row.color }"></span>
                  {{ row.label }}
                </span>
                <strong class="font-mono tabular-nums font-medium text-slate-100">{{ row.value }}</strong>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- X-Axis Time Labels -->
      <div class="flex items-center justify-between text-[10px] font-mono tabular-nums text-slate-500 pl-[52px] pt-1.5 mt-0.5 shrink-0">
        <span>{{ xLabels.start }}</span>
        <span>{{ xLabels.mid }}</span>
        <span :class="xLabels.end === 'Live' ? 'text-emerald-400' : 'text-slate-400'">{{ xLabels.end }}</span>
      </div>
    </div>

    <!-- Optional Interpretation / Status Footer -->
    <div v-if="$slots.note" class="shrink-0">
      <slot name="note" />
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { buildAreaPath, buildMonotonePath, type PlotPoint } from '../utils/chartMath';

export interface ChartSeriesInput {
  key: string;
  label: string;
  color: string;
  values: (number | null)[];
  fill?: boolean;
  fillOpacity?: number;
  width?: number;
  dashed?: boolean;
  formatValue?: (val: number, index: number) => string;
}

export interface ChartReferenceLine {
  value: number;
  label?: string;
  color: string;
}

export interface ChartStat {
  label: string;
  value: string;
  className?: string;
}

export interface ChartBadge {
  text: string;
  className: string;
}

const props = withDefaults(
  defineProps<{
    title: string;
    subtitle?: string;
    dotColor?: string;
    liveBadge?: ChartBadge | null;
    stats?: ChartStat[];
    series: ChartSeriesInput[];
    timestamps: string[];
    maxPoints: number;
    yMin?: number;
    yMax: number;
    yTicks: number[];
    formatTick?: (value: number) => string;
    referenceLines?: ChartReferenceLine[];
    hoverIndex?: number | null;
    emptyLabel?: string;
  }>(),
  {
    subtitle: '',
    dotColor: '',
    liveBadge: null,
    stats: () => [],
    yMin: 0,
    formatTick: (v: number) => String(v),
    referenceLines: () => [],
    hoverIndex: undefined,
    emptyLabel: 'Menunggu data...'
  }
);

const emit = defineEmits<{
  (e: 'hover-index', idx: number | null): void;
}>();

const PAD_Y = 8;
const uid = `c${Math.random().toString(36).slice(2, 8)}`;

const plotRef = ref<HTMLElement | null>(null);
const plotWidth = ref(0);
const plotHeight = ref(0);
const localHoverIndex = ref<number | null>(null);
let resizeObserver: ResizeObserver | null = null;

function measurePlot() {
  if (!plotRef.value) return;
  const rect = plotRef.value.getBoundingClientRect();
  const nextW = Math.max(0, Math.floor(rect.width));
  const nextH = Math.max(0, Math.floor(rect.height));
  if (nextW !== plotWidth.value) plotWidth.value = nextW;
  if (nextH !== plotHeight.value) plotHeight.value = nextH;
}

onMounted(() => {
  measurePlot();
  if (typeof ResizeObserver !== 'undefined' && plotRef.value) {
    resizeObserver = new ResizeObserver(measurePlot);
    resizeObserver.observe(plotRef.value);
  }
  window.addEventListener('resize', measurePlot);
});

onUnmounted(() => {
  if (resizeObserver) {
    resizeObserver.disconnect();
    resizeObserver = null;
  }
  window.removeEventListener('resize', measurePlot);
});

const sampleCount = computed(() => props.timestamps.length);
const safeSpan = computed(() => Math.max(1e-6, props.yMax - props.yMin));
const plotInnerH = computed(() => Math.max(1, plotHeight.value - PAD_Y * 2));

function xForIndex(idx: number): number {
  const denom = Math.max(1, props.maxPoints - 1);
  const slot = Math.max(0, props.maxPoints - sampleCount.value) + idx;
  return (slot / denom) * plotWidth.value;
}

function yForValue(val: number): number {
  const ratio = Math.min(1, Math.max(0, (val - props.yMin) / safeSpan.value));
  return PAD_Y + (1 - ratio) * plotInnerH.value;
}

const renderedTicks = computed(() => {
  const sorted = [...props.yTicks].sort((a, b) => a - b);
  return sorted.map((val) => {
    const y = yForValue(val);
    const pct = plotHeight.value > 0 ? (y / plotHeight.value) * 100 : 0;
    return {
      val,
      y,
      pct,
      label: props.formatTick(val)
    };
  });
});

const renderedRefLines = computed(() =>
  props.referenceLines
    .filter((r) => Number.isFinite(r.value) && r.value > props.yMin && r.value < props.yMax)
    .map((r) => ({
      ...r,
      y: yForValue(r.value)
    }))
);

const filledSeries = computed(() => props.series.filter((s) => s.fill));

const hasAnyData = computed(() =>
  props.series.some((s) => s.values.some((v) => typeof v === 'number' && Number.isFinite(v)))
);

const renderedSeries = computed(() =>
  props.series.map((s) => {
    const pts: PlotPoint[] = [];
    let lastPoint: PlotPoint | null = null;
    for (let i = 0; i < s.values.length; i++) {
      const v = s.values[i];
      if (typeof v === 'number' && Number.isFinite(v)) {
        const pt = { x: xForIndex(i), y: yForValue(v) };
        pts.push(pt);
        lastPoint = pt;
      }
    }
    const minY = PAD_Y;
    const maxY = plotHeight.value - PAD_Y;
    return {
      key: s.key,
      color: s.color,
      width: s.width ?? 2,
      dashed: Boolean(s.dashed),
      linePath: pts.length >= 2 ? buildMonotonePath(pts, minY, maxY) : '',
      areaPath: s.fill && pts.length >= 2 ? buildAreaPath(pts, maxY, minY, maxY) : '',
      lastPoint
    };
  })
);

const primaryLastPoint = computed(() => {
  if (sampleCount.value < 2) return null;
  const first = renderedSeries.value[0];
  if (!first?.lastPoint) return null;
  return { x: first.lastPoint.x, y: first.lastPoint.y, color: first.color };
});

function latestSeriesValue(s: ChartSeriesInput): number | null {
  for (let i = s.values.length - 1; i >= 0; i--) {
    const v = s.values[i];
    if (typeof v === 'number' && Number.isFinite(v)) return v;
  }
  return null;
}

function formatValueFor(s: ChartSeriesInput, val: number, idx?: number): string {
  const i = idx ?? Math.max(0, s.values.length - 1);
  if (s.formatValue) return s.formatValue(val, i);
  return props.formatTick(val);
}

const xLabels = computed(() => {
  const n = sampleCount.value;
  if (n === 0) return { start: '--:--:--', mid: '--:--:--', end: '--:--:--' };
  const start = props.timestamps[0] ?? '--:--:--';
  const mid = props.timestamps[Math.floor((n - 1) / 2)] ?? '--:--:--';
  const end = props.timestamps[n - 1] ?? 'Live';
  return { start, mid, end };
});

const activeHoverIdx = computed<number | null>(() => {
  const idx = props.hoverIndex !== undefined ? props.hoverIndex : localHoverIndex.value;
  if (idx === null || sampleCount.value === 0) return null;
  if (idx < 0 || idx >= sampleCount.value) return null;
  return idx;
});

watch(
  () => [props.timestamps.length, props.timestamps[0], props.maxPoints] as const,
  ([newLen, newFirst, newMax], [oldLen, oldFirst, oldMax]) => {
    if (localHoverIndex.value === null) return;
    if (newLen === 0 || newLen < oldLen || newMax !== oldMax) {
      localHoverIndex.value = null;
      return;
    }
    if (oldFirst !== undefined && newFirst !== oldFirst && newLen === oldLen) {
      const next = localHoverIndex.value - 1;
      localHoverIndex.value = next < 0 ? null : next;
    } else if (localHoverIndex.value >= newLen) {
      localHoverIndex.value = newLen - 1;
    }
  }
);

function clearHover() {
  localHoverIndex.value = null;
  emit('hover-index', null);
}

const hoverX = computed<number | null>(() => {
  if (activeHoverIdx.value === null || plotWidth.value <= 0) return null;
  return xForIndex(activeHoverIdx.value);
});

const hoverTimestamp = computed(() => {
  if (activeHoverIdx.value === null) return '';
  return props.timestamps[activeHoverIdx.value] ?? '';
});

const hoverDots = computed(() => {
  if (activeHoverIdx.value === null) return [];
  const idx = activeHoverIdx.value;
  const out: { key: string; y: number; color: string }[] = [];
  for (const s of props.series) {
    const v = s.values[idx];
    if (typeof v === 'number' && Number.isFinite(v)) {
      out.push({ key: s.key, y: yForValue(v), color: s.color });
    }
  }
  return out;
});

const hoverRows = computed(() => {
  if (activeHoverIdx.value === null) return [];
  const idx = activeHoverIdx.value;
  return props.series
    .map((s) => {
      const v = s.values[idx];
      if (typeof v !== 'number' || !Number.isFinite(v)) return null;
      return {
        key: s.key,
        label: s.label,
        color: s.color,
        value: formatValueFor(s, v, idx)
      };
    })
    .filter((row): row is { key: string; label: string; color: string; value: string } => row !== null);
});

const tooltipStyle = computed(() => {
  if (hoverX.value === null || plotWidth.value <= 0) return {};
  const flipLeft = hoverX.value > plotWidth.value * 0.62;
  if (flipLeft) {
    return {
      right: `${Math.max(6, plotWidth.value - hoverX.value + 12)}px`
    };
  }
  return {
    left: `${Math.max(6, hoverX.value + 12)}px`
  };
});

function handlePointerMove(e: MouseEvent) {
  if (!plotRef.value || sampleCount.value === 0) {
    clearHover();
    return;
  }
  const rect = plotRef.value.getBoundingClientRect();
  if (rect.width <= 0) return;
  const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  const denom = Math.max(1, props.maxPoints - 1);
  const slot = Math.round(rel * denom);
  const offset = Math.max(0, props.maxPoints - sampleCount.value);
  const idx = slot - offset;
  if (idx < 0 || idx >= sampleCount.value) {
    clearHover();
    return;
  }
  localHoverIndex.value = idx;
  emit('hover-index', idx);
}
</script>
