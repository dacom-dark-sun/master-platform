<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <p class="intro-line">
      Мастера, с которыми вы контактировали по QR-коду или заявке.
    </p>

    <div class="masters-grid">
      <article v-for="m in state.savedMasters" :key="m.id" class="master-card">
        <div class="m-head">
          <img :src="m.avatar" :alt="m.name" class="m-avatar" />
          <div class="m-info">
            <div class="m-title-row">
              <h3 class="m-name">{{ m.name }}</h3>
              <span v-if="activeOrdersCount(m.id) > 0" class="m-orders-tag num">
                Заказов: {{ activeOrdersCount(m.id) }}
              </span>
            </div>
            <div class="m-role">{{ m.role }}</div>
            <div class="m-source">{{ m.sourceTag }} · {{ m.city }}</div>
          </div>
        </div>

        <div v-if="state.settings.bonusesEnabled" class="m-bonus-strip">
          <div>
            <div class="m-bal-val display-num">{{ m.bonusBalance }} баллов</div>
            <div class="m-bal-label">Бонусный баланс у мастера</div>
          </div>
          <button
            v-if="state.settings.featureBounty"
            type="button"
            class="bounty-link"
            @click="shareBounty(m)"
          >
            <AppIcon name="gift" :size="14" />
            Другу +300 б.
          </button>
        </div>

        <div class="m-foot">
          <BaseButton variant="jade" size="sm" class="m-cta" @click="openStorefront(m.id)">
            Открыть витрину
            <AppIcon name="arrow-right" :size="15" />
          </BaseButton>
        </div>
      </article>
    </div>
  </div>
</template>

<script setup>
import { state, openStorefront, showToast } from '../../store/appStore';
import BaseButton from '../../ui/components/BaseButton.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

function activeOrdersCount(masterId) {
  return state.orders.filter(o => o.masterId === masterId && o.isCurrentClient).length;
}

function shareBounty(master) {
  const link = `https://masters.ru/@${master.slug}?ref=olga-300`;
  if (navigator.clipboard) navigator.clipboard.writeText(link).catch(() => {});
  showToast(`Купон +300 б. к мастеру ${master.name} скопирован`);
}
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 14px; }

.intro-line {
  font-size: 13px;
  color: var(--ink-3);
}

.masters-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 14px;
}

.screen.is-desktop .masters-grid {
  grid-template-columns: repeat(2, 1fr);
  gap: 18px;
}

.master-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 16px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.m-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.m-avatar {
  width: 52px;
  height: 52px;
  border-radius: 16px;
  object-fit: cover;
  flex-shrink: 0;
  border: 1px solid var(--border);
}

.m-info {
  flex: 1;
  min-width: 0;
}

.m-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.m-name {
  font-family: var(--font-display);
  font-size: 16.5px;
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.2;
}

.m-orders-tag {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--info);
  background: var(--info-tint);
  padding: 3px 8px;
  border-radius: var(--r-pill);
  white-space: nowrap;
  flex-shrink: 0;
}

.m-role {
  font-size: 13px;
  color: var(--ink-2);
  margin-top: 3px;
  line-height: 1.38;
}

.m-source {
  font-size: 12px;
  color: var(--ink-3);
  margin-top: 3px;
}

.m-bonus-strip {
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.m-bal-val {
  font-size: 19px;
  font-weight: 700;
  color: var(--jade);
  line-height: 1.15;
}

.m-bal-label {
  font-size: 12px;
  color: var(--ink-3);
  margin-top: 2px;
}

.bounty-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 7px 11px;
  border-radius: var(--r-pill);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--jade-ink);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  flex-shrink: 0;
  transition: transform var(--t-press) var(--ease-out), border-color var(--t-ui) ease;
}

.bounty-link:active { transform: scale(0.96); }

.m-foot {
  margin-top: auto;
  display: flex;
  justify-content: flex-end;
}

.screen:not(.is-desktop) .m-cta {
  width: 100%;
}
</style>
