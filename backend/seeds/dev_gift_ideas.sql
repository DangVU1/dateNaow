-- Sample gift idea catalogue for local development and manual testing (plan
-- 4, P56). DEV ONLY: never load it into a production database. The 15 ideas
-- are made up (the "(mẫu)" suffix marks them), with prices that are usual in
-- Saigon. The real catalogue is entered by an admin at /admin/gift-ideas.
--
-- Nothing loads this file automatically. With the Docker stack running
-- (`docker compose up -d`), from the repository root:
--
--   bash, zsh, cmd:
--     docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 < backend/seeds/dev_gift_ideas.sql
--
--   PowerShell or cmd (in Git Bash, prefix both with MSYS_NO_PATHCONV=1,
--   or Git Bash rewrites /tmp/... into a Windows path):
--     docker compose cp backend/seeds/dev_gift_ideas.sql postgres:/tmp/dev_gift_ideas.sql
--     docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 -f /tmp/dev_gift_ideas.sql
--
-- (Windows PowerShell 5.1 re-encodes text piped into a program, so
-- `Get-Content ... | docker compose exec ...` would garble the Vietnamese.)
--
-- Safe to load twice: the ids are fixed and existing ideas are left as they
-- are, so an admin's edits and hidden ideas are kept.
--
-- Every row must pass the gift idea rules of `gifts::domain`
-- (GiftIdeaFields::validate): the repository re-checks each row it reads.
-- The admin list answers 500 for a row that breaks them, and gift selection
-- skips it. Text is stored in the form the API writes: names at most 60
-- characters (NFC, single spaces); `gift_type` NULL or exactly a gift name
-- of the seeded keyword dictionary; prices in VND, min <= max; tags
-- normalised (lower case, no punctuation, at most 4 syllables, no digits, at
-- most 10 per idea), mostly dictionary tags so that they match notes and
-- wishes; `occasions` from the nine occasion codes, empty = no particular
-- occasion; `search_text` = `search_key(name)` (no accents, `đ` -> `d`,
-- punctuation -> space).
-- `backend/tests/integration/dev_gift_ideas_seed.rs` loads this file and
-- checks all of it, except that tags are dictionary tags.

SET client_encoding = 'UTF8';

BEGIN;

INSERT INTO gift_ideas
  (id, name, gift_type, price_min_vnd, price_max_vnd, tags, occasions,
   search_text)
VALUES
  ('de5eed01-0000-4000-8000-000000000001', 'Hộp nến thơm handmade (mẫu)',
   'Nến thơm', 200000, 400000, ARRAY['thư giãn', 'mùi hương', 'handmade'],
   ARRAY['birthday', 'valentine'],
   'hop nen thom handmade mau'),
  ('de5eed01-0000-4000-8000-000000000002', 'Bó hoa hồng đỏ (mẫu)',
   'Hoa', 250000, 450000, ARRAY['lãng mạn'],
   ARRAY['valentine', 'womens_day', 'vn_womens_day', 'anniversary'],
   'bo hoa hong do mau'),
  ('de5eed01-0000-4000-8000-000000000003', 'Hộp socola trái tim (mẫu)',
   'Socola', 150000, 350000, ARRAY['đồ ngọt', 'lãng mạn'],
   ARRAY['valentine', 'white_valentine'],
   'hop socola trai tim mau'),
  ('de5eed01-0000-4000-8000-000000000004', 'Son lì màu đất (mẫu)',
   'Son', 180000, 350000, ARRAY['làm đẹp'],
   ARRAY['womens_day', 'vn_womens_day', 'birthday'],
   'son li mau dat mau'),
  ('de5eed01-0000-4000-8000-000000000005', 'Nước hoa chai nhỏ (mẫu)',
   'Nước hoa', 450000, 1200000, ARRAY['làm đẹp', 'mùi hương'],
   ARRAY['birthday', 'anniversary', 'christmas'],
   'nuoc hoa chai nho mau'),
  ('de5eed01-0000-4000-8000-000000000006', 'Gấu bông ôm ngủ (mẫu)',
   'Gấu bông', 120000, 300000, ARRAY['dễ thương'],
   ARRAY['white_valentine', 'qixi'],
   'gau bong om ngu mau'),
  ('de5eed01-0000-4000-8000-000000000007', 'Khăn len đan tay (mẫu)',
   'Khăn len', 150000, 350000, ARRAY['handmade'],
   ARRAY['christmas', 'mens_day'],
   'khan len dan tay mau'),
  ('de5eed01-0000-4000-8000-000000000008', 'Tai nghe không dây (mẫu)',
   'Tai nghe', 500000, 1500000, ARRAY['công nghệ', 'âm nhạc'],
   ARRAY['mens_day', 'birthday', 'christmas'],
   'tai nghe khong day mau'),
  ('de5eed01-0000-4000-8000-000000000009', 'Album ảnh tự dán (mẫu)',
   'Album ảnh', 120000, 280000, ARRAY['kỷ niệm', 'handmade'],
   ARRAY['anniversary', 'qixi'],
   'album anh tu dan mau'),
  ('de5eed01-0000-4000-8000-000000000010', 'Vòng tay đôi khắc tên (mẫu)',
   'Vòng tay', 200000, 600000, ARRAY['phụ kiện', 'lãng mạn'],
   ARRAY['qixi', 'valentine', 'anniversary'],
   'vong tay doi khac ten mau'),
  ('de5eed01-0000-4000-8000-000000000011', 'Hộp trà hoa cúc (mẫu)',
   'Trà', 90000, 250000, ARRAY['thư giãn'],
   ARRAY[]::text[],
   'hop tra hoa cuc mau'),
  ('de5eed01-0000-4000-8000-000000000012', 'Máy ảnh lấy liền (mẫu)',
   'Máy ảnh', 1500000, 2600000, ARRAY['chụp ảnh', 'công nghệ'],
   ARRAY['birthday', 'christmas'],
   'may anh lay lien mau'),
  -- No gift type: matched by tags, price and occasion only.
  ('de5eed01-0000-4000-8000-000000000013', 'Buổi làm gốm cho hai người (mẫu)',
   NULL, 400000, 800000, ARRAY['handmade', 'lãng mạn'],
   ARRAY['anniversary', 'valentine'],
   'buoi lam gom cho hai nguoi mau'),
  ('de5eed01-0000-4000-8000-000000000014', 'Bộ pha cà phê thủ công (mẫu)',
   NULL, 350000, 750000, ARRAY['cà phê'],
   ARRAY['mens_day', 'christmas', 'birthday'],
   'bo pha ca phe thu cong mau'),
  ('de5eed01-0000-4000-8000-000000000015', 'Đèn cắm trại mini (mẫu)',
   NULL, 150000, 400000, ARRAY['ngoài trời', 'du lịch'],
   ARRAY[]::text[],
   'den cam trai mini mau')
ON CONFLICT (id) DO NOTHING;

COMMIT;
