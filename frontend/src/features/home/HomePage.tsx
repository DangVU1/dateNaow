import { useCallback, useRef, useState } from 'react';
import { Link } from 'react-router';
import { SIGN_OUT_NOT_REACHED_MESSAGE } from '../auth/messages';
import { useAuth } from '../auth/useAuth';
import { Button } from '../../shared/ui/Button';
import { CatHost, type CatHandle } from '../cat/CatHost';
import { FormMessage } from '../../shared/ui/FormMessage';
import styles from './HomePage.module.css';

// Placeholder home; later plans replace its content.
export function HomePage() {
  const { user, signOut } = useAuth();
  const [signingOut, setSigningOut] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const catRef = useRef<CatHandle>(null);
  const focusHeading = useCallback(() => {
    headingRef.current?.focus();
  }, []);

  const handleSignOut = async () => {
    setSigningOut(true);
    setError(null);
    // signOut never rejects. Once it signs out, the guard leaves this page
    // (and the sign-in page says if the server did not confirm it). If the
    // request got no backend answer, nothing changed: offer a retry.
    if ((await signOut()) === 'not_reached') {
      setError(SIGN_OUT_NOT_REACHED_MESSAGE);
      setSigningOut(false);
    }
  };

  return (
    <section className={styles.page}>
      {/* Focusable from code only: takes focus when the cat goes away. */}
      <h1 ref={headingRef} tabIndex={-1} className={styles.title}>
        Xin chào, {user?.email}
      </h1>
      <nav className={styles.actions}>
        <Link to="/couple" className={styles.link}>
          Người ấy
        </Link>
        <Link to="/partner-notes" className={styles.link}>
          Về người ấy
        </Link>
        <Link to="/wishes" className={styles.link}>
          Mong muốn của mình
        </Link>
        <Link to="/date-plans" className={styles.link}>
          Buổi hẹn
        </Link>
        <Button
          variant="secondary"
          onClick={() => {
            catRef.current?.ask();
          }}
        >
          Gợi ý quà
        </Button>
        <Link to="/settings" className={styles.link}>
          Cài đặt
        </Link>
        {/* A courtesy only: the admin API checks the role itself. */}
        {user?.role === 'admin' && (
          <Link to="/admin" className={styles.link}>
            Trang quản trị
          </Link>
        )}
        <Button
          variant="secondary"
          onClick={() => {
            void handleSignOut();
          }}
          disabled={signingOut}
        >
          Đăng xuất
        </Button>
        <FormMessage message={error} />
      </nav>
      {/* Only here: the cat asks about notes from the home page (P26). */}
      <CatHost context="home" onNotesGone={focusHeading} ref={catRef} />
    </section>
  );
}
