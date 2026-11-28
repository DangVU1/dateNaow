# Kế hoạch 2: Cặp đôi, "Về người ấy", mong muốn, bộ phân tích câu — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Nếu plugin Superpowers không có, chạy cùng mô hình bằng tay như `docs/DECISIONS.md` #10 (addendum).

**Goal:** Hai tài khoản liên kết thành một cặp bằng mã mời hoặc link mời, và hủy liên kết được. Khi hủy hoặc tạo liên kết, mèo (bản tạm) hỏi có làm mới hoặc cập nhật ghi chú không. Mỗi người có kho "Về người ấy" (kèm ngày sinh của người ấy) và kho mong muốn một dòng. Câu tự do được phân tích bằng từ điển từ khóa ra loại quà, thẻ, giá và mức "rất muốn". Quản trị viên sửa được từ điển và xem danh sách từ khóa chưa nhận ra, mà không bao giờ thấy câu gốc của người dùng.

**Architecture:**
- Thêm bốn module vào modular monolith của kế hoạch 1: `text_analysis`, `partner_notes`, `wishes`, `couples`, cùng route quản trị trong `admin` (`.claude/CLAUDE.md` §3.1).
- Bộ phân tích câu là domain service thuần (không phụ thuộc DB hay HTTP), dùng một bản từ điển nằm trong bộ nhớ. Bản từ điển được nạp từ PostgreSQL ở lần dùng đầu và nạp lại khi quản trị viên sửa.
- Kết quả phân tích **không lưu** trong DB: chỉ lưu câu gốc, và phân tích lại mỗi khi cần (P17).
- Quyền riêng tư được kiểm tra ở tầng Application: mọi truy vấn ghi chú và mong muốn đều lọc theo người đang đăng nhập.

**Tech Stack:** giữ nguyên kế hoạch 1 (`.claude/CLAUDE.md` §2.4). Kế hoạch này **không thêm dependency nào** (P28).

**Spec:** `docs/superpowers/specs/2026-11-23-datenaow-design.md` §2, §6.2, §6.3, §6.4, §6.7 (phần hỏi ghi chú), §6.8 (phần từ điển), §7.2, §8. Lộ trình: `docs/superpowers/plans/2026-11-25-datenaow-roadmap.md`, mục "Kế hoạch 2".

**Review:** subagent `reviewer` đã review bản nháp ngày 2026-11-26 (2 lỗi chặn, 9 lỗi quan trọng, 11 lỗi nhỏ). Bản này đã sửa hết các lỗi đó: chế độ dấu theo từng cụm (P18), luật phủ định, token giá và alias, bộ đếm thế hệ của từ điển (P19), xóa cụm cũ dưới ngưỡng sau 90 ngày và ghi rõ rủi ro còn lại (P15), lỗi tạo mã đồng thời, test "người trong cặp" chuyển sang Task 7, câu "cập nhật" mở cả trang mong muốn (P25), cách đặt biến môi trường, và test quét quyền riêng tư. Riêng lỗi M8 (tên migration bắt đầu ở `…000002`) không cần sửa: `20261126000001` đã được dùng bởi migration của #17.

---

## Cách đọc kế hoạch này

- **Quyết định của chủ dự án**, không bàn lại: spec đã duyệt, `.claude/CLAUDE.md`, và `docs/DECISIONS.md` từ #1 đến #17. Ngoài ra có ba lựa chọn chủ dự án đã trả lời trong chat ngày 2026-11-26, trước khi kế hoạch được viết:
  - **O1 — nhánh:** tách nhánh `feat/plan-2-couples-notes-wishes` để làm kế hoạch 2. Lúc trả lời, chủ dự án chọn tách từ `feat/plan-1-foundation-accounts` mà không chờ PR #1. *Cập nhật sau review (2026-11-26):* kế hoạch 1 nay đã nằm trọn trên `main` (PR #1 `19a5831` và PR #2 `44d3508`, gồm cả #17), nên nhánh 2 tách thẳng từ `main` và không cần rebase.
  - **O2 — mã mời:** `MEO-` + 6 ký tự chữ/số, bỏ ký tự dễ nhầm, kèm giới hạn số lần nhập mã (chi tiết ở P14). Thay cho ví dụ `MEO-4827` của spec §6.2.
  - **O3 — từ khóa chưa nhận ra:** quản trị viên chỉ thấy một cụm từ khi có **ít nhất 3 người dùng khác nhau** đã viết cụm đó (chi tiết ở P15). Bổ sung cho spec §7.2 bước 6, và đổi "số lần xuất hiện" của spec thành "số người khác nhau".
- **Đề xuất của Claude:** những gì spec để ngỏ (spec §9) hoặc không nói tới. Mã tiếp nối kế hoạch 1: **P14, P15…** Duyệt kế hoạch tức là duyệt các đề xuất này. Chúng được ghi vào `docs/DECISIONS.md` ngay khi được duyệt (Task 0).
- Mã code viết bằng tiếng Anh. Chữ trên giao diện viết bằng tiếng Việt, ghi sẵn trong từng task.

## Đề xuất cần duyệt cùng kế hoạch

Bạn có thể đồng ý cả bảng hoặc phản đối từng mục. Mục nào bị từ chối thì mình sửa kế hoạch rồi trình lại phần đó.

### Nhóm A: ảnh hưởng tới người dùng

| Mã | Đề xuất | Lý do / ví dụ | Nếu bạn không đồng ý |
|---|---|---|---|
| **P14** | **Mã mời (theo O2).** Dạng `MEO-` + 6 ký tự lấy từ 31 ký tự `23456789ABCDEFGHJKMNPQRSTUVWXYZ` (bỏ 0, 1, I, L, O), khoảng 887 triệu mã. Khi nhập, không phân biệt hoa thường, bỏ qua khoảng trắng và gạch nối, có hay không có `MEO-` đều được: `meo 7k3qxd` = `MEO-7K3QXD`. Mã sống 24 giờ, dùng một lần. Mỗi người chỉ có **một** mã đang chờ: tạo mã mới thì mã cũ hết hiệu lực. Link mời: `{APP_BASE_URL}/link?code=MEO-7K3QXD`. Mở link **không tự liên kết**: trang hiện mã và nút "Liên kết", người dùng phải bấm. Giới hạn: mỗi tài khoản 10 lần nhập mã mỗi giờ, mỗi IP 30 lần mỗi giờ (dùng lại bộ đếm của kế hoạch 1), vượt thì 429. Mã lưu nguyên dạng, không băm, chữ in hoa `MEO-XXXXXX`. Việc mở link không tự liên kết cũng sửa câu "mở link là… thành một cặp" của spec §6.2 (ghi chú vào spec ở Task 0). | Với 887 triệu mã và 10 lần thử mỗi giờ, kẻ gian gần như không thể đoán trúng mã của ai. Băm mã không giúp gì: mã ngắn tới mức ai có DB cũng thử hết được trong vài giây, mà lưu chữ thường thì người tạo mã mở lại màn hình vẫn thấy mã. Link dùng `?code=` chứ không dùng `#` như link đặt lại mật khẩu, vì khi phải đăng nhập trước, app chỉ giữ lại đường dẫn và phần `?`. Đổi lại, mã có thể nằm trong log của reverse proxy; chấp nhận được vì mã dùng một lần và sống 24 giờ. Không tự liên kết khi mở link để người lạ không gửi link rồi "kéo" bạn vào cặp của họ. | Dùng `#code=` và giữ mã qua bước đăng nhập bằng `sessionStorage` (thêm code frontend). |
| **P15** | **Danh sách từ khóa chưa nhận ra (theo O3).** Chỉ ghi các cụm **1-3 âm tiết liền nhau** không khớp từ điển; cụm dài hơn 3 âm tiết thì bỏ, không cắt nhỏ. Bỏ qua: số, giá tiền, từ dừng (nhóm `stopword` của từ điển), âm tiết 1 ký tự. Mỗi cụm có một bảng "ai đã viết", nhưng mỗi người chỉ được lưu bằng **mã băm có khóa bí mật** của (cụm, id người dùng), nên không ai ghép được hai cụm của cùng một người. Quản trị viên chỉ thấy cụm có **≥ 3 người khác nhau**, kèm số người đó. Cụm dưới ngưỡng không có trên bất kỳ API nào. Khóa bí mật là biến môi trường mới `KEYWORD_USER_SECRET` (≥ 32 byte). Quản trị viên bấm "Bỏ qua" thì cụm bị xóa, nhưng cụm có thể hiện lại khi lại có 3 người viết; muốn bỏ hẳn thì thêm cụm vào nhóm "Từ bỏ qua" (`stopword`). Thêm cụm vào từ điển thì cụm cũng bị xóa khỏi danh sách. **Cụm chưa đủ 3 người sau 90 ngày thì bị xóa** (dọn lúc ghi, giống cách dọn bộ đếm đăng nhập của kế hoạch 1), để câu nhạy cảm của một người không nằm trong DB mãi. Xóa mong muốn hoặc làm mới ghi chú **không** xóa các dòng này, vì chúng không gắn với ai. `user_id` được băm dưới dạng 16 byte thô. Đổi `KEYWORD_USER_SECRET` thì số người của mọi cụm coi như đếm lại từ đầu. **Rủi ro còn lại (chấp nhận):** ai có cả DB lẫn khóa bí mật (tức người vận hành server) vẫn thử được câu hỏi "người X có từng viết cụm Y không". Khóa không nằm trong DB nên bản sao DB bị lộ một mình không làm được việc này. | Ví dụ: chỉ An viết "mình bị trầm cảm", nên "bị trầm cảm" có 1 người, admin không thấy, và sau 90 ngày cụm bị xóa. Khi 3 người khác nhau cùng viết "muốn nến sáp ong", cụm "nến sáp ong" hiện ra (từ điển chỉ có "nến thơm", không có "nến") để admin thêm vào từ điển. Băm có khóa theo từng cụm để không ghép được các cụm của cùng một người thành câu. Spec §7.2 nói "kèm số lần xuất hiện"; O3 đổi thành "số người khác nhau", nên phải lưu mã băm theo người để không đếm một người hai lần. | Đổi ngưỡng (2 hoặc 5 người) hoặc thời hạn 90 ngày. |
| **P21** | **Giới hạn kích thước.** Một mong muốn dài 1-200 ký tự, mỗi người tối đa 100 mong muốn. Một ghi chú "Về người ấy" dài 1-500 ký tự, tối đa 100 ghi chú. Khoảng trắng hai đầu bị cắt; xuống dòng và nhiều khoảng trắng liền nhau được gộp thành một dấu cách (mong muốn là "một dòng"). Vượt số lượng thì 409 `limit_reached`. Danh sách trả về đầy đủ, không phân trang, vì đã có trần 100. | Một dòng mong muốn như ví dụ của spec dài khoảng 60 ký tự. Trần 100 mục giữ phản hồi nhỏ mà không cần phân trang (ngoại lệ có lý do cho quy tắc phân trang ở CLAUDE.md §9). Hai yêu cầu tạo đồng thời lúc đang có 99 mục có thể vượt lên 101; chấp nhận vì đây là trần chống lạm dụng, không phải luật nghiệp vụ. | Đổi các con số. |
| **P22** | **Ngày sinh của người ấy.** Bắt buộc ngày và tháng, **năm không bắt buộc** (nhiều người biết sinh nhật mà không biết năm sinh). 29/2 hợp lệ khi không có năm hoặc năm nhuận; năm từ 1900 đến năm hiện tại, và khi có năm thì cả ngày sinh không được sau hôm nay (giờ Việt Nam). Mỗi người có tối đa một ngày sinh "của người ấy". | Kế hoạch 4 chỉ cần ngày và tháng để nhắc sinh nhật. | Bắt buộc cả năm. |
| **P24** | **Người trong cặp thấy gì về nhau.** Trang "Người ấy" hiện **email** của người kia, ngày liên kết và ngày bắt đầu yêu nhau. Không bao giờ có giới tính, ghi chú, mong muốn hay ngày sinh. Ngày bắt đầu yêu nhau là của chung: ai trong cặp cũng đặt, sửa hoặc xóa được; không được sau hôm nay (giờ Việt Nam) và không trước 1950. | Hiện email để bạn chắc mình đã liên kết đúng người. App chưa có "tên hiển thị"; tên người ấy trên thanh chat (spec §6.6) để kế hoạch 3 quyết định. | Thêm tên hiển thị vào hồ sơ người dùng (thay đổi spec). |
| **P25** | **Mèo hỏi về ghi chú.** Hủy liên kết thì **cả hai** người có câu hỏi "làm mới" chờ sẵn; người kia thấy khi mở app lần sau. Tạo liên kết thì câu hỏi "cập nhật" chỉ dành cho người **đã từng liên kết trước đó** (spec: "người chưa từng liên kết… hệ thống không hỏi gì"). Nếu đang có câu hỏi "làm mới" chưa trả lời mà lại liên kết với người mới, câu "làm mới" vẫn giữ và được hỏi trước. Hủy liên kết thì câu "cập nhật" đang chờ (nếu có) bị bỏ. Trả lời "Có" ở câu "làm mới" phải qua **bước xác nhận lần hai** trên giao diện; khi đó server xóa vĩnh viễn toàn bộ ghi chú "Về người ấy", ngày sinh của người ấy và toàn bộ mong muốn của người đó, trong một transaction. Kế hoạch 4 mở rộng bước này để xóa cả lịch sử "đã gợi ý" (lộ trình). Trả lời "Có" ở câu "cập nhật" mở trang "Về người ấy", đầu trang có dòng "Xem lại cả danh sách mong muốn của bạn nhé" kèm link tới `/wishes` (spec §6.2: mở cả hai kho). | Ví dụ: An và Bình hủy liên kết lúc Bình đang offline. An thấy mèo hỏi ngay; tối đó Bình mở app cũng thấy câu hỏi. Ghi chú của An không ảnh hưởng tới Bình. | Hỏi câu "cập nhật" cho mọi người khi liên kết, kể cả người lần đầu liên kết. |
| **P26** | **Mèo bản tạm và câu thoại.** Ảnh tạm là một SVG pixel đơn giản (khối màu kem, hai mắt), rộng 96px, ló ra ở nửa trên mép trái, chỉ hiện ở trang chủ khi có câu hỏi chờ. Câu thoại ở Task 15. Bấm vào khung nói thì khung thu gọn (spec §6.7). | Bản vẽ của họa sĩ thay vào ở kế hoạch 4. | Sửa câu thoại. |
| **P27** | **Trang và đường dẫn mới.** `/couple` (Người ấy: tạo mã, nhập mã, xem cặp, hủy liên kết), `/link?code=…`, `/partner-notes` (Về người ấy), `/wishes` (Mong muốn của mình), `/admin/keywords`, `/admin/unrecognized-keywords`. Trang chủ có link tới các trang này. Trang mong muốn có dòng nhắc "Người ấy không bao giờ thấy danh sách này. Mèo chỉ chọn sẵn một món hợp ngân sách cho người ấy." | | |

### Nhóm B: quy ước kỹ thuật (người dùng không thấy)

| Mã | Đề xuất | Lý do / ví dụ |
|---|---|---|
| **P16** | **Bảng và cột** (đầy đủ ở từng task): `keywords`, `unrecognized_keywords`, `unrecognized_keyword_users`, `partner_notes`, `partner_birthdays`, `wishes`, `couples`, `couple_members`, `couple_invites`, `note_prompts`. Giữ quy ước P1. "Mỗi người tối đa một cặp" do index unique một phần `uq_couple_members_active_user ON couple_members (user_id) WHERE left_at IS NULL` đảm bảo, nên hai yêu cầu liên kết đồng thời không thể tạo hai cặp cho cùng một người. Cặp đã hủy vẫn giữ lại (có `unlinked_at`), vì kế hoạch 3 giữ buổi hẹn đã diễn ra làm lịch sử. | Ràng buộc nằm trong DB nên đúng cả khi hai request chạy cùng lúc. |
| **P17** | **Không lưu kết quả phân tích.** DB chỉ giữ câu gốc. Khi kế hoạch 3 và 4 cần thẻ, giá hay "rất muốn", use case phân tích lại câu bằng từ điển hiện tại. Danh sách từ chưa nhận ra được ghi **lúc lưu** (tạo hoặc sửa), không ghi lúc đọc. | Mỗi người có tối đa 100 câu, phân tích trong bộ nhớ mất chưa tới một mili giây. Lợi ích: admin sửa từ điển là mọi câu cũ được hiểu theo từ điển mới ngay, không cần tác vụ phân tích lại. "Khi sửa, câu được phân tích lại" (spec §6.4) đúng một cách tự nhiên. |
| **P18** | **Luật của bộ phân tích** (chi tiết ở Task 1-2): chuẩn hóa NFC, chữ thường, đổi teencode; **chế độ dấu theo từng cụm**: cụm đang xét có chữ có dấu thì so với từ điển có dấu, cụm không có dấu nào thì so với bản không dấu của từ điển (nên câu gõ lẫn "mún nen thom" vẫn hiểu "nen thom"); dò cụm dài nhất trước, tối đa 4 âm tiết; phủ định là một mục `negation` (có thể nhiều âm tiết như "không thích") đứng **ngay trước** từ khóa, bỏ qua từ dừng và giá chen giữa ("không có son": "son" bị phủ định); một cụm trùng nhiều mục (cùng cụm ở hai nhóm, hoặc hai cụm có dấu thành cùng một cụm không dấu như `dc`/`đc`) thì áp dụng tất cả các mục đó; mỗi từ khóa món quà không bị phủ định tạo một mong muốn con; có từ "rất muốn" ở đâu trong câu thì mọi mong muốn con đều "rất muốn"; giá đọc theo bảng mẫu ở Task 1; câu không có giá thì giá là `None` (kế hoạch 4 lấy giá trung bình từ kho quà, spec §7.2 bước 5). | Chế độ dấu tránh nhầm "mê" (rất muốn) với "me" (quả me) khi người dùng gõ có dấu, mà vẫn hiểu "nen thom" khi người dùng gõ không dấu. Chọn theo từng cụm chứ không theo cả câu, vì người dùng hay gõ lẫn ("mún nen thom", "đc tặng nen thom"). |
| **P19** | **Từ điển.** Một bảng `keywords` với các nhóm (`kind`): `gift` (món quà, có `gift_name` là tên chuẩn và `tags`), `context` (thẻ ngữ cảnh/sở thích), `intensity` (mức "rất muốn"), `negation` (phủ định), `stopword` (từ bỏ qua khi tìm từ chưa nhận ra), `alias` (teencode, có `replacement`). Thẻ là chữ tiếng Việt thường, ví dụ `thư giãn`, `đồ ngọt`, để kế hoạch 3 và 4 dùng chung với thẻ địa điểm và thẻ quà. Bản trong bộ nhớ là `RwLock<Option<Arc<Dictionary>>>` kèm một bộ đếm "thế hệ" (`AtomicU64`): đọc thì lấy `Arc`; sửa thì xóa bản cũ và tăng thế hệ; một lần nạp chỉ được cất vào bộ nhớ nếu thế hệ không đổi trong lúc nạp (tránh trường hợp yêu cầu đang nạp bản cũ cất đè lên sau khi admin vừa sửa). | Spec §7.2 có 4 nhóm cộng bảng teencode và từ phủ định. Gom vào một bảng để admin sửa tất cả ở một trang. Có lý do rõ để dùng `RwLock` (CLAUDE.md §16): một instance, đọc nhiều, sửa hiếm. |
| **P20** | **Từ điển khởi đầu** được seed bằng một migration, khoảng 120 mục (Phụ lục A). Test của trang quản trị phải tính tới các dòng seed này (ví dụ lọc theo `q` riêng của test). Chủ dự án hoặc admin sửa và bổ sung sau (spec §9). | Môi trường dev và test có sẵn dữ liệu. Bộ đầy đủ "vài trăm từ khóa" do chủ dự án soạn. |
| **P23** | **Quy tắc riêng tư trên API.** Gọi tới ghi chú hoặc mong muốn của người khác (kể cả người trong cặp và admin) trả **404**, không phải 403, để không lộ là mục đó có tồn tại. Phản hồi của ghi chú và mong muốn không chứa kết quả phân tích (spec §6.4: không xem trước). Không bao giờ ghi nội dung ghi chú, mong muốn hay cụm từ chưa nhận ra vào log. Mọi route mới có `Cache-Control: no-store`. Một test "quét toàn bộ API" (Task 10) đọc danh sách đường dẫn từ OpenAPI và chứng minh người kia không nhận được dữ liệu riêng tư qua bất kỳ đường nào. | Test quét tự động bao luôn các endpoint kế hoạch 3 và 4 thêm sau này. |
| **P29** | **Ghép module.** `couples` gọi các hàm hạ tầng `delete_all_for_author_in_tx` (partner_notes) và `delete_all_for_owner_in_tx` (wishes) trong transaction làm mới ghi chú, theo cách P11 đã làm với `set_password_hash_in_tx`. Giới hạn nhập mã dùng `AttemptLimiter` của `auth`, thêm hàm `LimitKey::user(action, user_id, policy)`. `wishes` và `partner_notes` gọi `text_analysis` qua struct `TextAnalysis` (không tạo trait). Use case quản trị tự gọi `actor.require_admin()` (ghi chú trong `AdminActor`). | Không tạo trait mới khi không cần (CLAUDE.md §16). |
| **P30** | **API quản trị từ điển** có phân trang `?page=1&per_page=50` (tối đa 100), lọc `kind` và tìm theo đầu cụm `q`. | |
| **P28** | **Không thêm dependency.** Bỏ dấu tiếng Việt dùng `unicode-normalization =0.1.26`, crate đã được duyệt và có sẵn trong `Cargo.toml` từ #17 cộng một bảng nhỏ cho `đ`. Băm có khóa (P15) dùng `sha2` (đã có): `SHA-256(secret ‖ 0x00 ‖ cụm ‖ 0x00 ‖ user_id)`. Ngày giờ Việt Nam dùng `chrono::FixedOffset` +07:00 (Việt Nam không đổi giờ theo mùa). | |

## Global Constraints

Mọi task đều phải tuân theo các ràng buộc sau, dù task đó không nhắc lại. Các ràng buộc của kế hoạch 1 vẫn giữ nguyên.

- **"Về người ấy" chỉ tác giả thấy**, kể cả sau khi liên kết. Không đường API nào trả ghi chú hay ngày sinh của người ấy cho người khác (spec §6.3, CLAUDE.md §0.3).
- **Mong muốn chỉ chủ thấy.** Không đường API nào trả câu mong muốn cho người khác (spec §6.4, §0.3).
- **Giới tính không bao giờ hiện cho người kia** (spec §6.1).
- **Admin không bao giờ thấy câu gốc** của người dùng. Danh sách từ chưa nhận ra chỉ có cụm 1-3 âm tiết và số người, không gắn với người dùng (spec §7.2, O3, P15).
- Mọi kiểm tra quyền nằm ở tầng Application, có test cho chủ dữ liệu, người trong cặp, người lạ và admin (CLAUDE.md §8). Truy vấn repository luôn lọc theo id người đang đăng nhập, không bao giờ lấy id chủ dữ liệu từ client.
- Mã mời sống 24 giờ, dùng một lần; mỗi người thuộc tối đa một cặp (spec §6.2, CLAUDE.md §8).
- Mong muốn là một dòng chữ tự do, lưu ngay, không hiện kết quả phân tích (spec §2, §6.4).
- Mèo và khung nói nhỏ, ở một góc (spec §2, §6.7).
- Không dùng AI/LLM; phân tích chỉ bằng từ điển (spec §2, §4).
- Bộ phân tích (`text_analysis::domain`) không phụ thuộc SQLx, Axum hay tokio (CLAUDE.md §3.1).
- Không ghi nội dung ghi chú, mong muốn, cụm từ chưa nhận ra hoặc mã mời vào log. `ApiError::Internal` log lỗi bằng `?error`, nên mỗi kiểu lỗi mới (`TextAnalysisError`, `PartnerNotesError`, `WishesError`, `CouplesError`) viết `Debug` bằng tay và dùng `display_chain`, theo mẫu `users/application/error.rs`, để không bao giờ in nội dung người dùng.
- Truy vấn dùng `query!`/`query_as!`. Mỗi task thêm truy vấn chạy `cargo sqlx prepare` và commit thư mục `backend/.sqlx/` cùng task đó; sau mỗi task backend chạy `cargo sqlx prepare --check`.
- Sau mỗi task backend, trong `backend/`: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo sqlx prepare --check`. Sau mỗi task frontend, trong `frontend/`: `npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test`.
- Mỗi endpoint mới được thêm vào `shared::openapi::ApiDoc`.
- Không thêm dependency (P28).
- Làm trên nhánh `feat/plan-2-couples-notes-wishes`, tách từ `main` (O1). Mỗi bước "Commit" chỉ chạy khi chủ dự án đã đồng ý; chủ dự án có thể đồng ý một lần cho cả kế hoạch lúc chọn cách thực thi. Không push khi chưa được duyệt riêng.

## Review Focus

Sáu tình huống dễ làm người dùng thật gặp lỗi nhất, xếp theo khả năng xảy ra. Mỗi tình huống có test ở task được ghi kèm.

1. **Người kia đọc được ghi chú hoặc mong muốn.** Bình đã liên kết với An, rồi gọi thử mọi endpoint, kể cả với id ghi chú của An. Kết quả mong đợi: không phản hồi nào chứa câu của An, giới tính của An hay ngày sinh An ghi về Bình. Test ở Task 4, 5 và Task 10 (`partner_cannot_see_private_data_through_any_get_endpoint`).
2. **Gõ không dấu, gõ lẫn có dấu và không dấu, teencode, hoặc bàn phím gửi chữ dạng NFD.** `"mún nen thom tam 300k"`, `"mun nen thom tam 300k"` và `"muốn nến thơm tầm 300k"` (kể cả dạng NFD từ bàn phím macOS) cho cùng kết quả. Test ở Task 1 và 2.
3. **Hai người nhập mã cùng lúc.** Bình và Chi cùng nhập mã của An; hoặc An nhập mã của Bình đúng lúc Bình nhập mã của An. Kết quả mong đợi: chỉ một cặp được tạo, yêu cầu còn lại nhận lỗi rõ ràng. Test ở Task 7.
4. **Gõ mã kiểu tự nhiên**: `meo 7k3qxd`, `7K3-QXD`. Kết quả mong đợi: vẫn nhận. Test ở Task 6.
5. **Hủy liên kết khi người kia offline.** Câu hỏi "làm mới" vẫn chờ người kia; người này làm mới thì ghi chú của người kia không mất. Test ở Task 8 và 15.
6. **Admin sửa từ điển xong**, câu cũ được hiểu theo từ điển mới ngay mà không phải khởi động lại. Test ở Task 9.

---

## Phiên bản và phụ thuộc

Không có dependency mới. Toàn bộ phiên bản giữ như `.claude/CLAUDE.md` §2.4. Task 17 kiểm tra `cargo tree -d` và `npm ls` không đổi so với `main`. Nếu trong lúc làm thấy cần một crate hoặc package mới, dừng lại và hỏi chủ dự án; không tự thêm.

Biến môi trường mới: `KEYWORD_USER_SECRET` (bắt buộc, ≥ 32 byte, kiểm tra giống `JWT_SECRET`, kể cả luật trong `config/mod.rs` chặn giá trị mẫu có chữ `change-me` khi `COOKIE_SECURE=true`). Thêm vào `backend/.env.example` (giá trị dev) và `test_config()`. `docker-compose.yml` đọc biến từ `env_file: backend/.env`, nên không sửa file đó. README nhắc lập trình viên thêm biến này vào `backend/.env` đang có, vì thiếu thì server không chạy.

---

## Bản đồ file

```text
backend/
├── migrations/
│   ├── 20261126000002_create_keywords.sql              # keywords + seed (Phụ lục A)
│   ├── 20261126000003_create_unrecognized_keywords.sql
│   ├── 20261126000004_create_partner_notes.sql         # partner_notes, partner_birthdays
│   ├── 20261126000005_create_wishes.sql
│   ├── 20261126000006_create_couples.sql               # couples, couple_members, couple_invites
│   └── 20261126000007_create_note_prompts.sql
├── src/
│   ├── shared/time.rs                                  # vn_today(now) -> NaiveDate (UTC+7)
│   └── modules/
│       ├── text_analysis/
│       │   ├── domain/{mod.rs, entities/dictionary.rs, enums/keyword_kind.rs,
│       │   │          value_objects/{phrase.rs, keyword.rs},
│       │   │          services/{normalize.rs, price.rs, analyzer.rs},
│       │   │          repositories/{keyword_repository.rs, unrecognized_repository.rs}}
│       │   ├── application/{mod.rs, error.rs, services/{dictionary_store.rs, text_analysis.rs},
│       │   │          record_unrecognized/, list_keywords/, create_keyword/, update_keyword/,
│       │   │          delete_keyword/, list_unrecognized/, dismiss_unrecognized/}
│       │   ├── infrastructure/repositories/{pg_keyword_repository.rs, pg_unrecognized_repository.rs}
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}         # route quản trị
│       ├── partner_notes/
│       │   ├── domain/{entities/{partner_note.rs, birthday.rs}, value_objects/note_body.rs,
│       │   │          repositories/partner_note_repository.rs}
│       │   ├── application/{error.rs, list_partner_notes/, create_partner_note/, update_partner_note/,
│       │   │          delete_partner_note/, set_partner_birthday/, clear_partner_birthday/,
│       │   │          get_partner_tags/}
│       │   ├── infrastructure/repositories/pg_partner_note_repository.rs
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}
│       ├── wishes/
│       │   ├── domain/{entities/wish.rs, value_objects/wish_body.rs, repositories/wish_repository.rs}
│       │   ├── application/{error.rs, list_wishes/, create_wish/, update_wish/, delete_wish/,
│       │   │          get_analyzed_wishes/}
│       │   ├── infrastructure/repositories/pg_wish_repository.rs
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}
│       ├── couples/
│       │   ├── domain/{entities/{couple.rs, invite.rs}, value_objects/invite_code.rs,
│       │   │          enums/note_prompt_kind.rs, repositories/couple_repository.rs}
│       │   ├── application/{error.rs, get_my_couple/, create_invite/, redeem_invite/,
│       │   │          update_anniversary/, unlink/, list_note_prompts/, answer_note_prompt/,
│       │   │          get_partner/}
│       │   ├── infrastructure/repositories/pg_couple_repository.rs
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}
│       └── admin/presentation/routes.rs                 # gom route quản trị dưới /admin
└── tests/integration/
    ├── text_analysis_dictionary.rs, admin_keywords.rs, partner_notes.rs, wishes.rs,
    ├── couples_link.rs, couples_unlink_prompts.rs, privacy_sweep.rs
frontend/src/
├── shared/api/types.ts                                  # thêm DTO mới
├── features/
│   ├── couple/{api.ts, messages.ts, CouplePage.tsx, LinkPage.tsx, *.module.css, *.test.tsx}
│   ├── partner-notes/{api.ts, PartnerNotesPage.tsx, BirthdayForm.tsx, *.test.tsx}
│   ├── wishes/{api.ts, WishesPage.tsx, *.test.tsx}
│   ├── cat/{api.ts, CatBubble.tsx, NotePromptCat.tsx, cat-placeholder.svg, *.module.css, *.test.tsx}
│   ├── home/HomePage.tsx                                # thêm link và NotePromptCat
│   └── admin/{api.ts, AdminHomePage.tsx, KeywordsPage.tsx, UnrecognizedKeywordsPage.tsx, *.test.tsx}
└── app/router.tsx
```

Mỗi module theo cấu trúc CLAUDE.md §4.1: mỗi use case một thư mục `{mod.rs, command.rs | query.rs, handler.rs}`. Test unit của domain nằm trong file (`#[cfg(test)]`). Test use case dùng repository giả viết tay, giống `update_gender/handler.rs` của kế hoạch 1. Test API và repository dùng PostgreSQL thật qua `#[sqlx::test]`.

---

## Task 0: Chuẩn bị (không viết code)

- [x] **Step 1:** (Xong 2026-11-26: DECISIONS #18-#21, ghi chú trong spec §6.2 và §7.2, CLAUDE.md §0.2.) Ghi các đề xuất P14-P30 đã được duyệt và ba lựa chọn O1-O3 vào `docs/DECISIONS.md` (#18 trở đi), kèm mục bị sửa hoặc từ chối. Ghi rõ O2 sửa ví dụ mã mời của spec §6.2, P14 sửa câu "mở link là… thành một cặp" của spec §6.2, và O3/P15 bổ sung spec §7.2 bước 6 (đếm số người thay cho số lần, kèm rủi ro còn lại). Thêm một dòng ghi chú vào các chỗ đó trong spec, trỏ về DECISIONS. Sửa `.claude/CLAUDE.md` §0.2: kế hoạch 1 đã merge vào `main` qua PR #1 và #2; kế hoạch 2 đã duyệt.
- [ ] **Step 2:** (Khi chủ dự án đồng ý commit.) Từ `main` mới nhất, tạo nhánh `git switch -c feat/plan-2-couples-notes-wishes`, rồi commit file kế hoạch, DECISIONS, spec và CLAUDE.md: `docs: add plan 2 (couples, partner notes, wishes, text analysis)`. Chỉ đổi nhánh khi không có session nào khác đang dùng thư mục này.
- [x] **Step 3:** (Xong: DECISIONS #22, subagent-driven.) Hỏi chủ dự án chọn cách thực thi (subagent-driven như #10, hay một session làm hết). Ghi lựa chọn vào DECISIONS.
- [x] **Step 4:** Chạy toàn bộ kiểm tra của kế hoạch 1 trên nhánh mới để có mốc xuất phát: backend và frontend phải xanh trước khi viết dòng code đầu tiên.

---

## Task 1: Chuẩn hóa câu và đọc giá (domain thuần)

**Files:**
- Create: `backend/src/modules/text_analysis/{mod.rs, domain/mod.rs, domain/services/{normalize.rs, price.rs}}`
- Modify: `backend/src/modules/mod.rs`
- Test: unit test trong từng file

**Interfaces:**
- Produces:
  - `normalize::normalize(text: &str) -> String`: NFC, chữ thường, thay mọi ký tự không phải chữ/số bằng dấu cách (giữ `.` và `,` nằm giữa hai chữ số, ví dụ `1.5tr`, `300,000`), gộp khoảng trắng, cắt hai đầu.
  - `normalize::strip_accents(s: &str) -> String`: NFD, bỏ dấu kết hợp (combining marks), `đ`→`d`, rồi NFC.
  - `normalize::has_vietnamese_marks(s: &str) -> bool`: `true` khi `strip_accents(s) != s`.
  - `normalize::syllables(s: &str) -> Vec<&str>`: tách theo dấu cách.
  - `price::PriceMatch { amount_vnd: i64, start: usize, len: usize }` (vị trí tính theo âm tiết) và `price::find_prices(syllables: &[&str]) -> Vec<PriceMatch>`.
  - `price::estimate(syllables: &[&str]) -> Option<i64>`: giá ước tính của cả câu theo bảng dưới.

**Bảng mẫu giá** (đầu vào đã chuẩn hóa, có dấu hoặc không dấu đều phải đúng):

| Câu | Giá ước tính |
|---|---|
| `300k`, `300 k`, `300 nghìn`, `300 ngàn`, `300 ngan`, `300000đ`, `300.000 đồng`, `300,000 vnd` | 300 000 |
| `1tr`, `1 tr`, `1 triệu`, `1 trieu`, `1 củ` | 1 000 000 |
| `1tr5`, `1.5tr`, `1,5 triệu`, `1 triệu rưỡi`, `1 trieu ruoi` | 1 500 000 |
| `2 triệu 3` | 2 300 000 |
| `dưới 500k`, `tối đa 500k`, `không quá 500k` | 500 000 |
| `từ 200k đến 400k`, `200k - 400k`, `200-400k` | 300 000 (trung điểm) |
| `tầm 300k`, `khoảng 300k` | 300 000 |
| Hai giá rời nhau trong một câu (`son 300k và hoa 200k`) | giá đầu tiên: 300 000 |
| `300` (không có đơn vị), `1000 năm`, `số 7` | `None` |
| Số quá lớn (> 1 000 000 000 000) | `None` (không tràn số) |

Các từ của giá (`k`, `nghìn`, `triệu`, `củ`, `rưỡi`, `dưới`, `tầm`, `khoảng`…) do `price.rs` tự nhận, không cần từ điển (`tầm` và `khoảng` cũng là `stopword` trong seed, nhưng điều đó chỉ ảnh hưởng tới danh sách từ chưa nhận ra, không ảnh hưởng việc đọc giá), để teencode `k`→`không` (Task 2) không làm hỏng `300 k`: giá được dò trước, rồi mới đổi teencode trên các âm tiết còn lại.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// normalize.rs
fn lowercases_and_collapses_spaces() { assert_eq!(normalize("  Rất   MUỐN\nnến!! "), "rất muốn nến"); }
fn nfd_input_equals_nfc_input() { assert_eq!(normalize("ne\u{0302}\u{0301}n tho\u{031b}m"), normalize("nến thơm")); }
fn keeps_decimal_separators_between_digits() { assert_eq!(normalize("1.5tr, ok."), "1.5tr ok"); }
fn strip_accents_handles_d_stroke() { assert_eq!(strip_accents("đồ ngọt Đà Lạt"), "do ngot da lat"); }
fn detects_marks() { assert!(has_vietnamese_marks("mê")); assert!(!has_vietnamese_marks("me")); }
// price.rs: một test cho mỗi dòng của bảng mẫu giá, đặt tên theo dòng, ví dụ
fn reads_k_and_nghin_forms() / fn reads_trieu_and_cu() / fn reads_one_and_a_half_million_forms()
fn reads_million_with_trailing_hundreds() / fn upper_bound_words_give_the_bound()
fn range_gives_midpoint() / fn first_of_two_prices_wins() / fn bare_number_is_not_a_price()
fn huge_number_is_ignored_without_overflow()
```

- [x] **Step 2:** Chạy `cargo test text_analysis`. Kết quả mong đợi: FAIL (chưa có module).
- [x] **Step 3:** Viết code. Dùng `checked_mul`/`checked_add` khi tính tiền.
- [x] **Step 4:** Chạy `cargo test text_analysis`. Kết quả mong đợi: PASS. Chạy fmt và clippy.
- [x] **Step 5: Commit:** `feat(text-analysis): add vietnamese text normalisation and price reader`

---

## Task 2: Từ điển trong bộ nhớ và bộ phân tích (domain thuần)

**Files:**
- Create: `text_analysis/domain/{enums/keyword_kind.rs, value_objects/{phrase.rs, keyword.rs}, entities/dictionary.rs, services/analyzer.rs}`
- Test: unit test trong từng file, với một từ điển nhỏ dựng trong test

**Interfaces:**
- Produces:
  - `KeywordKind { Gift, Context, Intensity, Negation, Stopword, Alias }`, serde `snake_case`, `as_str()`, `FromStr`.
  - `Phrase::parse(&str) -> Result<Phrase, PhraseError>`: chạy `normalize`, phải còn 1-4 âm tiết, tối đa 60 ký tự, không có chữ số. `PhraseError::{Empty, TooLong, TooManyWords, HasDigits}` ứng với mã `required`, `too_long`, `too_many_words`, `has_digits`.
  - `Keyword { id: Uuid, kind: KeywordKind, phrase: Phrase, gift_name: Option<String>, tags: Vec<String>, replacement: Option<Phrase> }`. Luật: `gift_name` có khi và chỉ khi `kind = Gift` (1-60 ký tự); `replacement` có khi và chỉ khi `kind = Alias`; `tags` chỉ cho `Gift` và `Context`, tối đa 10 thẻ, mỗi thẻ là một `Phrase`. Hàm `Keyword::validate(...) -> Result<_, FieldErrors>` trả mã lỗi theo trường.
  - `Dictionary::new(entries: Vec<Keyword>) -> Dictionary`. Dựng sẵn hai bảng tra (có dấu và không dấu) từ cụm âm tiết sang mục từ điển.
  - Kết quả phân tích:

    ```rust
    pub struct WishItem { pub gift_name: String, pub tags: BTreeSet<String> }
    pub struct WishAnalysis {
        pub items: Vec<WishItem>,          // mỗi món không bị phủ định là một mong muốn con
        pub context_tags: BTreeSet<String>,
        pub very_wanted: bool,
        pub price_vnd: Option<i64>,
    }
    pub struct NoteAnalysis { pub liked_tags: BTreeSet<String>, pub disliked_tags: BTreeSet<String> }
    pub fn analyze_wish(dict: &Dictionary, text: &str) -> WishAnalysis;
    pub fn analyze_note(dict: &Dictionary, text: &str) -> NoteAnalysis;
    pub fn unrecognized_phrases(dict: &Dictionary, text: &str) -> BTreeSet<String>; // P15
    ```

**Thuật toán** (P18):
1. `normalize`, tìm giá (`price::find_prices`). Từ đây câu là một danh sách **token**: mỗi giá gộp thành một token `Price`, mỗi âm tiết còn lại là một token `Word`. Các bước sau làm trên danh sách token nên không phải tính lại vị trí.
2. Đổi teencode: token `Word` trùng một `alias` (tra bảng có dấu nếu token có dấu, bảng không dấu nếu không) thì được thay bằng các âm tiết của `replacement`, có thể là nhiều token (`ny` → `người`, `yêu`).
3. Quét từ trái sang phải, ở mỗi vị trí thử cụm dài nhất (4 → 1 token `Word` liền nhau) có trong từ điển. **Chế độ dấu theo từng cụm:** cụm có ít nhất một chữ có dấu (`has_vietnamese_marks`) thì tra bảng có dấu, cụm không dấu thì tra bảng không dấu. Token khớp được đánh dấu.
4. Một cụm khớp nhiều mục (cùng cụm ở hai nhóm, hoặc hai cụm khác nhau nhưng cùng bản không dấu như `dc`/`đc`, `chả`/`cha`) thì áp dụng tất cả các mục đó.
5. Một mục `gift`/`context`/`intensity` bị phủ định khi mục đứng trước gần nhất của nó là một `negation`, **bỏ qua** token `Price` và `stopword` chen giữa ("không có son", "chẳng muốn son": "son" bị phủ định). Một token không khớp gì chen giữa thì cắt mối phủ định ("không phải mệt": "phải" chen giữa). *Bổ sung (DECISIONS #24):* một cụm chỉ gồm `intensity` đứng sau phủ định thì bị phủ định **và** mối phủ định đi tiếp tới mục kế tiếp ("không thèm son", "không mê son": "son" bị phủ định).
6. `analyze_wish`: mỗi `gift` không bị phủ định → một `WishItem` (trùng `gift_name` thì gộp, giữ thứ tự xuất hiện); `context` không bị phủ định → `context_tags`; có `intensity` không bị phủ định → `very_wanted`; `price_vnd = price::estimate`.
7. `analyze_note`: thẻ của `gift` và `context` không bị phủ định → `liked_tags`; bị phủ định → `disliked_tags`. Thẻ nằm ở cả hai thì chỉ giữ ở `disliked_tags`.
8. `unrecognized_phrases`: các đoạn âm tiết liền nhau chưa khớp, sau khi bỏ `stopword`, âm tiết có chữ số và âm tiết 1 ký tự; giữ đoạn dài 1-3 âm tiết, bỏ đoạn dài hơn (P15). Trả dạng đã chuẩn hóa.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** Từ điển test gồm: gift `nến thơm` (gift_name "Nến thơm", tags `thư giãn`, `mùi hương`), gift `son` ("Son", `làm đẹp`), gift `nước hoa` ("Nước hoa", `làm đẹp`, `mùi hương`), context `mệt` (`thư giãn`), context `đồ ngọt` (`đồ ngọt`), intensity `rất muốn`, intensity `mê`, negation `không`, negation `không thích`, negation `ghét`, stopword `dạo này`, `quá`, `muốn`, `có`, `hộp`, `tầm`, `mình`, alias `mún`→`muốn`, alias `ko`→`không`, alias `k`→`không`, alias `ny`→`người yêu`, alias `dc`→`được`, alias `đc`→`được`, context `người yêu` (`lãng mạn`). Từ điển test **không** có `nến` riêng lẻ.

```rust
fn spec_example_wish() { // spec §6.4
    let a = analyze_wish(&d, "Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k");
    assert_eq!(names(&a), ["Nến thơm"]); assert!(a.very_wanted);
    assert_eq!(a.price_vnd, Some(300_000)); assert!(a.context_tags.contains("thư giãn"));
}
fn unaccented_and_teencode_give_same_result() { assert_eq!(analyze_wish(&d, "mun nen thom tam 300k"), analyze_wish(&d, "muốn nến thơm tầm 300k")); }
fn mixed_accents_match_per_phrase() { assert_eq!(analyze_wish(&d, "mún nen thom tam 300k"), analyze_wish(&d, "muốn nến thơm tầm 300k")); } // Review Focus 2
fn stopword_and_price_between_negation_and_gift_are_skipped() { /* "không có son", "chẳng muốn son 300k" → không có món nào */ }
fn alias_expanding_to_two_syllables_keeps_price() { /* "ny thích son 300k" → có context "lãng mạn", món "Son", giá 300000 */ }
fn phrases_colliding_without_accents_apply_all_entries() { /* "dc" và "đc" cùng thành "dc" không dấu; cả hai đều đổi thành "được" */ }
fn accented_me_is_intensity_but_unaccented_mode_still_matches() { /* "mê son" → very_wanted; "me son" → very_wanted (chế độ không dấu) */ }
fn accented_text_does_not_match_unaccented_lookalike() { /* "sơn tường" (có dấu) không khớp "son" */ }
fn two_gifts_become_two_items() { assert_eq!(names(&analyze_wish(&d, "muốn son hoặc nước hoa")), ["Son", "Nước hoa"]); }
fn negated_gift_is_not_a_wish() { assert_eq!(names(&analyze_wish(&d, "muốn son chứ không thích nước hoa")), ["Son"]); }
fn negation_only_counts_immediately_before() { /* "không phải mệt mà muốn son": "phải" chen giữa → "mệt" không bị phủ định */ }
fn longest_match_wins() { /* từ điển có "nước" và "nước hoa" → "nước hoa" */ }
fn price_k_is_not_turned_into_khong() { /* alias k→không có trong từ điển; "son 300 k" vẫn có giá 300000 */ }
fn missing_price_is_none() / fn sentence_without_gift_has_no_items()
fn note_dislike_becomes_disliked_tag() { let n = analyze_note(&d, "ghét nến thơm, mê đồ ngọt"); /* disliked: thư giãn, mùi hương; liked: đồ ngọt */ }
fn unrecognized_keeps_runs_of_one_to_three_syllables() { assert_eq!(unrecognized_phrases(&d, "muốn nến sáp ong"), set(["nến sáp ong"])); }
fn unrecognized_drops_long_runs_numbers_and_stopwords() { /* "mình bị đau dạ dày" → "bị đau dạ dày" 4 âm tiết bị bỏ; "số 7" bỏ; "mình bị trầm cảm" → {"bị trầm cảm"} */ }
fn phrase_rejects_digits_and_five_words() / fn keyword_validate_requires_gift_name_for_gift() / fn keyword_validate_rejects_tags_on_negation()
```

- [x] **Step 2:** Chạy `cargo test text_analysis`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code theo thuật toán trên.
- [x] **Step 4:** Chạy `cargo test text_analysis`. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(text-analysis): add keyword dictionary and free-text analyser`

---

## Task 3: Lưu từ điển, nạp vào bộ nhớ và ghi từ chưa nhận ra

**Files:**
- Create: migration `20261126000002_create_keywords.sql` (kèm seed Phụ lục A), `20261126000003_create_unrecognized_keywords.sql`
- Create: `text_analysis/domain/repositories/*`, `text_analysis/application/{error.rs, services/{dictionary_store.rs, text_analysis.rs}, record_unrecognized/}`, `text_analysis/infrastructure/repositories/*`
- Modify: `config/mod.rs` (thêm `keyword_user_secret`, che trong `Debug`, chặn giá trị mẫu như `JWT_SECRET`), `backend/.env.example`, `state.rs`, `main.rs` (gọi `warm_up` sau khi migrate), `tests/common/mod.rs` (`test_config`, thêm `TestApp::put` và `TestApp::delete`)
- Test: `tests/integration/text_analysis_dictionary.rs`, unit test của `DictionaryStore` và `RecordUnrecognizedHandler`

**Interfaces:**
- Migration:

```sql
CREATE TABLE keywords (
    id          UUID PRIMARY KEY DEFAULT uuidv7(),
    kind        TEXT NOT NULL CHECK (kind IN ('gift','context','intensity','negation','stopword','alias')),
    phrase      TEXT NOT NULL CHECK (char_length(phrase) BETWEEN 1 AND 60),
    gift_name   TEXT NULL CHECK (char_length(gift_name) BETWEEN 1 AND 60),
    tags        TEXT[] NOT NULL DEFAULT '{}',
    replacement TEXT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((kind = 'gift') = (gift_name IS NOT NULL)),
    CHECK ((kind = 'alias') = (replacement IS NOT NULL)),
    CHECK (kind IN ('gift','context') OR cardinality(tags) = 0)
);
CREATE UNIQUE INDEX uq_keywords_kind_phrase ON keywords (kind, phrase);

CREATE TABLE unrecognized_keywords (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    phrase     TEXT NOT NULL CHECK (char_length(phrase) BETWEEN 1 AND 60),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX uq_unrecognized_keywords_phrase ON unrecognized_keywords (phrase);
-- Một dòng cho mỗi người đã viết cụm này. user_key = SHA-256(secret ‖ 0 ‖ phrase ‖ 0 ‖ user_id 16 byte thô),
-- khác nhau theo từng cụm, nên không ghép được các cụm của cùng một người (P15).
CREATE TABLE unrecognized_keyword_users (
    keyword_id UUID NOT NULL REFERENCES unrecognized_keywords (id) ON DELETE CASCADE,
    user_key   BYTEA NOT NULL CHECK (length(user_key) = 32),
    PRIMARY KEY (keyword_id, user_key)
);
```

- Produces:
  - `KeywordRepository` (trait, generic như P11): `load_all() -> Vec<Keyword>`, `list(filter: KeywordFilter, page: Page) -> (Vec<Keyword>, total: i64)`, `create(NewKeyword) -> Keyword` (lỗi `KeywordRepoError::Exists` khi trùng `uq_keywords_kind_phrase`; cùng transaction xóa dòng `unrecognized_keywords` có cùng cụm), `update(id, NewKeyword) -> Keyword` (`NotFound`, `Exists`), `delete(id) -> bool`.
  - `UnrecognizedRepository`: `record(phrase: &str, user_key: [u8; 32])` (`INSERT … ON CONFLICT DO NOTHING` cho cả hai bảng), `list_visible(min_users: i64, page: Page) -> (Vec<UnrecognizedEntry { id, phrase, user_count }>, total)` (sắp theo `user_count` giảm dần, rồi `phrase`), `delete(id) -> bool`.
  - `shared::pagination::{Page { page: u32, per_page: u32 }, Paged<T> { items, page, per_page, total }}` (mặc định 1 và 50, `per_page` tối đa 100; giá trị sai trả 422 `page`/`per_page`: `out_of_range`).
  - `DictionaryStore<R: KeywordRepository>`: `async fn snapshot(&self) -> Result<Arc<Dictionary>, TextAnalysisError>` (nạp ở lần gọi đầu), `fn invalidate(&self)` (xóa bản đang giữ và tăng bộ đếm thế hệ), `async fn warm_up(&self)`. Một lần nạp chỉ được cất nếu thế hệ lúc cất bằng thế hệ lúc bắt đầu nạp (P19).
  - `UnrecognizedRepository::record` cũng xóa các cụm có `created_at` cũ hơn 90 ngày mà chưa đủ `MIN_DISTINCT_USERS` người (P15).
  - `TextAnalysis` (struct cụ thể, `Clone`, bọc `Arc<DictionaryStore<PgKeywordRepository>>` và `Arc<RecordUnrecognizedHandler<…>>`): `analyze_wish(&str)`, `analyze_note(&str)` (đều `async`, trả `Result`), và `record_unrecognized(user_id: Uuid, text: &str)`: **không bao giờ trả lỗi**; lỗi chỉ được log bằng `display_chain`, không kèm câu.
  - `pub const MIN_DISTINCT_USERS: i64 = 3;` (O3).
  - `AppState` thêm trường `text_analysis: TextAnalysis` và nhóm handler `admin_keywords` (Task 9).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// tests/integration/text_analysis_dictionary.rs (#[sqlx::test])
async fn seed_dictionary_is_loaded_and_analyses_spec_example(pool: PgPool) { /* TextAnalysis từ state; analyze_wish(câu spec) có "Nến thơm", 300000, very_wanted */ }
async fn create_keyword_with_same_kind_and_phrase_returns_exists(pool: PgPool)
async fn creating_keyword_removes_matching_unrecognized_entry(pool: PgPool)
async fn invalidate_makes_next_snapshot_see_new_keyword(pool: PgPool)
async fn record_counts_distinct_users_not_saves(pool: PgPool) { /* cùng người lưu 5 lần → 1 dòng user; 3 người → user_count 3 */ }
async fn list_visible_hides_phrases_below_three_users(pool: PgPool)
async fn user_key_differs_per_phrase_for_same_user(pool: PgPool) { /* hai cụm của cùng một người có user_key khác nhau */ }
async fn tables_never_store_user_id_or_sentence(pool: PgPool) { /* sau khi record câu có "CANARY": không cột nào chứa user_id dạng chữ, không dòng nào chứa cả câu */ }
// unit: dictionary_store.rs
async fn snapshot_loads_once_until_invalidated() / async fn load_failure_is_returned_and_retried_next_time()
async fn invalidate_during_load_is_not_lost() // repo giả chặn lần nạp; invalidate() trong lúc đó; lần snapshot sau phải nạp lại
// integration
async fn record_prunes_phrases_below_threshold_older_than_90_days(pool: PgPool) // cụm 3 người cũ vẫn còn
// unit: record_unrecognized
async fn record_failure_is_swallowed_and_logged_without_text()
// config
fn keyword_user_secret_shorter_than_32_bytes_is_rejected() / fn debug_hides_keyword_user_secret()
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết migration, repository (`query!`), `DictionaryStore`, `TextAnalysis`. Nối vào `AppState::new` và `main.rs`. Chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(text-analysis): store keyword dictionary and privacy-preserving unrecognised phrases`

---

## Task 4: Kho "Về người ấy"

**Files:**
- Create: migration `20261126000004_create_partner_notes.sql`, toàn bộ module `partner_notes` theo bản đồ file
- Modify: `modules/mod.rs`, `state.rs`, `routes.rs` (merge route, bọc `no_store`), `shared/openapi.rs`
- Test: unit test domain và use case, `tests/integration/partner_notes.rs`

**Interfaces:**
- Migration:

```sql
CREATE TABLE partner_notes (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    author_id  UUID NOT NULL REFERENCES users (id),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 500),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_partner_notes_author_id ON partner_notes (author_id, created_at);
CREATE TABLE partner_birthdays (
    author_id  UUID PRIMARY KEY REFERENCES users (id),
    day        SMALLINT NOT NULL CHECK (day BETWEEN 1 AND 31),
    month      SMALLINT NOT NULL CHECK (month BETWEEN 1 AND 12),
    year       SMALLINT NULL CHECK (year BETWEEN 1900 AND 2100),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

- Produces:
  - Domain: `NoteBody::parse(&str)` (P21: cắt, gộp khoảng trắng, 1-500 ký tự; mã `required`, `too_long`), `PartnerBirthday::new(day, month, year: Option<i16>, today: NaiveDate)` (P22; mã `invalid_date`, `year_out_of_range`), `PartnerNote { id, author_id, body, created_at, updated_at }`.
  - `PartnerNoteRepository`: mọi hàm nhận `author_id` và lọc theo nó: `list(author_id)`, `count(author_id)`, `create(author_id, body)`, `update(author_id, id, body) -> Option<PartnerNote>`, `delete(author_id, id) -> bool`, `get_birthday(author_id)`, `set_birthday(author_id, PartnerBirthday)`, `clear_birthday(author_id)`. Không có hàm nào tìm theo `id` mà không có `author_id`.
  - Hàm hạ tầng `pub async fn delete_all_for_author_in_tx(conn: &mut PgConnection, author_id: Uuid)`: xóa ghi chú và ngày sinh (Task 8 dùng).
  - `shared::time::vn_today(now: DateTime<Utc>) -> NaiveDate` (UTC+7).
  - `PartnerNotesError::{Validation(FieldErrors), NotFound, LimitReached, Internal(..)}` → 422 / 404 `not_found` / 409 `limit_reached` / 500.
  - Use case tạo và sửa gọi `text_analysis.record_unrecognized(actor_id, body)` **sau** khi lưu thành công.
  - `GetPartnerTagsHandler::execute(GetPartnerTagsQuery { author_id }) -> PartnerTags { liked: BTreeSet<String>, disliked: BTreeSet<String> }`: gộp `analyze_note` của mọi ghi chú. Dùng nội bộ cho kế hoạch 3 và 4, **không có route HTTP**.
  - API (mọi route cần `CurrentUser`, id chủ lấy từ token):

| Method và đường dẫn | Body | Phản hồi |
|---|---|---|
| `GET /api/v1/partner-notes` | | 200 `{"birthday": {"day":29,"month":11,"year":1999} \| null, "notes": [{"id","body","created_at","updated_at"}]}` (cũ trước, mới sau) |
| `POST /api/v1/partner-notes` | `{"body": "..."}` | 201 note |
| `PATCH /api/v1/partner-notes/{id}` | `{"body": "..."}` | 200 note; của người khác hoặc không có: 404 |
| `DELETE /api/v1/partner-notes/{id}` | | 204; của người khác hoặc không có: 404 |
| `PUT /api/v1/partner-notes/birthday` | `{"day","month","year"?}` | 200 birthday |
| `DELETE /api/v1/partner-notes/birthday` | | 204 (kể cả khi chưa có) |

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit: domain
fn note_body_collapses_whitespace_and_counts_chars() / fn note_body_rejects_501_chars()
fn birthday_29_feb_ok_without_year_or_in_leap_year() / fn birthday_31_apr_is_invalid() / fn birthday_future_year_rejected()
fn birthday_later_this_year_with_current_year_is_rejected()   // P22: có năm thì cả ngày không được sau hôm nay
// unit: use case với repo giả (người: owner, partner, stranger, admin)
async fn owner_updates_own_note() / async fn partner_update_is_not_found_and_repo_untouched()
async fn stranger_delete_is_not_found() / async fn admin_delete_is_not_found()
async fn list_passes_actor_id_as_author() / async fn create_at_100_notes_is_limit_reached()
async fn create_records_unrecognized_after_saving() / async fn get_partner_tags_merges_all_notes()
// tests/integration/partner_notes.rs (HTTP + PostgreSQL thật)
async fn owner_creates_lists_updates_and_deletes_notes(pool: PgPool)
async fn stranger_and_admin_get_404_for_someone_elses_note(pool: PgPool)
// Trường hợp "người trong cặp" ở tầng HTTP chưa viết được vì bảng couples có ở Task 6; nó nằm ở Task 7
// (linked_partner_cannot_list_update_or_delete_notes). Ở task này người trong cặp được test ở tầng use case.
async fn birthday_set_read_and_clear_only_for_author(pool: PgPool)
async fn responses_never_include_analysis_fields(pool: PgPool)          // không có "tags", "liked", "price"
async fn requires_access_token(pool: PgPool) / async fn responses_are_no_store(pool: PgPool)
async fn delete_all_for_author_in_tx_rolls_back_with_transaction(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code. Thêm các endpoint vào `ApiDoc`. Chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(partner-notes): add private partner notes and partner birthday`

---

## Task 5: Kho mong muốn

**Files:**
- Create: migration `20261126000005_create_wishes.sql`, toàn bộ module `wishes`
- Modify: `modules/mod.rs`, `state.rs`, `routes.rs`, `shared/openapi.rs`
- Test: unit test domain và use case, `tests/integration/wishes.rs`

**Interfaces:**
- Migration:

```sql
CREATE TABLE wishes (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    owner_id   UUID NOT NULL REFERENCES users (id),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX idx_wishes_owner_id ON wishes (owner_id, created_at);
```

- Produces:
  - `WishBody::parse(&str)` (1-200 ký tự, một dòng, P21), `Wish { id, owner_id, body, created_at, updated_at }`.
  - `WishRepository`: như `PartnerNoteRepository`, mọi hàm nhận `owner_id`. Hàm hạ tầng `delete_all_for_owner_in_tx(conn, owner_id)`.
  - `WishesError` giống `PartnerNotesError`.
  - `GetAnalyzedWishesHandler::execute(GetAnalyzedWishesQuery { owner_id }) -> Vec<AnalyzedWish { wish_id, analysis: WishAnalysis }>`: chỉ giữ câu có ít nhất một món (spec §6.4: câu không nhận ra món nào không tham gia chấm điểm). Nội bộ, **không có route HTTP**. Ghi chú trong code: người gọi (kế hoạch 4) phải tự kiểm tra người tặng đang là người kia của `owner_id` trong cặp hiện tại, và không bao giờ đưa `body` ra phản hồi.
  - API: `GET /api/v1/wishes` → 200 `{"wishes": [{"id","body","created_at","updated_at"}]}`; `POST /api/v1/wishes` `{"body"}` → 201; `PATCH /api/v1/wishes/{id}` → 200 hoặc 404; `DELETE /api/v1/wishes/{id}` → 204 hoặc 404.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
fn wish_body_turns_newlines_into_spaces() / fn wish_body_rejects_201_chars() / fn wish_body_rejects_blank()
async fn partner_stranger_and_admin_cannot_update_or_delete_a_wish()   // bốn vai, mỗi vai một assert
async fn create_at_100_wishes_is_limit_reached()
async fn update_records_unrecognized_for_new_text()
async fn analyzed_wishes_skip_sentences_without_gift_and_reflect_edits() // sửa câu → phân tích lại
// tests/integration/wishes.rs
async fn owner_crud_round_trip(pool: PgPool)
async fn spec_example_is_saved_verbatim_without_preview(pool: PgPool)     // phản hồi chỉ có id, body, thời gian
async fn stranger_and_admin_get_404_on_someone_elses_wish(pool: PgPool)
// linked_partner_gets_only_own_wishes_and_404_on_others nằm ở Task 7 (cần bảng couples).
async fn analyzed_wishes_use_current_dictionary_after_admin_edit(pool: PgPool) // thêm keyword + invalidate → món mới xuất hiện
async fn responses_are_no_store(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(wishes): add private one-line wish list`

---

## Task 6: Cặp đôi: bảng, mã mời và repository

**Files:**
- Create: migration `20261126000006_create_couples.sql`, `20261126000007_create_note_prompts.sql`, `couples/domain/*`, `couples/infrastructure/*`
- Modify: `modules/auth/application/services/attempt_limiter.rs` (thêm `LimitKey::user` cùng test của nó)
- Test: unit test `invite_code.rs`, `tests/integration/couples_link.rs` (phần repository)

**Interfaces:**
- Migration:

```sql
CREATE TABLE couples (
    id             UUID PRIMARY KEY DEFAULT uuidv7(),
    linked_at      TIMESTAMPTZ NOT NULL,
    anniversary_on DATE NULL,
    unlinked_at    TIMESTAMPTZ NULL
);
CREATE TABLE couple_members (
    couple_id UUID NOT NULL REFERENCES couples (id),
    user_id   UUID NOT NULL REFERENCES users (id),
    left_at   TIMESTAMPTZ NULL,
    PRIMARY KEY (couple_id, user_id)
);
-- Mỗi người thuộc tối đa một cặp đang hoạt động (spec §6.2, P16).
CREATE UNIQUE INDEX uq_couple_members_active_user ON couple_members (user_id) WHERE left_at IS NULL;
CREATE INDEX idx_couple_members_user_id ON couple_members (user_id);
CREATE TABLE couple_invites (
    id         UUID PRIMARY KEY DEFAULT uuidv7(),
    inviter_id UUID NOT NULL REFERENCES users (id),
    code       TEXT NOT NULL CHECK (code ~ '^MEO-[2-9A-HJKMNP-Z]{6}$'),
    created_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at    TIMESTAMPTZ NULL,
    revoked_at TIMESTAMPTZ NULL
);
CREATE UNIQUE INDEX uq_couple_invites_code ON couple_invites (code);
CREATE UNIQUE INDEX uq_couple_invites_open_inviter ON couple_invites (inviter_id) WHERE used_at IS NULL AND revoked_at IS NULL;

CREATE TABLE note_prompts (
    user_id    UUID NOT NULL REFERENCES users (id),
    kind       TEXT NOT NULL CHECK (kind IN ('refresh', 'update')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, kind)
);
```

- Produces:
  - `InviteCode::generate() -> InviteCode` (6 ký tự từ bảng 31 ký tự, lấy bằng `rand::rngs::SysRng`, chọn không lệch bằng cách loại giá trị ≥ 248 của mỗi byte), `InviteCode::parse_user_input(&str) -> Result<InviteCode, InvalidInviteCode>` (P14: bỏ khoảng trắng và `-`, chữ hoa, bỏ tiền tố `MEO` nếu có, phải còn đúng 6 ký tự hợp lệ), `as_str()` trả `MEO-XXXXXX`, `Debug` in `InviteCode(***)`.
  - `NotePromptKind { Refresh, Update }`.
  - `CoupleView { couple_id, partner_id, partner_email: Email, linked_at, anniversary_on: Option<NaiveDate> }`, `OpenInvite { code: InviteCode, expires_at }`.
  - `CoupleRepository` (mỗi hàm ghi là một transaction):
    - `active_couple(user_id) -> Option<CoupleView>`
    - `open_invite(user_id, now) -> Option<OpenInvite>` (chưa dùng, chưa thu hồi, chưa hết hạn)
    - `replace_invite(user_id, code, now, expires_at) -> Result<OpenInvite, CoupleRepoError>`: thu hồi mã mở cũ rồi thêm mã mới; trùng `uq_couple_invites_code` → `CodeCollision` (use case sinh mã khác); trùng `uq_couple_invites_open_inviter` (hai yêu cầu tạo mã của cùng một người chạy cùng lúc) → `ConcurrentReplace` (use case thử lại). Cả hai lỗi dùng chung tối đa 3 lần thử, quá thì 500.
    - `redeem(code, redeemer_id, now) -> Result<CoupleView, RedeemError>`: khóa dòng mã (`FOR UPDATE`); mã không có, đã dùng, đã thu hồi, hết hạn, hoặc người tạo mã đang trong một cặp → `InvalidOrExpired`; người nhập là người tạo → `OwnCode`; người nhập đang trong một cặp, hoặc index `uq_couple_members_active_user` báo trùng → `AlreadyLinked`; ngược lại tạo `couples` + hai `couple_members`, đánh dấu mã đã dùng, thu hồi mọi mã mở của hai người, và thêm câu hỏi `update` cho người nào đã có dòng `couple_members` cũ (`left_at IS NOT NULL`) (P25).
    - `set_anniversary(user_id, Option<NaiveDate>) -> Option<CoupleView>`
    - `unlink(user_id, now) -> bool`: đặt `unlinked_at` và `left_at` cho hai người; với cả hai: thêm `refresh`, xóa `update` (P25).
    - `list_prompts(user_id) -> Vec<NotePromptKind>` (`refresh` trước), `delete_prompt(user_id, kind) -> bool`.
    - `partner_of(user_id) -> Option<(couple_id, partner_id)>` (cho kế hoạch 3 và 4).
  - `LimitKey::user(action: &str, user_id: Uuid, policy: LimitPolicy)`, nhãn `"{action}:user:{uuid}"`, băm như các khóa khác.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit: invite_code.rs
fn generated_code_matches_format() { /* 1000 lần, đều khớp ^MEO-[2-9A-HJKMNP-Z]{6}$ */ }
fn parse_accepts_lowercase_spaces_dashes_and_missing_prefix() { /* "meo 7k3qxd", "7K3-QXD", "MEO-7K3QXD" → cùng một mã */ }
fn parse_rejects_ambiguous_letters_and_wrong_length() { /* "MEO-7K3QX0", "MEO-7K3QX", "MEO-7K3QXDD" */ }
fn debug_hides_code()
// tests/integration/couples_link.rs (repository)
async fn replace_invite_revokes_previous_open_invite(pool: PgPool)
async fn concurrent_replace_invite_maps_to_concurrent_replace_not_500(pool: PgPool)
async fn redeem_creates_couple_visible_to_both(pool: PgPool)
async fn redeem_twice_is_invalid_or_expired(pool: PgPool)
async fn redeem_after_24h_is_invalid_or_expired(pool: PgPool)          // now = expires_at
async fn redeem_own_code_is_own_code(pool: PgPool)
async fn redeem_when_redeemer_already_linked_is_already_linked(pool: PgPool)
async fn redeem_when_inviter_already_linked_is_invalid_or_expired(pool: PgPool)
async fn redeem_revokes_redeemers_own_open_invite(pool: PgPool)
async fn unlink_sets_refresh_prompt_for_both_and_drops_update(pool: PgPool)
async fn relink_adds_update_prompt_only_for_previously_linked_user(pool: PgPool)
async fn database_rejects_second_active_membership(pool: PgPool)       // INSERT trực tiếp → lỗi unique
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(couples): add couples, invite codes and note prompt storage`

---

## Task 7: Cặp đôi: use case và API

**Files:**
- Create: `couples/application/{error.rs, get_my_couple/, create_invite/, redeem_invite/, update_anniversary/, unlink/, get_partner/}`, `couples/presentation/*`
- Modify: `state.rs`, `routes.rs`, `shared/openapi.rs`, `tests/common/mod.rs` (helper `link(&self, a_token, b_token)`)
- Test: unit test use case, `tests/integration/couples_link.rs` (phần API)

**Interfaces:**
- Produces:
  - `CouplesError::{Validation(FieldErrors), AlreadyLinked, NotLinked, RateLimited{..}, Internal(..)}` → 422 / 409 `already_linked` / 404 `not_found` / 429 / 500. `RedeemError::InvalidOrExpired` → 422 `{"code": ["invalid_or_expired"]}`, `OwnCode` → 422 `{"code": ["own_code"]}`, mã sai định dạng → 422 `{"code": ["invalid_format"]}`.
  - Giới hạn nhập mã (P14): `COUPLE_REDEEM_PER_USER = 10 / 60 phút`, `COUPLE_REDEEM_PER_IP = 30 / 60 phút`, action `COUPLE_REDEEM_ACTION = "couple_redeem"`, một tầng `[user, ip]`. Các hằng số đặt trong `attempt_limiter.rs` cạnh các policy của #13/#17 và được thêm vào test `policies_match_decisions_13_and_17_and_fit_the_prune_window` (cửa sổ 60 phút ≤ `PRUNE_AFTER`). Ghi lần thử **trước** khi kiểm tra định dạng mã, nên gửi chuỗi rác cũng bị đếm. Lỗi của bộ đếm đổi như sau: `AuthError::RateLimited { retry_after_secs }` → `CouplesError::RateLimited { retry_after_secs }`, `AuthError::Internal` → `CouplesError::Internal`.
  - `GetPartnerHandler::execute(user_id) -> Option<PartnerLink { couple_id, partner_id }>`: nội bộ, cho kế hoạch 3 và 4.
  - API:

| Method và đường dẫn | Body | Phản hồi |
|---|---|---|
| `GET /api/v1/couple` | | 200 `{"status":"single","invite":{"code","link","expires_at"} \| null}` hoặc `{"status":"linked","partner_email","linked_at","anniversary_on"}` |
| `POST /api/v1/couple/invites` | | 201 `{"code","link","expires_at"}`; đang có cặp: 409 `already_linked` |
| `POST /api/v1/couple/redeem` | `{"code"}` | 201 dạng `linked`; lỗi như trên; 429 kèm `Retry-After` |
| `PATCH /api/v1/couple` | `{"anniversary_on": "2024-02-14" \| null}` | 200 dạng `linked`; không có cặp: 404; ngày sau hôm nay (giờ VN) hoặc trước 1950: 422 `anniversary_on`: `out_of_range` |
| `DELETE /api/v1/couple` | | 204; không có cặp: 404 |

  `link` = `{APP_BASE_URL}/link?code=MEO-XXXXXX`. Phản hồi không bao giờ có giới tính hay bất kỳ dữ liệu nào của module khác (P24).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit (repo giả, FakeClock)
async fn create_invite_while_linked_is_already_linked()
async fn create_invite_retries_on_code_collision_then_succeeds()
async fn redeem_counts_attempt_before_parsing_code()
async fn update_anniversary_rejects_tomorrow_in_vietnam_time() // now = 2026-11-26T17:30Z = 00:30 ngày 27 ở VN → 27/11 hợp lệ, 28/11 bị từ chối
// tests/integration/couples_link.rs (API)
async fn a_creates_code_b_redeems_both_see_linked_status(pool: PgPool)
async fn status_shows_open_invite_and_its_link(pool: PgPool)
async fn redeem_accepts_code_typed_loosely(pool: PgPool)                 // "meo 7k3-qxd"
async fn redeem_error_codes_for_invalid_own_and_already_linked(pool: PgPool)
async fn eleventh_redeem_in_an_hour_is_rate_limited(pool: PgPool)
async fn concurrent_redeems_of_one_code_create_one_couple(pool: PgPool)  // tokio::join!, một 201 và một 422
async fn crossed_redeems_create_one_couple(pool: PgPool)                 // A nhập mã B và B nhập mã A cùng lúc
async fn either_partner_can_set_and_clear_anniversary(pool: PgPool)
async fn couple_response_never_contains_gender(pool: PgPool)             // cả hai đặt giới tính; GET /couple của mỗi người không có chuỗi giới tính của người kia
async fn routes_require_token_and_are_no_store(pool: PgPool)
// chuyển từ Task 4 và 5, liên kết bằng helper TestApp::link (qua API):
async fn linked_partner_cannot_list_update_or_delete_notes(pool: PgPool)      // trong tests/integration/partner_notes.rs
async fn linked_partner_gets_only_own_wishes_and_404_on_others(pool: PgPool)  // trong tests/integration/wishes.rs
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(couples): add invite, redeem, anniversary and unlink api`

---

## Task 8: Câu hỏi của mèo về ghi chú và làm mới ghi chú

**Files:**
- Create: `couples/application/{list_note_prompts/, answer_note_prompt/}`
- Modify: `couples/infrastructure/repositories/pg_couple_repository.rs` (hàm `refresh_notes_in_tx`), `couples/presentation/*`, `shared/openapi.rs`
- Test: unit test use case, `tests/integration/couples_unlink_prompts.rs`

**Interfaces:**
- Produces:
  - `GET /api/v1/note-prompts` → 200 `{"prompts": ["refresh", "update"]}` (`refresh` trước; danh sách rỗng khi không có).
  - `POST /api/v1/note-prompts/{kind}/answer` với `{"accept": true|false}` → 204. `kind` không phải `refresh`/`update` → 404. Không có câu hỏi đó đang chờ → 404 (tránh xóa ghi chú khi không ai hỏi).
    - `refresh` + `accept: true`: **một transaction** gồm `partner_notes::infrastructure::delete_all_for_author_in_tx`, `wishes::infrastructure::delete_all_for_owner_in_tx` và xóa câu hỏi. Lỗi giữa chừng thì không xóa gì (P25, P29).
    - `refresh` + `false`, `update` + `true`/`false`: chỉ xóa câu hỏi. (`update` + `true` thì frontend mở trang "Về người ấy", có link tới trang mong muốn, P25.)
  - Comment `// Plan 4: also delete this user's suggestion history here (roadmap).` ngay tại transaction.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
async fn refresh_accept_deletes_only_the_answering_users_data()
async fn answering_without_pending_prompt_is_not_found_and_deletes_nothing()
// tests/integration/couples_unlink_prompts.rs
async fn unlink_gives_both_users_a_refresh_prompt(pool: PgPool)
async fn refresh_accept_wipes_own_notes_birthday_and_wishes_but_not_the_ex_partners(pool: PgPool)
async fn refresh_decline_keeps_everything(pool: PgPool)
async fn never_linked_user_has_no_prompts(pool: PgPool)
async fn first_link_asks_nothing_relink_asks_update(pool: PgPool)
async fn refresh_still_pending_after_relinking_and_listed_first(pool: PgPool)
async fn refresh_is_atomic_when_a_delete_fails(pool: PgPool)   // dùng transaction rồi rollback qua hàm test, dữ liệu còn nguyên
async fn unrecognized_entries_survive_refresh(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(couples): ask to refresh or update notes after unlinking or relinking`

---

## Task 9: API quản trị từ điển và danh sách từ chưa nhận ra

**Files:**
- Create: `text_analysis/application/{list_keywords/, create_keyword/, update_keyword/, delete_keyword/, list_unrecognized/, dismiss_unrecognized/}`, `text_analysis/presentation/*`, `admin/presentation/routes.rs`
- Modify: `admin/mod.rs`, `routes.rs` (nest `/admin`, bọc `no_store`), `state.rs`, `shared/openapi.rs`
- Test: unit test use case, `tests/integration/admin_keywords.rs`

**Interfaces:**
- Produces:
  - Mỗi use case nhận `actor: Actor` và gọi `actor.require_admin()?` trước mọi việc khác; handler HTTP dùng `AdminActor` (P29).
  - Sau mỗi lần tạo, sửa hoặc xóa từ khóa thành công: `DictionaryStore::invalidate()`.
  - API (tất cả cần vai trò `admin` trong DB: 401 khi không có token, 403 khi không phải admin):

| Method và đường dẫn | Body / query | Phản hồi |
|---|---|---|
| `GET /api/v1/admin/keywords` | `?kind=gift&q=nến&page=1&per_page=50` | 200 `Paged<{"id","kind","phrase","gift_name","tags","replacement"}>` |
| `POST /api/v1/admin/keywords` | `{"kind","phrase","gift_name"?,"tags"?,"replacement"?}` | 201; trùng: 409 `keyword_exists`; sai luật: 422 theo trường |
| `PATCH /api/v1/admin/keywords/{id}` | như trên (thay toàn bộ) | 200 / 404 / 409 / 422 |
| `DELETE /api/v1/admin/keywords/{id}` | | 204 / 404 |
| `GET /api/v1/admin/unrecognized-keywords` | `?page&per_page` | 200 `Paged<{"id","phrase","user_count"}>`, chỉ cụm có `user_count ≥ 3` |
| `DELETE /api/v1/admin/unrecognized-keywords/{id}` | | 204 / 404 |

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
async fn every_admin_use_case_rejects_non_admin_actor()       // 6 use case, repo không bị gọi
// tests/integration/admin_keywords.rs
async fn non_admin_gets_403_and_anonymous_401_on_every_admin_route(pool: PgPool)
async fn demoted_admin_loses_access_immediately(pool: PgPool)
async fn admin_creates_keyword_and_next_analysis_uses_it(pool: PgPool)   // Review Focus 6
async fn create_validates_fields_by_kind(pool: PgPool)
async fn list_filters_by_kind_and_prefix_and_paginates(pool: PgPool)
async fn unrecognized_list_shows_only_phrases_from_three_users(pool: PgPool) // 3 người viết "muốn nến sáp ong" → hiện "nến sáp ong" với user_count 3; "bị trầm cảm" của 1 người không hiện
async fn unrecognized_list_never_contains_full_sentences_or_user_ids(pool: PgPool)
async fn dismiss_removes_entry(pool: PgPool)
async fn adding_phrase_to_dictionary_removes_it_from_unrecognized(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare`.
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(admin): manage keyword dictionary and review unrecognised phrases`

---

## Task 10: Test quét quyền riêng tư, OpenAPI và Docker

**Files:**
- Create: `tests/integration/privacy_sweep.rs`
- Modify: `tests/integration/openapi.rs`, `tests/integration/main.rs`

**Interfaces:**
- Test `privacy_sweep.rs` dựng dữ liệu:
  - An (gender `prefer_not_to_say`) và Bình (gender `null`) đã liên kết.
  - An ghi ghi chú `"CANARYNOTE thích nến thơm"`, ngày sinh người ấy 29/11/1987, mong muốn `"CANARYWISH rất muốn son 300k"`.
  - Chi là admin (gender `null`), không trong cặp nào.
- Với **mọi** thao tác `GET` trong `ApiDoc` (đọc từ `/api/v1/openapi.json`, không viết tay danh sách), gọi bằng token của Bình rồi của Chi. Hiện chưa có `GET` nào có `{id}`; nếu kế hoạch sau thêm, test thay `{id}` lần lượt bằng từng id ghi chú và mong muốn của An. Mọi phản hồi:
  - không chứa `canarynote`, `canarywish`, `prefer_not_to_say` (so không phân biệt hoa thường);
  - không có khóa `"year"` mang giá trị `1987` ở bất kỳ độ sâu nào trong JSON (so theo cấu trúc, không tìm chuỗi `1987`, vì chuỗi đó có thể tình cờ nằm trong một UUID);
  - không có khóa `"birthday"` hay `"gender"` nào có giá trị khác `null`, trừ `GET /me` của chính người gọi.
- Với mọi `PATCH`/`DELETE` có `{id}`: thay `{id}` bằng id của An; mọi lệnh của Bình và Chi trả 404, và dữ liệu của An không đổi.

- [x] **Step 1: Viết test chạy trước.**

```rust
async fn partner_cannot_see_private_data_through_any_get_endpoint(pool: PgPool)
async fn admin_cannot_see_private_data_through_any_get_endpoint(pool: PgPool)
async fn partner_and_admin_cannot_modify_private_data_by_id(pool: PgPool)
async fn sweep_covers_at_least_the_known_get_paths(pool: PgPool)  // phòng khi đọc OpenAPI lỗi mà vòng lặp rỗng
// openapi.rs
async fn openapi_lists_every_plan_2_path(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: PASS ngay (các task trước đã làm đúng). Nếu FAIL, đó là lỗ hổng thật: sửa ở use case, không sửa test.
- [x] **Step 3:** `docker compose build backend && docker compose up -d`, gọi `GET /api/v1/health` và `GET /api/v1/couple` (401). Chạy `cargo sqlx prepare --check`.
- [x] **Step 4: Commit:** `test: sweep every endpoint for private data leaks`

---

## Task 11: Frontend: kiểu dữ liệu, API và điều hướng

**Files:**
- Modify: `shared/api/types.ts`, `app/router.tsx`, `features/home/HomePage.tsx`, `features/admin/AdminHomePage.tsx`
- Create: `features/{couple,partner-notes,wishes,cat,admin}/api.ts`
- Test: `app/router.test.tsx` (thêm case), `features/home/HomePage.test.tsx`

**Interfaces:**
- Produces:
  - Kiểu: `CoupleStatus = { status: 'single'; invite: InviteDto | null } | { status: 'linked'; partner_email: string; linked_at: string; anniversary_on: string | null }`, `InviteDto`, `PartnerNoteDto`, `PartnerBirthdayDto`, `PartnerNotesDto`, `WishDto`, `NotePromptKind = 'refresh' | 'update'`, `KeywordDto`, `KeywordKind`, `UnrecognizedKeywordDto`, `Paged<T>`.
  - Hàm API, mỗi hàm gọi `apiFetch` như `features/settings/api.ts`: `getCouple`, `createInvite`, `redeemInvite(code)`, `updateAnniversary(date | null)`, `unlink`; `getPartnerNotes`, `createPartnerNote`, `updatePartnerNote`, `deletePartnerNote`, `setPartnerBirthday`, `clearPartnerBirthday`; `getWishes`, `createWish`, `updateWish`, `deleteWish`; `getNotePrompts`, `answerNotePrompt(kind, accept)`; `listKeywords(params)`, `createKeyword`, `updateKeyword`, `deleteKeyword`, `listUnrecognized(page)`, `dismissUnrecognized(id)`.
  - Khóa TanStack Query: `['couple']`, `['partner-notes']`, `['wishes']`, `['note-prompts']`, `['admin', 'keywords', params]`, `['admin', 'unrecognized', page]`.
  - Route mới (P27) trong `RequireAuth`: `couple`, `link`, `partner-notes`, `wishes`; trong `RequireAdmin`: `admin/keywords`, `admin/unrecognized-keywords`. Tạm render trang rỗng có tiêu đề; các task sau thay bằng trang thật.
  - `HomePage`: thêm link "Người ấy" (`/couple`), "Về người ấy" (`/partner-notes`), "Mong muốn của mình" (`/wishes`); admin thấy thêm "Trang quản trị". `AdminHomePage`: link "Từ điển từ khóa" và "Từ khóa chưa nhận ra".

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('home shows links to couple, partner notes and wishes')
test('home shows the admin link only to admins')
test('/admin/keywords is blocked for a non-admin user')
test('/link keeps ?code through the sign-in redirect')   // anonymous → /sign-in → đăng nhập → /link?code=MEO-7K3QXD
test('/link keeps ?code through sign-up')                // phần lớn người được mời là người mới: /sign-in → /sign-up → đăng ký → /link?code=…
```

- [x] **Step 2:** Chạy `npm test`: FAIL. Viết code, chạy `npm test`: PASS. Chạy lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add plan 2 api client, types and routes`

---

## Task 12: Frontend: trang "Người ấy" và trang link mời

**Files:**
- Create: `features/couple/{messages.ts, CouplePage.tsx, LinkPage.tsx, CouplePage.module.css}`, test cạnh file

**Interfaces:**
- `CouplePage` (`/couple`):
  - **Chưa liên kết:** nút "Tạo mã mời". Có mã thì hiện mã chữ lớn, link, "Mã dùng được tới {HH:mm ngày dd/MM}" và nút "Sao chép link" (`navigator.clipboard`, thành công hiện "Đã sao chép."). Bên dưới: ô "Nhập mã của người ấy" (placeholder `MEO-XXXXXX`) và nút "Liên kết".
  - **Đã liên kết:** "Bạn đang liên kết với {partner_email}", "Từ ngày {dd/MM/yyyy}". Ô ngày "Ngày bắt đầu yêu nhau" (`<input type="date">`, `max` = hôm nay) với nút "Lưu" và "Xóa ngày". Nút "Hủy liên kết" mở xác nhận: "Hủy liên kết với {partner_email}? Muốn liên kết lại, hai bạn phải dùng mã mới." [Hủy liên kết] [Thôi].
  - Liên kết hoặc hủy xong thì làm mới `['couple']` và `['note-prompts']`.
- `LinkPage` (`/link?code=`): "Liên kết với người ấy bằng mã {code}?" [Liên kết] [Không, quay về]. Không tự gửi khi mở trang (P14). Đã liên kết thì hiện "Bạn đang liên kết với một người rồi." kèm link `/couple`. Thành công thì chuyển sang `/couple`.
- `messages.ts`: `invalid_or_expired`: "Mã này không đúng, đã hết hạn hoặc đã được dùng."; `own_code`: "Đây là mã của chính bạn. Gửi mã này cho người ấy nhé."; `invalid_format`: "Mã có dạng MEO- và 6 ký tự, ví dụ MEO-7K3QXD."; `already_linked`: "Bạn đang liên kết với một người rồi."; `anniversary_on` + `out_of_range`: "Ngày này chưa hợp lệ."; 429 dùng `errorMessage` của kế hoạch 1.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi** (giả `features/couple/api` bằng `vi.mock`):

```tsx
test('single user creates a code and sees code, link and expiry')
test('copy link writes the link to the clipboard')
test('entering a code links and shows the partner email')
test('shows the own_code, invalid_or_expired and invalid_format messages')
test('linked user sets the anniversary and cannot pick a future date')
test('unlink asks for confirmation and only then calls the api')
test('LinkPage does not redeem until the button is pressed')
test('LinkPage shows already linked message for a linked user')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add couple linking and invite link pages`

---

## Task 13: Frontend: trang "Về người ấy"

**Files:**
- Create: `features/partner-notes/{PartnerNotesPage.tsx, BirthdayForm.tsx, PartnerNotesPage.module.css}`, test cạnh file

**Interfaces:**
- Tiêu đề "Về người ấy". Dòng nhắc: "Chỉ mình bạn thấy những ghi chú này, kể cả khi đã liên kết."
- **Ngày sinh của người ấy:** ô "Ngày" (1-31), chọn "Tháng" (1-12), ô "Năm (không bắt buộc)"; nút "Lưu" và "Xóa". Lỗi `invalid_date`: "Ngày này không có thật, bạn kiểm tra lại nhé."; `year_out_of_range`: "Năm sinh chưa hợp lệ."
- **Ghi chú:** ô "Thêm ghi chú" (placeholder "Ví dụ: Thích đồ ngọt, dị ứng tôm"), tối đa 500 ký tự, Enter hoặc nút "Thêm" để lưu. Mỗi ghi chú có "Sửa" (sửa tại chỗ, "Lưu"/"Thôi") và "Xóa" (hỏi "Xóa ghi chú này?"). `limit_reached`: "Bạn đã có 100 ghi chú rồi. Xóa bớt rồi thêm nhé." Danh sách trống: "Chưa có ghi chú nào."
- Không hiện thẻ hay kết quả phân tích.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('adds a note with Enter and shows it in the list')
test('edits and deletes a note after confirmation')
test('saves a birthday without a year')
test('shows the invalid_date message from the server')
test('shows the limit_reached message')
test('with ?from=update shows a link to the wish list')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add partner notes page`

---

## Task 14: Frontend: trang mong muốn

**Files:**
- Create: `features/wishes/{WishesPage.tsx, WishesPage.module.css}`, test cạnh file

**Interfaces:**
- Tiêu đề "Mong muốn của mình". Dòng nhắc (P27): "Người ấy không bao giờ thấy danh sách này. Mèo chỉ chọn sẵn một món hợp ngân sách cho người ấy."
- **Một** ô một dòng (`<input>`, `maxLength=200`), placeholder "Ví dụ: Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k", Enter hoặc "Lưu" để lưu ngay; không có bước xem trước và không có trường nào khác (spec §2, §6.4).
- Mỗi dòng có "Sửa" và "Xóa" như trang ghi chú. `limit_reached`: "Bạn đã có 100 mong muốn rồi. Xóa bớt rồi thêm nhé." Trống: "Chưa có mong muốn nào. Bạn muốn được tặng gì?"

- [ ] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('the add form has exactly one text input')
test('saving a wish shows it immediately with no analysis preview')
test('edits and deletes a wish')
test('shows the limit_reached message')
```

- [ ] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [ ] **Step 3: Commit:** `feat(frontend): add one-line wish list page`

---

## Task 15: Frontend: mèo bản tạm hỏi về ghi chú

**Files:**
- Create: `features/cat/{CatBubble.tsx, NotePromptCat.tsx, cat-placeholder.svg, CatBubble.module.css}`, test cạnh file
- Modify: `features/home/HomePage.tsx`

**Interfaces:**
- `CatBubble({ children, actions })`: ảnh `cat-placeholder.svg` rộng 96px, `image-rendering: pixelated`, `position: fixed`, ló từ mép trái ở khoảng 25% chiều cao, nghiêng 25°. Khung nói viền đậm, dòng đầu luôn là **"Bạn có biết?"** (spec §6.7). Bấm vào khung (ngoài nút) thì thu gọn chỉ còn mèo; bấm mèo thì mở lại. Có `role="dialog"` và `aria-label="Mèo hỏi"`. Trên màn hình 375px, mèo và khung không chiếm quá khoảng 1/3 chiều rộng khi thu gọn.
- `NotePromptCat` (chỉ ở trang chủ): đọc `['note-prompts']`, hiện câu hỏi đầu tiên.
  - **refresh:** "Bạn vừa hủy liên kết. Bạn có muốn làm mới ghi chú không?" [Có, làm mới] [Không, giữ nguyên].
    - "Có" → bước hai: "Làm mới sẽ xóa vĩnh viễn toàn bộ 'Về người ấy' và danh sách mong muốn của bạn. Không hoàn tác được đâu nhé." [Xóa hết] [Thôi, giữ lại]. "Thôi" quay lại bước một, chưa gọi API.
    - "Xóa hết" → `answerNotePrompt('refresh', true)`, rồi "Xong rồi! Ghi chú của bạn đã được làm mới." và làm mới `['partner-notes']`, `['wishes']`, `['note-prompts']`.
    - "Không" → `answerNotePrompt('refresh', false)`.
  - **update:** "Bạn vừa liên kết với người mới. Bạn có muốn cập nhật ghi chú không?" [Có] [Không]. "Có" → `answerNotePrompt('update', true)` rồi mở `/partner-notes?from=update`; trang này khi có `from=update` hiện dòng "Xem lại cả danh sách mong muốn của bạn nhé" kèm link `/wishes` (P25). "Không" → `answerNotePrompt('update', false)`. Trả lời xong thì làm mới `['note-prompts']`.
  - Lỗi khi gọi API: "Mèo chưa làm được, bạn thử lại nhé." và giữ nguyên câu hỏi.

- [ ] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('no cat when there is no pending prompt')
test('bubble always starts with Bạn có biết?')
test('refresh yes needs a second confirmation before calling the api')
test('refresh second step Thôi goes back without calling the api')
test('refresh confirmed calls answer with accept true and shows the done message')
test('update yes answers and navigates to partner notes with a link to wishes')
test('update no answers with accept false and hides the cat')
test('tapping the bubble collapses it and tapping the cat reopens it')
test('refresh is shown before update when both are pending')
```

- [ ] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [ ] **Step 3: Commit:** `feat(frontend): add placeholder cat asking to refresh or update notes`

---

## Task 16: Frontend: trang quản trị từ điển

**Files:**
- Create: `features/admin/{KeywordsPage.tsx, UnrecognizedKeywordsPage.tsx, KeywordForm.tsx, *.module.css}`, test cạnh file

**Interfaces:**
- `KeywordsPage` (`/admin/keywords`): bộ lọc nhóm (Tất cả, Món quà, Ngữ cảnh, Mức độ muốn, Phủ định, Từ bỏ qua, Teencode), ô tìm, bảng (cụm, nhóm, tên món, thẻ, thay bằng), phân trang "Trang trước"/"Trang sau". Nút "Thêm từ khóa" mở `KeywordForm`: chọn nhóm; ô "Cụm từ"; "Tên món" chỉ hiện với Món quà; "Thẻ" (cách nhau bằng dấu phẩy) chỉ với Món quà và Ngữ cảnh; "Thay bằng" chỉ với Teencode. Sửa dùng cùng form. Xóa hỏi "Xóa từ khóa này?". `keyword_exists`: "Từ khóa này đã có trong nhóm."; lỗi trường theo mã của Task 2.
- `UnrecognizedKeywordsPage` (`/admin/unrecognized-keywords`): giải thích "Các cụm từ người dùng hay viết mà từ điển chưa biết. Chỉ hiện cụm có từ 3 người trở lên, không kèm câu gốc." Bảng (cụm, số người), nút "Thêm vào từ điển" (mở `KeywordForm` điền sẵn cụm), "Bỏ qua" và "Không bao giờ hiện lại" (thêm cụm vào nhóm Từ bỏ qua). Dưới nút "Bỏ qua" có chú thích nhỏ: "Cụm này có thể hiện lại nếu lại có 3 người viết." (P15)

- [ ] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('form shows gift name only for gift and replacement only for alias')
test('creating a keyword refreshes the list')
test('shows keyword_exists message')
test('filtering by kind sends the kind parameter')
test('add to dictionary prefills the phrase')
test('dismiss removes the row')
test('never show again adds the phrase as a stopword')
```

- [ ] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck, build.
- [ ] **Step 3: Commit:** `feat(frontend): add admin keyword dictionary pages`

---

## Task 17: Kiểm tra toàn bộ, tài liệu và review

**Files:**
- Modify: `README.md` (biến `KEYWORD_USER_SECRET`, trang mới), `.claude/CLAUDE.md` (§0.2 trạng thái: kế hoạch 2 đã làm xong trên nhánh `feat/plan-2-couples-notes-wishes`), `docs/DECISIONS.md` (quyết định phát sinh nếu có), lộ trình (đánh dấu kế hoạch 2 đã viết chi tiết)

- [ ] **Step 1:** Chạy đủ kiểm tra backend (`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo check`, `cargo test`, `cargo build`, `cargo sqlx prepare --check`) và frontend (`npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test`, `npm run build`). Kiểm tra `cargo tree -d` và `npm ls` không khác `main`. Ghi output; lệnh nào lỗi thì báo nguyên văn.
- [ ] **Step 2: Kiểm tra tay** ở khung 375×812, với hai trình duyệt (hoặc một cửa sổ ẩn danh) cho An và Bình:
  1. An tạo mã, sao chép link. Bình mở link khi chưa đăng nhập → đăng nhập → thấy mã, bấm "Liên kết" → cả hai thấy email của nhau.
  2. Bình nhập ngày bắt đầu yêu nhau; An tải lại trang thấy ngày đó.
  3. An ghi mong muốn bằng câu không dấu `"mun nen thom tam 300k"` và một ghi chú; Bình không thấy gì của An ở bất kỳ trang nào.
  4. An hủy liên kết. Mèo hỏi An ngay; Bình tải lại trang chủ cũng thấy mèo hỏi. An chọn "Có, làm mới" → "Xóa hết": ghi chú và mong muốn của An mất, của Bình còn.
  5. Bình liên kết với Chi (lần đầu của Chi): chỉ Bình thấy câu "cập nhật ghi chú".
  6. Admin thêm từ khóa mới, rồi kiểm tra bằng `cargo test` hoặc thao tác ở bước 3 rằng câu cũ được hiểu theo từ khóa mới.
  7. Ba tài khoản cùng ghi một cụm lạ; trang "Từ khóa chưa nhận ra" hiện cụm đó với 3 người. Một câu riêng của một người không hiện.
- [ ] **Step 3:** Nhờ subagent `code-reviewer` review toàn bộ nhánh, chú trọng: mọi truy vấn ghi chú/mong muốn lọc theo người đang đăng nhập, transaction liên kết và làm mới, giới hạn nhập mã, việc không log câu của người dùng, và việc danh sách từ chưa nhận ra không thể ghép lại câu. Sửa lỗi tìm được, kèm test.
- [ ] **Step 4: Commit** (khi được đồng ý): `docs: record plan 2 state and run instructions`
- [ ] **Step 5:** Báo cáo chủ dự án theo mẫu global CLAUDE.md §14. Hỏi có push hoặc mở PR không, và có bắt đầu viết kế hoạch 3 không.

---

## Phụ lục A: Từ điển khởi đầu (seed, P20)

Đây là bộ nhỏ để chạy thử và test; chủ dự án soạn bộ đầy đủ sau. Thẻ viết thường, có dấu.

**gift** (cụm → tên món: thẻ): nến thơm → Nến thơm: thư giãn, mùi hương · tinh dầu → Tinh dầu: thư giãn, mùi hương · son → Son: làm đẹp · son môi → Son: làm đẹp · nước hoa → Nước hoa: làm đẹp, mùi hương · hoa → Hoa: lãng mạn · bó hoa → Hoa: lãng mạn · gấu bông → Gấu bông: dễ thương · thú bông → Gấu bông: dễ thương · sách → Sách: đọc sách · tai nghe → Tai nghe: công nghệ, âm nhạc · đồng hồ → Đồng hồ: phụ kiện · vòng tay → Vòng tay: phụ kiện · dây chuyền → Dây chuyền: phụ kiện · túi xách → Túi xách: thời trang · áo → Áo: thời trang · giày → Giày: thời trang · socola → Socola: đồ ngọt · chocolate → Socola: đồ ngọt · bánh kem → Bánh kem: đồ ngọt · trà → Trà: thư giãn · cây cảnh → Cây cảnh: thiên nhiên · máy ảnh → Máy ảnh: chụp ảnh, công nghệ · album ảnh → Album ảnh: kỷ niệm, handmade · thiệp → Thiệp: handmade, lãng mạn · khăn len → Khăn len: handmade.

**context** (cụm: thẻ): mệt: thư giãn · stress: thư giãn · căng thẳng: thư giãn · thư giãn: thư giãn · handmade: handmade · tự làm: handmade · đọc sách: đọc sách · đồ ngọt: đồ ngọt · ngọt: đồ ngọt · ngoài trời: ngoài trời · cắm trại: ngoài trời · du lịch: du lịch · nấu ăn: nấu ăn · chụp ảnh: chụp ảnh · âm nhạc: âm nhạc · nghe nhạc: âm nhạc · cà phê: cà phê · lãng mạn: lãng mạn · dễ thương: dễ thương · mùi hương: mùi hương.

**intensity:** rất muốn · ước gì · ước · mê · thèm · cực thích · siêu thích · muốn lắm · thích lắm.

**negation:** không · chẳng · chả · đừng · ghét · không thích · không muốn · chẳng thích · không cần · sợ · dị ứng · chả cần · chẳng cần (thêm theo DECISIONS #24).

**stopword:** mua · tặng · cần · bị · nhưng · chứ · rất · vậy · tớ · người yêu (thêm theo DECISIONS #24) · mình · tôi · em · anh · người ấy · muốn · thích · có · một · cái · hộp · chai · tầm · khoảng · cho · được · quá · nha · nhé · là · và · hoặc · với · của · những · các · dạo này · gần đây · lắm · rồi · nữa · cũng · thì · mà · nè · ạ · đi · ra · nào · gì.

**alias** (teencode → thay bằng): mún → muốn · mìn → mình · dc → được · đc → được · ko → không · k → không · kh → không · hok → không · khum → không · thik → thích · iu → yêu · cx → cũng · ny → người yêu · j → gì · z → vậy.

## Phụ lục B: Việc cố ý để lại cho kế hoạch sau

- Hủy liên kết thì hủy buổi hẹn chưa diễn ra: kế hoạch 3 (lộ trình).
- Tên người ấy trên thanh chat chọn địa điểm: kế hoạch 3 quyết định (P24).
- Giá dự phòng khi câu không có giá (giá trung bình của loại quà trong kho quà): kế hoạch 4 (P18).
- Làm mới ghi chú xóa cả lịch sử "đã gợi ý": kế hoạch 4 (P25).
- Mèo bản hoàn chỉnh (sprite của họa sĩ, khung hình động): kế hoạch 4 (P26).
- Xem trước "bạn sắp liên kết với ai" trước khi bấm "Liên kết": không làm ở bản đầu (ngoài phạm vi, có thể đề xuất sau).
