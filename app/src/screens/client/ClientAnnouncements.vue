<template>
  <div class="screen view-enter">
    <article
      v-for="ann in state.announcements"
      :key="ann.id"
      class="ann-card"
      :class="{ 'is-muted': !isSubscribed(ann.masterId) }"
    >
      <div class="ann-head">
        <div class="ann-author">
          <img :src="ann.masterAvatar" :alt="ann.masterName" class="ann-ava" />
          <div>
            <div class="ann-name">{{ ann.masterName }}</div>
            <div class="ann-time">{{ ann.time }}</div>
          </div>
        </div>
        <BaseButton
          variant="ghost"
          size="sm"
          @click="toggleMasterSubscription(ann.masterId)"
        >
          {{ isSubscribed(ann.masterId) ? 'Отписаться' : 'Вернуть подписку' }}
        </BaseButton>
      </div>

      <h3 class="ann-title">{{ ann.title }}</h3>
      <p class="ann-body">{{ ann.body }}</p>

      <div class="ann-foot">
        <span class="ann-meta">
          {{ isSubscribed(ann.masterId) ? 'Анонсы этого мастера включены' : 'Рассылки этого мастера отключены' }}
        </span>
        <BaseButton variant="jade" size="sm" @click="openStorefront(ann.masterId)">
          На витрину
          <AppIcon name="arrow-right" :size="15" />
        </BaseButton>
      </div>
    </article>
  </div>
</template>

<script setup>
import { state, openStorefront, toggleMasterSubscription } from '../../store/appStore';
import BaseButton from '../../ui/components/BaseButton.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

function isSubscribed(masterId) {
  const m = state.savedMasters.find(x => x.id === masterId);
  return m ? m.subscribed : true;
}
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 14px; }

.ann-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 11px;
  transition: opacity var(--t-ui) ease;
}

.ann-card.is-muted { opacity: 0.58; }

.ann-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.ann-author { display: flex; align-items: center; gap: 10px; }

.ann-ava {
  width: 40px;
  height: 40px;
  border-radius: 13px;
  object-fit: cover;
  border: 1px solid var(--border);
}

.ann-name { font-weight: 600; font-size: 14.5px; }
.ann-time { font-size: var(--fs-cap); color: var(--ink-3); }

.ann-title {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 600;
  letter-spacing: -0.02em;
}

.ann-body { font-size: 14px; color: var(--ink-2); line-height: 1.5; }

.ann-foot {
  padding-top: 12px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}

.ann-meta { font-size: var(--fs-cap); color: var(--ink-3); }
</style>
