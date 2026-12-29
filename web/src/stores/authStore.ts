import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  ApiClientError,
  confirmEmailOtp,
  fetchMe,
  logoutSession,
  recordConsent,
  requestEmailOtp,
  verifyEmailOtp,
  type AuthUserDto,
  type ConsentRecordDto,
} from '../api/client';

export const useAuthStore = defineStore('auth', () => {
  const user = ref<AuthUserDto | null>(null);
  const consents = ref<ConsentRecordDto[]>([]);
  const loading = ref(false);
  const initialized = ref(false);

  async function loadSession(): Promise<boolean> {
    loading.value = true;
    try {
      const data = await fetchMe();
      user.value = data.user;
      consents.value = data.consents;
      return true;
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 401) {
        user.value = null;
        consents.value = [];
      }
      return false;
    } finally {
      loading.value = false;
      initialized.value = true;
    }
  }

  async function sendOtp(email: string, purpose: 'login' | 'verify_email' = 'login') {
    return requestEmailOtp(email, purpose);
  }

  async function loginByOtp(payload: {
    email: string;
    code: string;
    display_name?: string;
    consent_pdn: boolean;
    consent_marketing: boolean;
    entry_point?: string;
  }) {
    const res = await verifyEmailOtp(payload);
    user.value = res.user;
    await loadSession();
    return res;
  }

  async function confirmEmail(email: string, code: string) {
    const updated = await confirmEmailOtp(email, code);
    user.value = updated;
    return updated;
  }

  async function updateConsent(
    consentType: 'pdn_152fz' | 'marketing_announcements',
    granted: boolean,
    entryPoint = 'account_settings'
  ) {
    const rec = await recordConsent(consentType, granted, entryPoint);
    consents.value = [rec, ...consents.value];
    return rec;
  }

  async function logout() {
    try {
      await logoutSession();
    } finally {
      user.value = null;
      consents.value = [];
    }
  }

  return {
    user,
    consents,
    loading,
    initialized,
    loadSession,
    sendOtp,
    loginByOtp,
    confirmEmail,
    updateConsent,
    logout,
  };
});
