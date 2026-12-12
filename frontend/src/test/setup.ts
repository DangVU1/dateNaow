import '@testing-library/jest-dom/vitest';
import { FakeWebSocket } from './fakeWebSocket';

// No test opens a real socket: the plan page connects as soon as it shows
// a together plan. Stubbed before each test, since some tests restore every
// global afterwards (`vi.unstubAllGlobals`).
beforeEach(() => {
  FakeWebSocket.reset();
  vi.stubGlobal('WebSocket', FakeWebSocket);
});
