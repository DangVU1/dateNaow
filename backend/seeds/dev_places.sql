-- Sample place catalogue for local development and manual testing (plan 3,
-- P47). DEV ONLY: never load it into a production database. The 12 places
-- are made up (the "(mẫu)" suffix marks them); their coordinates are real
-- spots in Quận 1, Quận 3, Bình Thạnh and Phú Nhuận. The real catalogue is
-- entered by an admin at /admin/places.
--
-- Nothing loads this file automatically. With the Docker stack running
-- (`docker compose up -d`), from the repository root:
--
--   bash, zsh, cmd:
--     docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 < backend/seeds/dev_places.sql
--
--   PowerShell or cmd (in Git Bash, prefix both with MSYS_NO_PATHCONV=1,
--   or Git Bash rewrites /tmp/... into a Windows path):
--     docker compose cp backend/seeds/dev_places.sql postgres:/tmp/dev_places.sql
--     docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 -f /tmp/dev_places.sql
--
-- (Windows PowerShell 5.1 re-encodes text piped into a program, so
-- `Get-Content ... | docker compose exec ...` would garble the Vietnamese.)
--
-- Safe to load twice: the ids are fixed, existing places are left as they
-- are (an admin's edits are kept), and opening hours are only added to the
-- places this run inserts.
--
-- Every row must pass the place rules of `places::domain` (PlaceFields::
-- validate): the repository re-checks each row it reads and answers 500 for
-- a row that breaks them. Text is stored in the form the API writes: names,
-- addresses and districts as typed (NFC, single spaces), tags normalised
-- (lower case, no punctuation, at most 4 syllables, no digits, at most 10
-- per place), and `search_text` = `search_key(name + ' ' + address + ' ' +
-- district)` (no accents, `đ` -> `d`, punctuation -> space). Opening hours:
-- weekday 0 = Monday ... 6 = Sunday, at most 2 ranges per day, no overlaps;
-- `closes_at <= opens_at` runs past midnight; no rows = hours unknown.
-- `backend/tests/integration/dev_places_seed.rs` loads this file and checks
-- all of it.

SET client_encoding = 'UTF8';

BEGIN;

WITH seeded AS (
  INSERT INTO places
    (id, name, address, district, lat, lng, price_min_vnd, price_max_vnd,
     rating_x10, category, tags, search_text)
  VALUES
    ('de5eed00-0000-4000-8000-000000000001', 'Cà phê Gác Mây (mẫu)',
     '42 Nguyễn Huệ, Phường Bến Nghé', 'Quận 1', 10.7743, 106.7038,
     45000, 120000, 44, 'cafe', ARRAY['yên tĩnh', 'view đẹp', 'lãng mạn'],
     'ca phe gac may mau 42 nguyen hue phuong ben nghe quan 1'),
    ('de5eed00-0000-4000-8000-000000000002', 'Bún Chả Phố Cũ (mẫu)',
     '15 Lê Thánh Tôn, Phường Bến Nghé', 'Quận 1', 10.7772, 106.7018,
     40000, 90000, 41, 'food', ARRAY['ấm cúng', 'bình dân'],
     'bun cha pho cu mau 15 le thanh ton phuong ben nghe quan 1'),
    ('de5eed00-0000-4000-8000-000000000003', 'Sân Thượng Sao Đêm (mẫu)',
     '60 Đồng Khởi, Phường Bến Nghé', 'Quận 1', 10.7760, 106.7040,
     150000, 600000, 46, 'bar', ARRAY['lãng mạn', 'view đẹp', 'nhạc sống'],
     'san thuong sao dem mau 60 dong khoi phuong ben nghe quan 1'),
    ('de5eed00-0000-4000-8000-000000000004', 'Xưởng Gốm Nhỏ (mẫu)',
     '27 Đinh Tiên Hoàng, Phường Đa Kao', 'Quận 1', 10.7885, 106.6990,
     200000, 450000, 47, 'activity', ARRAY['tự làm', 'sáng tạo', 'yên tĩnh'],
     'xuong gom nho mau 27 dinh tien hoang phuong da kao quan 1'),
    ('de5eed00-0000-4000-8000-000000000005', 'Cà phê Sân Vườn Lá (mẫu)',
     '88 Võ Văn Tần, Phường Võ Thị Sáu', 'Quận 3', 10.7770, 106.6905,
     40000, 90000, 43, 'cafe', ARRAY['sân vườn', 'yên tĩnh', 'chụp ảnh'],
     'ca phe san vuon la mau 88 vo van tan phuong vo thi sau quan 3'),
    ('de5eed00-0000-4000-8000-000000000006', 'Lẩu Nấm Bếp Nhà (mẫu)',
     '120 Kỳ Đồng, Phường 9', 'Quận 3', 10.7840, 106.6810,
     120000, 300000, 42, 'food', ARRAY['ấm cúng', 'lẩu'],
     'lau nam bep nha mau 120 ky dong phuong 9 quan 3'),
    ('de5eed00-0000-4000-8000-000000000007', 'Rạp Phim Góc Phố (mẫu)',
     '210 Hai Bà Trưng, Phường 6', 'Quận 3', 10.7880, 106.6900,
     90000, 180000, 40, 'activity', ARRAY['xem phim', 'phòng riêng'],
     'rap phim goc pho mau 210 hai ba trung phuong 6 quan 3'),
    ('de5eed00-0000-4000-8000-000000000008', 'Nướng Sân Gạch (mẫu)',
     '35 Nguyễn Gia Trí, Phường 25', 'Bình Thạnh', 10.8040, 106.7155,
     100000, 250000, 39, 'food', ARRAY['nướng', 'đông vui', 'ngoài trời'],
     'nuong san gach mau 35 nguyen gia tri phuong 25 binh thanh'),
    ('de5eed00-0000-4000-8000-000000000009', 'Cà phê Ven Sông Chiều (mẫu)',
     '15 Bình Quới, Phường 27', 'Bình Thạnh', 10.8180, 106.7260,
     35000, 80000, 45, 'cafe', ARRAY['ven sông', 'lãng mạn', 'ngoài trời'],
     'ca phe ven song chieu mau 15 binh quoi phuong 27 binh thanh'),
    ('de5eed00-0000-4000-8000-000000000010', 'Bowling Vòng Xoay (mẫu)',
     '180 Điện Biên Phủ, Phường 17', 'Bình Thạnh', 10.8005, 106.7105,
     120000, 300000, 40, 'activity', ARRAY['vận động', 'đông vui'],
     'bowling vong xoay mau 180 dien bien phu phuong 17 binh thanh'),
    ('de5eed00-0000-4000-8000-000000000011', 'Tiệm Nến Thơm Hoa Khô (mẫu)',
     '52 Phan Xích Long, Phường 2', 'Phú Nhuận', 10.7990, 106.6885,
     60000, 250000, 38, 'other', ARRAY['nến thơm', 'quà tặng', 'tự làm'],
     'tiem nen thom hoa kho mau 52 phan xich long phuong 2 phu nhuan'),
    ('de5eed00-0000-4000-8000-000000000012', 'Quán Vang Hiên Nhỏ (mẫu)',
     '75 Huỳnh Văn Bánh, Phường 12', 'Phú Nhuận', 10.7930, 106.6765,
     120000, 400000, 44, 'bar', ARRAY['nhạc sống', 'ấm cúng'],
     'quan vang hien nho mau 75 huynh van banh phuong 12 phu nhuan')
  ON CONFLICT (id) DO NOTHING
  RETURNING id
)
-- One line per run of weekdays: (place, first_day, last_day, opens, closes).
INSERT INTO place_opening_hours (place_id, weekday, opens_at, closes_at)
SELECT seeded.id, day.weekday::smallint, h.opens_at::time, h.closes_at::time
FROM (VALUES
    -- Cà phê Gác Mây: every day 07:00-22:30.
    ('de5eed00-0000-4000-8000-000000000001', 0, 6, '07:00', '22:30'),
    -- Bún Chả Phố Cũ: Monday-Saturday, two ranges a day (lunch break);
    -- closed on Sunday.
    ('de5eed00-0000-4000-8000-000000000002', 0, 5, '10:00', '14:00'),
    ('de5eed00-0000-4000-8000-000000000002', 0, 5, '17:00', '21:00'),
    -- Sân Thượng Sao Đêm: every day 18:00 until 02:00 the next morning.
    ('de5eed00-0000-4000-8000-000000000003', 0, 6, '18:00', '02:00'),
    -- Xưởng Gốm Nhỏ: Tuesday-Sunday 09:00-18:00, closed on Monday.
    ('de5eed00-0000-4000-8000-000000000004', 1, 6, '09:00', '18:00'),
    -- Cà phê Sân Vườn Lá: every day 06:30-22:00.
    ('de5eed00-0000-4000-8000-000000000005', 0, 6, '06:30', '22:00'),
    -- Lẩu Nấm Bếp Nhà: every day 10:00-22:00.
    ('de5eed00-0000-4000-8000-000000000006', 0, 6, '10:00', '22:00'),
    -- Rạp Phim Góc Phố: no rows, hours unknown.
    -- Nướng Sân Gạch: every day 16:00-23:30.
    ('de5eed00-0000-4000-8000-000000000008', 0, 6, '16:00', '23:30'),
    -- Cà phê Ven Sông Chiều: every day 07:00-23:00.
    ('de5eed00-0000-4000-8000-000000000009', 0, 6, '07:00', '23:00'),
    -- Bowling Vòng Xoay: Monday-Friday 14:00-23:00, weekend 09:00-midnight.
    ('de5eed00-0000-4000-8000-000000000010', 0, 4, '14:00', '23:00'),
    ('de5eed00-0000-4000-8000-000000000010', 5, 6, '09:00', '00:00'),
    -- Tiệm Nến Thơm Hoa Khô: every day 08:00-21:00.
    ('de5eed00-0000-4000-8000-000000000011', 0, 6, '08:00', '21:00'),
    -- Quán Vang Hiên Nhỏ: Monday-Thursday 17:00-midnight, Friday and
    -- Saturday 17:00-01:30, Sunday 17:00-23:00.
    ('de5eed00-0000-4000-8000-000000000012', 0, 3, '17:00', '00:00'),
    ('de5eed00-0000-4000-8000-000000000012', 4, 5, '17:00', '01:30'),
    ('de5eed00-0000-4000-8000-000000000012', 6, 6, '17:00', '23:00')
  ) AS h(place_id, first_day, last_day, opens_at, closes_at)
CROSS JOIN LATERAL generate_series(h.first_day, h.last_day) AS day(weekday)
JOIN seeded ON seeded.id = h.place_id::uuid
ON CONFLICT DO NOTHING;

COMMIT;
