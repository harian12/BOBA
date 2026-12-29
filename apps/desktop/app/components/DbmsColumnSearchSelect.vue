<template>
  <div ref="rootRef" :class="['relative', fullWidth ? 'w-full' : 'shrink-0']">
    <!-- Trigger Button -->
    <button
      ref="triggerRef"
      type="button"
      :disabled="disabled"
      @click="toggleOpen"
      @keydown="onTriggerKeydown"
      :title="selectedColumn ? `${selectedColumn.name} (${selectedColumn.data_type})` : placeholder"
      :class="[
        'bg-boba-950 border rounded px-2 py-1 text-xs focus:outline-none flex items-center justify-between gap-1.5 transition',
        fullWidth ? 'w-full' : 'min-w-[180px] max-w-[260px]',
        disabled ? 'opacity-50 cursor-not-allowed border-boba-800 text-slate-500' : 'cursor-pointer',
        isOpen
          ? 'border-sky-500 text-slate-100 ring-1 ring-sky-500/30'
          : 'border-boba-700 hover:border-sky-600/70 text-slate-200',
        triggerClass
      ]"
    >
      <span v-if="selectedColumn" class="truncate flex items-center gap-1 min-w-0">
        <span class="truncate font-mono text-sky-300">{{ selectedColumn.name }}</span>
        <span class="text-[10px] text-slate-500 font-mono shrink-0">({{ selectedColumn.data_type }})</span>
      </span>
      <span v-else class="truncate text-slate-500">{{ placeholder }}</span>
      <Icon
        icon="lucide:chevron-down"
        :class="['w-3.5 h-3.5 text-slate-400 shrink-0 transition-transform duration-150', isOpen ? 'rotate-180 text-sky-400' : '']"
      />
    </button>

    <!-- Floating Searchable Dropdown (Teleported to avoid clipping inside overflow-y-auto containers) -->
    <Teleport to="body">
      <div
        v-if="isOpen"
        ref="dropdownRef"
        :style="dropdownStyle"
        class="fixed z-[9999] bg-[#111622] border border-sky-700/70 rounded-lg shadow-2xl overflow-hidden font-mono text-xs flex flex-col"
        @mousedown.stop
      >
        <!-- Search Box -->
        <div class="p-1.5 bg-[#0b0f18] border-b border-boba-800 shrink-0">
          <div class="relative flex items-center">
            <Icon icon="lucide:search" class="w-3.5 h-3.5 absolute left-2 text-slate-400 pointer-events-none" />
            <input
              ref="searchInputRef"
              v-model="searchQuery"
              type="text"
              placeholder="Cari kolom..."
              @keydown="onSearchKeydown"
              class="w-full bg-boba-950 border border-boba-700 focus:border-sky-500 rounded pl-7 pr-6 py-1 text-[11px] text-slate-100 placeholder-slate-500 focus:outline-none"
            />
            <button
              v-if="searchQuery"
              type="button"
              @click="clearSearch"
              class="absolute right-1.5 text-slate-400 hover:text-white text-[11px] leading-none"
              title="Bersihkan pencarian"
            >
              ✕
            </button>
          </div>
          <div class="mt-1 px-0.5 flex items-center justify-between text-[10px] text-slate-500 font-sans">
            <span>{{ filteredColumns.length }} / {{ columns.length }} kolom</span>
            <button
              v-if="allowClear && modelValue"
              type="button"
              @click="selectValue('')"
              class="text-slate-400 hover:text-rose-300 transition"
            >
              Kosongkan
            </button>
          </div>
        </div>

        <!-- Options List -->
        <div ref="listRef" class="max-h-60 overflow-y-auto divide-y divide-boba-850/60">
          <button
            v-for="(col, idx) in filteredColumns"
            :key="col.name"
            :data-option-idx="idx"
            type="button"
            @click="selectValue(col.name)"
            @mouseenter="highlightedIndex = idx"
            :class="[
              'w-full px-2.5 py-1.5 text-left flex items-center justify-between gap-2 transition cursor-pointer',
              idx === highlightedIndex
                ? 'bg-sky-900/60 text-white'
                : modelValue === col.name
                  ? 'bg-sky-950/70 text-sky-200'
                  : 'text-slate-200 hover:bg-boba-800/80'
            ]"
          >
            <div class="flex items-center gap-1.5 min-w-0">
              <Icon
                v-if="col.is_primary_key"
                icon="lucide:key"
                class="w-3 h-3 text-amber-400 shrink-0"
                title="Primary Key"
              />
              <span class="truncate font-semibold" :class="modelValue === col.name ? 'text-sky-300' : ''">
                {{ col.name }}
              </span>
            </div>
            <div class="flex items-center gap-1.5 shrink-0">
              <span class="text-[10px] text-amber-300/80">{{ col.data_type }}</span>
              <Icon
                v-if="modelValue === col.name"
                icon="lucide:check"
                class="w-3 h-3 text-sky-400"
              />
            </div>
          </button>

          <div
            v-if="filteredColumns.length === 0"
            class="px-3 py-4 text-center text-[11px] text-slate-500 font-sans italic"
          >
            Tidak ada kolom yang cocok.
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue';
import { Icon } from '@iconify/vue';
import type { DbColumnMeta } from '../types/index.js';

const props = withDefaults(
  defineProps<{
    modelValue: string;
    columns: DbColumnMeta[];
    placeholder?: string;
    disabled?: boolean;
    fullWidth?: boolean;
    allowClear?: boolean;
    triggerClass?: string;
  }>(),
  {
    placeholder: '-- Pilih Kolom --',
    disabled: false,
    fullWidth: false,
    allowClear: true,
    triggerClass: '',
  }
);

const emit = defineEmits<{
  (e: 'update:modelValue', value: string): void;
  (e: 'change', value: string): void;
}>();

const rootRef = ref<HTMLElement | null>(null);
const triggerRef = ref<HTMLButtonElement | null>(null);
const dropdownRef = ref<HTMLElement | null>(null);
const searchInputRef = ref<HTMLInputElement | null>(null);
const listRef = ref<HTMLElement | null>(null);

const isOpen = ref(false);
const searchQuery = ref('');
const highlightedIndex = ref(0);
const dropdownStyle = ref<Record<string, string>>({});

const selectedColumn = computed(() =>
  props.columns.find((c) => c.name === props.modelValue) || null
);

const filteredColumns = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  if (!q) return props.columns;
  return props.columns.filter(
    (c) =>
      c.name.toLowerCase().includes(q) ||
      (c.data_type && c.data_type.toLowerCase().includes(q))
  );
});

watch(filteredColumns, () => {
  highlightedIndex.value = 0;
});

function updateDropdownPosition() {
  const el = triggerRef.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  const margin = 8;
  const estimatedHeight = 300;
  const minWidth = Math.max(rect.width, 260);
  const maxWidth = Math.min(360, window.innerWidth - margin * 2);
  const width = Math.min(minWidth, maxWidth);

  let left = rect.left;
  if (left + width > window.innerWidth - margin) {
    left = Math.max(margin, window.innerWidth - margin - width);
  }

  const spaceBelow = window.innerHeight - rect.bottom - margin;
  const spaceAbove = rect.top - margin;
  const openAbove = spaceBelow < 220 && spaceAbove > spaceBelow;

  if (openAbove) {
    const bottom = window.innerHeight - rect.top + 4;
    dropdownStyle.value = {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(bottom)}px`,
      width: `${Math.round(width)}px`,
      maxHeight: `${Math.max(160, Math.min(estimatedHeight, spaceAbove - 4))}px`,
    };
  } else {
    const top = rect.bottom + 4;
    dropdownStyle.value = {
      left: `${Math.round(left)}px`,
      top: `${Math.round(top)}px`,
      width: `${Math.round(width)}px`,
      maxHeight: `${Math.max(160, Math.min(estimatedHeight, spaceBelow - 4))}px`,
    };
  }
}

async function openDropdown() {
  if (props.disabled || isOpen.value) return;
  searchQuery.value = '';
  isOpen.value = true;
  const selectedIdx = props.columns.findIndex((c) => c.name === props.modelValue);
  highlightedIndex.value = selectedIdx >= 0 ? selectedIdx : 0;
  updateDropdownPosition();
  await nextTick();
  searchInputRef.value?.focus();
  scrollHighlightedIntoView();
}

function closeDropdown(focusTrigger = false) {
  if (!isOpen.value) return;
  isOpen.value = false;
  searchQuery.value = '';
  if (focusTrigger) {
    nextTick(() => triggerRef.value?.focus());
  }
}

function toggleOpen() {
  if (props.disabled) return;
  if (isOpen.value) {
    closeDropdown(false);
  } else {
    openDropdown();
  }
}

function clearSearch() {
  searchQuery.value = '';
  nextTick(() => searchInputRef.value?.focus());
}

function selectValue(val: string) {
  emit('update:modelValue', val);
  emit('change', val);
  closeDropdown(false);
}

function scrollHighlightedIntoView() {
  nextTick(() => {
    const target = listRef.value?.querySelector(`[data-option-idx="${highlightedIndex.value}"]`) as HTMLElement | null;
    target?.scrollIntoView({ block: 'nearest' });
  });
}

function onTriggerKeydown(e: KeyboardEvent) {
  if (props.disabled) return;
  if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
    e.preventDefault();
    openDropdown();
  }
}

function onSearchKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    e.preventDefault();
    closeDropdown(true);
    return;
  }
  if (e.key === 'ArrowDown') {
    e.preventDefault();
    if (filteredColumns.value.length > 0) {
      highlightedIndex.value = (highlightedIndex.value + 1) % filteredColumns.value.length;
      scrollHighlightedIntoView();
    }
    return;
  }
  if (e.key === 'ArrowUp') {
    e.preventDefault();
    if (filteredColumns.value.length > 0) {
      highlightedIndex.value =
        (highlightedIndex.value - 1 + filteredColumns.value.length) % filteredColumns.value.length;
      scrollHighlightedIntoView();
    }
    return;
  }
  if (e.key === 'Enter') {
    e.preventDefault();
    const chosen = filteredColumns.value[highlightedIndex.value];
    if (chosen) {
      selectValue(chosen.name);
    }
  }
}

function onDocumentMouseDown(e: MouseEvent) {
  if (!isOpen.value) return;
  const target = e.target as Node | null;
  if (!target) return;
  if (rootRef.value?.contains(target) || dropdownRef.value?.contains(target)) return;
  closeDropdown(false);
}

function onWindowScrollOrResize(e: Event) {
  if (!isOpen.value) return;
  // Ignore scrolling inside the dropdown list itself
  if (e.type === 'scroll' && dropdownRef.value?.contains(e.target as Node | null)) return;
  updateDropdownPosition();
}

onMounted(() => {
  document.addEventListener('mousedown', onDocumentMouseDown);
  window.addEventListener('resize', onWindowScrollOrResize);
  window.addEventListener('scroll', onWindowScrollOrResize, true);
});

onUnmounted(() => {
  document.removeEventListener('mousedown', onDocumentMouseDown);
  window.removeEventListener('resize', onWindowScrollOrResize);
  window.removeEventListener('scroll', onWindowScrollOrResize, true);
});
</script>
