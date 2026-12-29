<template>
  <button
    type="button"
    role="switch"
    class="toggle"
    :class="{ 'is-on': modelValue }"
    :aria-checked="modelValue"
    @click="$emit('update:modelValue', !modelValue)"
  >
    <span class="track">
      <span class="thumb"></span>
    </span>
  </button>
</template>

<script setup>
defineProps({
  modelValue: { type: Boolean, required: true },
});
defineEmits(['update:modelValue']);
</script>

<style scoped>
.toggle {
  min-width: 48px;
  min-height: 44px;
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  flex-shrink: 0;
}

.track {
  width: 46px;
  height: 27px;
  border-radius: var(--r-pill);
  background: var(--border-strong);
  padding: 3px;
  display: flex;
  align-items: center;
  transition: background-color var(--t-ui) var(--ease-out);
}

.is-on .track {
  background: var(--jade);
}

.thumb {
  width: 21px;
  height: 21px;
  border-radius: 50%;
  background: #FFFFFF;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.22);
  transform: translateX(0);
  transition: transform var(--t-ui) var(--ease-out);
}

.is-on .thumb {
  transform: translateX(19px);
}
</style>
