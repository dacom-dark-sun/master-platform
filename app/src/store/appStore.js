import { reactive, computed } from 'vue';
import mugPhoto from '../assets/photos/mug.webp';
import teasetPhoto from '../assets/photos/teaset.webp';
import workshopPhoto from '../assets/photos/workshop.webp';
import djembePhoto from '../assets/photos/djembe.webp';
import annaPhoto from '../assets/photos/anna.webp';
import dmitryPhoto from '../assets/photos/dmitry.webp';

export const photos = {
  mug: mugPhoto,
  teaset: teasetPhoto,
  workshop: workshopPhoto,
  djembe: djembePhoto,
  anna: annaPhoto,
  dmitry: dmitryPhoto,
};

export const state = reactive({
  // Режим просмотра оболочки (телефон 390px или широкий экран браузера)
  viewportMode: 'mobile', // 'mobile' | 'desktop'
  // Тема интерфейса
  theme: 'light', // 'light' | 'dark'
  // Активная роль внутри единого аккаунта
  role: 'master', // 'master' | 'client'
  // Активный экран
  masterTab: 'orders', // 'orders' | 'showcase' | 'crm' | 'broadcasts' | 'qr' | 'profile'
  clientTab: 'masters', // 'masters' | 'storefront' | 'orders' | 'news' | 'profile'
  activeStorefrontId: 'anna',

  // Модальные шторки
  qrSheetId: null,
  orderSheetItem: null,
  orderSheetSlot: '',
  handoverOrderId: null,
  channelSheetKey: null,
  addItemSheetOpen: false,
  editingItemId: null,
  addClientSheetOpen: false,
  addQrSheetOpen: false,
  quizSheetOpen: false,
  payDetailsOrder: null,

  // Уведомление-остров
  toast: { visible: false, text: '' },

  // Настройки единого аккаунта и мастера
  settings: {
    masterName: 'Анна Ковалёва',
    masterBio: 'Авторская керамика из каменной глины и камерные гончарные занятия в Москве.',
    slug: 'anna-ceramics',
    indexedInSearch: true,
    requireClientEmail: false,
    paymentPhone: '+7 999 420-18-90',
    paymentBank: 'Т-Банк (СБП)',
    paymentQrLabel: 'Личный QR-код СБП загружен',
    useKopekHint: true,
    pickupEnabled: true,
    pickupAddress: 'Москва, ул. Бауманская, д. 12, мастерская 4',
    pickupHours: 'Сб–Вс 12:00–19:00 или по договорённости: +7 999 420-18-90',
    shippingEnabled: true,
    shippingCarriers: {
      cdek: true,
      pochta: true,
    },
    bonusesEnabled: true,
    bonusWelcome: 300,
    bonusEarnPct: 10,
    bonusMaxRedeemPct: 20,
    featureSlots: true,
    featureQuizzes: true,
    featureBounty: true,
    channels: {
      email: { connected: false, enabled: false, handle: 'anna.ceramics@example.ru' },
      telegram: { connected: true, enabled: true, handle: '@anna_ceramics' },
      vk: { connected: false, enabled: false, handle: '' },
      max: { connected: false, enabled: false, handle: '' },
      pwa: { connected: true, enabled: true, handle: 'Этот браузер' },
    },
    clientName: 'Ольга Морозова',
    clientEmail: 'olga.morozova@example.ru',
    clientPhone: '+7 916 550-24-11',
  },

  // Мастера, с которыми контактировал клиент («Мои мастера»)
  savedMasters: [
    {
      id: 'anna',
      name: 'Анна Ковалёва',
      slug: 'anna-ceramics',
      role: 'Керамика · сервизы на заказ · мастер-классы',
      city: 'Москва',
      avatar: annaPhoto,
      sourceTag: 'Ярмарка 18 мая',
      bonusBalance: 300,
      subscribed: true,
    },
    {
      id: 'dmitry',
      name: 'Дмитрий Волков',
      slug: 'dmitry-sound',
      role: 'Банные практики (парение) · обучение на барабанах',
      city: 'Москва',
      avatar: dmitryPhoto,
      sourceTag: 'Студия ритма',
      bonusBalance: 150,
      subscribed: true,
    },
  ],

  // Позиции витрин (мультиформатный каталог)
  items: [
    {
      id: 'it-1',
      masterId: 'anna',
      category: 'ready',
      categoryLabel: 'В наличии',
      title: 'Кружка «Северный туман» 320 мл',
      desc: 'Матовая каменная глина, ручная глазуровка, подходит для посудомоечной машины.',
      price: 1950,
      pricePrefix: '',
      prepayMode: 'full',
      prepayLabel: 'Полная предоплата',
      leadTime: 'Готова к выдаче',
      photo: mugPhoto,
    },
    {
      id: 'it-2',
      masterId: 'anna',
      category: 'custom',
      categoryLabel: 'На заказ',
      title: 'Чайный сервиз по эскизу',
      desc: 'Чайник 700 мл и две пиалы, подбор оттенка глазури по вашему референсу.',
      price: 4800,
      pricePrefix: 'от ',
      prepayMode: 'partial',
      prepayPct: 50,
      prepayLabel: 'Предоплата 50 %',
      leadTime: '10–14 дней',
      photo: teasetPhoto,
    },
    {
      id: 'it-3',
      masterId: 'anna',
      category: 'learning',
      categoryLabel: 'Обучение',
      title: 'Мастер-класс: гончарный круг',
      desc: 'Два часа в светлой студии, глина и два обжига готовых изделий включены.',
      price: 2800,
      pricePrefix: '',
      prepayMode: 'none',
      prepayLabel: 'Без предоплаты',
      leadTime: 'По выходным',
      photo: workshopPhoto,
    },
    {
      id: 'it-4',
      masterId: 'dmitry',
      category: 'learning',
      categoryLabel: 'Обучение',
      title: 'Вводное занятие на джембе',
      desc: 'Инструмент выдаю в студии, базовые ритмы и постановка рук за 90 минут.',
      price: 2200,
      pricePrefix: '',
      prepayMode: 'none',
      prepayLabel: 'Без предоплаты',
      leadTime: 'Воскресенье, 18:00',
      photo: djembePhoto,
    },
  ],

  // Заказы (единая лента для кабинета мастера и кабинета клиента)
  orders: [
    {
      id: 'ord-104',
      kind: 'item', // 'item' | 'service'
      masterId: 'anna',
      masterName: 'Анна Ковалёва',
      clientName: 'Ольга Морозова',
      isCurrentClient: true,
      title: 'Чайный сервиз по эскизу (4 персоны)',
      sourceTag: 'Ярмарка 18 мая',
      amount: 4500.17,
      prepayAmount: 2250.17,
      remainderAmount: 2250,
      bonusUsed: 300,
      bonusAwarded: false,
      deadline: '29 мая',
      stage: 1, // item: 0=Заявка, 1=Оплата, 2=В работе, 3=Передача | service: 0=Заявка, 1=Подтверждён, 2=Проведён
      completed: false,
      paymentStatus: 'marked', // 'none' | 'unpaid' | 'marked' | 'partial' | 'remainder_marked' | 'paid'
      receiptAttached: true,
      deliveryMethod: 'pickup', // 'pickup' | 'shipping' | 'studio'
      deliveryCarrier: 'СДЭК',
      trackingNumber: '',
      pickupNote: 'Мастерская на Бауманской, сб–вс 12:00–19:00',
      handoverNotified: false,
      note: 'Глазурь светло-серая матовая, тонкий графитовый кант.',
    },
    {
      id: 'ord-103',
      kind: 'service',
      masterId: 'anna',
      masterName: 'Анна Ковалёва',
      clientName: 'Иван Соколов',
      isCurrentClient: false,
      title: 'Мастер-класс: гончарный круг (2 места)',
      sourceTag: 'Шапка Instagram',
      amount: 5600,
      prepayAmount: 0,
      remainderAmount: 5600,
      bonusUsed: 0,
      bonusAwarded: false,
      deadline: 'Суббота, 14:00',
      stage: 1,
      completed: false,
      paymentStatus: 'none',
      receiptAttached: false,
      deliveryMethod: 'studio',
      deliveryCarrier: '',
      trackingNumber: '',
      pickupNote: 'Студия на Бауманской, 12',
      handoverNotified: false,
      note: 'Оплата на месте после занятия.',
    },
    {
      id: 'ord-102',
      kind: 'item',
      masterId: 'anna',
      masterName: 'Анна Ковалёва',
      clientName: 'Елена Власова',
      isCurrentClient: false,
      title: 'Кружка «Северный туман» 320 мл',
      sourceTag: 'Офлайн (вручную)',
      amount: 1950,
      prepayAmount: 1950,
      remainderAmount: 0,
      bonusUsed: 0,
      bonusAwarded: true,
      deadline: 'Готова к выдаче',
      stage: 3,
      completed: false,
      paymentStatus: 'paid',
      receiptAttached: false,
      deliveryMethod: 'pickup',
      deliveryCarrier: 'СДЭК',
      trackingNumber: '',
      pickupNote: 'Мастерская на Бауманской, сб–вс 12:00–19:00',
      handoverNotified: true,
      note: 'Самовывоз из мастерской на Бауманской.',
    },
  ],

  // CRM-база мастера Анны
  clients: [
    {
      id: 'cl-1',
      name: 'Ольга Морозова',
      contact: 'olga.morozova@example.ru',
      sourceTag: 'Ярмарка 18 мая',
      ordersCount: 2,
      totalSpent: 6450,
      bonusBalance: 300,
      subscribed: true,
      linkedAccount: true,
      note: 'Любит спокойную графитовую глазурь.',
    },
    {
      id: 'cl-2',
      name: 'Иван Соколов',
      contact: '@ivansokolov (Telegram)',
      sourceTag: 'Шапка Instagram',
      ordersCount: 1,
      totalSpent: 5600,
      bonusBalance: 280,
      subscribed: true,
      linkedAccount: true,
      note: 'Записался вдвоём с женой на гончарный круг.',
    },
    {
      id: 'cl-3',
      name: 'Елена Власова',
      contact: '+7 926 301-44-18',
      sourceTag: 'Офлайн (вручную)',
      ordersCount: 1,
      totalSpent: 1950,
      bonusBalance: 195,
      subscribed: true,
      linkedAccount: false,
      note: 'Купила кружку на месте; баланс привяжется при первом входе.',
    },
    {
      id: 'cl-4',
      name: 'Максим Громов',
      contact: 'm.gromov@yandex.ru',
      sourceTag: 'Карточка в упаковку',
      ordersCount: 2,
      totalSpent: 4900,
      bonusBalance: 490,
      subscribed: true,
      linkedAccount: true,
      note: 'Постоянный покупатель, брал подарки коллегам.',
    },
  ],

  // Размеченные QR-коды мастера Анны
  qrCodes: [
    {
      id: 'qr-1',
      label: 'Ярмарка 18 мая',
      slug: 'yarmarka-18-maya',
      welcomeBonus: 300,
      scans: 24,
      crmClients: 16,
      orders: 3,
      active: true,
    },
    {
      id: 'qr-2',
      label: 'Карточка в упаковку',
      slug: 'pack-card',
      welcomeBonus: 200,
      scans: 11,
      crmClients: 7,
      orders: 2,
      active: false,
    },
    {
      id: 'qr-3',
      label: 'Шапка Instagram',
      slug: 'ig-bio',
      welcomeBonus: 150,
      scans: 48,
      crmClients: 12,
      orders: 4,
      active: false,
    },
  ],

  // Анонсы мастеров
  announcements: [
    {
      id: 'an-1',
      masterId: 'anna',
      masterName: 'Анна Ковалёва',
      masterAvatar: annaPhoto,
      title: 'Новая партия кружек из печи',
      body: 'В субботу выкладываю 8 новых кружек «Северный туман» и две вазы. Можете списать накопленные баллы прямо в заявке на витрине.',
      time: 'Сегодня, 11:20',
      recipients: 16,
    },
    {
      id: 'an-2',
      masterId: 'dmitry',
      masterName: 'Дмитрий Волков',
      masterAvatar: dmitryPhoto,
      title: 'Открытый ритм-круг в воскресенье',
      body: 'Собираемся в 18:00 на вводное занятие по джембе без предоплаты. Осталось 4 свободных места.',
      time: '2 дня назад',
      recipients: 19,
    },
  ],
  weeklyBroadcastUsed: 1,
  weeklyBroadcastLimit: 2,
});

let toastTimer = null;

export function openChannelSheet(key) {
  state.channelSheetKey = key;
}

export function completeChannelConnect(key, handle = '') {
  const ch = state.settings.channels[key];
  if (!ch) return;
  ch.connected = true;
  ch.enabled = true;
  if (handle) ch.handle = handle;
  state.channelSheetKey = null;
  const names = {
    email: 'Email подтверждён — уведомления включены',
    telegram: 'Бот Telegram подключён',
    vk: 'Сообщество ВКонтакте подключено',
    max: 'Бот MAX подключён',
    pwa: 'Уведомления в браузере включены',
  };
  showToast(names[key] || 'Канал подключён');
}

export function toggleChannelEnabled(key) {
  const ch = state.settings.channels[key];
  if (!ch || !ch.connected) return;
  ch.enabled = !ch.enabled;
}

export function showToast(text) {
  state.toast.text = text;
  state.toast.visible = true;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    state.toast.visible = false;
  }, 2800);
}

export function setTheme(mode) {
  state.theme = mode;
  document.documentElement.setAttribute('data-theme', mode);
}

export function switchRole(role, targetTab = null) {
  state.role = role;
  if (role === 'master') {
    state.masterTab = targetTab || 'orders';
  } else {
    state.clientTab = targetTab || 'masters';
  }
}

export function openStorefront(masterId) {
  state.role = 'client';
  state.activeStorefrontId = masterId;
  state.clientTab = 'storefront';
}

function awardOrderBonuses(order) {
  if (!state.settings.bonusesEnabled || order.bonusAwarded) return 0;
  const earned = Math.round(order.amount * (state.settings.bonusEarnPct / 100));
  order.bonusAwarded = true;
  if (order.isCurrentClient && earned > 0) {
    const anna = state.savedMasters.find(m => m.id === order.masterId);
    if (anna) anna.bonusBalance += earned;
    const cl = state.clients.find(c => c.name === order.clientName);
    if (cl) cl.bonusBalance += earned;
  }
  return earned;
}

export function confirmOrderPayment(orderId) {
  const order = state.orders.find(o => o.id === orderId);
  if (!order) return;
  const isPartial = order.prepayAmount > 0 && order.remainderAmount > 0;
  order.paymentStatus = isPartial ? 'partial' : 'paid';
  if (!isPartial) order.remainderAmount = 0;
  if (order.kind === 'service') {
    order.stage = 1;
  } else {
    order.stage = 2;
  }
  const earned = awardOrderBonuses(order);
  const bonusText = earned > 0 ? ` · клиенту начислено +${earned} б.` : '';
  showToast((isPartial ? 'Предоплата подтверждена' : 'Оплата подтверждена') + bonusText);
}

export function confirmOrderRemainder(orderId) {
  const order = state.orders.find(o => o.id === orderId);
  if (!order) return;
  order.remainderAmount = 0;
  order.paymentStatus = 'paid';
  const earned = awardOrderBonuses(order);
  showToast(`Доплата подтверждена — заказ оплачен полностью${earned > 0 ? ` (+${earned} б.)` : ''}`);
}

export function startOrderWork(orderId) {
  const order = state.orders.find(o => o.id === orderId);
  if (!order) return;
  order.stage = order.kind === 'service' ? 1 : 2;
  showToast(order.kind === 'service' ? 'Запись подтверждена — клиент оповещён' : 'Заказ взят в работу');
}

export function openHandoverSheet(orderId) {
  state.handoverOrderId = orderId;
}

export function submitHandover({ orderId, deliveryMethod, deliveryCarrier, trackingNumber, pickupNote }) {
  const order = state.orders.find(o => o.id === orderId);
  if (!order) return;
  order.stage = 3;
  order.deliveryMethod = deliveryMethod;
  order.deliveryCarrier = deliveryCarrier || 'СДЭК';
  order.trackingNumber = (trackingNumber || '').trim();
  order.pickupNote = (pickupNote || '').trim();
  order.handoverNotified = true;
  state.handoverOrderId = null;
  const msg =
    deliveryMethod === 'shipping'
      ? `Отправка (${order.deliveryCarrier}${order.trackingNumber ? ` · ${order.trackingNumber}` : ''}) — клиент оповещён`
      : 'Заказ готов к самовывозу — клиент получил уведомление';
  showToast(msg);
}

export function completeOrder(orderId) {
  const order = state.orders.find(o => o.id === orderId);
  if (!order) return;
  order.completed = true;
  order.stage = order.kind === 'service' ? 2 : 3;
  if (order.remainderAmount > 0) {
    order.remainderAmount = 0;
    order.paymentStatus = 'paid';
  }
  const earned = awardOrderBonuses(order);
  const label = order.kind === 'service' ? 'Занятие отмечено проведённым' : 'Заказ завершён и передан клиенту';
  showToast(label + (earned > 0 ? ` (+${earned} б.)` : ''));
}

export function clientMarkPaid(orderId) {
  const order = state.orders.find(o => o.id === orderId);
  if (!order) return;
  if (order.paymentStatus === 'partial') {
    order.paymentStatus = 'remainder_marked';
    showToast('Отметка о доплате остатка отправлена мастеру');
    return;
  }
  order.paymentStatus = 'marked';
  order.receiptAttached = true;
  showToast('Отметка «Я оплатил» отправлена мастеру');
}

export function openOrderSheet(item, slot = '') {
  state.orderSheetItem = item;
  state.orderSheetSlot = slot;
}

export function submitClientOrder({
  item,
  comment,
  useBonus,
  deliveryMethod,
  deliveryCarrier,
  deliveryAddress,
}) {
  const master = state.savedMasters.find(m => m.id === item.masterId);
  const discount =
    useBonus && state.settings.bonusesEnabled
      ? Math.min(master?.bonusBalance || 0, Math.round(item.price * 0.2))
      : 0;
  const baseTotal = Math.max(0, item.price - discount);
  const kopeks = state.settings.useKopekHint && item.prepayMode !== 'none' ? 0.29 : 0;
  const total = Number((baseTotal + kopeks).toFixed(2));
  let prepay = 0;
  if (item.prepayMode === 'full') prepay = total;
  else if (item.prepayMode === 'partial') prepay = Number((Math.round(baseTotal * 0.5) + kopeks).toFixed(2));

  const isService = item.category === 'learning' || item.category === 'service';
  const slotSuffix = state.orderSheetSlot ? ` (${state.orderSheetSlot})` : '';
  const finalMethod = isService ? 'studio' : deliveryMethod || 'pickup';
  const noteParts = [];
  if (finalMethod === 'shipping' && deliveryAddress?.trim()) {
    noteParts.push(`Адрес доставки (${deliveryCarrier || 'СДЭК'}): ${deliveryAddress.trim()}`);
  }
  if (comment?.trim()) noteParts.push(comment.trim());

  const newOrder = {
    id: 'ord-' + (105 + state.orders.length),
    kind: isService ? 'service' : 'item',
    masterId: item.masterId,
    masterName: master?.name || 'Анна Ковалёва',
    clientName: state.settings.clientName,
    isCurrentClient: true,
    title: item.title + slotSuffix,
    sourceTag: master?.sourceTag || 'Витрина',
    amount: total,
    prepayAmount: prepay,
    remainderAmount: Math.max(0, Number((total - prepay).toFixed(2))),
    bonusUsed: discount,
    bonusAwarded: false,
    deadline: state.orderSheetSlot || item.leadTime,
    stage: !isService && prepay > 0 ? 1 : 0,
    completed: false,
    paymentStatus: prepay > 0 ? 'unpaid' : 'none',
    receiptAttached: false,
    deliveryMethod: finalMethod,
    deliveryCarrier: deliveryCarrier || 'СДЭК',
    trackingNumber: '',
    pickupNote: `${state.settings.pickupAddress} · ${state.settings.pickupHours}`,
    handoverNotified: false,
    note: noteParts.join(' · ') || 'Заявка с личной витрины.',
  };

  state.orders.unshift(newOrder);
  if (discount > 0 && master) {
    master.bonusBalance = Math.max(0, master.bonusBalance - discount);
    const cl = state.clients.find(c => c.name === state.settings.clientName);
    if (cl) cl.bonusBalance = master.bonusBalance;
  }
  state.orderSheetItem = null;
  state.orderSheetSlot = '';
  state.clientTab = 'orders';
  showToast('Заявка отправлена и добавлена в заказы мастера');
}

export function addOfflineClient({ name, contact, sourceTag, amount, note }) {
  const numAmount = Number(amount) || 0;
  const earned = Math.round(numAmount * (state.settings.bonusEarnPct / 100));
  state.clients.unshift({
    id: 'cl-' + Date.now(),
    name: name.trim(),
    contact: contact.trim() || 'Контакт не указан',
    sourceTag: sourceTag.trim() || 'Офлайн (вручную)',
    ordersCount: numAmount > 0 ? 1 : 0,
    totalSpent: numAmount,
    bonusBalance: earned,
    subscribed: true,
    linkedAccount: false,
    note: note.trim() || 'Внесён мастером вручную.',
  });
  state.addClientSheetOpen = false;
  showToast(`Клиент добавлен в CRM${earned > 0 ? ` (+${earned} б.)` : ''}`);
}

export function openAddItemSheet() {
  state.editingItemId = null;
  state.addItemSheetOpen = true;
}

export function openEditItemSheet(itemId) {
  state.editingItemId = itemId;
  state.addItemSheetOpen = true;
}

export function saveCatalogItem({ id, title, category, price, prepayMode, desc, photo }) {
  const catMap = {
    ready: 'В наличии',
    custom: 'На заказ',
    service: 'Услуга',
    learning: 'Обучение',
  };
  const prepayMap = {
    none: 'Без предоплаты',
    partial: 'Предоплата 50 %',
    full: 'Полная предоплата',
  };
  const photoMap = {
    ready: mugPhoto,
    custom: teasetPhoto,
    service: djembePhoto,
    learning: workshopPhoto,
  };
  const resolvedPhoto = photo || photoMap[category] || mugPhoto;

  if (id) {
    const existing = state.items.find(i => i.id === id);
    if (existing) {
      existing.title = title.trim();
      existing.category = category;
      existing.categoryLabel = catMap[category] || 'В наличии';
      existing.price = Number(price) || 0;
      existing.pricePrefix = category === 'custom' ? 'от ' : '';
      existing.prepayMode = prepayMode;
      existing.prepayPct = prepayMode === 'partial' ? 50 : 100;
      existing.prepayLabel = prepayMap[prepayMode];
      existing.desc = desc.trim() || 'Авторская работа под ваш запрос.';
      existing.photo = resolvedPhoto;
    }
    state.editingItemId = null;
    state.addItemSheetOpen = false;
    showToast('Изменения позиции сохранены');
    return;
  }

  state.items.unshift({
    id: 'it-' + Date.now(),
    masterId: 'anna',
    category,
    categoryLabel: catMap[category] || 'В наличии',
    title: title.trim(),
    desc: desc.trim() || 'Авторская работа под ваш запрос.',
    price: Number(price) || 2500,
    pricePrefix: category === 'custom' ? 'от ' : '',
    prepayMode,
    prepayPct: prepayMode === 'partial' ? 50 : 100,
    prepayLabel: prepayMap[prepayMode],
    leadTime: category === 'ready' ? 'Готово к выдаче' : 'По согласованию',
    photo: resolvedPhoto,
  });
  state.addItemSheetOpen = false;
  showToast('Позиция опубликована на витрине');
}

export function deleteCatalogItem(itemId) {
  const idx = state.items.findIndex(i => i.id === itemId);
  if (idx !== -1) state.items.splice(idx, 1);
  state.editingItemId = null;
  state.addItemSheetOpen = false;
  showToast('Позиция удалена с витрины');
}

export function createQrCode({ label, welcomeBonus }) {
  const id = 'qr-' + Date.now();
  state.qrCodes.unshift({
    id,
    label: label.trim(),
    slug: 'event-' + (state.qrCodes.length + 1),
    welcomeBonus: Number(welcomeBonus) || 200,
    scans: 0,
    crmClients: 0,
    orders: 0,
    active: false,
  });
  state.addQrSheetOpen = false;
  state.qrSheetId = id;
  showToast(`QR-код «${label.trim()}» создан`);
}

export function sendAnnouncement({ title, body }) {
  if (state.weeklyBroadcastUsed >= state.weeklyBroadcastLimit) {
    showToast('Достигнут недельный лимит защиты от спама (2 анонса)');
    return;
  }
  state.announcements.unshift({
    id: 'an-' + Date.now(),
    masterId: 'anna',
    masterName: state.settings.masterName,
    masterAvatar: annaPhoto,
    title: title.trim() || 'Новости мастерской',
    body: body.trim(),
    time: 'Только что',
    recipients: state.clients.filter(c => c.subscribed).length,
  });
  state.weeklyBroadcastUsed += 1;
  showToast('Анонс отправлен базе и отображается в «Моих мастерах»');
}

export function toggleMasterSubscription(masterId) {
  const m = state.savedMasters.find(x => x.id === masterId);
  if (!m) return;
  m.subscribed = !m.subscribed;
  showToast(
    m.subscribed
      ? `Подписка на анонсы ${m.name} восстановлена`
      : `Вы отписались от анонсов ${m.name}. Баллы и аккаунт сохранены.`
  );
}

export function exportCrmCsv() {
  const headers = ['Имя', 'Контакт', 'Источник (QR)', 'Заказов', 'Сумма (₽)', 'Бонусные баллы', 'Подписка', 'Заметка'];
  const rows = state.clients.map(c => [
    c.name,
    c.contact,
    c.sourceTag,
    c.ordersCount,
    c.totalSpent,
    c.bonusBalance,
    c.subscribed ? 'Да' : 'Отписан',
    c.note,
  ]);
  const escape = v => `"${String(v ?? '').replace(/"/g, '""')}"`;
  const csv = '\uFEFF' + [headers, ...rows].map(r => r.map(escape).join(';')).join('\n');
  const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `crm-${state.settings.slug}.csv`;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
  showToast(`Файл crm-${state.settings.slug}.csv (${state.clients.length} записей) сохранён`);
}

export const pendingVerifyCount = computed(
  () =>
    state.orders.filter(
      o => o.masterId === 'anna' && (o.paymentStatus === 'marked' || o.paymentStatus === 'remainder_marked')
    ).length
);

export const activeQr = computed(
  () => state.qrCodes.find(q => q.active) || state.qrCodes[0]
);
