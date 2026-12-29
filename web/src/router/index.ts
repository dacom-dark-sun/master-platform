import { createRouter, createWebHistory } from 'vue-router';
import LandingPage from '../screens/public/LandingPage.vue';
import LoginPage from '../screens/public/LoginPage.vue';
import AccountHomePage from '../screens/app/AccountHomePage.vue';

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'landing', component: LandingPage },
    { path: '/login', name: 'login', component: LoginPage },
    { path: '/app', name: 'account-home', component: AccountHomePage },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
});
