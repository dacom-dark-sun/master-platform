import { createRouter, createWebHistory } from 'vue-router';
import LandingPage from '../screens/public/LandingPage.vue';

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'landing', component: LandingPage },
    { path: '/:pathMatch(.*)*', name: 'fallback', component: LandingPage },
  ],
});
