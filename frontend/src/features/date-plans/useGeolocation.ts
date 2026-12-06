import { useCallback, useState } from 'react';

/** Where the device is, or nothing (denied, failed or not supported). */
export type GeolocationResult =
  { ok: true; lat: number; lng: number } | { ok: false };

/**
 * P33: a coarse position is enough (coordinates are rounded to about 1 km
 * before they leave the browser), so no GPS; one cached for 5 minutes is
 * fine; give up after 10 seconds.
 */
const OPTIONS: PositionOptions = {
  enableHighAccuracy: false,
  timeout: 10000,
  maximumAge: 300000,
};

function currentPosition(): Promise<GeolocationResult> {
  // Read at call time: the property is missing on old or locked-down
  // browsers (and in tests).
  const geolocation = navigator.geolocation as Geolocation | undefined;
  if (geolocation === undefined) return Promise.resolve({ ok: false });
  return new Promise((resolve) => {
    geolocation.getCurrentPosition(
      (position) => {
        resolve({
          ok: true,
          lat: position.coords.latitude,
          lng: position.coords.longitude,
        });
      },
      () => {
        resolve({ ok: false });
      },
      OPTIONS,
    );
  });
}

/**
 * The browser's position, asked only when `locate` is called (a button
 * press, P33): opening the page never shows the permission prompt.
 */
export function useGeolocation(): {
  locating: boolean;
  locate: () => Promise<GeolocationResult>;
} {
  const [locating, setLocating] = useState(false);
  const locate = useCallback(async () => {
    setLocating(true);
    try {
      return await currentPosition();
    } finally {
      setLocating(false);
    }
  }, []);
  return { locating, locate };
}
