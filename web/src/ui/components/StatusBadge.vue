<template>
  <span class="status-badge" :class="`tone-${tone}`">
    <svg
      v-if="shape === 'check'"
      class="glyph shape-check"
      width="12"
      height="12"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <polyline points="20 6 9 17 4 12" />
    </svg>
    <span v-else class="glyph" :class="`shape-${shape}`" aria-hidden="true"></span>
    <slot />
  </span>
</template>

<script setup lang="ts">
withDefaults(
  defineProps<{
    tone?: 'jade' | 'warn' | 'info' | 'cyan' | 'danger' | 'neutral';
    shape?: 'dot' | 'ring' | 'square' | 'check';
  }>(),
  {
    tone: 'neutral',
    shape: 'dot',
  }
);
</script>

<style scoped>
.status-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border-radius: var(--r-pill);
  font-size: var(--fs-cap);
  font-weight: 600;
  line-height: 1.25;
  width: fit-content;
  white-space: nowrap;
  flex-shrink: 0;
}

.tone-jade { background: var(--jade-tint); color: var(--jade-ink); }
.tone-warn { background: var(--warn-tint); color: var(--warn); }
.tone-info { background: var(--info-tint); color: var(--info); }
.tone-cyan { background: var(--cyan-tint); color: var(--cyan); }
.tone-danger { background: var(--danger-tint); color: var(--danger); }
.tone-neutral { background: var(--surface-muted); color: var(--ink-2); }

.glyph { flex-shrink: 0; }
.shape-dot { width: 7px; height: 7px; border-radius: 50%; background: currentColor; }
.shape-ring { width: 8px; height: 8px; border-radius: 50%; border: 2px solid currentColor; }
.shape-square { width: 7px; height: 7px; border-radius: 2px; background: currentColor; }
.shape-check { display: block; }
</style>
