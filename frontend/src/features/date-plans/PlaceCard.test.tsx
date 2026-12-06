import { render, screen } from '@testing-library/react';
import { chatPlace, placeCard } from '../../test/datePlans';
import { PlaceCard } from './PlaceCard';

test('shows a catalogue place without distance or coordinates', () => {
  render(
    <PlaceCard
      place={placeCard({
        name: 'Cà phê Mây',
        district: 'Quận 3',
        price_min_vnd: 200000,
        price_max_vnd: 300000,
        rating: 4.3,
        photo_url: '/media/places/a.jpg',
      })}
    />,
  );
  const card = screen.getByRole('article', { name: 'Cà phê Mây' });
  expect(card).toHaveTextContent('Quận 3');
  expect(card).toHaveTextContent('200k-300k/người');
  expect(card).toHaveTextContent('4,3 ★');
  expect(card.querySelector('img')).toHaveAttribute(
    'src',
    '/media/places/a.jpg',
  );
  expect(card).not.toHaveTextContent(/km|\d+\.\d{3,}/);
});

test('a place without a photo shows an icon for its category', () => {
  render(
    <PlaceCard place={placeCard({ category: 'food', photo_url: null })} />,
  );
  const card = screen.getByRole('article');
  expect(card.querySelector('img')).toBeNull();
  expect(screen.getByRole('img', { name: 'Quán ăn' })).toBeInTheDocument();
});

test('an action is rendered when given', () => {
  render(
    <PlaceCard
      place={placeCard()}
      action={<button type="button">Làm</button>}
    />,
  );
  expect(screen.getByRole('button', { name: 'Làm' })).toBeInTheDocument();
});

test('a hidden place is dimmed and says it is paused', () => {
  render(<PlaceCard place={chatPlace({ available: false })} />);
  const card = screen.getByRole('article');
  expect(card).toHaveAttribute('data-unavailable', 'true');
  expect(card).toHaveTextContent('Chỗ này tạm ngưng');
});

test('a custom place shows its name, address and label', () => {
  render(
    <PlaceCard custom={{ name: 'Nhà bạn Lan', address: '5 Hai Bà Trưng' }} />,
  );
  const card = screen.getByRole('article', { name: 'Nhà bạn Lan' });
  expect(card).toHaveTextContent('5 Hai Bà Trưng');
  expect(card).toHaveTextContent('Tự nhập');
});

test('a confirmed card is labelled', () => {
  render(<PlaceCard place={placeCard()} confirmed />);
  expect(screen.getByRole('article')).toHaveTextContent('Đã chốt');
});
