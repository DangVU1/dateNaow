import { act, renderHook } from '@testing-library/react';
import { useGeolocation } from './useGeolocation';

type Success = (position: GeolocationPosition) => void;
type Failure = (error: GeolocationPositionError) => void;

function fakeGeolocation() {
  const getCurrentPosition =
    vi.fn<(ok: Success, fail: Failure, options: PositionOptions) => void>();
  Object.defineProperty(navigator, 'geolocation', {
    value: { getCurrentPosition },
    configurable: true,
  });
  return getCurrentPosition;
}

afterEach(() => {
  Object.defineProperty(navigator, 'geolocation', {
    value: undefined,
    configurable: true,
  });
});

test('asks once with coarse, cached options and returns the position', async () => {
  const getCurrentPosition = fakeGeolocation();
  const { result } = renderHook(() => useGeolocation());
  expect(getCurrentPosition).not.toHaveBeenCalled();
  expect(result.current.locating).toBe(false);

  let promise!: Promise<unknown>;
  act(() => {
    promise = result.current.locate();
  });
  expect(result.current.locating).toBe(true);
  expect(getCurrentPosition).toHaveBeenCalledTimes(1);
  const [ok, , options] = getCurrentPosition.mock.calls[0];
  expect(options).toEqual({
    enableHighAccuracy: false,
    timeout: 10000,
    maximumAge: 300000,
  });
  await act(async () => {
    ok({
      coords: { latitude: 10.7769, longitude: 106.7009 },
    } as GeolocationPosition);
    await promise;
  });
  await expect(promise).resolves.toEqual({
    ok: true,
    lat: 10.7769,
    lng: 106.7009,
  });
  expect(result.current.locating).toBe(false);
});

test('a denied or failed request gives no position', async () => {
  const getCurrentPosition = fakeGeolocation();
  getCurrentPosition.mockImplementation((_ok, fail) => {
    fail({ code: 1, message: 'denied' } as GeolocationPositionError);
  });
  const { result } = renderHook(() => useGeolocation());
  let outcome: unknown;
  await act(async () => {
    outcome = await result.current.locate();
  });
  expect(outcome).toEqual({ ok: false });
  expect(result.current.locating).toBe(false);
});

test('a browser without geolocation gives no position', async () => {
  const { result } = renderHook(() => useGeolocation());
  let outcome: unknown;
  await act(async () => {
    outcome = await result.current.locate();
  });
  expect(outcome).toEqual({ ok: false });
});
