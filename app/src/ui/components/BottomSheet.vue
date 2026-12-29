<template>
  <div
    class="sheet-layer"
    :class="{ 'is-open': open, 'is-desktop': state.viewportMode === 'desktop' }"
    :aria-hidden="!open"
    @click.self="$emit('close')"
  >
    <div class="sheet-card" role="dialog" aria-modal="true" :aria-label="title">
      <div class="sheet-handle" aria-hidden="true"></div>
      <div class="sheet-head">
        <h2 class="sheet-title">{{ title }}</h2>
        <button type="button" class="close-btn" aria-label="Закрыть" @click="$emit('close')">
          <AppIcon name="close" :size="18" />
        </button>
      </div>
      <div class="sheet-body">
        <slot />
      </div>
    </div>
  </div>
</template>

<script setup>
import { onMounted, onUnmounted } from 'vue';
import { state } from '../../store/appStore';
import AppIcon from './AppIcon.vue';

const props = defineProps({
  open: { type: Boolean, default: false },
  title: { type: String, default: '' },
});
const emit = defineEmits(['close']);

function onKey(e) {
  if (e.key === 'Escape' && props.open) emit('close');
}
onMounted(() => window.addEventListener('keydown', onKey));
onUnmounted(() => window.removeEventListener('keydown', onKey));
</script>

<style scoped>
.sheet-layer {
  position: absolute;
  inset: 0;
  z-index: var(--z-sheet);
  background: var(--backdrop);
  display: flex;
  align-items: flex-end;
  justify-content: center;
  padding: 12px;
  opacity: 0;
  visibility: hidden;
  pointer-events: none;
  transition: opacity var(--t-ui) var(--ease-out), visibility var(--t-ui) var(--ease-out);
}

.sheet-layer.is-open {
  opacity: 1;
  visibility: visible;
  pointer-events: auto;
}

.sheet-card {
  width: 100%;
  max-width: 440px;
  max-height: 88%;
  overflow-y: auto;
  background: var(--surface-elevated);
  border: 1px solid var(--border);
  border-radius: 26px;
  padding: 12px 20px 22px;
  box-shadow: var(--shadow-sheet);
  transform: translateY(24px) scale(0.98);
  transition: transform var(--t-sheet) var(--ease-drawer);
}

.sheet-layer.is-open .sheet-card {
  transform: translateY(0) scale(1);
}

.sheet-handle {
  width: 38px;
  height: 4px;
  border-radius: 2px;
  background: var(--border-strong);
  margin: 0 auto 14px;
}

.sheet-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
}

.sheet-title {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.close-btn {
  width: 36px;
  height: 36px;
  border-radius: 50%;
  background: var(--surface-muted);
  color: var(--ink-2);
  display: grid;
  place-items: center;
  transition: transform var(--t-press) var(--ease-out), background-color var(--t-ui) ease;
}

.close-btn:active { transform: scale(0.94); }

.sheet-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.sheet-layer.is-desktop {
  align-items: center;
}

.sheet-layer.is-desktop .sheet-handle {
  display: none;
}

@media (prefers-reduced-motion: reduce) {
  .sheet-card { transform: none; }
}
</style>
