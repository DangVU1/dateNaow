import { useLocation } from 'react-router';

/**
 * Shows the current path so tests can assert where navigation ended, and the
 * router state as JSON in `data-state`.
 */
export function LocationProbe() {
  const location = useLocation();
  return (
    <output
      data-testid="location"
      data-state={JSON.stringify(location.state ?? null)}
      hidden
    >
      {location.pathname + location.search}
    </output>
  );
}
