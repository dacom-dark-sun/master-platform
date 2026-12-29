<template>
  <button
    :type="type"
    class="base-btn"
    :class="[`v-${variant}`, `s-${size}`, { 'is-block': block }]"
    :disabled="disabled"
  >
    <slot />
  </button>
</template>

<script setup>
defineProps({
  variant: { type: String, default: 'primary' }, // primary | jade | secondary | soft | ghost | danger
  size: { type: String, default: 'md' }, // sm | md
  type: { type: String, default: 'button' },
  block: { type: Boolean, default: false },
  disabled: { type: Boolean, default: false },
});
</script>

<style scoped>
.base-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  font-weight: 600;
  white-space: nowrap;
  border-radius: var(--r-s);
  transition: transform var(--t-press) var(--ease-out),
              background-color var(--t-ui) ease,
              border-color var(--t-ui) ease,
              opacity var(--t-ui) ease;
}

.s-md {
  min-height: 44px;
  padding: 0 18px;
  font-size: 14px;
}

.s-sm {
  min-height: 44px;
  padding: 0 14px;
  font-size: 13.5px;
  border-radius: var(--r-s);
}

.is-block {
  width: 100%;
}

.base-btn:active:not(:disabled) {
  transform: scale(0.97);
}

.base-btn:disabled {
  opacity: 0.52;
  cursor: not-allowed;
}

.v-primary {
  background: var(--primary);
  color: var(--on-primary);
}
.v-jade {
  background: var(--jade);
  color: var(--on-jade);
}
.v-secondary {
  background: var(--surface);
  color: var(--ink);
  border: 1px solid var(--border-strong);
}
.v-soft {
  background: var(--surface-muted);
  color: var(--ink);
}
.v-ghost {
  background: transparent;
  color: var(--ink-2);
  padding: 0 10px;
}
.v-danger {
  background: var(--danger-tint);
  color: var(--danger);
}

@media (hover: hover) and (pointer: fine) {
  .v-primary:hover:not(:disabled) { background: var(--primary-hover); }
  .v-jade:hover:not(:disabled) { background: var(--jade-hover); }
  .v-secondary:hover:not(:disabled) { background: var(--surface-muted); }
  .v-soft:hover:not(:disabled) { background: var(--bg-subtle); }
  .v-ghost:hover:not(:disabled) { background: var(--surface-muted); color: var(--ink); }
}
</style>
