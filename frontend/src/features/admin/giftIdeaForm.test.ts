import type { AdminGiftIdeaDto } from '../../shared/api/types';
import {
  draftFromGiftIdea,
  emptyGiftIdeaDraft,
  giftIdeaFieldErrors,
  isStaleGiftType,
  toGiftIdeaInput,
} from './giftIdeaForm';

const IDEA: AdminGiftIdeaDto = {
  id: 'g1',
  name: 'Hộp nến thơm handmade',
  gift_type: 'Nến thơm',
  price_min_vnd: 200000,
  price_max_vnd: 400000,
  tags: ['thư giãn', 'handmade'],
  occasions: ['valentine', 'birthday'],
  hidden: false,
};

test('a gift idea fills the draft and converts back to the same input', () => {
  const draft = draftFromGiftIdea(IDEA);
  expect(draft).toEqual({
    name: 'Hộp nến thơm handmade',
    giftType: 'Nến thơm',
    priceMin: '200000',
    priceMax: '400000',
    tags: 'thư giãn, handmade',
    occasions: ['valentine', 'birthday'],
  });
  expect(toGiftIdeaInput(draft)).toEqual({
    input: {
      name: 'Hộp nến thơm handmade',
      gift_type: 'Nến thơm',
      price_min_vnd: 200000,
      price_max_vnd: 400000,
      tags: ['thư giãn', 'handmade'],
      occasions: ['valentine', 'birthday'],
    },
  });
  expect(draftFromGiftIdea({ ...IDEA, gift_type: null }).giftType).toBe('');
});

test('an empty draft sends null for no type and no prices', () => {
  expect(toGiftIdeaInput(emptyGiftIdeaDraft())).toEqual({
    input: {
      name: '',
      gift_type: null,
      price_min_vnd: null,
      price_max_vnd: null,
      tags: [],
      occasions: [],
    },
  });
});

test('occasions are sent in the canonical order, whatever was ticked first', () => {
  const result = toGiftIdeaInput({
    ...emptyGiftIdeaDraft(),
    occasions: ['anniversary', 'qixi', 'valentine'],
  });
  expect(result).toMatchObject({
    input: { occasions: ['valentine', 'qixi', 'anniversary'] },
  });
});

test('client errors stop garbage from being sent, all at once', () => {
  expect(
    toGiftIdeaInput({
      ...emptyGiftIdeaDraft(),
      priceMin: '200k',
      priceMax: '1.5',
      tags: 'a, b, c, d, e, f, g, h, i, j, k',
    }),
  ).toEqual({
    errors: {
      price_min_vnd: 'Giá là số nguyên, ví dụ 150000.',
      price_max_vnd: 'Giá là số nguyên, ví dụ 150000.',
      tags: 'Tối đa 10 thẻ.',
    },
  });
});

test.each([
  ['name', 'required', 'Bạn nhập tên nhé.'],
  ['name', 'too_long', 'Tên dài tối đa 60 ký tự.'],
  ['name', 'invalid', 'Tên có ký tự không hợp lệ.'],
  ['gift_type', 'invalid', 'Loại quà có ký tự không hợp lệ.'],
  ['gift_type', 'too_long', 'Loại quà dài tối đa 60 ký tự.'],
  ['price_min_vnd', 'required', 'Bạn nhập giá thấp nhất nhé.'],
  ['price_min_vnd', 'out_of_range', 'Giá từ 0 đến 100 000 000 đ.'],
  ['price_max_vnd', 'required', 'Bạn nhập giá cao nhất nhé.'],
  ['price_max_vnd', 'out_of_range', 'Giá từ 0 đến 100 000 000 đ.'],
  [
    'price_max_vnd',
    'min_above_max',
    'Giá cao nhất không được nhỏ hơn giá thấp nhất.',
  ],
  ['tags', 'too_many_tags', 'Tối đa 10 thẻ.'],
  ['tags', 'invalid_tag', 'Mỗi thẻ tối đa 4 từ và 60 ký tự, không có chữ số.'],
  ['occasions', 'invalid_occasion', 'Có dịp không hợp lệ.'],
  ['occasions', 'something_new', 'Giá trị chưa hợp lệ.'],
])('server code %s: %s has its message', (field, code, message) => {
  expect(giftIdeaFieldErrors({ [field]: [code] })).toEqual({
    [field]: message,
  });
});

test('server fields the form does not have are dropped', () => {
  expect(giftIdeaFieldErrors({ unknown_field: ['whatever'] })).toEqual({});
});

test('a gift type is stale only when no dictionary type matches it', () => {
  const types = ['Nến thơm', 'Son'];
  expect(isStaleGiftType('Gấu bông', types)).toBe(true);
  expect(isStaleGiftType('Nến thơm', types)).toBe(false);
  // Matched like the backend: case, outer spaces and NFC do not matter.
  expect(isStaleGiftType('son', types)).toBe(false);
  expect(isStaleGiftType(' SON ', types)).toBe(false);
  expect(isStaleGiftType('NẾN THƠM'.normalize('NFD'), types)).toBe(false);
  // No type is never stale.
  expect(isStaleGiftType('', types)).toBe(false);
  expect(isStaleGiftType('Son', [])).toBe(true);
});
