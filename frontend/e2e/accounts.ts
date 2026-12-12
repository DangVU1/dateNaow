// Fixed end-to-end accounts. These passwords are test values for the local
// development database only (created by `global-setup.ts` on the first run);
// never reuse them anywhere else.

export interface Account {
  email: string;
  password: string;
}

export const ADMIN: Account = {
  email: 'e2e-admin@example.test',
  password: 'e2e-admin-meo-hen-2026',
};

export const AN: Account = {
  email: 'e2e-an@example.test',
  password: 'e2e-an-meo-hen-2026',
};

export const BINH: Account = {
  email: 'e2e-binh@example.test',
  password: 'e2e-binh-meo-hen-2026',
};

export const CHI: Account = {
  email: 'e2e-chi@example.test',
  password: 'e2e-chi-meo-hen-2026',
};

export const ALL_ACCOUNTS: readonly Account[] = [ADMIN, AN, BINH, CHI];
