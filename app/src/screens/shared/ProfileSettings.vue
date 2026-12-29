<template>
  <div class="screen view-enter" :class="{ 'is-desktop': state.viewportMode === 'desktop' }">
    <!-- Единый аккаунт и переключение роли -->
    <section class="group-card">
      <div class="profile-hero">
        <img :src="photos.anna" alt="Аватар аккаунта" class="p-avatar" />
        <div class="p-info">
          <h2 class="p-name">
            {{ state.role === 'master' ? state.settings.masterName : state.settings.clientName }}
          </h2>
          <div class="p-sub">
            Единый аккаунт «Платформы мастеров» · @{{ state.settings.slug }}
          </div>
        </div>
      </div>

      <div class="role-switch-bar">
        <button
          type="button"
          class="role-opt"
          :class="{ 'is-active': state.role === 'master' }"
          @click="switchRole('master', 'profile')"
        >
          <AppIcon name="store" :size="16" />
          Кабинет мастера
        </button>
        <button
          type="button"
          class="role-opt"
          :class="{ 'is-active': state.role === 'client' }"
          @click="switchRole('client', 'profile')"
        >
          <AppIcon name="user" :size="16" />
          Кабинет клиента
        </button>
      </div>
    </section>

    <!-- Оформление (Светлая / Тёмная тема) -->
    <section class="group-card">
      <h3 class="group-title">Оформление</h3>
      <div class="setting-row">
        <div>
          <div class="s-label">Тёмная тема «Ночная студия»</div>
          <div class="s-hint">Светлая тема оптимизирована под дневной свет на ярмарках.</div>
        </div>
        <ToggleSwitch
          :model-value="state.theme === 'dark'"
          @update:model-value="v => setTheme(v ? 'dark' : 'light')"
        />
      </div>
    </section>

    <!-- НАСТРОЙКИ МАСТЕРА -->
    <template v-if="state.role === 'master'">
      <section class="group-card">
        <h3 class="group-title">Прямая оплата (на ваши реквизиты)</h3>
        <div class="field-grid">
          <div class="field">
            <label for="payPhone">Телефон для СБП или реквизиты</label>
            <input id="payPhone" v-model="state.settings.paymentPhone" type="text" />
          </div>
          <div class="field">
            <label for="payBank">Банк / пояснение</label>
            <input id="payBank" v-model="state.settings.paymentBank" type="text" />
          </div>
        </div>
        <div class="setting-row">
          <div>
            <div class="s-label">Личный QR-код оплаты</div>
            <div class="s-hint">{{ state.settings.paymentQrLabel }} (любой банк, НПД или ИП)</div>
          </div>
          <BaseButton variant="secondary" size="sm" @click="showToast('Загрузка нового QR-кода оплаты')">
            Заменить QR
          </BaseButton>
        </div>
        <div class="setting-row">
          <div>
            <div class="s-label">Уникальные копейки для ручной сверки</div>
            <div class="s-hint">Подсказывает клиенту сумму вида 4 500,17 ₽.</div>
          </div>
          <ToggleSwitch v-model="state.settings.useKopekHint" />
        </div>
      </section>

      <section class="group-card">
        <h3 class="group-title">Способы получения заказов</h3>
        <div class="setting-row">
          <div>
            <div class="s-label">Самовывоз</div>
            <div class="s-hint">Адрес и время отображаются клиенту сразу при оформлении заявки.</div>
          </div>
          <ToggleSwitch v-model="state.settings.pickupEnabled" />
        </div>
        <div v-if="state.settings.pickupEnabled" class="field-grid">
          <div class="field">
            <label for="pkAddr">Адрес самовывоза</label>
            <input id="pkAddr" v-model="state.settings.pickupAddress" type="text" />
          </div>
          <div class="field">
            <label for="pkHours">График и контакт для договорённости</label>
            <input
              id="pkHours"
              v-model="state.settings.pickupHours"
              type="text"
              placeholder="Сб–Вс 12:00–19:00 или по договорённости: +7 ..."
            />
          </div>
        </div>
        <div class="setting-row">
          <div>
            <div class="s-label">Доставка (оплата при получении)</div>
            <div class="s-hint">Доставка оплачивается клиентом отдельно при получении в пункте выдачи.</div>
          </div>
          <ToggleSwitch v-model="state.settings.shippingEnabled" />
        </div>
        <div v-if="state.settings.shippingEnabled" class="channels-row">
          <button
            v-for="car in carrierOptions"
            :key="car.key"
            type="button"
            class="ch-pill"
            :class="{ 'is-on': state.settings.shippingCarriers[car.key] }"
            @click="state.settings.shippingCarriers[car.key] = !state.settings.shippingCarriers[car.key]"
          >
            <AppIcon v-if="state.settings.shippingCarriers[car.key]" name="check" :size="14" />
            {{ car.label }}
          </button>
        </div>
      </section>

      <section class="group-card">
        <h3 class="group-title">Бонусный баланс у мастера</h3>
        <div class="setting-row">
          <div>
            <div class="s-label">Использовать бонусные баллы</div>
            <div class="s-hint">Если отключить, витрина и заказы работают без начисления баллов.</div>
          </div>
          <ToggleSwitch v-model="state.settings.bonusesEnabled" />
        </div>
        <div v-if="state.settings.bonusesEnabled" class="field-grid cols-3">
          <div class="field">
            <label for="bWel">Вход по QR, б.</label>
            <input id="bWel" v-model.number="state.settings.bonusWelcome" type="number" min="0" />
          </div>
          <div class="field">
            <label for="bEarn">С покупки, %</label>
            <input id="bEarn" v-model.number="state.settings.bonusEarnPct" type="number" min="0" max="50" />
          </div>
          <div class="field">
            <label for="bMax">Скидка до, %</label>
            <input id="bMax" v-model.number="state.settings.bonusMaxRedeemPct" type="number" min="0" max="50" />
          </div>
        </div>
      </section>

      <section class="group-card">
        <h3 class="group-title">Дополнительные функции</h3>
        <div class="setting-row">
          <div>
            <div class="s-label">Запись по временным окнам</div>
            <div class="s-hint">Свободные слоты времени в карточках услуг и мастер-классов на витрине.</div>
          </div>
          <ToggleSwitch v-model="state.settings.featureSlots" />
        </div>
        <div class="setting-row">
          <div>
            <div class="s-label">Опросы и мини-квизы на витрине</div>
            <div class="s-hint">Анонимный подбор изделия за 2 вопроса без регистрации и 152-ФЗ.</div>
          </div>
          <ToggleSwitch v-model="state.settings.featureQuizzes" />
        </div>
        <div class="setting-row">
          <div>
            <div class="s-label">Реферальные баллы за друга (баунти)</div>
            <div class="s-hint">Кнопка «Подарить другу +300 б.» в карточке мастера у клиента.</div>
          </div>
          <ToggleSwitch v-model="state.settings.featureBounty" />
        </div>
      </section>

      <section class="group-card">
        <h3 class="group-title">Данные и экспорт базы</h3>
        <div class="setting-row">
          <div>
            <div class="s-label">Полная выгрузка CRM ({{ state.clients.length }} клиентов)</div>
            <div class="s-hint">Все контакты, метки QR, история и бонусы в файле CSV / Excel без ограничений.</div>
          </div>
          <BaseButton variant="secondary" size="sm" @click="exportCrmCsv">
            <AppIcon name="download" :size="15" />
            Экспорт CSV
          </BaseButton>
        </div>
      </section>

      <section class="group-card">
        <h3 class="group-title">Витрина, поиск и 152-ФЗ</h3>
        <div class="setting-row">
          <div>
            <div class="s-label">Открыта в Яндексе и Google</div>
            <div class="s-hint">Выключите, если витрина работает только по прямой ссылке и QR.</div>
          </div>
          <ToggleSwitch v-model="state.settings.indexedInSearch" />
        </div>
        <div class="setting-row">
          <div>
            <div class="s-label">Обязательно запрашивать email клиента</div>
            <div class="s-hint">При входе через соцсеть система дополнительно спросит почту.</div>
          </div>
          <ToggleSwitch v-model="state.settings.requireClientEmail" />
        </div>
      </section>
    </template>

    <!-- НАСТРОЙКИ КЛИЕНТА -->
    <template v-else>
      <section class="group-card">
        <h3 class="group-title">Профиль клиента</h3>
        <div class="field-grid">
          <div class="field">
            <label for="cName">Имя</label>
            <input id="cName" v-model="state.settings.clientName" type="text" />
          </div>
          <div class="field">
            <label for="cEmail">Email для чеков и анонсов</label>
            <input id="cEmail" v-model="state.settings.clientEmail" type="email" />
          </div>
        </div>
      </section>
    </template>

    <!-- КАНАЛЫ УВЕДОМЛЕНИЙ -->
    <section class="group-card">
      <h3 class="group-title">Каналы уведомлений</h3>
      <div class="channel-list">
        <div v-for="ch in channelList" :key="ch.key" class="channel-row">
          <div class="ch-info">
            <div class="s-label">{{ ch.label }}</div>
            <div class="s-hint">
              <template v-if="state.settings.channels[ch.key].connected">
                {{ ch.connectedText }}
                <template v-if="state.settings.channels[ch.key].handle">
                  · {{ state.settings.channels[ch.key].handle }}
                </template>
              </template>
              <template v-else>{{ ch.disconnectedText }}</template>
            </div>
          </div>
          <ToggleSwitch
            v-if="state.settings.channels[ch.key].connected"
            :model-value="state.settings.channels[ch.key].enabled"
            @update:model-value="toggleChannelEnabled(ch.key)"
          />
          <BaseButton
            v-else
            variant="secondary"
            size="sm"
            @click="openChannelSheet(ch.key)"
          >
            {{ ch.connectBtn }}
          </BaseButton>
        </div>
      </div>
    </section>

    <!-- ПРАВА НА ДАННЫЕ (152-ФЗ) -->
    <section class="group-card">
      <div class="setting-row">
        <div>
          <div class="s-label">Персональные данные (152-ФЗ РФ)</div>
          <div class="s-hint">Согласие фиксируется только при передаче контактов.</div>
        </div>
        <BaseButton variant="danger" size="sm" @click="showToast('Запрос на удаление ПДн зарегистрирован в службе поддержки')">
          Удалить данные
        </BaseButton>
      </div>
    </section>
  </div>
</template>

<script setup>
import {
  state,
  photos,
  setTheme,
  switchRole,
  exportCrmCsv,
  openChannelSheet,
  toggleChannelEnabled,
  showToast,
} from '../../store/appStore';
import ToggleSwitch from '../../ui/components/ToggleSwitch.vue';
import BaseButton from '../../ui/components/BaseButton.vue';
import AppIcon from '../../ui/components/AppIcon.vue';

const channelList = [
  {
    key: 'email',
    label: 'Email',
    connectedText: 'Почта подтверждена кодом',
    disconnectedText: 'Подтвердите адрес одноразовым кодом из письма',
    connectBtn: 'Подтвердить',
  },
  {
    key: 'telegram',
    label: 'Telegram',
    connectedText: 'Бот подключён',
    disconnectedText: 'Подпишитесь на бота для уведомлений о заказах',
    connectBtn: 'Подключить',
  },
  {
    key: 'vk',
    label: 'ВКонтакте',
    connectedText: 'Сообщения сообщества разрешены',
    disconnectedText: 'Разрешите сообщения от бота сообщества ВКонтакте',
    connectBtn: 'Подключить',
  },
  {
    key: 'max',
    label: 'MAX',
    connectedText: 'Бот подключён',
    disconnectedText: 'Откройте бота в MAX и нажмите «Старт»',
    connectBtn: 'Подключить',
  },
  {
    key: 'pwa',
    label: 'Уведомления в браузере',
    connectedText: 'Разрешены на этом устройстве',
    disconnectedText: 'Запросить разрешение браузера на push-уведомления',
    connectBtn: 'Разрешить',
  },
];

const carrierOptions = [
  { key: 'cdek', label: 'СДЭК' },
  { key: 'pochta', label: 'Почта России' },
];
</script>

<style scoped>
.screen { display: flex; flex-direction: column; gap: 16px; max-width: 760px; }

.group-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r-l);
  padding: 18px;
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.group-title {
  font-family: var(--font-display);
  font-size: 15.5px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.profile-hero {
  display: flex;
  align-items: center;
  gap: 14px;
}

.p-avatar {
  width: 54px;
  height: 54px;
  border-radius: 18px;
  object-fit: cover;
  border: 1px solid var(--border);
  flex-shrink: 0;
}

.p-name {
  font-family: var(--font-display);
  font-size: 18px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.p-sub {
  font-size: 13px;
  color: var(--ink-3);
  margin-top: 2px;
}

.role-switch-bar {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 6px;
  padding: 4px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.role-opt {
  min-height: 40px;
  border-radius: 12px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink-2);
  transition: background-color var(--t-ui) ease, color var(--t-ui) ease;
}

.role-opt.is-active {
  background: var(--surface);
  color: var(--jade-ink);
  box-shadow: 0 2px 8px rgba(11, 17, 26, 0.08);
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}

.group-card > .setting-row:first-child,
.group-title + .setting-row {
  padding-top: 0;
  border-top: none;
}

.s-label { font-size: 14.5px; font-weight: 600; }
.s-hint { font-size: 12.5px; color: var(--ink-3); margin-top: 2px; }

.field-grid {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

.screen.is-desktop .field-grid {
  grid-template-columns: repeat(2, 1fr);
}

.field-grid.cols-3,
.screen.is-desktop .field-grid.cols-3 {
  grid-template-columns: repeat(3, 1fr);
  align-items: end;
}

.field { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.field label {
  font-size: 12px;
  font-weight: 600;
  color: var(--ink-2);
  line-height: 1.25;
}
.field input {
  width: 100%;
  min-height: 42px;
  padding: 0 12px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--bg);
  color: var(--ink);
  font-size: 14px;
}

.channel-list {
  display: flex;
  flex-direction: column;
}

.channel-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 0;
  border-top: 1px solid var(--border);
}

.channel-row:first-child {
  padding-top: 0;
  border-top: none;
}

.channel-row:last-child {
  padding-bottom: 0;
}

.ch-info {
  flex: 1;
  min-width: 0;
}

.channels-row { display: flex; gap: 8px; flex-wrap: wrap; }

.ch-pill {
  min-height: 38px;
  padding: 0 14px;
  border-radius: var(--r-pill);
  border: 1px solid var(--border-strong);
  background: var(--bg);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.ch-pill.is-on {
  background: var(--jade-tint);
  border-color: var(--jade);
  color: var(--jade-ink);
}
</style>
