<template>
  <div class="toast-wrap" :class="{ 'is-visible': state.toast.visible }" role="status" aria-live="polite">
    <div class="toast-pill">
      <span class="toast-dot" aria-hidden="true"></span>
      <span>{{ state.toast.text }}</span>
    </div>
  </div>
</template>

<script setup>
import { state } from '../../store/appStore';
</script>

<style scoped>
.toast-wrap {
  position: fixed;
  top: 66px;
  left: 50%;
  transform: translate(-50%, -10px) scale(0.96);
  z-index: var(--z-toast);
  opacity: 0;
  visibility: hidden;
  pointer-events: none;
  transition: opacity 220ms var(--ease-out), transform 220ms var(--ease-out), visibility 220ms var(--ease-out);
}

.toast-wrap.is-visible {
  opacity: 1;
  visibility: visible;
  transform: translate(-50%, 0) scale(1);
}

.toast-pill {
  display: inline-flex;
  align-items: center;
  gap: 9px;
  background: var(--primary);
  color: var(--on-primary);
  padding: 10px 16px;
  border-radius: var(--r-pill);
  font-size: 13.5px;
  font-weight: 500;
  box-shadow: var(--shadow-dock);
  max-width: min(92vw, 420px);
}

.toast-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--jade-bright);
  flex-shrink: 0;
}
</style>
