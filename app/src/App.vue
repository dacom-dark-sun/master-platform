<template>
  <div class="preview-root" :class="{ 'is-desktop-stage': state.viewportMode === 'desktop' }">
    <!-- Служебная полоса предпросмотра (визуально отделена от интерфейса продукта) -->
    <div class="demo-bar">
      <div class="demo-left">
        <span class="demo-brand">Платформа мастеров · Прототип «Хрусталь и Нефрит»</span>
      </div>
      <div class="demo-controls">
        <div class="demo-seg" role="group" aria-label="Роль кабинета">
          <button
            type="button"
            :class="{ 'is-on': state.role === 'master' }"
            @click="switchRole('master')"
          >
            Кабинет мастера
          </button>
          <button
            type="button"
            :class="{ 'is-on': state.role === 'client' }"
            @click="switchRole('client')"
          >
            Кабинет клиента
          </button>
        </div>
        <div class="demo-seg" role="group" aria-label="Размер экрана">
          <button
            type="button"
            :class="{ 'is-on': state.viewportMode === 'mobile' }"
            @click="state.viewportMode = 'mobile'"
          >
            Телефон 390px
          </button>
          <button
            type="button"
            :class="{ 'is-on': state.viewportMode === 'desktop' }"
            @click="state.viewportMode = 'desktop'"
          >
            Десктоп
          </button>
        </div>
        <button
          type="button"
          class="theme-chip"
          :aria-label="state.theme === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему'"
          @click="setTheme(state.theme === 'light' ? 'dark' : 'light')"
        >
          <AppIcon :name="state.theme === 'light' ? 'moon' : 'sun'" :size="15" />
          {{ state.theme === 'light' ? 'Тёмная' : 'Светлая' }}
        </button>
      </div>
    </div>

    <div class="stage">
      <div
        class="device"
        :class="state.viewportMode === 'desktop' ? 'is-desktop' : 'is-mobile'"
      >
        <!-- ДЕСКТОПНАЯ БОКОВАЯ РЕЙКА -->
        <aside class="side-rail">
          <div class="rail-brand">
            <div class="brand-glyph" aria-hidden="true">
              <AppIcon name="store" :size="18" />
            </div>
            <div>
              <div class="brand-title">Платформа мастеров</div>
              <div class="brand-role">
                {{ state.role === 'master' ? 'Кабинет мастера' : 'Кабинет клиента' }}
              </div>
            </div>
          </div>

          <nav v-if="state.role === 'master'" class="rail-nav" aria-label="Разделы мастера">
            <button
              v-for="item in masterNav"
              :key="item.id"
              type="button"
              class="rail-item"
              :class="{ 'is-active': state.masterTab === item.id }"
              @click="state.masterTab = item.id"
            >
              <span class="rail-item-left">
                <AppIcon :name="item.icon" :size="18" />
                {{ item.label }}
              </span>
              <span v-if="item.badge" class="rail-badge num">{{ item.badge }}</span>
            </button>
          </nav>

          <nav v-else class="rail-nav" aria-label="Разделы клиента">
            <button
              v-for="item in clientNav"
              :key="item.id"
              type="button"
              class="rail-item"
              :class="{
                'is-active':
                  state.clientTab === item.id ||
                  (item.id === 'masters' && state.clientTab === 'storefront'),
              }"
              @click="state.clientTab = item.id"
            >
              <span class="rail-item-left">
                <AppIcon :name="item.icon" :size="18" />
                {{ item.label }}
              </span>
              <span v-if="item.badge" class="rail-badge num">{{ item.badge }}</span>
            </button>
          </nav>

          <button
            type="button"
            class="rail-profile"
            :class="{
              'is-active':
                (state.role === 'master' && state.masterTab === 'profile') ||
                (state.role === 'client' && state.clientTab === 'profile'),
            }"
            @click="openProfile"
          >
            <img :src="photos.anna" alt="Профиль" class="rail-ava" />
            <div class="rail-user">
              <div class="rail-name">
                {{ state.role === 'master' ? state.settings.masterName : state.settings.clientName }}
              </div>
              <div class="rail-meta">Профиль и настройки</div>
            </div>
            <AppIcon name="sliders" :size="16" />
          </button>
        </aside>

        <!-- ОСНОВНАЯ КОЛОНКА -->
        <div class="shell-main">
          <header class="app-header">
            <div class="head-left">
              <h1 class="screen-title">{{ headerMeta.title }}</h1>
              <div class="screen-sub">{{ headerMeta.sub }}</div>
            </div>
            <div class="head-right">
              <button
                v-if="state.role === 'master'"
                type="button"
                class="hdr-icon-btn"
                title="Показать QR-код"
                aria-label="Показать QR-код"
                @click="state.qrSheetId = activeQr.id"
              >
                <AppIcon name="qr" :size="19" />
              </button>
              <button
                type="button"
                class="avatar-btn"
                :class="{ 'is-active': isProfileOpen }"
                title="Профиль и настройки"
                aria-label="Открыть профиль и настройки"
                @click="openProfile"
              >
                <img :src="photos.anna" alt="Профиль" class="hdr-ava" />
                <span class="role-dot" aria-hidden="true"></span>
              </button>
            </div>
          </header>

          <main class="shell-content">
            <template v-if="state.role === 'master'">
              <MasterOrders v-if="state.masterTab === 'orders'" />
              <MasterShowcase v-else-if="state.masterTab === 'showcase'" />
              <MasterClients v-else-if="state.masterTab === 'crm'" />
              <MasterBroadcasts v-else-if="state.masterTab === 'broadcasts'" />
              <MasterQrCodes v-else-if="state.masterTab === 'qr'" />
              <ProfileSettings v-else-if="state.masterTab === 'profile'" />
            </template>

            <template v-else>
              <ClientMasters v-if="state.clientTab === 'masters'" />
              <MasterStorefront v-else-if="state.clientTab === 'storefront'" />
              <ClientOrders v-else-if="state.clientTab === 'orders'" />
              <ClientAnnouncements v-else-if="state.clientTab === 'news'" />
              <ProfileSettings v-else-if="state.clientTab === 'profile'" />
            </template>
          </main>

          <!-- МОБИЛЬНАЯ ПАРЯЩАЯ НИЖНЯЯ КАПСУЛА -->
          <div class="dock-container">
            <nav v-if="state.role === 'master'" class="bottom-dock" aria-label="Навигация мастера">
              <button
                v-for="item in masterNav"
                :key="item.id"
                type="button"
                class="dock-item"
                :class="{ 'is-active': state.masterTab === item.id }"
                @click="state.masterTab = item.id"
              >
                <span v-if="item.id === 'orders' && pendingVerifyCount > 0" class="dock-dot"></span>
                <AppIcon :name="item.icon" :size="19" />
                <span class="dock-label">{{ item.shortLabel }}</span>
              </button>
            </nav>

            <nav v-else class="bottom-dock" aria-label="Навигация клиента">
              <button
                v-for="item in clientNav"
                :key="item.id"
                type="button"
                class="dock-item"
                :class="{
                  'is-active':
                    state.clientTab === item.id ||
                    (item.id === 'masters' && state.clientTab === 'storefront'),
                }"
                @click="state.clientTab = item.id"
              >
                <AppIcon :name="item.icon" :size="20" />
                <span class="dock-label">{{ item.shortLabel }}</span>
              </button>
            </nav>
          </div>
        </div>

        <!-- ШТОРКА 1: ПОЛНОЭКРАННЫЙ QR-КОД СОБЫТИЯ -->
        <BottomSheet
          :open="Boolean(selectedQr)"
          :title="selectedQr ? `QR · ${selectedQr.label}` : ''"
          @close="state.qrSheetId = null"
        >
          <div v-if="selectedQr" class="qr-sheet-body">
            <div class="qr-plate">
              <svg width="176" height="176" viewBox="0 0 21 21" class="qr-svg" aria-label="QR-код">
                <rect width="7" height="7" rx="1.2" fill="currentColor" />
                <rect x="1" y="1" width="5" height="5" fill="var(--surface)" />
                <rect x="2" y="2" width="3" height="3" fill="currentColor" />
                <rect x="14" width="7" height="7" rx="1.2" fill="currentColor" />
                <rect x="15" y="1" width="5" height="5" fill="var(--surface)" />
                <rect x="16" y="2" width="3" height="3" fill="currentColor" />
                <rect y="14" width="7" height="7" rx="1.2" fill="currentColor" />
                <rect x="1" y="15" width="5" height="5" fill="var(--surface)" />
                <rect x="2" y="16" width="3" height="3" fill="currentColor" />
                <rect x="8" y="8" width="5" height="5" rx="1.2" fill="var(--jade)" />
                <rect x="9" y="1" width="2" height="4" fill="currentColor" />
                <rect x="1" y="9" width="5" height="2" fill="currentColor" />
                <rect x="15" y="10" width="5" height="2" fill="currentColor" />
                <rect x="10" y="15" width="3" height="5" fill="currentColor" />
                <rect x="15" y="15" width="5" height="5" rx="1" fill="currentColor" />
              </svg>
              <div class="qr-card-name">{{ state.settings.masterName }} · @{{ state.settings.slug }}</div>
              <div class="qr-card-sub">
                Платформа мастеров · +{{ selectedQr.welcomeBonus }} баллов за вход
              </div>
            </div>
            <div class="qr-sheet-stats num">
              Сканов: {{ selectedQr.scans }} · В CRM: {{ selectedQr.crmClients }} · Заказов: {{ selectedQr.orders }}
            </div>
            <BaseButton
              variant="jade"
              block
              @click="showToast(`Макет QR «${selectedQr.label}» сохранён в PDF`); state.qrSheetId = null"
            >
              <AppIcon name="download" :size="17" />
              Скачать макет для печати (PDF / PNG)
            </BaseButton>
            <BaseButton
              variant="secondary"
              block
              @click="state.qrSheetId = null; state.masterTab = 'qr'"
            >
              Все QR-коды и статистика
              <AppIcon name="arrow-right" :size="15" />
            </BaseButton>
          </div>
        </BottomSheet>

        <!-- ШТОРКА 2: ОФОРМЛЕНИЕ ЗАЯВКИ КЛИЕНТА -->
        <BottomSheet
          :open="Boolean(state.orderSheetItem)"
          :title="state.orderSheetItem ? state.orderSheetItem.title : ''"
          @close="state.orderSheetItem = null; state.orderSheetSlot = ''"
        >
          <div v-if="state.orderSheetItem" class="form-stack">
            <div v-if="state.orderSheetSlot" class="slot-chosen">
              <AppIcon name="calendar" :size="15" />
              Выбранное окно: <strong>{{ state.orderSheetSlot }}</strong>
            </div>
            <div class="order-summary">
              <div>
                <div class="sum-lbl">Итого к заявке</div>
                <div class="sum-val display-num">{{ orderPreviewTotal.toLocaleString('ru-RU') }} ₽</div>
                <div
                  v-if="orderForm.deliveryMethod === 'shipping' && (state.orderSheetItem.category === 'ready' || state.orderSheetItem.category === 'custom')"
                  class="sum-ship-note"
                >
                  + доставка оплачивается отдельно при получении
                </div>
              </div>
              <StatusBadge tone="jade" shape="square">{{ state.orderSheetItem.prepayLabel }}</StatusBadge>
            </div>

            <div class="bonus-toggle-row" v-if="state.settings.bonusesEnabled && activeStorefrontMaster && activeStorefrontMaster.bonusBalance > 0">
              <div>
                <div class="bt-lbl">Списать баллы у этого мастера</div>
                <div class="bt-sub num">
                  Доступно {{ activeStorefrontMaster.bonusBalance }} б. (скидка −{{ maxOrderDiscount }} ₽)
                </div>
              </div>
              <ToggleSwitch v-model="orderForm.useBonus" />
            </div>

            <template
              v-if="state.orderSheetItem.category === 'ready' || state.orderSheetItem.category === 'custom'"
            >
              <div class="field">
                <label>Способ получения</label>
                <div class="seg-two">
                  <button
                    v-if="state.settings.pickupEnabled"
                    type="button"
                    class="seg-opt"
                    :class="{ 'is-on': orderForm.deliveryMethod === 'pickup' }"
                    @click="orderForm.deliveryMethod = 'pickup'"
                  >
                    Самовывоз
                  </button>
                  <button
                    v-if="state.settings.shippingEnabled && enabledCarriers.length > 0"
                    type="button"
                    class="seg-opt"
                    :class="{ 'is-on': orderForm.deliveryMethod === 'shipping' }"
                    @click="orderForm.deliveryMethod = 'shipping'"
                  >
                    Доставка
                  </button>
                </div>
              </div>

              <!-- Адрес и время самовывоза видны сразу -->
              <div v-if="orderForm.deliveryMethod === 'pickup'" class="pickup-info-box">
                <div class="pk-head">
                  <AppIcon name="store" :size="15" />
                  <strong>Адрес самовывоза</strong>
                </div>
                <div class="pk-addr">{{ state.settings.pickupAddress }}</div>
                <div class="pk-hours">{{ state.settings.pickupHours }}</div>
              </div>

              <!-- Выбор службы доставки (из настроенных мастером) + отдельное поле адреса -->
              <template v-else-if="orderForm.deliveryMethod === 'shipping'">
                <div class="field">
                  <label>Служба доставки</label>
                  <div class="carrier-chips">
                    <button
                      v-for="car in enabledCarriers"
                      :key="car"
                      type="button"
                      class="carrier-chip"
                      :class="{ 'is-on': orderForm.deliveryCarrier === car }"
                      @click="orderForm.deliveryCarrier = car"
                    >
                      {{ car }}
                    </button>
                  </div>
                  <p class="ship-note">Доставка оплачивается отдельно при получении в пункте выдачи.</p>
                </div>

                <div class="field">
                  <label for="ordAddr">Адрес доставки или пункт выдачи</label>
                  <input
                    id="ordAddr"
                    v-model="orderForm.deliveryAddress"
                    type="text"
                    required
                    placeholder="Город, улица, дом или адрес пункта выдачи"
                  />
                </div>
              </template>
            </template>

            <div class="field">
              <label for="ordComm">Комментарий к заказу</label>
              <textarea
                id="ordComm"
                v-model="orderForm.comment"
                rows="2"
                placeholder="Пожелания по оттенку, дате или упаковке (необязательно)"
              ></textarea>
            </div>

            <BaseButton variant="jade" block @click="handleClientSubmit">
              Отправить заявку мастеру
            </BaseButton>
          </div>
        </BottomSheet>

        <!-- ШТОРКА 3: ДОБАВИТЬ / РЕДАКТИРОВАТЬ ПОЗИЦИЮ ВИТРИНЫ -->
        <BottomSheet
          :open="state.addItemSheetOpen"
          :title="state.editingItemId ? 'Редактировать позицию' : 'Новая позиция витрины'"
          @close="closeItemSheet"
        >
          <form class="form-stack" @submit.prevent="handleSaveItem">
            <div class="field">
              <label>Фотография позиции</label>
              <div class="photo-preview-box">
                <img
                  v-if="itemForm.photo"
                  :src="itemForm.photo"
                  alt="Предпросмотр фотографии"
                  class="photo-preview-img"
                />
                <div v-else class="photo-empty">
                  Выберите фото с устройства или из примеров ниже
                </div>
                <label class="upload-pill">
                  <input type="file" accept="image/*" class="file-hidden" @change="onPhotoUpload" />
                  <AppIcon name="plus" :size="14" />
                  {{ itemForm.photo ? 'Заменить фото' : 'Загрузить фото' }}
                </label>
              </div>
              <div class="preset-thumbs" aria-label="Быстрый выбор студийного фото">
                <button
                  v-for="pr in photoPresets"
                  :key="pr.id"
                  type="button"
                  class="thumb-btn"
                  :class="{ 'is-on': itemForm.photo === pr.src }"
                  :title="pr.label"
                  @click="itemForm.photo = pr.src"
                >
                  <img :src="pr.src" :alt="pr.label" />
                </button>
              </div>
            </div>

            <div class="field">
              <label for="newItTitle">Название</label>
              <input id="newItTitle" v-model="itemForm.title" type="text" required placeholder="Например: Пиала «Серый лёд»" />
            </div>
            <div class="two-col">
              <div class="field">
                <label for="newItCat">Категория</label>
                <select id="newItCat" v-model="itemForm.category">
                  <option value="ready">В наличии</option>
                  <option value="custom">На заказ</option>
                  <option value="service">Услуга / практика</option>
                  <option value="learning">Обучение</option>
                </select>
              </div>
              <div class="field">
                <label for="newItPrice">Цена (₽)</label>
                <input id="newItPrice" v-model.number="itemForm.price" type="number" min="0" required />
              </div>
            </div>
            <div class="field">
              <label for="newItPrepay">Режим предоплаты</label>
              <select id="newItPrepay" v-model="itemForm.prepayMode">
                <option value="none">Без предоплаты (простая запись)</option>
                <option value="partial">Частичная предоплата (50 %)</option>
                <option value="full">Полная предоплата (100 %)</option>
              </select>
            </div>
            <div class="field">
              <label for="newItDesc">Короткое описание</label>
              <textarea id="newItDesc" v-model="itemForm.desc" rows="2" placeholder="Материал, срок изготовления, условия..."></textarea>
            </div>
            <div class="sheet-submit-row">
              <BaseButton
                v-if="state.editingItemId"
                type="button"
                variant="danger"
                @click="deleteCatalogItem(state.editingItemId)"
              >
                Удалить
              </BaseButton>
              <BaseButton type="submit" variant="primary" block>
                {{ state.editingItemId ? 'Сохранить изменения' : 'Опубликовать на витрине' }}
              </BaseButton>
            </div>
          </form>
        </BottomSheet>

        <!-- ШТОРКА 4: ДОБАВИТЬ КЛИЕНТА ВРУЧНУЮ -->
        <BottomSheet
          :open="state.addClientSheetOpen"
          title="Добавить клиента"
          @close="state.addClientSheetOpen = false"
        >
          <form class="form-stack" @submit.prevent="handleAddClient">
            <div class="field">
              <label for="clName">Имя клиента</label>
              <input id="clName" v-model="newClient.name" type="text" required placeholder="Например: Сергей Орлов" />
            </div>
            <div class="field">
              <label for="clContact">Телефон или email</label>
              <input id="clContact" v-model="newClient.contact" type="text" placeholder="+7 999 000-00-00" />
            </div>
            <div class="two-col">
              <div class="field">
                <label for="clTag">Метка события</label>
                <input id="clTag" v-model="newClient.sourceTag" type="text" placeholder="Ярмарка 18 мая" />
              </div>
              <div class="field">
                <label for="clSum">Сумма сделки (₽)</label>
                <input id="clSum" v-model.number="newClient.amount" type="number" min="0" />
              </div>
            </div>
            <div class="field">
              <label for="clNote">Заметка</label>
              <input id="clNote" v-model="newClient.note" type="text" placeholder="Что купил или чем интересовался" />
            </div>
            <BaseButton type="submit" variant="jade" block>Сохранить в CRM</BaseButton>
          </form>
        </BottomSheet>

        <!-- ШТОРКА 5: СОЗДАТЬ РАЗМЕЧЕННЫЙ QR-КОД -->
        <BottomSheet
          :open="state.addQrSheetOpen"
          title="Новый размеченный QR-код"
          @close="state.addQrSheetOpen = false"
        >
          <form class="form-stack" @submit.prevent="handleCreateQr">
            <div class="field">
              <label for="qrLbl">Метка события или точки касания</label>
              <input id="qrLbl" v-model="newQr.label" type="text" required placeholder="Например: Маркет на Флаконе 7 июня" />
            </div>
            <div class="field">
              <label for="qrBon">Приветственные баллы за вход</label>
              <input id="qrBon" v-model.number="newQr.welcomeBonus" type="number" min="0" />
            </div>
            <BaseButton type="submit" variant="jade" block>Создать QR-код</BaseButton>
          </form>
        </BottomSheet>

        <!-- ШТОРКА 6: МИНИ-КВИЗ РАСШИРЕНИЯ «ОПРОСЫ И КВИЗЫ» (БЕЗ 152-ФЗ) -->
        <BottomSheet
          :open="state.quizSheetOpen"
          title="Мини-квиз · Подбор керамики"
          @close="resetQuiz"
        >
          <div class="form-stack">
            <template v-if="quizState.step === 1">
              <div class="quiz-q">Для чего вы подбираете изделие?</div>
              <button type="button" class="quiz-opt" @click="chooseQuizPurpose('ready')">
                Подарок или кружка для себя — хочу забрать сразу
              </button>
              <button type="button" class="quiz-opt" @click="chooseQuizPurpose('custom')">
                Особенный сервиз в оттенке под мой интерьер
              </button>
              <button type="button" class="quiz-opt" @click="chooseQuizPurpose('learning')">
                Хочу попробовать слепить своими руками в студии
              </button>
              <p class="legal-hint">
                Анонимный опрос: личные данные не запрашиваются, окно 152-ФЗ не требуется.
              </p>
            </template>
            <template v-else>
              <div class="quiz-q">Подходящий вариант на витрине Анны:</div>
              <div v-if="quizRecommendation" class="quiz-result">
                <img :src="quizRecommendation.photo" :alt="quizRecommendation.title" class="quiz-img" />
                <div>
                  <div class="quiz-res-title">{{ quizRecommendation.title }}</div>
                  <div class="quiz-res-price display-num">
                    {{ quizRecommendation.pricePrefix }}{{ quizRecommendation.price.toLocaleString('ru-RU') }} ₽
                  </div>
                </div>
              </div>
              <BaseButton
                v-if="quizRecommendation"
                variant="jade"
                block
                @click="orderFromQuiz"
              >
                Перейти к заявке
              </BaseButton>
              <BaseButton variant="secondary" block @click="quizState.step = 1">
                Выбрать другой вариант
              </BaseButton>
            </template>
          </div>
        </BottomSheet>

        <!-- ШТОРКА 7: ПЕРЕДАЧА ЗАКАЗА И УВЕДОМЛЕНИЕ КЛИЕНТА -->
        <BottomSheet
          :open="Boolean(handoverOrder)"
          title="Передача заказа клиенту"
          @close="state.handoverOrderId = null"
        >
          <form v-if="handoverOrder" class="form-stack" @submit.prevent="handleHandoverSubmit">
            <div class="ho-order-meta">
              <strong>{{ handoverOrder.title }}</strong>
              <span>{{ handoverOrder.clientName }}</span>
            </div>

            <div class="field">
              <label>Как передаёте заказ?</label>
              <div class="seg-two">
                <button
                  type="button"
                  class="seg-opt"
                  :class="{ 'is-on': handoverForm.deliveryMethod === 'pickup' }"
                  @click="handoverForm.deliveryMethod = 'pickup'"
                >
                  Самовывоз
                </button>
                <button
                  type="button"
                  class="seg-opt"
                  :class="{ 'is-on': handoverForm.deliveryMethod === 'shipping' }"
                  @click="handoverForm.deliveryMethod = 'shipping'"
                >
                  Отправка доставкой
                </button>
              </div>
            </div>

            <template v-if="handoverForm.deliveryMethod === 'pickup'">
              <div class="field">
                <label for="hoPickup">Адрес и время самовывоза</label>
                <textarea
                  id="hoPickup"
                  v-model="handoverForm.pickupNote"
                  rows="2"
                  placeholder="Например: Мастерская на Бауманской, сб–вс 12:00–19:00"
                ></textarea>
              </div>
            </template>

            <template v-else>
              <div class="two-col">
                <div class="field">
                  <label for="hoCarrier">Служба доставки</label>
                  <select id="hoCarrier" v-model="handoverForm.deliveryCarrier">
                    <option value="СДЭК">СДЭК</option>
                    <option value="Почта России">Почта России</option>
                  </select>
                </div>
                <div class="field">
                  <label for="hoTrack">Трек-номер</label>
                  <input
                    id="hoTrack"
                    v-model="handoverForm.trackingNumber"
                    type="text"
                    placeholder="Например: 1489203411"
                  />
                </div>
              </div>
              <p class="legal-hint">
                Отправку мастер оформляет самостоятельно — платформа сохраняет трек-номер и передаёт его клиенту.
              </p>
            </template>

            <div v-if="handoverOrder.remainderAmount > 0" class="ho-rem-box">
              В уведомлении клиент увидит напоминание о доплате остатка
              <strong class="num">{{ handoverOrder.remainderAmount.toLocaleString('ru-RU') }} ₽</strong>
              по вашим реквизитам СБП.
            </div>

            <BaseButton type="submit" variant="jade" block>
              <AppIcon name="send" :size="15" />
              Готов — оповестить клиента
            </BaseButton>
          </form>
        </BottomSheet>

        <!-- ШТОРКА 8: ПОДКЛЮЧЕНИЕ КАНАЛА УВЕДОМЛЕНИЙ / ПОДТВЕРЖДЕНИЕ EMAIL -->
        <BottomSheet
          :open="Boolean(state.channelSheetKey)"
          :title="channelModalMeta.title"
          @close="closeChannelSheet"
        >
          <div v-if="state.channelSheetKey === 'email'" class="form-stack">
            <div class="field">
              <label for="verEmail">Адрес электронной почты</label>
              <input id="verEmail" v-model="emailVerify.address" type="email" placeholder="name@example.ru" />
            </div>

            <template v-if="!emailVerify.codeSent">
              <p class="legal-hint">
                Отправим на почту одноразовый 6-значный код для подтверждения адреса и включения уведомлений.
              </p>
              <BaseButton variant="primary" block @click="sendEmailCode">
                Отправить код на почту
              </BaseButton>
            </template>

            <template v-else>
              <div class="field">
                <label for="verCode">Код из письма</label>
                <input
                  id="verCode"
                  v-model="emailVerify.code"
                  type="text"
                  inputmode="numeric"
                  maxlength="6"
                  placeholder="Например: 482910"
                />
              </div>
              <p class="legal-hint">
                Код отправлен на {{ emailVerify.address }} (для проверки в прототипе введите любые 4–6 цифр).
              </p>
              <BaseButton
                variant="jade"
                block
                :disabled="emailVerify.code.trim().length < 4"
                @click="confirmEmailCode"
              >
                Подтвердить почту
              </BaseButton>
            </template>
          </div>

          <div v-else-if="state.channelSheetKey" class="form-stack">
            <p class="ch-desc">{{ channelModalMeta.desc }}</p>
            <div class="ch-steps">
              <div class="ch-step">1. {{ channelModalMeta.step1 }}</div>
              <div class="ch-step">2. {{ channelModalMeta.step2 }}</div>
            </div>
            <BaseButton variant="jade" block @click="confirmBotConnect">
              {{ channelModalMeta.cta }}
            </BaseButton>
          </div>
        </BottomSheet>
      </div>
    </div>

    <ToastIsland />
  </div>
</template>

<script setup>
import { reactive, computed, watch } from 'vue';
import {
  state,
  photos,
  activeQr,
  pendingVerifyCount,
  setTheme,
  switchRole,
  submitClientOrder,
  submitHandover,
  completeChannelConnect,
  saveCatalogItem,
  deleteCatalogItem,
  addOfflineClient,
  createQrCode,
  showToast,
} from './store/appStore';
import AppIcon from './ui/components/AppIcon.vue';
import BaseButton from './ui/components/BaseButton.vue';
import StatusBadge from './ui/components/StatusBadge.vue';
import BottomSheet from './ui/components/BottomSheet.vue';
import ToggleSwitch from './ui/components/ToggleSwitch.vue';
import ToastIsland from './ui/components/ToastIsland.vue';

import MasterOrders from './screens/master/MasterOrders.vue';
import MasterShowcase from './screens/master/MasterShowcase.vue';
import MasterClients from './screens/master/MasterClients.vue';
import MasterBroadcasts from './screens/master/MasterBroadcasts.vue';
import MasterQrCodes from './screens/master/MasterQrCodes.vue';
import ClientMasters from './screens/client/ClientMasters.vue';
import MasterStorefront from './screens/client/MasterStorefront.vue';
import ClientOrders from './screens/client/ClientOrders.vue';
import ClientAnnouncements from './screens/client/ClientAnnouncements.vue';
import ProfileSettings from './screens/shared/ProfileSettings.vue';

const masterNav = computed(() => [
  { id: 'orders', label: 'Заказы', shortLabel: 'Заказы', icon: 'orders', badge: pendingVerifyCount.value || null },
  { id: 'showcase', label: 'Витрина', shortLabel: 'Витрина', icon: 'grid', badge: state.items.filter(i => i.masterId === 'anna').length },
  { id: 'crm', label: 'Клиенты', shortLabel: 'Клиенты', icon: 'users', badge: state.clients.length },
  { id: 'broadcasts', label: 'Анонсы', shortLabel: 'Анонсы', icon: 'bell', badge: null },
  { id: 'qr', label: 'QR-коды', shortLabel: 'QR', icon: 'qr', badge: state.qrCodes.length },
]);

const clientNav = computed(() => [
  { id: 'masters', label: 'Мои мастера', shortLabel: 'Мастера', icon: 'user', badge: state.savedMasters.length },
  { id: 'orders', label: 'Заказы', shortLabel: 'Заказы', icon: 'box', badge: state.orders.filter(o => o.isCurrentClient).length },
  { id: 'news', label: 'Анонсы', shortLabel: 'Анонсы', icon: 'bell', badge: state.announcements.length },
]);

const isProfileOpen = computed(
  () =>
    (state.role === 'master' && state.masterTab === 'profile') ||
    (state.role === 'client' && state.clientTab === 'profile')
);

const headerMeta = computed(() => {
  if (state.role === 'master') {
    const map = {
      orders: { title: 'Заказы', sub: `${state.settings.masterName} · @${state.settings.slug}` },
      showcase: { title: 'Витрина', sub: 'Мультиформатный каталог позиций' },
      crm: { title: 'Клиенты', sub: 'Изолированная CRM-база мастера' },
      broadcasts: { title: 'Анонсы', sub: 'Короткие рассылки и история отправок' },
      qr: { title: 'QR-коды', sub: 'Размеченные источники и печатные макеты' },
      profile: { title: 'Профиль и настройки', sub: 'Оплата, бонусы, функции, экспорт CSV и тема' },
    };
    return map[state.masterTab];
  }
  const map = {
    masters: { title: 'Мои мастера', sub: `${state.settings.clientName} · единый аккаунт` },
    storefront: { title: 'Витрина мастера', sub: `masters.ru/@${activeStorefrontMaster.value?.slug || ''}` },
    orders: { title: 'Мои заказы', sub: 'Статусы и реквизиты прямой оплаты' },
    news: { title: 'Анонсы', sub: 'Сообщения от ваших мастеров' },
    profile: { title: 'Профиль и настройки', sub: 'Единый аккаунт, тема и 152-ФЗ' },
  };
  return map[state.clientTab];
});

const selectedQr = computed(() => state.qrCodes.find(q => q.id === state.qrSheetId) || null);

const activeStorefrontMaster = computed(
  () => state.savedMasters.find(m => m.id === state.activeStorefrontId) || state.savedMasters[0]
);

const enabledCarriers = computed(() => {
  const map = [
    { key: 'cdek', label: 'СДЭК' },
    { key: 'pochta', label: 'Почта России' },
  ];
  return map.filter(m => state.settings.shippingCarriers[m.key]).map(m => m.label);
});

const orderForm = reactive({
  comment: '',
  useBonus: true,
  deliveryMethod: 'pickup',
  deliveryCarrier: 'СДЭК',
  deliveryAddress: '',
});

watch(
  () => state.orderSheetItem,
  item => {
    if (!item) return;
    if (state.settings.pickupEnabled) orderForm.deliveryMethod = 'pickup';
    else if (state.settings.shippingEnabled && enabledCarriers.value.length > 0) {
      orderForm.deliveryMethod = 'shipping';
    }
    if (!enabledCarriers.value.includes(orderForm.deliveryCarrier)) {
      orderForm.deliveryCarrier = enabledCarriers.value[0] || 'СДЭК';
    }
  }
);

const handoverOrder = computed(
  () => state.orders.find(o => o.id === state.handoverOrderId) || null
);

const handoverForm = reactive({
  deliveryMethod: 'pickup',
  deliveryCarrier: 'СДЭК',
  trackingNumber: '',
  pickupNote: 'Мастерская на Бауманской, сб–вс 12:00–19:00',
});

watch(handoverOrder, ord => {
  if (!ord) return;
  handoverForm.deliveryMethod = ord.deliveryMethod === 'shipping' ? 'shipping' : 'pickup';
  handoverForm.deliveryCarrier = ord.deliveryCarrier || 'СДЭК';
  handoverForm.trackingNumber = ord.trackingNumber || '';
  handoverForm.pickupNote = ord.pickupNote || 'Мастерская на Бауманской, сб–вс 12:00–19:00';
});

function handleHandoverSubmit() {
  if (!handoverOrder.value) return;
  submitHandover({
    orderId: handoverOrder.value.id,
    deliveryMethod: handoverForm.deliveryMethod,
    deliveryCarrier: handoverForm.deliveryCarrier,
    trackingNumber: handoverForm.trackingNumber,
    pickupNote: handoverForm.pickupNote,
  });
}

const emailVerify = reactive({
  address: state.settings.channels.email.handle || state.settings.clientEmail,
  codeSent: false,
  code: '',
});

watch(
  () => state.channelSheetKey,
  key => {
    if (key === 'email') {
      emailVerify.address =
        state.role === 'master'
          ? state.settings.channels.email.handle || 'anna.ceramics@example.ru'
          : state.settings.clientEmail;
      emailVerify.codeSent = false;
      emailVerify.code = '';
    }
  }
);

const channelModalMeta = computed(() => {
  const map = {
    email: { title: 'Подтверждение Email' },
    telegram: {
      title: 'Подключение Telegram-бота',
      desc: 'Уведомления о заявках, оплатах и анонсах направляются через официального бота «Платформы мастеров».',
      step1: 'Откройте @MastersPlatformBot по персональной ссылке привязки.',
      step2: 'Нажмите «Запустить» в Telegram — канал активируется автоматически.',
      cta: 'Открыть бота и подтвердить',
      handle: '@anna_ceramics',
    },
    vk: {
      title: 'Подключение ВКонтакте',
      desc: 'Для отправки уведомлений во ВКонтакте разрешите сообщения от сообщества «Платформа мастеров».',
      step1: 'Перейдите в диалог сообщества «Платформа мастеров» во ВКонтакте.',
      step2: 'Нажмите «Разрешить сообщения» — аккаунт свяжется автоматически.',
      cta: 'Разрешить сообщения ВКонтакте',
      handle: 'vk.com/anna_ceramics',
    },
    max: {
      title: 'Подключение бота MAX',
      desc: 'Подпишитесь на бота «Платформы мастеров» в мессенджере MAX для получения уведомлений.',
      step1: 'Откройте бота «Платформа мастеров» в MAX по персональной ссылке.',
      step2: 'Нажмите «Старт» — канал сразу станет активным.',
      cta: 'Открыть бота MAX и подключить',
      handle: 'MAX подключён',
    },
    pwa: {
      title: 'Уведомления в браузере',
      desc: 'Браузер покажет мгновенное push-уведомление на экране телефона при новой заявке или смене статуса.',
      step1: 'Нажмите кнопку ниже.',
      step2: 'Выберите «Разрешить» во всплывающем запросе браузера.',
      cta: 'Разрешить уведомления',
      handle: 'Этот браузер',
    },
  };
  return map[state.channelSheetKey] || { title: '' };
});

function closeChannelSheet() {
  state.channelSheetKey = null;
}

function sendEmailCode() {
  if (!emailVerify.address.includes('@')) {
    showToast('Укажите корректный адрес электронной почты');
    return;
  }
  emailVerify.codeSent = true;
  emailVerify.code = '482910';
  showToast(`Код подтверждения отправлен на ${emailVerify.address}`);
}

function confirmEmailCode() {
  completeChannelConnect('email', emailVerify.address.trim());
}

function confirmBotConnect() {
  const key = state.channelSheetKey;
  completeChannelConnect(key, channelModalMeta.value.handle || '');
}

const maxOrderDiscount = computed(() => {
  if (!state.orderSheetItem || !activeStorefrontMaster.value) return 0;
  return Math.min(
    activeStorefrontMaster.value.bonusBalance,
    Math.round(state.orderSheetItem.price * 0.2)
  );
});

const orderPreviewTotal = computed(() => {
  if (!state.orderSheetItem) return 0;
  return Math.max(0, state.orderSheetItem.price - (orderForm.useBonus ? maxOrderDiscount.value : 0));
});

function handleClientSubmit() {
  const isPhysical =
    state.orderSheetItem &&
    (state.orderSheetItem.category === 'ready' || state.orderSheetItem.category === 'custom');
  if (isPhysical && orderForm.deliveryMethod === 'shipping' && !orderForm.deliveryAddress.trim()) {
    showToast('Укажите адрес доставки или пункт выдачи');
    return;
  }
  submitClientOrder({
    item: state.orderSheetItem,
    comment: orderForm.comment,
    useBonus: orderForm.useBonus,
    deliveryMethod: orderForm.deliveryMethod,
    deliveryCarrier: orderForm.deliveryCarrier,
    deliveryAddress: orderForm.deliveryAddress,
  });
  orderForm.comment = '';
  orderForm.deliveryAddress = '';
}

const photoPresets = [
  { id: 'mug', label: 'Кружка', src: photos.mug },
  { id: 'teaset', label: 'Сервиз', src: photos.teaset },
  { id: 'workshop', label: 'Мастер-класс', src: photos.workshop },
  { id: 'djembe', label: 'Практика', src: photos.djembe },
];

const itemForm = reactive({
  id: null,
  title: '',
  category: 'ready',
  price: 2400,
  prepayMode: 'partial',
  desc: '',
  photo: photos.mug,
});

watch(
  () => [state.addItemSheetOpen, state.editingItemId],
  ([isOpen, editId]) => {
    if (!isOpen) return;
    if (editId) {
      const existing = state.items.find(i => i.id === editId);
      if (existing) {
        itemForm.id = existing.id;
        itemForm.title = existing.title;
        itemForm.category = existing.category;
        itemForm.price = existing.price;
        itemForm.prepayMode = existing.prepayMode;
        itemForm.desc = existing.desc;
        itemForm.photo = existing.photo;
      }
    } else {
      itemForm.id = null;
      itemForm.title = '';
      itemForm.category = 'ready';
      itemForm.price = 2400;
      itemForm.prepayMode = 'partial';
      itemForm.desc = '';
      itemForm.photo = photos.mug;
    }
  }
);

function onPhotoUpload(e) {
  const file = e.target.files && e.target.files[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = ev => {
    if (typeof ev.target?.result === 'string') {
      itemForm.photo = ev.target.result;
    }
  };
  reader.readAsDataURL(file);
}

function closeItemSheet() {
  state.addItemSheetOpen = false;
  state.editingItemId = null;
}

function handleSaveItem() {
  saveCatalogItem({ ...itemForm });
}

const newClient = reactive({ name: '', contact: '', sourceTag: 'Ярмарка 18 мая', amount: 1950, note: '' });
function handleAddClient() {
  addOfflineClient({ ...newClient });
  newClient.name = '';
  newClient.contact = '';
  newClient.note = '';
}

const newQr = reactive({ label: '', welcomeBonus: 300 });
function handleCreateQr() {
  createQrCode({ ...newQr });
  newQr.label = '';
}

const quizState = reactive({ step: 1, purpose: 'ready' });
const quizRecommendation = computed(
  () => state.items.find(i => i.masterId === 'anna' && i.category === quizState.purpose) || state.items[0]
);
function chooseQuizPurpose(purpose) {
  quizState.purpose = purpose;
  quizState.step = 2;
}
function resetQuiz() {
  state.quizSheetOpen = false;
  quizState.step = 1;
}
function orderFromQuiz() {
  const item = quizRecommendation.value;
  resetQuiz();
  if (item) {
    state.orderSheetItem = item;
    state.orderSheetSlot = '';
  }
}

function openProfile() {
  if (state.role === 'master') state.masterTab = 'profile';
  else state.clientTab = 'profile';
}
</script>

<style scoped>
.preview-root {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
}

/* Служебная полоса предпросмотра */
.demo-bar {
  position: sticky;
  top: 0;
  z-index: 80;
  background: #0B111A;
  color: #E2E8F0;
  padding: 10px 18px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  font-size: 13px;
}

.demo-brand {
  font-family: var(--font-display);
  font-weight: 600;
  color: #FFFFFF;
  letter-spacing: -0.015em;
}

.demo-controls {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.demo-seg {
  display: inline-flex;
  background: #17202E;
  padding: 3px;
  border-radius: 10px;
  gap: 2px;
}

.demo-seg button {
  padding: 5px 11px;
  border-radius: 7px;
  font-size: 12.5px;
  font-weight: 500;
  color: #CBD5E1;
  transition: background-color var(--t-ui) ease, color var(--t-ui) ease;
}

.demo-seg button.is-on {
  background: #047857;
  color: #FFFFFF;
  font-weight: 600;
}

.theme-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 11px;
  border-radius: 9px;
  background: #17202E;
  color: #F1F5F9;
  font-size: 12.5px;
  font-weight: 500;
}

.stage {
  flex: 1;
  padding: 24px 16px 40px;
  display: flex;
  justify-content: center;
  align-items: flex-start;
}

.is-desktop-stage .stage {
  padding: 18px 20px 32px;
}

/* Корпус приложения */
.device {
  background-color: var(--bg);
  background-image: var(--ambient-glow);
  color: var(--ink);
  position: relative;
  overflow: hidden;
  transition: width 240ms var(--ease-out), border-radius 240ms var(--ease-out);
}

.device.is-mobile {
  width: 394px;
  min-height: 836px;
  border-radius: 40px;
  border: 8px solid #0B111A;
  box-shadow: 0 28px 72px rgba(11, 17, 26, 0.24);
  display: flex;
  flex-direction: column;
}

.device.is-desktop {
  width: 100%;
  max-width: 1280px;
  min-height: 840px;
  border-radius: 20px;
  border: 1px solid var(--border-strong);
  box-shadow: 0 20px 56px rgba(11, 17, 26, 0.14);
  display: flex;
  align-items: stretch;
}

/* Десктопная боковая рейка */
.side-rail {
  width: 256px;
  flex-shrink: 0;
  background: var(--bg-subtle);
  border-right: 1px solid var(--border);
  padding: 20px 14px 16px;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.device.is-mobile .side-rail {
  display: none;
}

.rail-brand {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 2px 8px;
}

.brand-glyph {
  width: 36px;
  height: 36px;
  border-radius: 11px;
  background: var(--jade);
  color: var(--on-jade);
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.brand-title {
  font-family: var(--font-display);
  font-weight: 700;
  font-size: 14.5px;
  letter-spacing: -0.02em;
}

.brand-role {
  font-size: var(--fs-cap);
  color: var(--ink-3);
}

.rail-nav {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.rail-group-lbl {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-3);
  padding: 2px 12px 4px;
  letter-spacing: 0.01em;
}

.rail-group-lbl.is-spaced {
  margin-top: 12px;
}

.rail-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 42px;
  padding: 0 12px;
  border-radius: var(--r-s);
  font-size: 14px;
  font-weight: 500;
  color: var(--ink-2);
  transition: background-color var(--t-ui) ease, color var(--t-ui) ease;
}

.rail-item-left {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.rail-item.is-active {
  background: var(--surface);
  color: var(--jade-ink);
  font-weight: 600;
  border: 1px solid var(--border);
  box-shadow: var(--shadow-card);
}

.rail-badge {
  font-size: var(--fs-micro);
  font-weight: 600;
  padding: 2px 8px;
  border-radius: var(--r-pill);
  background: var(--jade-tint);
  color: var(--jade-ink);
}

.rail-profile {
  margin-top: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: var(--r-m);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink-2);
  text-align: left;
  transition: border-color var(--t-ui) ease;
}

.rail-profile.is-active {
  border-color: var(--jade);
}

.rail-ava {
  width: 36px;
  height: 36px;
  border-radius: 12px;
  object-fit: cover;
  flex-shrink: 0;
}

.rail-user { flex: 1; min-width: 0; }
.rail-name { font-size: 13.5px; font-weight: 600; color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.rail-meta { font-size: var(--fs-micro); color: var(--ink-3); }

/* Основная колонка */
.shell-main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.app-header {
  position: sticky;
  top: 0;
  z-index: var(--z-header);
  padding: 16px 18px 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.device.is-desktop .app-header {
  padding: 22px 28px 14px;
}

.screen-title {
  font-family: var(--font-display);
  font-size: 24px;
  font-weight: 700;
  letter-spacing: -0.03em;
  line-height: 1.15;
}

.device.is-desktop .screen-title {
  font-size: 26px;
}

.screen-sub {
  font-size: 12.5px;
  color: var(--ink-3);
  margin-top: 2px;
}

.head-right {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}

.hdr-icon-btn {
  width: 42px;
  height: 42px;
  border-radius: 50%;
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--ink);
  display: grid;
  place-items: center;
  box-shadow: var(--shadow-card);
  transition: transform var(--t-press) var(--ease-out);
}

.hdr-icon-btn:active { transform: scale(0.95); }

.avatar-btn {
  position: relative;
  width: 42px;
  height: 42px;
  border-radius: 50%;
  padding: 2px;
  border: 2px solid transparent;
  transition: border-color var(--t-ui) ease, transform var(--t-press) var(--ease-out);
}

.avatar-btn.is-active {
  border-color: var(--jade);
}

.avatar-btn:active { transform: scale(0.95); }

.device.is-desktop .avatar-btn {
  display: none;
}

.hdr-ava {
  width: 100%;
  height: 100%;
  border-radius: 50%;
  object-fit: cover;
}

.role-dot {
  position: absolute;
  right: 1px;
  bottom: 1px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--jade-bright);
  border: 2px solid var(--bg);
}

.shell-content {
  flex: 1;
  min-width: 0;
  padding: 6px 16px 104px;
  overflow-y: auto;
  overflow-x: hidden;
}

.device.is-desktop .shell-content {
  padding: 8px 28px 36px;
}

/* Мобильная парящая капсула навигации */
.dock-container {
  display: none;
}

.device.is-mobile .dock-container {
  display: flex;
  justify-content: center;
  position: sticky;
  bottom: 14px;
  z-index: var(--z-dock);
  padding: 0 14px;
  pointer-events: none;
}

.bottom-dock {
  pointer-events: auto;
  width: 100%;
  background: var(--dock-bg);
  backdrop-filter: blur(18px);
  -webkit-backdrop-filter: blur(18px);
  border: 1px solid var(--border);
  border-radius: var(--r-pill);
  padding: 6px;
  box-shadow: var(--shadow-dock);
  display: flex;
  align-items: center;
  justify-content: space-around;
  gap: 4px;
}

.dock-item {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 46px;
  padding: 0 2px;
  border-radius: var(--r-pill);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  color: var(--ink-3);
  transition: background-color var(--t-ui) var(--ease-out), color var(--t-ui) ease, transform var(--t-press) var(--ease-out);
}

.dock-item:active { transform: scale(0.95); }

.dock-item.is-active {
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-weight: 600;
}

.dock-label {
  font-size: var(--fs-micro);
  line-height: 1.1;
  white-space: nowrap;
}

.dock-dot {
  position: absolute;
  top: 6px;
  right: 14px;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--warn);
}

/* Внутренности шторок */
.qr-sheet-body { display: flex; flex-direction: column; gap: 14px; }
.qr-plate {
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 20px;
  padding: 24px 18px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  color: var(--ink);
}
.qr-card-name { font-family: var(--font-display); font-weight: 700; font-size: 15.5px; }
.qr-card-sub { font-size: 12.5px; color: var(--ink-3); text-align: center; }
.qr-sheet-stats { font-size: 13px; color: var(--ink-2); text-align: center; }

.form-stack { display: flex; flex-direction: column; gap: 13px; }
.two-col { display: grid; grid-template-columns: repeat(2, 1fr); gap: 10px; }

.photo-preview-box {
  position: relative;
  aspect-ratio: 16 / 10;
  border-radius: var(--r-m);
  overflow: hidden;
  background: var(--surface-muted);
  border: 1px dashed var(--border-strong);
  display: grid;
  place-items: center;
}

.photo-preview-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.photo-empty {
  font-size: 12.5px;
  color: var(--ink-3);
  text-align: center;
  padding: 16px;
}

.upload-pill {
  position: absolute;
  right: 10px;
  bottom: 10px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border-radius: var(--r-pill);
  background: rgba(11, 17, 26, 0.82);
  color: #FFFFFF;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  backdrop-filter: blur(8px);
}

.file-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
  pointer-events: none;
}

.preset-thumbs {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
  margin-top: 4px;
}

.thumb-btn {
  aspect-ratio: 4 / 3;
  border-radius: 10px;
  overflow: hidden;
  border: 2px solid transparent;
  padding: 0;
  opacity: 0.72;
  transition: border-color var(--t-ui) ease, opacity var(--t-ui) ease;
}

.thumb-btn img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.thumb-btn.is-on {
  border-color: var(--jade);
  opacity: 1;
}

.sheet-submit-row {
  display: flex;
  gap: 8px;
}

.seg-two {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 6px;
  padding: 4px;
  border-radius: var(--r-s);
  background: var(--surface-muted);
}

.seg-opt {
  min-height: 38px;
  border-radius: 9px;
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-2);
  transition: background-color var(--t-ui) ease, color var(--t-ui) ease;
}

.seg-opt.is-on {
  background: var(--surface);
  color: var(--jade-ink);
  box-shadow: 0 2px 6px rgba(11, 17, 26, 0.08);
}

.pickup-info-box {
  padding: 12px 13px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.pk-head {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  color: var(--jade-ink);
}

.pk-addr {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--ink);
}

.pk-hours {
  font-size: 12.5px;
  color: var(--ink-3);
}

.carrier-chips {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

.carrier-chip {
  min-height: 36px;
  padding: 0 12px;
  border-radius: var(--r-pill);
  border: 1px solid var(--border-strong);
  background: var(--bg);
  color: var(--ink-2);
  font-size: 13px;
  font-weight: 600;
  transition: background-color var(--t-ui) ease, border-color var(--t-ui) ease, color var(--t-ui) ease;
}

.carrier-chip.is-on {
  background: var(--jade-tint);
  border-color: var(--jade);
  color: var(--jade-ink);
}

.ho-order-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--border);
  font-size: 14px;
}
.ho-order-meta span { font-size: 12.5px; color: var(--ink-3); }

.ho-rem-box {
  padding: 10px 12px;
  border-radius: var(--r-s);
  background: var(--warn-tint);
  color: var(--warn);
  font-size: 12.5px;
  line-height: 1.45;
}

.field { display: flex; flex-direction: column; gap: 5px; }
.field label { font-size: 12px; font-weight: 600; color: var(--ink-2); }
.field input,
.field select,
.field textarea {
  width: 100%;
  padding: 10px 12px;
  border-radius: var(--r-s);
  border: 1px solid var(--border-strong);
  background: var(--bg);
  color: var(--ink);
  font-size: 14px;
}

.slot-chosen {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 9px 12px;
  border-radius: var(--r-s);
  background: var(--jade-tint);
  color: var(--jade-ink);
  font-size: 13px;
}

.quiz-q {
  font-family: var(--font-display);
  font-size: 15.5px;
  font-weight: 700;
  letter-spacing: -0.015em;
}

.quiz-opt {
  width: 100%;
  text-align: left;
  padding: 13px 14px;
  border-radius: var(--r-m);
  border: 1px solid var(--border-strong);
  background: var(--surface);
  font-size: 13.5px;
  font-weight: 500;
  color: var(--ink);
  transition: border-color var(--t-ui) ease, background-color var(--t-ui) ease;
}

.quiz-opt:hover {
  border-color: var(--jade);
  background: var(--jade-tint);
}

.quiz-result {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
}

.quiz-img {
  width: 64px;
  height: 64px;
  border-radius: 12px;
  object-fit: cover;
  flex-shrink: 0;
}

.quiz-res-title { font-weight: 700; font-size: 14.5px; }
.quiz-res-price { font-weight: 700; font-size: 16px; color: var(--jade); margin-top: 2px; }

.order-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border);
}
.sum-lbl { font-size: var(--fs-cap); color: var(--ink-3); }
.sum-val { font-size: 24px; font-weight: 700; color: var(--jade); }
.sum-ship-note { font-size: 12px; color: var(--ink-3); margin-top: 2px; }
.ship-note { font-size: 12px; color: var(--ink-3); margin-top: 4px; }

.ch-desc { font-size: 13.5px; color: var(--ink-2); line-height: 1.48; }
.ch-steps {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 14px;
  border-radius: var(--r-m);
  background: var(--surface-muted);
  font-size: 13px;
  color: var(--ink);
}

.bonus-toggle-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.bt-lbl { font-size: 14px; font-weight: 600; }
.bt-sub { font-size: 12.5px; color: var(--ink-3); }
.legal-hint { font-size: var(--fs-cap); color: var(--ink-3); }

@media (hover: hover) and (pointer: fine) {
  .rail-item:hover:not(.is-active) { background: rgba(11, 17, 26, 0.04); color: var(--ink); }
  .rail-profile:hover { border-color: var(--border-strong); }
}
</style>
