export type OverviewSummary = {
  providers: {
    total: number;
    active: number;
  };
  models: {
    total: number;
    available: number;
  };
  clients: {
    total: number;
    active: number;
  };
  controls: {
    tokenQuotas: number;
    rateLimits: number;
    modelPermissions: number;
    clientsWithTokenQuota: number;
    clientsWithRateLimit: number;
    clientsWithModelPermissions: number;
  };
};
