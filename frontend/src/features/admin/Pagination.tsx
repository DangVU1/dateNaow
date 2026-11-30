import { Button } from '../../shared/ui/Button';
import styles from './AdminPages.module.css';

/**
 * "Trang trước" / "Trang sau". The buttons are never `disabled`, so focus
 * stays on them at either end; a press there does nothing.
 */
export function Pagination({
  page,
  total,
  perPage,
  onPage,
}: {
  page: number;
  /** Matching rows over all pages. */
  total: number;
  perPage: number;
  onPage: (page: number) => void;
}) {
  const pages = Math.max(1, Math.ceil(total / Math.max(1, perPage)));
  const first = page <= 1;
  const last = page >= pages;
  return (
    <nav aria-label="Phân trang" className={styles.pagination}>
      <Button
        variant="secondary"
        aria-disabled={first}
        onClick={() => {
          if (!first) onPage(page - 1);
        }}
      >
        Trang trước
      </Button>
      <p
        className={styles.pageInfo}
        aria-live="polite"
      >{`Trang ${String(page)} / ${String(pages)}`}</p>
      <Button
        variant="secondary"
        aria-disabled={last}
        onClick={() => {
          if (!last) onPage(page + 1);
        }}
      >
        Trang sau
      </Button>
    </nav>
  );
}
