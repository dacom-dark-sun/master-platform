import { createRouter, createWebHistory } from 'vue-router';
import LandingPage from '../screens/public/LandingPage.vue';
import LoginPage from '../screens/public/LoginPage.vue';
import PublicStorefrontPage from '../screens/public/PublicStorefrontPage.vue';
import MasterShowcasePage from '../screens/master/MasterShowcasePage.vue';
import ProfileSettingsPage from '../screens/app/ProfileSettingsPage.vue';
import SectionPlaceholderPage from '../screens/app/SectionPlaceholderPage.vue';

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'landing', component: LandingPage },
    { path: '/login', name: 'login', component: LoginPage },
    { path: '/@:slug', name: 'public-storefront', component: PublicStorefrontPage },
    { path: '/app', redirect: '/app/master/showcase' },
    { path: '/app/profile', name: 'profile-settings', component: ProfileSettingsPage },
    { path: '/app/master/showcase', name: 'master-showcase', component: MasterShowcasePage },
    {
      path: '/app/master/orders',
      name: 'master-orders',
      component: SectionPlaceholderPage,
      props: {
        title: 'Заказы',
        description: 'Приём заявок, ручная сверка предоплат, передача самовывозом и трек-номера СДЭК/Почты России подключаются в следующем обновлении.',
        icon: 'orders',
        mode: 'master',
      },
    },
    {
      path: '/app/master/clients',
      name: 'master-clients',
      component: SectionPlaceholderPage,
      props: {
        title: 'Клиенты',
        description: 'Изолированная CRM мастера, заметки, локальный бонусный баланс и экспорт базы в CSV/XLSX подключаются в следующем обновлении.',
        icon: 'users',
        mode: 'master',
      },
    },
    {
      path: '/app/master/announcements',
      name: 'master-announcements',
      component: SectionPlaceholderPage,
      props: {
        title: 'Анонсы',
        description: 'Короткие рассылки по вашей клиентской базе с защитой от спама и отпиской в один клик подключаются в следующем обновлении.',
        icon: 'bell',
        mode: 'master',
      },
    },
    {
      path: '/app/master/qr',
      name: 'master-qr',
      component: SectionPlaceholderPage,
      props: {
        title: 'QR-коды',
        description: 'Размеченные QR-коды с бессрочной меткой источника и печатными макетами подключаются в следующем обновлении.',
        icon: 'qr',
        mode: 'master',
      },
    },
    {
      path: '/app/client/masters',
      name: 'client-masters',
      component: SectionPlaceholderPage,
      props: {
        title: 'Мои мастера',
        description: 'Личный список ваших мастеров и локальных бонусных баллов без общего каталога подключается в следующем обновлении.',
        icon: 'store',
        mode: 'client',
      },
    },
    {
      path: '/app/client/orders',
      name: 'client-orders',
      component: SectionPlaceholderPage,
      props: {
        title: 'Мои заказы',
        description: 'Живое отслеживание статусов ваших заявок, реквизитов прямой оплаты и получения заказов подключается в следующем обновлении.',
        icon: 'orders',
        mode: 'client',
      },
    },
    {
      path: '/app/client/announcements',
      name: 'client-announcements',
      component: SectionPlaceholderPage,
      props: {
        title: 'Анонсы мастеров',
        description: 'Лента коротких анонсов от ваших мастеров с управлением подписками подключается в следующем обновлении.',
        icon: 'bell',
        mode: 'client',
      },
    },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
});
