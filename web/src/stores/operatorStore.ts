import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  adminAnonymizeUser,
  adminGetJobsHealth,
  adminListAuditLog,
  adminListReports,
  adminModerateMaster,
  adminResolveReport,
  createMasterApiToken,
  listMasterApiTokens,
  revokeMasterApiToken,
  type AbuseReportDto,
  type AnonymizeUserResponse,
  type ApiTokenDto,
  type AuditLogEntryDto,
  type CreateApiTokenRequest,
  type CreatedApiTokenResponse,
  type JobsHealthResponse,
  type ModerateMasterRequest,
  type ResolveAbuseReportRequest,
} from '../api/client';

export const useOperatorStore = defineStore('operator', () => {
  const tokens = ref<ApiTokenDto[]>([]);
  const allowedScopes = ref<string[]>([]);
  const tokensLoaded = ref(false);

  const reports = ref<AbuseReportDto[]>([]);
  const reportsNextCursor = ref<string | null>(null);
  const reportsFilter = ref<string>('open');
  const jobsHealth = ref<JobsHealthResponse | null>(null);
  const auditLog = ref<AuditLogEntryDto[]>([]);
  const auditNextCursor = ref<string | null>(null);
  const loadingAdmin = ref(false);

  async function loadTokens() {
    const res = await listMasterApiTokens();
    tokens.value = res.items;
    allowedScopes.value = res.allowed_scopes;
    tokensLoaded.value = true;
  }

  async function issueToken(payload: CreateApiTokenRequest): Promise<CreatedApiTokenResponse> {
    const created = await createMasterApiToken(payload);
    tokens.value = [created.token, ...tokens.value];
    return created;
  }

  async function revokeToken(id: string) {
    await revokeMasterApiToken(id);
    const idx = tokens.value.findIndex((t) => t.id === id);
    if (idx >= 0) {
      tokens.value[idx] = { ...tokens.value[idx], revoked_at: new Date().toISOString() };
    }
  }

  async function loadReports(status = reportsFilter.value, append = false) {
    reportsFilter.value = status;
    const cursor = append ? (reportsNextCursor.value ?? undefined) : undefined;
    const res = await adminListReports({ status, cursor, limit: 20 });
    reports.value = append ? [...reports.value, ...res.items] : res.items;
    reportsNextCursor.value = res.next_cursor ?? null;
  }

  async function loadAuditLog(append = false) {
    const cursor = append ? (auditNextCursor.value ?? undefined) : undefined;
    const res = await adminListAuditLog(cursor, 25);
    auditLog.value = append ? [...auditLog.value, ...res.items] : res.items;
    auditNextCursor.value = res.next_cursor ?? null;
  }

  async function loadAdminOverview() {
    loadingAdmin.value = true;
    try {
      const [repRes, jobsRes, auditRes] = await Promise.all([
        adminListReports({ status: reportsFilter.value, limit: 20 }),
        adminGetJobsHealth(),
        adminListAuditLog(undefined, 25),
      ]);
      reports.value = repRes.items;
      reportsNextCursor.value = repRes.next_cursor ?? null;
      jobsHealth.value = jobsRes;
      auditLog.value = auditRes.items;
      auditNextCursor.value = auditRes.next_cursor ?? null;
    } finally {
      loadingAdmin.value = false;
    }
  }

  async function resolveReport(id: string, payload: ResolveAbuseReportRequest) {
    const updated = await adminResolveReport(id, payload);
    await loadAdminOverview();
    return updated;
  }

  async function moderateMaster(id: string, payload: ModerateMasterRequest) {
    const res = await adminModerateMaster(id, payload);
    await loadAdminOverview();
    return res;
  }

  async function anonymizeUser(userId: string): Promise<AnonymizeUserResponse> {
    const res = await adminAnonymizeUser(userId);
    await loadAuditLog(false);
    return res;
  }

  function reset() {
    tokens.value = [];
    allowedScopes.value = [];
    tokensLoaded.value = false;
    reports.value = [];
    reportsNextCursor.value = null;
    jobsHealth.value = null;
    auditLog.value = [];
    auditNextCursor.value = null;
  }

  return {
    tokens,
    allowedScopes,
    tokensLoaded,
    reports,
    reportsNextCursor,
    reportsFilter,
    jobsHealth,
    auditLog,
    auditNextCursor,
    loadingAdmin,
    loadTokens,
    issueToken,
    revokeToken,
    loadReports,
    loadAuditLog,
    loadAdminOverview,
    resolveReport,
    moderateMaster,
    anonymizeUser,
    reset,
  };
});
