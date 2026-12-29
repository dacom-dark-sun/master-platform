<template>
  <AppShell :title="title" :mode="mode">
    <section class="placeholder-card">
      <div class="icon-wrap" aria-hidden="true">
        <AppIcon :name="icon" :size="24" />
      </div>
      <h1 class="title">{{ title }}</h1>
      <p class="desc">{{ description }}</p>
      <RouterLink to="/app/master/showcase" class="cta-link">
        Перейти к витрине
      </RouterLink>
    </section>
  </AppShell>
</template>

<script setup lang="ts">
import { RouterLink } from 'vue-router';
import AppIcon from '../../ui/components/AppIcon.vue';
import AppShell from '../../ui/components/AppShell.vue';

defineProps<{
  title: string;
  description: string;
  icon: string;
  mode: 'master' | 'client';
}>();
</script>

<style scoped>
.placeholder-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 28px 24px;
  box-shadow: var(--shadow-card);
  max-width: 560px;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 12px;
}

.icon-wrap {
  width: 48px;
  height: 48px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  color: var(--ink-2);
  display: grid;
  place-items: center;
}

.title {
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: 700;
}

.desc {
  font-size: 14px;
  color: var(--ink-2);
  line-height: 1.5;
}

.cta-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 16px;
  border-radius: var(--r-s);
  background: var(--primary);
  color: var(--on-primary);
  font-size: 14px;
  font-weight: 600;
  text-decoration: none;
}
</style>
