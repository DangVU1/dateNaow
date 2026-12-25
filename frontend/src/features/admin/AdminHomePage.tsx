import { Link } from 'react-router';

export function AdminHomePage() {
  return (
    <section>
      <h1>Trang quản trị</h1>
      <nav>
        <ul>
          <li>
            <Link to="/admin/keywords">Từ điển từ khóa</Link>
          </li>
          <li>
            <Link to="/admin/unrecognized-keywords">Từ khóa chưa nhận ra</Link>
          </li>
          <li>
            <Link to="/admin/places">Địa điểm</Link>
          </li>
          <li>
            <Link to="/admin/gift-ideas">Kho quà</Link>
          </li>
        </ul>
      </nav>
    </section>
  );
}
