import { createRouter, createWebHistory } from 'vue-router';
import LandingPage from '../screens/public/LandingPage.vue';
import LoginPage from '../screens/public/LoginPage.vue';
import PublicStorefrontPage from '../screens/public/PublicStorefrontPage.vue';
import MasterOrdersPage from '../screens/master/MasterOrdersPage.vue';
import MasterShowcasePage from '../screens/master/MasterShowcasePage.vue';
import MasterClientsPage from '../screens/master/MasterClientsPage.vue';
import MasterQrCodesPage from '../screens/master/MasterQrCodesPage.vue';
import ClientMastersPage from '../screens/client/ClientMastersPage.vue';
import ClientOrdersPage from '../screens/client/ClientOrdersPage.vue';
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
    { path: '/app/master/orders', name: 'master-orders', component: MasterOrdersPage },
    { path: '/app/master/clients', name: 'master-clients', component: MasterClientsPage },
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
    { path: '/app/master/qr', name: 'master-qr', component: MasterQrCodesPage },
    { path: '/app/client/masters', name: 'client-masters', component: ClientMastersPage },
    { path: '/app/client/orders', name: 'client-orders', component: ClientOrdersPage },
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
