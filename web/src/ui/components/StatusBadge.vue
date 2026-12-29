<template>
  <span class="status-badge" :class="`tone-${tone}`">
    <span class="glyph" :class="`shape-${shape}`" aria-hidden="true"></span>
    <slot />
  </span>
</template>

<script setup>
defineProps({
  tone: { type: String, default: 'neutral' }, // jade | warn | info | violet | danger | neutral
  shape: { type: String, default: 'dot' }, // dot | ring | square
});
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
</style>
