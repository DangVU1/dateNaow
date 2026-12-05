import { useParams } from 'react-router';

// Placeholder for `/admin/places/new` and `/admin/places/:id`; plan 3
// Task 13 builds the form.
export function PlaceFormPage() {
  const { id } = useParams();
  return (
    <section>
      <h1>{id === undefined ? 'Thêm địa điểm' : 'Sửa địa điểm'}</h1>
    </section>
  );
}
