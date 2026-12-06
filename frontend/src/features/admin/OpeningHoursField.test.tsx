import { fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { OpeningHoursField } from './OpeningHoursField';
import {
  blankHours,
  hoursFromEntries,
  hoursToEntries,
  WEEKDAY_LABELS,
  type HoursDraft,
} from './placeForm';

/** The last value passed to `onChange`; `null` until a change. */
let latest: HoursDraft | null = null;

function Harness({
  initial,
  readOnly = false,
  error,
}: {
  initial: HoursDraft;
  readOnly?: boolean;
  error?: string;
}) {
  const [value, setValue] = useState(initial);
  return (
    <OpeningHoursField
      value={value}
      onChange={(next) => {
        latest = next;
        setValue(next);
      }}
      readOnly={readOnly}
      error={error}
    />
  );
}

function day(label: string) {
  return screen.getByRole('group', { name: label });
}

function setTime(input: HTMLElement, value: string) {
  fireEvent.change(input, { target: { value } });
}

afterEach(() => {
  latest = null;
});

test('opening hours apply-to-all copies the range to every day', async () => {
  render(<Harness initial={blankHours()} />);
  const user = userEvent.setup();
  const monday = day('Thứ 2');
  setTime(within(monday).getByLabelText('Giờ mở'), '18:00');
  setTime(within(monday).getByLabelText('Giờ đóng'), '02:00');

  const apply = within(monday).getByRole('button', {
    name: 'Áp dụng cho mọi ngày',
  });
  expect(apply).toHaveAccessibleDescription(
    'Chép giờ của Thứ 2 sang mọi ngày.',
  );
  await user.click(apply);

  for (const label of WEEKDAY_LABELS) {
    const group = day(label);
    expect(within(group).getByLabelText('Giờ mở')).toHaveValue('18:00');
    expect(within(group).getByLabelText('Giờ đóng')).toHaveValue('02:00');
  }
  expect(screen.getByRole('status')).toHaveTextContent(
    'Đã áp dụng giờ Thứ 2 cho mọi ngày.',
  );
  expect(latest && hoursToEntries(latest)).toEqual({
    entries: WEEKDAY_LABELS.map((_, weekday) => ({
      weekday,
      opens_at: '18:00',
      closes_at: '02:00',
    })),
  });
  // Only Monday has the button.
  expect(
    screen.getAllByRole('button', { name: 'Áp dụng cho mọi ngày' }),
  ).toHaveLength(1);
});

test('shows the overnight note and one row per weekday', () => {
  render(<Harness initial={blankHours()} />);
  expect(
    screen.getByText('Giờ đóng nhỏ hơn giờ mở nghĩa là đóng sau nửa đêm.'),
  ).toBeInTheDocument();
  expect(
    WEEKDAY_LABELS.map(
      (label) => day(label).querySelector('legend')?.textContent,
    ),
  ).toEqual([...WEEKDAY_LABELS]);
});

test('"Chưa rõ giờ mở cửa" hides the days and keeps them for later', async () => {
  render(<Harness initial={blankHours()} />);
  const user = userEvent.setup();
  setTime(within(day('Thứ 3')).getByLabelText('Giờ mở'), '09:00');

  const unknown = screen.getByRole('checkbox', { name: 'Chưa rõ giờ mở cửa' });
  expect(unknown).not.toBeChecked();
  await user.click(unknown);
  expect(
    screen.queryByRole('group', { name: 'Thứ 3' }),
  ).not.toBeInTheDocument();
  expect(latest && hoursToEntries(latest)).toEqual({ entries: [] });

  await user.click(unknown);
  expect(within(day('Thứ 3')).getByLabelText('Giờ mở')).toHaveValue('09:00');
});

test('loaded unknown hours start with the box ticked', () => {
  render(<Harness initial={hoursFromEntries([])} />);
  expect(
    screen.getByRole('checkbox', { name: 'Chưa rõ giờ mở cửa' }),
  ).toBeChecked();
  expect(
    screen.queryByRole('group', { name: 'Thứ 2' }),
  ).not.toBeInTheDocument();
});

test('a closed day has no times and sends no entry', async () => {
  render(
    <Harness
      initial={hoursFromEntries([
        { weekday: 0, opens_at: '08:00', closes_at: '22:00' },
      ])}
    />,
  );
  const user = userEvent.setup();
  const sunday = day('Chủ nhật');
  expect(
    within(sunday).getByRole('checkbox', { name: 'Đóng cửa' }),
  ).toBeChecked();
  expect(within(sunday).queryByLabelText('Giờ mở')).not.toBeInTheDocument();

  const monday = day('Thứ 2');
  await user.click(within(monday).getByRole('checkbox', { name: 'Đóng cửa' }));
  expect(within(monday).queryByLabelText('Giờ mở')).not.toBeInTheDocument();
  // Every day closed: known hours but nothing open.
  expect(latest && hoursToEntries(latest)).toEqual({ problem: 'all_closed' });
  await user.click(within(monday).getByRole('checkbox', { name: 'Đóng cửa' }));
  expect(within(monday).getByLabelText('Giờ mở')).toHaveValue('08:00');
});

test('a day takes a second range and can drop it again', async () => {
  render(<Harness initial={blankHours()} />);
  const user = userEvent.setup();
  const friday = day('Thứ 6');
  await user.click(within(friday).getByRole('button', { name: 'Thêm ca' }));
  expect(within(friday).getByLabelText('Giờ mở ca 2')).toBeInTheDocument();
  expect(within(friday).getByLabelText('Giờ mở ca 2')).toHaveFocus();
  // Two is the most a day takes.
  expect(
    within(friday).queryByRole('button', { name: 'Thêm ca' }),
  ).not.toBeInTheDocument();
  setTime(within(friday).getByLabelText('Giờ mở ca 2'), '17:00');

  await user.click(within(friday).getByRole('button', { name: 'Bỏ ca 2' }));
  expect(
    within(friday).queryByLabelText('Giờ mở ca 2'),
  ).not.toBeInTheDocument();
  expect(latest?.days[4]?.ranges).toHaveLength(1);
});

test('read-only while saving: nothing changes', async () => {
  render(<Harness initial={blankHours()} readOnly />);
  const user = userEvent.setup();
  const monday = day('Thứ 2');
  const opens = within(monday).getByLabelText('Giờ mở');
  expect(opens).toHaveAttribute('readonly');
  const unknown = screen.getByRole('checkbox', { name: 'Chưa rõ giờ mở cửa' });
  expect(unknown).toHaveAttribute('aria-disabled', 'true');
  await user.click(unknown);
  await user.click(within(monday).getByRole('checkbox', { name: 'Đóng cửa' }));
  await user.click(within(monday).getByRole('button', { name: 'Thêm ca' }));
  await user.click(
    within(monday).getByRole('button', { name: 'Áp dụng cho mọi ngày' }),
  );
  expect(latest).toBeNull();
  expect(within(monday).getByLabelText('Giờ mở')).toBeInTheDocument();
  expect(unknown).not.toBeChecked();
});

test('an error describes the whole field, not the unknown box', () => {
  render(
    <Harness
      initial={blankHours()}
      error="Bạn nhập đủ giờ mở và giờ đóng nhé."
    />,
  );
  const field = screen.getByRole('group', { name: 'Giờ mở cửa' });
  expect(field).toHaveAccessibleDescription(
    'Bạn nhập đủ giờ mở và giờ đóng nhé.',
  );
  // Focusable for the form's "first field with a message" step.
  expect(field).toHaveAttribute('tabindex', '-1');
  expect(field).toHaveAttribute('data-invalid', 'true');
  // A Space on a focused, invalid "unknown" box would throw the hours away.
  const unknown = screen.getByRole('checkbox', { name: 'Chưa rõ giờ mở cửa' });
  expect(unknown).not.toHaveAttribute('aria-invalid', 'true');
  expect(unknown).not.toHaveAccessibleDescription();
});

test('without an error the field is not focusable', () => {
  render(<Harness initial={blankHours()} />);
  const field = screen.getByRole('group', { name: 'Giờ mở cửa' });
  expect(field).not.toHaveAttribute('tabindex');
  expect(field).not.toHaveAttribute('data-invalid');
});
