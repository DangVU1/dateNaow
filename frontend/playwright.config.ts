import { defineConfig } from '@playwright/test';
import { BASE_URL, PHONE } from './e2e/helpers';

// End-to-end tests (plan 3 Task 18). The backend is not started here: run
// `docker compose up -d` first; `e2e/global-setup.ts` checks it is up. All
// specs share the dev database and its fixed e2e accounts, so they run one
// at a time and never retry (a retry would hide a real failure).
export default defineConfig({
  testDir: './e2e',
  globalSetup: './e2e/global-setup.ts',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  forbidOnly: true,
  // Raised from 30 s: one together scenario drives two phones through
  // linking, a plan, two locations and two picks over the WebSocket.
  timeout: 90_000,
  expect: {
    // Raised from 5 s: "Dùng vị trí hiện tại" may wait up to the app's own
    // 10 s geolocation timeout before the area select shows.
    timeout: 15_000,
  },
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: BASE_URL,
    trace: 'retain-on-failure',
  },
  projects: [
    {
      name: 'mobile-chromium',
      use: { ...PHONE },
    },
  ],
  // A dev server already on port 5173 is reused as it is, even one started
  // from another checkout or worktree: stop it first to test this one.
  // `--strictPort` makes Vite fail rather than move to 5174 when 5173 is
  // taken (5173 must stay: it is the WebSocket origin in APP_BASE_URL).
  webServer: [
    {
      command: 'npm run dev -- --strictPort',
      url: BASE_URL,
      reuseExistingServer: true,
    },
  ],
});
