# Kế hoạch 4: Quà, dịp tặng, chú mèo — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Nếu plugin Superpowers không có, chạy cùng mô hình bằng tay như `docs/DECISIONS.md` #10 (addendum).

**Goal:** Quản trị viên nhập kho ý tưởng quà. Hệ thống tính các **dịp tặng quà** của từng người (ngày lễ, Thất tịch theo bảng 2026-2035, ngày lễ theo giới tính, sinh nhật người ấy, ngày kỷ niệm, buổi hẹn). Mèo pixel **nhắc trước 7 ngày và 3 ngày**, **hỏi ngân sách quà**, **gợi ý quà ngẫu nhiên tối đa 3 lần** cho mỗi buổi hẹn và **trả lời khi người dùng tự hỏi**. Quà được chọn theo bảng điểm spec §7.4, có phương án dự phòng là kho ý tưởng quà, có lịch sử "đã gợi ý". Người tặng không bao giờ thấy câu gốc của người nhận; người nhận không bao giờ biết mong muốn nào đã được gợi ý. Mèo pixel có sprite, vài khung hình động và khung nói thu gọn được.

**Architecture:**
- Thêm module `gifts` vào modular monolith (`.claude/CLAUDE.md` §3.1), cùng route quản trị kho quà trong `admin`.
- Ba dịch vụ thuần trong `gifts::domain::services`, không phụ thuộc DB, HTTP hay tokio, nhận `now`/ngày làm tham số nên test được từng mốc ngày bằng đồng hồ giả:
  - `calendar`: các dịp sắp tới của một người (spec §7.3);
  - `cat_timing`: khi nào mèo nhắc, khi nào mèo gợi ý ngẫu nhiên (3 đoạn thời gian);
  - `selection`: chọn quà theo §7.4.
- Mèo không tự "đẩy" gì: mỗi lần người dùng mở trang chủ hoặc trang buổi hẹn, frontend gọi `POST /api/v1/cat/next` và server quyết định có hiện bong bóng nào không (spec §7.3: "tính dịp sắp tới ngay khi người dùng mở app", không có tác vụ nền nhắc quà).
- Quyền riêng tư kiểm tra ở tầng Application: mong muốn của người nhận chỉ được đọc qua một use case nhận **người tặng** và tự kiểm tra hai người đang liên kết (lộ trình, ghi chú review kế hoạch 2). Không phản hồi nào chứa câu gốc, id mong muốn hay nguồn gốc gợi ý. Thao tác quà không phát sự kiện WebSocket nào.

**Tech Stack:** giữ nguyên kế hoạch 1-3 (`.claude/CLAUDE.md` §2.4). **Không thêm phụ thuộc mới** (P64).

**Spec:** `docs/superpowers/specs/2026-11-23-datenaow-design.md` §2, §5, §6.2 (lịch sử "đã gợi ý" khi làm mới ghi chú), §6.4, §6.5, §6.7, §6.8 (kho quà), §7.2 bước 5, §7.3, §7.4, §8, §9. Lộ trình: `docs/superpowers/plans/2026-11-25-datenaow-roadmap.md`, mục "Kế hoạch 4". Việc kế hoạch 3 để lại: Phụ lục B của kế hoạch 3.

**Review:** subagent `reviewer` đã review bản nháp ngày 2026-12-12, có đối chiếu code thật (0 lỗi chặn, 11 lỗi quan trọng, 17 lỗi nhỏ). Bản này đã sửa hết: test quét quyền riêng tư dời ngày dò của buổi hẹn bất ngờ khỏi ngày lễ và có danh sách riêng cho các route gửi mã dịp trong body; ô ngân sách đọc được "500k", "1tr" bằng hàm mới; làm mới ghi chú chỉ xóa lịch sử của cặp cũ; việc dọn dịp cũ là một vòng lặp riêng trong `main.rs` (không để `date_plans` gọi `gifts`); trọng số §7.4 đọc từ biến môi trường như kế hoạch 3; lý do mặc định khi món không được cộng điểm; các đoạn gợi ý ngẫu nhiên kết thúc ở giờ hẹn (sửa đổi spec, P51); mèo luôn hiện thu gọn để bấm hỏi bất cứ lúc nào; chặn gọi `POST /cat/next` hai lần dưới `StrictMode`; mô tả rủi ro O13 đúng với giới hạn thật; luật cố định khi một ngày có hai buổi hẹn; ngày dịp không bao giờ nằm trong URL.

**Trạng thái:** chủ dự án đã trả lời O9-O13 theo phương án Claude khuyên (2026-12-12) và duyệt cả bảng P49-P66 (2026-12-13, "Duyệt cả bảng"), kể cả sửa đổi spec §7.3 ở P51 và mở rộng #39 ở P62. Task 0 Step 2 ghi chúng vào `docs/DECISIONS.md` (#50 trở đi).

---

## Cách đọc kế hoạch này

- **Quyết định của chủ dự án**, không bàn lại: spec đã duyệt, `.claude/CLAUDE.md`, và `docs/DECISIONS.md` từ #1 đến #49. Riêng cho kế hoạch này: ngân sách quà của buổi hẹn là của từng người, lưu ở `date_plan_gift_budgets` (#37 P32); buổi hẹn bất ngờ chỉ người tạo thấy (#37 P31); "Về người ấy" và mong muốn chỉ chủ của chúng thấy, người tặng chỉ nhận một gợi ý đã chọn sẵn (`.claude/CLAUDE.md` §0.3); bốn nút và tần suất "tối đa 3 lần" (#3).
- **Câu hỏi cho chủ dự án (O9-O13):** những chỗ chỉ chủ dự án quyết được. Mỗi câu có phương án Claude khuyên. Kế hoạch viết theo phương án được khuyên; nếu bạn chọn khác, task nào phải sửa được ghi ngay trong câu hỏi.
- **Đề xuất của Claude (P49-P66):** những gì spec để ngỏ (spec §9) hoặc không nói tới. Duyệt kế hoạch tức là duyệt các đề xuất này. Chúng được ghi vào `docs/DECISIONS.md` (#50 trở đi) ngay khi được duyệt (Task 0).
- Mã code viết bằng tiếng Anh. Chữ trên giao diện viết bằng tiếng Việt, ghi sẵn trong từng task; mọi câu thoại của mèo là **Claude tự soạn**, bạn duyệt cùng kế hoạch (P55).

## Câu hỏi cần chủ dự án trả lời

| Mã | Câu hỏi | Các lựa chọn | Claude khuyên |
|---|---|---|---|
| **O9** | **Nhánh làm kế hoạch 4.** Kế hoạch 3 đang ở PR #4, chưa merge. Kế hoạch 4 sửa `couples` (làm mới ghi chú, hủy liên kết), `date_plans` và `wishes`. | (a) Chờ PR #4 merge vào `main`, rồi tách `feat/plan-4-gifts-occasions-cat` từ `main`. (b) Tách ngay từ `feat/plan-3-places-date-plans`, sau này rebase lên `main`. | **(a)**, giống O4 (#32): kế hoạch 4 sửa code của kế hoạch 3, nên tách từ `main` đã có kế hoạch 3 tránh rebase có xung đột. Nếu PR #4 phải sửa thêm sau review, (b) sẽ phải rebase theo. Chọn (b) thì Task 0 Step 1 đổi điểm tách. **Chủ dự án đã chọn (a) trong chat ngày 2026-12-12.** |
| **O10** | **Hình mèo.** Spec §6.7: "Hình vẽ cuối cùng do họa sĩ pixel làm". Hiện chỉ có `cat-placeholder.svg` (P26). | (a) **Claude vẽ sprite tạm** bằng SVG từng ô pixel (lưới 32×32, phóng 3 lần thành 96 px), 4 khung: ló ra, giơ ngón trỏ, chớp mắt, đứng yên. Định dạng tệp cố định (P57) để sau này họa sĩ thay đúng tệp, không sửa code. (b) Chờ bạn gửi sprite của họa sĩ trước Task 10. (c) Giữ hình tạm hiện tại, chỉ làm hiệu ứng ló ra. | **(a)**: không chặn tiến độ; hợp đồng tệp (kích thước khung, thứ tự khung) giúp thay hình sau này chỉ là thay một tệp. Chọn (b) thì Task 10 chờ tệp của bạn; (c) bỏ phần khung hình động của Task 10 (lộ trình yêu cầu "vài khung hình động", nên (c) là bớt phạm vi). **Chủ dự án đã chọn (a) trong chat ngày 2026-12-12.** |
| **O11** | **Nhắc ngày lễ cho người chưa liên kết.** Spec §7.3 liệt kê "ngày lễ của cặp đôi" nhưng không nói người chưa liên kết có được nhắc không. App cũng dành cho "người mới quen chưa dùng app" (spec §6.3). | (a) Nhắc mọi người. (b) **Nhắc người đang liên kết, hoặc người đã có ít nhất một ghi chú "Về người ấy" hay ngày sinh người ấy.** (c) Chỉ nhắc người đang liên kết. | **(b)**: người có ghi chú về ai đó là đang để ý một người, nên nhắc Valentine là có ích; người vừa đăng ký chưa ghi gì thì không bị mèo làm phiền. Ví dụ: Chi chưa liên kết, có ghi chú "Anh ấy thích cà phê" → được nhắc 14/2. Sinh nhật luôn được nhắc khi có ngày sinh người ấy; ngày kỷ niệm chỉ khi đang liên kết (cả ba lựa chọn đều giữ hai điều này). Chọn khác thì sửa một hàm `eligible_for_holidays` ở Task 1. **Chủ dự án đã chọn (b) trong chat ngày 2026-12-12.** |
| **O12** | **Luật giới tính khi người dùng tự hỏi.** Spec §7.3: "8/3 và 20/10 chỉ gợi ý cho tài khoản Nam; 19/11 chỉ cho tài khoản Nữ". Rõ với lời nhắc; chưa rõ với danh sách "dịp nào?" khi người dùng tự bấm "Gợi ý quà". | (a) **Lời nhắc theo luật giới tính; danh sách tự chọn hiện mọi ngày lễ.** (b) Cả hai theo luật giới tính. | **(a)**: người dùng đã tự chủ động hỏi, nên không giấu bớt lựa chọn. Ví dụ: tài khoản Nữ muốn tặng quà 19/11 thì được nhắc; muốn tự tìm quà 20/10 (ví dụ cặp đồng giới) vẫn chọn được trong danh sách. Chọn (b) thì `GET /gifts/occasions` lọc theo cùng hàm của lời nhắc (Task 6). **Chủ dự án đã chọn (a) trong chat ngày 2026-12-12.** |
| **O13** | **Rủi ro còn lại: người tặng dò ra danh sách mong muốn.** Người tặng có thể hỏi gợi ý nhiều lần với các ngân sách khác nhau và bấm "Gợi ý khác" liên tục để biết **tên món** (không phải câu gốc) trong mong muốn của người ấy, và khoảng giá của từng món. Đây là bản chất của tính năng: người tặng phải nhận được món từ mong muốn. | (a) **Chấp nhận**, chỉ kèm giới hạn **30 lần gợi ý mỗi 10 phút mỗi người** (P60). Mỗi lượt "Gợi ý khác" đi qua tối đa 10 món, nhưng con số này **không chặn dò**: hỏi lại từ đầu, đổi ngân sách hay sang dịp khác (mỗi ngày "date thường" là một dịp mới) đều bắt đầu lại. Thực tế: tối đa khoảng 180 món mỗi giờ. (b) Chặn chặt hơn: mỗi người tối đa 20 lần gợi ý mỗi ngày (thêm một giới hạn theo ngày). (c) Không cho đổi ngân sách sau khi đã có gợi ý trong một dịp. | **(a)**: người nhận vẫn không biết món nào được gợi ý, câu gốc không bao giờ lộ; danh sách mong muốn tối đa 100 dòng (P21), nên giới hạn nào cũng chỉ làm chậm chứ không chặn hẳn được người cố tình dò. (b) có thể chặn cả người dùng thật đang phân vân. (c) gây khó chịu khi người dùng nhập nhầm ngân sách. Giống #38, bạn cần **chấp nhận rõ** rủi ro này nếu chọn (a). **Chủ dự án đã chọn (a), tức chấp nhận rõ rủi ro này, trong chat ngày 2026-12-12.** |

## Đề xuất cần duyệt cùng kế hoạch

Bạn có thể đồng ý cả bảng hoặc phản đối từng mục. Mục nào bị từ chối thì mình sửa kế hoạch rồi trình lại phần đó.

### Nhóm A: ảnh hưởng tới người dùng

| Mã | Đề xuất | Lý do / ví dụ | Nếu bạn không đồng ý |
|---|---|---|---|
| **P49** | **Lịch các dịp** (spec §7.3). Mỗi dịp có một **mã** (`occasion key`) gồm loại và ngày, ví dụ `valentine-2027-02-14`, `birthday-2027-05-03`, `anniversary-2027-06-01`, `plan-{id}` (buổi hẹn), `casual-2026-12-12` ("date thường", xem P52). Ngày lễ cố định: `valentine` 14/2, `white_valentine` 14/3, `womens_day` 8/3, `vn_womens_day` 20/10, `mens_day` 19/11, `christmas` **24/12** (một dịp duy nhất cho 24 và 25/12: nhắc tính tới 24/12, buổi hẹn ngày 24 hoặc 25 đều tính là "đã chuẩn bị"), `qixi` (Thất tịch) theo **bảng nhập sẵn 2026-2035** (Phụ lục A; sau 2035 không có Thất tịch cho tới khi bảng được nối dài). **Sinh nhật** lấy từ ngày sinh trong "Về người ấy" **của chính người tặng** (có cả khi chưa liên kết); sinh nhật 29/2 rơi vào năm không nhuận thì tính 28/2. **Ngày kỷ niệm** lấy từ `couples.anniversary_on` của cặp **đang liên kết**, mỗi năm một lần, bắt đầu từ năm sau ngày bắt đầu yêu (29/2 → 28/2 như trên). Mọi ngày tính theo **giờ Việt Nam**. **Luật giới tính** áp cho lời nhắc: `womens_day`, `vn_womens_day` chỉ cho Nam; `mens_day` chỉ cho Nữ; Khác, Không muốn nói hoặc chưa chọn → cả ba (spec §7.3). Ai được nhắc ngày lễ theo O11. Nếu một buổi hẹn rơi đúng ngày của một dịp lịch, gợi ý quà cho dịp đó **đi theo buổi hẹn** (ngân sách của buổi hẹn, tiêu chí "hợp với dịp" của ngày lễ đó), để không có hai ngân sách cho cùng một tối. Có từ hai buổi hẹn trùng ngày (ví dụ buổi hẹn bất ngờ của mình và buổi hẹn cùng chọn người ấy tạo): luôn chọn buổi có **giờ bắt đầu sớm nhất, rồi theo id**, ở mọi chỗ (lời nhắc, danh sách dịp, ngân sách, gợi ý). | Ví dụ: An (Nam) đã ghi sinh nhật Bình 03/05. Ngày 26/04/2027 An mở app → mèo nhắc "Còn 7 ngày nữa là sinh nhật người ấy". Bình (Nữ) không bao giờ được nhắc 8/3 và 20/10, nhưng được nhắc 19/11. Mã dịp có ngày nên một dịp năm nay và năm sau là hai dịp khác nhau (trạng thái "đã nhắc", "bấm Không" không mang sang năm sau). | Gộp 24 và 25/12 thành hai dịp; tính 29/2 thành 1/3. |
| **P50** | **"Đã chuẩn bị" và lịch nhắc** (spec §7.3). **Đã chuẩn bị** = có ít nhất một buổi hẹn **mình thấy được**, chưa hủy, chưa qua, có ngày bắt đầu (giờ VN) trùng ngày của dịp; **hoặc** đã nhập ngân sách quà cho dịp đó. Buổi hẹn bất ngờ của người kia không tính (mình không thấy nó, nên cũng không lộ). **Nhắc sớm**: hiện **một lần** ở lần mở app đầu tiên trong các ngày **T-7 đến T-4**, chỉ khi chưa chuẩn bị và chưa bấm "Không": "Còn {n} ngày nữa là {dịp}, bạn muốn chuẩn bị gì không?" với ba nút **Tạo buổi hẹn** (mở `/date-plans/new` với ngày điền sẵn, truyền qua state của router chứ không qua URL, vì ngày sinh không được nằm trong URL hay log, P59), **Gợi ý quà**, **Không** (từ đó không nhắc gì nữa cho dịp này). **Nhắc muộn**: một lần trong các ngày **T-3 đến T-1**. Đã chuẩn bị: "Còn {n} ngày nữa, bạn đã sẵn sàng cho buổi date chưa?" (chuẩn bị bằng buổi hẹn) hoặc "Còn {n} ngày nữa là {dịp}, bạn đã sẵn sàng chưa?" (chỉ có ngân sách), nút **Gợi ý quà**, **Sẵn sàng rồi**. Chưa chuẩn bị và chưa bấm "Không": "Chỉ còn {n} ngày nữa thôi, bạn chưa chuẩn bị gì nè!" với ba nút như nhắc sớm. Ngày T (chính ngày lễ) không nhắc. `{n}` là số ngày thật còn lại, nên mở app lần đầu ở T-5 thì mèo nói "Còn 5 ngày nữa". Lời nhắc được tính là **đã hiện** ngay khi server trả về (người dùng thu gọn bong bóng cũng không hiện lại). Buổi hẹn bản thân nó **không** có lời nhắc 7/3 ngày (đã có ngày thì đã chuẩn bị); buổi hẹn có gợi ý ngẫu nhiên (P51). | Spec nói "7 ngày" và "3 ngày" nhưng người dùng không mở app đúng ngày đó; dùng khoảng ngày để không bỏ lỡ. Ví dụ: Valentine 14/2. An mở app 9/2 (T-5), chưa chuẩn bị → "Còn 5 ngày nữa là Valentine…". An bấm "Gợi ý quà", nhập ngân sách 500k → đã chuẩn bị. Ngày 12/2 (T-2) An mở app → "Còn 2 ngày nữa là Valentine, bạn đã sẵn sàng chưa?". | Nhắc đúng ngày T-7 và T-3 (bỏ lỡ nếu không mở app hôm đó); cho nhắc cả ngày T. |
| **P51** | **Gợi ý quà ngẫu nhiên cho buổi hẹn** (spec §7.3, #3). Áp cho mọi buổi hẹn sắp tới mà người dùng thấy (buổi hẹn cùng chọn: **mỗi người một lịch riêng**, mỗi người gợi ý quà cho người kia; buổi hẹn bất ngờ: chỉ người tạo). Khoảng thời gian = từ lúc tạo buổi hẹn (`date_plans.created_at`) tới **giờ hẹn** (`starts_at`), chia **3 đoạn bằng nhau**. **Sửa đổi spec §7.3** ("cho đến hết ngày diễn ra"): từ giờ hẹn buổi hẹn đã thành lịch sử và không sửa được ngân sách nữa (#37 P31), nên phần sau giờ hẹn không dùng được; nếu giữ "hết ngày" thì đoạn thứ 3 có thể rơi một phần sau giờ hẹn và lần gợi ý thứ 3 mất hẳn (khoảng 11% với ví dụ bên phải). Thời điểm ngẫu nhiên của đoạn `i` = đầu đoạn + `f × độ dài đoạn`, với `f` lấy từ 8 byte đầu của `SHA-256("gift-window" ‖ plan_id ‖ user_id ‖ i)` chia 2^64: **không cần lưu, không cần bộ sinh ngẫu nhiên**, mỗi người mỗi buổi hẹn có thời điểm riêng và test tính lại được. Mèo hiện ở lần mở app đầu tiên **sau** thời điểm đó **nếu vẫn còn trong đoạn**; đoạn bị bỏ lỡ thì bỏ qua. Thêm điều kiện: tối đa 3 lần mỗi buổi hẹn, tối đa 1 lần mỗi ngày (giờ VN) mỗi buổi hẹn, và **dừng hẳn** khi người dùng đã bấm "Chốt món này", "Mình tự lo quà rồi" hoặc "Không tặng quà lần này". Đổi giờ hẹn thì đoạn được tính lại theo giờ mới; các đoạn đã qua không mở lại (DB lưu "đoạn kế tiếp được phép", không lưu số lần). Lần hiện đầu tiên mà buổi hẹn **chưa có ngân sách quà của mình** thì mèo hỏi ngân sách trước (P53), lưu vào `date_plan_gift_budgets` qua use case có sẵn của `date_plans` (không phát sự kiện WebSocket, #37 P42). | Ví dụ spec: tạo hẹn 8:00 thứ 2 cho 19:00 thứ 7 → 131 giờ, mỗi đoạn ≈ 44 giờ; mèo hiện một lần trong mỗi đoạn. Tạo hẹn lúc 10:00 cho 19:00 cùng ngày: ba đoạn đều trong một ngày → tối đa 1 lần. Băm theo `user_id` nên An và Bình (cùng một buổi hẹn) không thấy mèo cùng lúc, và không ai suy ra được lịch của người kia. | Giữ đúng spec ("tới hết ngày diễn ra") và chấp nhận lần thứ 3 đôi khi mất; lưu thời điểm ngẫu nhiên vào DB (thêm cột, khó test hơn); đổi số đoạn. |
| **P52** | **Người dùng tự hỏi gợi ý quà** (spec §7.3). Nút **"Gợi ý quà"** trên trang chủ và trang buổi hẹn. Spec cho "bấm vào mèo bất cứ lúc nào", nên từ kế hoạch này mèo **luôn hiện ở dạng thu gọn** (chỉ con mèo, 96 px) trên trang chủ và trang buổi hẹn, kể cả khi không có gì để nói; chạm vào mèo khi không có bong bóng nào đang chờ thì mở luồng này (kế hoạch 2 chỉ cho mèo hiện khi có câu hỏi, P26). **Trên trang buổi hẹn**: đi thẳng vào dịp của buổi hẹn đó, không hỏi lại. **Trên trang chủ**: "Quà này cho dịp lễ hay đi date thường?" [Dịp lễ] [Date thường]. **Dịp lễ** → danh sách các dịp lịch trong 365 ngày tới (ngày lễ theo O12, sinh nhật, ngày kỷ niệm), sắp theo ngày, mỗi dòng "Valentine · 14/02 · còn 64 ngày". **Date thường** → nếu có buổi hẹn sắp tới thì hiện danh sách buổi hẹn kèm dòng "Không gắn với buổi hẹn nào"; chọn buổi hẹn → dịp `plan-{id}`; không gắn → dịp `casual-{hôm nay}` (ngân sách chỉ dùng trong ngày hôm đó). Sau khi có dịp: chưa có ngân sách → hỏi ngân sách; có rồi → gợi ý ngay. Tự hỏi **luôn** làm lại từ món điểm cao nhất (P54), và dùng được cả khi dịp đã được "chốt" (bấm nút mới thì thay câu trả lời cũ). | Spec: "Đang ở trong một buổi hẹn hay một dịp cụ thể thì mèo không hỏi lại". Gắn "date thường" vào buổi hẹn có sẵn để không có hai ngân sách cho cùng một buổi. | Bỏ danh sách buổi hẹn trong "Date thường" (luôn hỏi ngân sách mới). |
| **P53** | **Bong bóng gợi ý và các nút** (spec §7.3, #3). **Hỏi ngân sách**: "Bạn định dành bao nhiêu cho quà {dịp} này?" kèm nút nhanh **200k**, **500k**, **1tr**, ô tự nhập (0-100 000 000 VND, như P32) và dòng "Chỉ mình bạn thấy". **Gợi ý**: câu thoại (P55) + bốn nút **Chốt món này**, **Gợi ý khác**, **Mình tự lo quà rồi**, **Không tặng quà lần này**. "Chốt món này" ghi món **đang hiện** vào lịch sử "đã gợi ý" (P54). "Gợi ý khác" hiện món điểm cao tiếp theo **chưa hiện trong dịp này**; hết món thì: "Mèo hết ý rồi. Bạn thử đổi ngân sách hoặc tự lo quà nhé." với nút **Đổi ngân sách**, **Mình tự lo quà rồi**, **Không tặng quà lần này**. Không có món nào vừa ngân sách: "Mèo chưa tìm được món nào vừa {ngân sách}. Bạn thử đổi ngân sách nhé." Bấm vào chữ trong bong bóng (hoặc Escape) thì thu gọn, như kế hoạch 2; thu gọn **không** tính là trả lời. | Lựa chọn của người dùng ("đã chốt", "tự lo", "không tặng") là trạng thái riêng của người đó, không bao giờ tới người kia. | Đổi các nút nhanh của ngân sách. |
| **P54** | **Chi tiết luật chọn quà §7.4** (Task 2). **Đầu vào**: ngân sách của dịp; dịp; mong muốn của **người ấy đang liên kết** (chưa liên kết → không có); thẻ "thích" và "không thích" rút từ "Về người ấy" **của chính người tặng**. **Ứng viên từ mong muốn**: mỗi món con của mỗi mong muốn (spec §7.2 bước 4) là một ứng viên; thẻ = thẻ của món ∪ thẻ ngữ cảnh của câu; giá = giá đọc được trong câu, nếu thiếu thì **giá trung bình của loại quà đó trong kho ý tưởng quà** (trung bình của `(min + max) / 2` các ý tưởng đang hiện có cùng `gift_type`, làm tròn tới 1 000 VND; spec §7.2 bước 5); vẫn không có giá → **loại** (không hứa được "vừa ngân sách"). **Bước 1**: giữ ứng viên có giá ≤ ngân sách. **Bước 2**: trùng thẻ "không thích" → loại; điểm = +3 nếu "rất muốn", +2 cho mỗi thẻ trùng thẻ "thích", +1 nếu hợp với dịp, +1 nếu giá ≥ 80% ngân sách, −3 nếu đã được chốt ở **dịp trước**. **Hợp với dịp**: với mong muốn, có ít nhất một ý tưởng quà đang hiện cùng `gift_type` mà danh sách "dịp phù hợp" chứa dịp này; với ý tưởng, cột "dịp phù hợp" của **chính ý tưởng đó** chứa dịp này; date thường thì bỏ tiêu chí. **Trọng số** cấu hình được (spec §7.4) bằng biến môi trường `GIFT_WEIGHT_VERY_WANTED`, `GIFT_WEIGHT_TAG`, `GIFT_WEIGHT_OCCASION`, `GIFT_WEIGHT_PRICE_FIT`, `GIFT_WEIGHT_REPEAT` (số nguyên 0-100, mặc định 3/2/1/1/3; `REPEAT` là số điểm bị trừ), giống `PLACE_WEIGHT_*` của kế hoạch 3. **Đã được chốt ở dịp trước**: lịch sử của **cùng người tặng, cùng cặp** (hoặc cùng là chưa liên kết) có món cùng **khóa món** ở một dịp khác dịp hiện tại. Khóa món = tên loại quà (`gift_name` của từ điển, hoặc `gift_type` của ý tưởng), hoặc `idea:{id}` khi ý tưởng không gắn loại; nên "Nến thơm" chốt từ mong muốn năm ngoái cũng trừ điểm "Nến thơm" từ kho năm nay. **Bước 3**: điểm cao nhất; bằng điểm thì giá gần ngân sách hơn; rồi theo tên, rồi theo khóa. **Dự phòng (bước 4)**: chưa liên kết, hoặc **không ứng viên mong muốn nào còn lại sau bước 1 và luật "không thích"** → chấm điểm kho ý tưởng quà (đang hiện) theo cùng cách, bỏ tiêu chí "rất muốn". Giá của ý tưởng: vừa ngân sách khi `giá min ≤ ngân sách`; "giá" dùng để tính +1 và xếp = `min(giá max, ngân sách)`; câu thoại hiện "tầm {min}-{min(max, ngân sách)}". **Gợi ý khác**: đi theo đúng thứ tự xếp hạng, bỏ món đã hiện trong dịp này; hết món mong muốn thì **đi tiếp sang kho ý tưởng** (xếp riêng như dự phòng); mỗi lượt tối đa 10 món (O13). Ngân sách 0 → không có món nào. | Ví dụ: ngân sách 500k, An ghi "Người ấy thích thư giãn". Mong muốn của Bình: "rất muốn nến thơm tầm 300k" → +3 (rất muốn) +2 (thư giãn) = 5; "muốn son 450k" → 450k ≥ 400k → +1 = 1. Mèo gợi ý nến thơm trước. Giả sử An đã "Chốt" nến thơm cho sinh nhật Bình; tới Valentine, nến thơm chỉ còn 5 − 3 = 2 điểm: son (1 điểm) vẫn xếp sau, nhưng một món 3 điểm sẽ lên trước nến thơm. Mỗi tiêu chí có một test unit với số tính tay. | Không đi tiếp sang kho ý tưởng sau khi hết mong muốn; giữ mong muốn không có giá. |
| **P55** | **Câu thoại của mèo** (spec §9 để lại; frontend ghép từ mã lý do, server không gửi câu). Dòng đầu luôn "Bạn có biết?" (spec §6.7). Lý do chính = tiêu chí cộng nhiều điểm nhất, bằng nhau thì theo thứ tự rất muốn > thẻ > dịp > giá; món không được cộng tiêu chí nào (ví dụ date thường, giá dưới 80% ngân sách, hoặc chỉ bị −3) dùng lý do **giá** làm mặc định. Mẫu câu: **rất muốn**: "Người ấy đang rất muốn có {món} đó. Tầm {giá} là vừa đẹp!" · **thẻ**: "Người ấy từng nói thích {thẻ}. {Món} tầm {giá} là vừa đẹp!" (đúng ví dụ spec §7.4) · **dịp**: "{Dịp} mà tặng {món} tầm {giá} là hợp lắm!" · **giá**: "{Món} tầm {giá} là vừa đẹp với ngân sách của bạn!". Tên dịp: Valentine, Valentine Trắng, ngày 8/3, ngày 20/10, ngày Quốc tế Nam giới, Giáng sinh, Thất tịch, sinh nhật người ấy, ngày kỷ niệm, buổi hẹn. Mọi câu chỉ dùng **tên món, tên thẻ, giá, tên dịp**, không bao giờ trích câu người nhận đã ghi (spec §7.4). | Câu thoại nằm ở frontend (giống câu nhắn nhanh P35), nên server chỉ trả mã và không có đường nào đưa chữ tự do ra ngoài. Bạn sửa câu nào cũng không cần sửa backend. | Sửa câu nào thì ghi lại câu đó. |
| **P56** | **Kho ý tưởng quà** (spec §6.8). Trường: tên 1-60 ký tự; **loại quà** không bắt buộc (`gift_type`: chọn trong danh sách tên loại quà của từ điển, ví dụ "Nến thơm"; dùng cho giá trung bình §7.2 bước 5 và tiêu chí "hợp với dịp" của mong muốn); giá min ≤ max (0 - 100 000 000 VND); tối đa 10 thẻ (dùng chung chữ thẻ với từ điển); "dịp phù hợp": chọn nhiều trong `valentine`, `white_valentine`, `womens_day`, `vn_womens_day`, `mens_day`, `christmas`, `qixi`, `birthday`, `anniversary`. Admin thêm, sửa, ẩn/hiện; **không xóa hẳn** (giống P39). Trang `/admin/gift-ideas` (thẻ chồng như #29), `/admin/gift-ideas/new`, `/admin/gift-ideas/:id`. Không seed bằng migration; có tệp `backend/seeds/dev_gift_ideas.sql` (15 ý tưởng "(mẫu)") nạp bằng tay như P47. | Ví dụ: ý tưởng "Hộp nến thơm handmade", loại "Nến thơm", 200k-400k, thẻ `thư giãn`, `handmade`, dịp `birthday`, `valentine`. Mong muốn "muốn nến thơm" (không ghi giá) → giá ước tính 300k; dịp Valentine → +1 "hợp với dịp". | Cho xóa hẳn ý tưởng. |
| **P57** | **Mèo pixel hoàn chỉnh** (spec §6.7, CLAUDE.md §18). Vị trí và cỡ giữ như kế hoạch 2 (ló chéo từ mép trái, nửa trên, nghiêng 25°, 96 px, `image-rendering: pixelated`). **Tệp sprite** (hợp đồng để họa sĩ thay sau, O10): `frontend/src/features/cat/cat-sprite.svg`, một hàng **4 khung 32×32** (họa sĩ giao `.png` cùng bố cục thì chỉ đổi đúng một dòng `import` trong `CatSprite.tsx`): 0 đứng yên, 1 chớp mắt, 2 giơ ngón trỏ ☝️, 3 ló ra (nửa thân). **Hiệu ứng** (CSS, không thư viện): khi có bong bóng mới, mèo trượt vào từ mép trái 400 ms `ease-out` dùng khung 3, rồi giơ tay (khung 2) suốt lúc bong bóng mở; khi thu gọn về khung 0, chớp mắt (khung 1, 150 ms) mỗi 4 giây; bong bóng hiện với `scale(0.9) → 1` 150 ms. Đổi khung bằng `background-position` + `steps()`. `prefers-reduced-motion`: không trượt, không chớp, chỉ đổi khung tĩnh. Mèo **luôn hiện thu gọn** trên trang chủ và trang buổi hẹn (P52). **Một bong bóng một lúc**, thứ tự ưu tiên: câu hỏi ghi chú của kế hoạch 2 > bong bóng từ `POST /cat/next`. **Nơi mèo hiện**: trang chủ (mọi loại bong bóng) và trang buổi hẹn (chỉ của buổi hẹn đó: hỏi ngân sách, gợi ý ngẫu nhiên, tự hỏi); mèo ẩn khi hộp thoại chọn chỗ (`PickOverlay`) đang mở. Mèo **không** gợi ý địa điểm (spec §6.7). | Spec: mèo nhỏ, một góc, không che màn hình (§2, §0.3). Một hàng 4 khung là bố cục sprite phổ biến nhất, họa sĩ quen làm. | Đổi thời gian hiệu ứng; thêm khung. |

### Nhóm B: quy ước kỹ thuật (người dùng không thấy)

| Mã | Đề xuất | Lý do / ví dụ |
|---|---|---|
| **P58** | **Bảng** (đầy đủ ở Task 3 và 5): `gift_ideas`; `gift_occasions` (trạng thái của **một người** với **một dịp**: ngân sách của dịp lịch, đã nhắc sớm/muộn, đã bấm "Không", câu trả lời quà, đoạn gợi ý ngẫu nhiên kế tiếp và ngày lần cuối, các khóa món đã hiện, món đang hiện); `gift_history` (lịch sử "đã chốt": người tặng, cặp, khóa món, dịp, thời điểm). Khóa chính `gift_occasions (user_id, occasion_key)`. Dịp của buổi hẹn có thêm cột `plan_id` khóa ngoại tới `date_plans` (`ON DELETE CASCADE`), và **không bao giờ có ngân sách** ở bảng này (`CHECK (plan_id IS NULL OR budget_vnd IS NULL)`): ngân sách buổi hẹn chỉ nằm ở `date_plan_gift_budgets` (#37 P32). Không có cột nào chứa câu của người dùng; khóa món là tên loại quà trong từ điển (do admin đặt). Giữ quy ước P1/P16 (`uuidv7()`, `TIMESTAMPTZ`, `CHECK` cho mọi giới hạn, tiền `BIGINT` VND). | Một chỗ duy nhất cho ngân sách buổi hẹn nên không bao giờ có hai số lệch nhau, và test quét quyền riêng tư của kế hoạch 3 vẫn bao trọn ngân sách buổi hẹn. |
| **P59** | **API.** `POST /api/v1/cat/next` (bong bóng tiếp theo, có thể ghi "đã hiện", nên là POST); `GET /api/v1/gifts/occasions` (danh sách dịp lịch cho P52); `PUT /api/v1/gifts/budget`, `POST /api/v1/gifts/suggestion`, `POST /api/v1/gifts/answer`; quản trị `…/admin/gift-ideas*` và `GET /api/v1/admin/gift-types`. **Mã dịp và ngày dịp luôn nằm trong body hoặc state của trang**, không bao giờ trong đường dẫn hay query (của API lẫn của trang frontend): mã sinh nhật chứa ngày sinh của người ấy, và log request (#30) cũng như log của reverse proxy ghi đường dẫn. Phản hồi gợi ý chỉ có `{"gift_name","price":{"min_vnd","max_vnd"},"reason":{"kind","tag"}}`: **không có id mong muốn, id ý tưởng, trường nguồn, điểm số**. Người tặng vẫn có thể *đoán* nguồn (lý do "rất muốn" chỉ có ở mong muốn; giá của mong muốn là một số, của ý tưởng là một khoảng). Điều này được chấp nhận: spec cho người tặng thấy món và lý do; điều phải giữ là người **nhận** không biết, và câu gốc không lộ. "Chốt món này" không gửi id món: server chốt **món đang hiện** của dịp đó (lưu trong `gift_occasions`), nên client không có id nào để dò. | Ví dụ: An gọi `POST /gifts/answer {"occasion":"plan-{id buổi hẹn bất ngờ của Bình}","answer":"chosen"}` → 404, giống mã không tồn tại. |
| **P60** | **Ghép module.** `gifts` gọi các module khác qua handler của tầng application (như P44), không đọc bảng của module khác bằng SQL: `couples` (`GetPartnerHandler`, `GetMyCoupleHandler` cho ngày kỷ niệm), `partner_notes` (`GetPartnerTagsHandler` với `author_id` = **người tặng**; handler nội bộ mới `GetPartnerFactsHandler`: ngày sinh người ấy và "đã có ghi chú hay chưa" cho O11, dùng `PartnerNoteRepository::count` đã có), `wishes` (**`GetWishesForGiverHandler` thay `GetAnalyzedWishesHandler`**: nhận `giver_id`, tự tìm người ấy đang liên kết qua `CoupleRepository::partner_of`, trả mong muốn đã phân tích của người ấy hoặc danh sách rỗng; không bao giờ trả `body`. `wishes::application` vì thế phụ thuộc trait `couples::domain::CoupleRepository`, trong khi hạ tầng `couples` đã gọi hạ tầng `wishes` (P29): hai chiều nằm ở hai tầng khác nhau, Rust biên dịch được, chấp nhận như `date_plans` ↔ `couples` ở P41), `date_plans` (handler nội bộ mới `ListGiftPlansHandler` và `GetGiftPlanHandler`: buổi hẹn mình thấy, kèm `created_at` và ngân sách quà **của mình**; dùng lại `SetGiftBudgetHandler`), `users` (`GetCurrentUserHandler` lấy giới tính), `text_analysis` (danh sách tên loại quà cho admin). Ngoại lệ có lý do: hàm hạ tầng `gifts::infrastructure::*_in_tx` được `couples` gọi trong transaction làm mới ghi chú và hủy liên kết (theo mẫu P29). `date_plans` **không** gọi `gifts` (tránh vòng `gifts` → `date_plans` → `gifts`). Giới hạn `AttemptLimiter`: `cat_next` 60 / 10 phút / người, `gift_suggest` 30 / 10 phút / người (O13); mọi cửa sổ ≤ 60 phút (`PRUNE_AFTER`). | Không tạo trait mới (CLAUDE.md §16): `GetWishesForGiverHandler` dùng trait `CoupleRepository` đã có. Kiểm tra quyền nằm ngay trong use case đọc mong muốn, nên không use case nào khác "quên" kiểm tra được (lộ trình, ghi chú review kế hoạch 2). |
| **P61** | **Ba dịch vụ thuần** trong `gifts::domain::services`: `calendar` (dịp sắp tới, mã dịp, luật giới tính, Thất tịch, 29/2), `cat_timing` (nhắc sớm/muộn, 3 đoạn, mỗi ngày một lần), `selection` (§7.4). Đầu vào là dữ liệu thuần và `now`/`today`; không gọi đồng hồ, DB hay tokio. Lộ trình yêu cầu "test với đồng hồ giả để kiểm tra từng mốc ngày": test unit đi qua T-8, T-7, T-4, T-3, T-1, T, T+1 và từng đoạn của P51; test tích hợp dùng `FakeClock` của `tests/common` (thêm `FakeClock::set`). | Mỗi luật của §7.3 và §7.4 có test riêng với số tính tay. |
| **P62** | **Làm mới ghi chú và hủy liên kết** (lộ trình: "kế hoạch 4 phải mở rộng luồng đó để xóa cả lịch sử, kèm test"). Trong transaction làm mới ghi chú của người X (`refresh_notes_in_tx`, sau khi xóa ghi chú và mong muốn): xóa `gift_history` của **các cặp X đã rời** (`couple_members.left_at IS NOT NULL`, mọi người tặng trong cặp đó: spec §6.2 "lịch sử của cặp cũ") và lịch sử của X **lúc chưa liên kết** (`giver_id = X AND couple_id IS NULL`, vì ghi chú về người ấy vừa bị xóa). **Không** đụng lịch sử của cặp đang liên kết: câu hỏi "làm mới" có thể vẫn chờ sau khi X đã liên kết với người mới (`redeem` không xóa nó), và lịch sử của cặp mới không phải "của cặp cũ". `gift_occasions` không cần xóa ở đây: hủy liên kết đã xóa hết (dưới đây), nên mọi dòng còn lại đều thuộc giai đoạn sau đó. Trong transaction hủy liên kết: xóa mọi `gift_occasions` của **cả hai** người (ngân sách dịp, trạng thái nhắc, món đang hiện đều gắn với người ấy cũ); `gift_history` giữ lại (chỉ dùng cho cùng cặp, nên không ảnh hưởng cặp mới) cho tới khi ai đó làm mới ghi chú. **Mở rộng #39**: `main.rs` chạy thêm một vòng dọn mỗi giờ thứ hai, cùng kiểu với vòng dọn vị trí (`gifts::infrastructure::run_occasion_sweep`, lần đầu chạy ngay, lỗi thì log rồi chạy tiếp, dừng khi server tắt), xóa `gift_occasions` của dịp đã qua hơn 30 ngày (để danh sách khóa món đã hiện, vốn rút từ mong muốn của người ấy, không nằm lại mãi). **Thứ tự khóa** (mở rộng P41): `users` → `couples`/`couple_members` → `date_plans` → `date_plan_*` → `gift_*`. | Ví dụ: An và Bình hủy liên kết; An bấm "Làm mới ghi chú" → lịch sử "đã chốt" của An và của cặp An-Bình bị xóa, kể cả dòng Bình đã chốt (spec: "Lịch sử đã gợi ý của cặp cũ cũng bị xóa theo"). Là tác vụ nền thứ hai của app; bạn duyệt P62 tức là duyệt mở rộng #39 (spec §7.3 nói không cần lịch chạy cho **lời nhắc**, và lời nhắc vẫn không cần). Nếu không muốn: bỏ vòng dọn, chấp nhận khóa món đã hiện nằm lại tới khi người dùng làm mới ghi chú hoặc hủy liên kết. |
| **P63** | **Quy tắc quyền riêng tư và API.** `Cache-Control: no-store` cho mọi route mới. Không thao tác nào của `gifts` gọi `PlanEvents` (WebSocket im lặng, như đặt ngân sách quà ở P42). Phản hồi buổi hẹn (`PlanDetail`, danh sách) **không** thêm gì về quà. Không ghi log: mã dịp, ngân sách, tên món, thẻ, câu trả lời. Kiểu lỗi mới `GiftsError` viết `Debug` bằng tay và dùng `display_chain`. Test quét quyền riêng tư (Task 8) thêm dữ liệu dò: câu mong muốn có từ lạ (`CANARYGIFTWISH`), ngân sách dịp `6 666 666` (một dịp **không** trùng ngày buổi hẹn nào), ngân sách buổi hẹn qua mèo `7 777 777`, và kiểm tra theo cấu trúc rằng không phản hồi nào của **người nhận** có khóa `gift_name`, `suggestion`, `history`. | Người nhận không có đường nào biết gì về việc mình được gợi ý; người tặng chỉ thấy tên món, giá, lý do. |
| **P64** | **Không thêm phụ thuộc.** Băm dùng `sha2` (đã có), ngày dùng `chrono` (đã có), Thất tịch dùng bảng (không crate âm lịch), hiệu ứng mèo dùng CSS. | Bảng Thất tịch được subagent `researcher` đối chiếu ngày 2026-12-12 (Phụ lục A). |
| **P65** | **Frontend.** `features/cat/` viết lại: `CatSprite.tsx` (sprite và hiệu ứng), `CatBubble.tsx` (giữ, nhận sprite mới), `CatHost.tsx` (chọn câu hỏi ghi chú hay `POST /cat/next`), `GiftCat.tsx` + `giftFlow.ts` (luồng bằng `useReducer`: hỏi dịp, hỏi ngân sách, gợi ý, các nút), `catLines.ts` (mẫu câu P55), `occasions.ts` (tên dịp). Gọi `POST /cat/next` **một lần** mỗi lần mở trang (không gọi lại khi bong bóng đang mở, không gọi khi tab ẩn). `formatVnd` (từ `date-plans/format.ts`) và `parseVnd` (từ `admin/placeForm.ts`) chuyển sang `src/shared/money.ts` (cat, date-plans và admin cùng dùng; bớt món nợ "feature nhập từ feature" của kế hoạch 3), cùng hàm mới `parseShortVnd` đọc được "500k", "1tr", "1,5tr" và số thường (`parseVnd` hiện từ chối "150k"). `NewDatePlanPage` nhận ngày điền sẵn qua `location.state` (không qua URL, P59). `POST /cat/next` chỉ gọi một lần mỗi lần mở trang, kể cả dưới `StrictMode` (chặn bằng `useRef`, test bằng `renderApp({ strictMode: true })` như `AuthProvider`): gọi hai lần sẽ làm lời nhắc bị đánh dấu "đã hiện" mà không ai thấy. Admin: `GiftIdeasPage`, `GiftIdeaFormPage`. | Khóa query mới: `['gift-occasions']`, `['admin-gift-ideas', …]`, `['admin-gift-types']`; bong bóng của mèo **không** dùng query cache (mỗi lần gọi có thể ghi "đã hiện"), mà dùng `useMutation`. |
| **P66** | **Test end-to-end** (Playwright, như P46): `gifts.spec.ts`: Bình ghi mong muốn "rất muốn nến thơm tầm 300k"; An tự hỏi gợi ý (Date thường, 500k) → mèo gợi ý "Nến thơm" → "Chốt món này". Rồi Bình mở mọi trang (mong muốn, buổi hẹn, trang chủ): không có chữ "Nến thơm" hay dấu vết nào; danh sách mong muốn của Bình giữ nguyên. Thêm kịch bản lời nhắc chạy được với đồng hồ thật: An ghi ngày sinh Bình là hôm nay + 5 ngày → trang chủ hiện "Còn 5 ngày nữa là sinh nhật người ấy…" → "Không" → tải lại không nhắc nữa. Gợi ý ngẫu nhiên và các mốc ngày khác cần đồng hồ giả: phủ bằng test tích hợp với `FakeClock` (Task 7). | Lộ trình: "có test chứng minh người tặng không thấy câu gốc, và người nhận không biết mong muốn nào đã được gợi ý". |

## Global Constraints

Mọi task đều phải tuân theo các ràng buộc sau, dù task đó không nhắc lại. Các ràng buộc của kế hoạch 1-3 vẫn giữ nguyên.

- **Người tặng không bao giờ thấy câu gốc** của người nhận: không phản hồi nào chứa `body` của mong muốn, id mong muốn, hay bất cứ chuỗi nào lấy nguyên văn từ câu (spec §7.4, CLAUDE.md §0.3). Câu thoại chỉ ghép từ tên món, tên thẻ, giá, tên dịp.
- **Người nhận không bao giờ biết** mong muốn nào đã được gợi ý: không route nào trả `gift_history`, `gift_occasions` của người khác, hay trạng thái quà của người kia; API mong muốn giữ nguyên; thao tác quà không phát sự kiện WebSocket (spec §7.4, P63).
- **Ngân sách quà là của từng người** (spec §6.5, #37 P32): ngân sách buổi hẹn chỉ ở `date_plan_gift_budgets`, ngân sách dịp lịch ở `gift_occasions` của chính người đó; không phản hồi nào cho người kia chứa các số này.
- **Mong muốn chỉ đọc qua `GetWishesForGiverHandler`**, luôn với `giver_id` lấy từ token; use case tự kiểm tra hai người đang liên kết (lộ trình). Thẻ "Về người ấy" chỉ đọc của chính người tặng.
- **Buổi hẹn bất ngờ** vẫn chỉ người tạo thấy: mã dịp `plan-{id}` của buổi hẹn mình không thấy → 404, giống id không tồn tại.
- Mọi kiểm tra quyền nằm ở tầng Application, có test cho người tặng, người nhận, người lạ và admin (CLAUDE.md §8). Route quản trị gọi `actor.require_admin()?` trước mọi việc khác.
- **Lời nhắc và gợi ý của mèo không dùng tác vụ nền** (spec §7.3): mọi thứ được tính khi người dùng mở trang. Tác vụ nền duy nhất mới là vòng dọn `gift_occasions` cũ mỗi giờ (P62, mở rộng #39), không bao giờ tạo lời nhắc.
- Dịch vụ `gifts::domain` không phụ thuộc SQLx, Axum, tokio hay đồng hồ (CLAUDE.md §3.1); mọi ngày tính theo giờ Việt Nam (`shared::time::VN_OFFSET`).
- **Thứ tự khóa**: `users` → `couples`/`couple_members` → `date_plans` → `date_plan_*` → `gift_*` (P62).
- Mèo nhỏ, một góc, một bong bóng một lúc, thu gọn được (spec §2, §6.7, CLAUDE.md §18).
- Không ghi vào log: mã dịp, ngày sinh, ngân sách, tên món, thẻ, token. Kiểu lỗi mới viết `Debug` bằng tay và dùng `display_chain`. Lỗi query string theo #28. Phân trang theo `shared::pagination`.
- Truy vấn dùng `query!`/`query_as!`. Mỗi task thêm truy vấn chạy `cargo sqlx prepare -- --all-targets` và commit `backend/.sqlx/` cùng task đó (nếu chỉ đổi kiểu xuống dòng của tệp cũ: `git checkout -- backend/.sqlx/<tệp cũ>`).
- Sau mỗi task backend, trong `backend/`: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo sqlx prepare --check -- --all-targets`. Sau mỗi task frontend, trong `frontend/`: `npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test` (tắt Vite dev server trước khi chạy `npm test`: nó làm test hết giờ hàng loạt, ghi chú Task 19 kế hoạch 3).
- Frontend: giữ các bài học của kế hoạch 2-3 (không `mutation.reset()` khi đang chờ; `aria-disabled` kèm chặn trong handler; `onSuccess` theo thứ tự `cancelQueries → setQueryData → invalidateQueries`; vùng `aria-live` luôn được render; test trạng thái chờ bằng promise không bao giờ resolve).
- Mỗi endpoint mới vào `shared::openapi::ApiDoc`, và **cùng task đó** cập nhật `tests/integration/privacy_sweep.rs` (mã mong đợi trong `expected_get_status`, route quản trị vào `ADMIN_ROUTES`, body hợp lệ cho POST/PUT/PATCH mới). Mỗi tệp test tích hợp mới thêm `mod <tên>;` vào `tests/integration/main.rs` trong cùng task.
- Không thêm phụ thuộc (P64); cần thêm gì thì dừng lại hỏi.
- Làm trên nhánh theo O9. Mỗi bước "Commit" chỉ chạy khi chủ dự án đã đồng ý (có thể đồng ý một lần cho cả kế hoạch lúc chọn cách thực thi). Không push khi chưa được duyệt riêng.

## Review Focus

Tám tình huống dễ làm người dùng thật gặp lỗi nhất, xếp theo mức hại. Mỗi tình huống có test ở task được ghi kèm.

1. **Người tặng thấy câu gốc.** Bình ghi "CANARYGIFTWISH rất muốn nến thơm 300k". Mọi phản hồi An nhận (gợi ý, bong bóng, dịp) không chứa `canarygiftwish`, id mong muốn, hay chữ "rất muốn nến thơm 300k". Test ở Task 4, 6, 8 và e2e Task 12.
2. **Người nhận biết món nào đã được gợi ý.** Sau khi An "Chốt món này", không phản hồi nào của Bình khác đi so với trước (so cả danh sách mong muốn, buổi hẹn, `/cat/next`, `/gifts/occasions`); WebSocket của buổi hẹn không nhận `changed`. Test ở Task 6, 7, 8 và e2e Task 12.
3. **Lộ ngân sách quà.** Ngân sách dịp và ngân sách buổi hẹn nhập qua mèo không có trong bất kỳ phản hồi nào cho người kia. Test ở Task 6, 8.
4. **Đọc mong muốn của người không phải người ấy.** `GetWishesForGiverHandler` với người lạ, người đã hủy liên kết, hoặc chính chủ → rỗng; mã dịp `plan-{id}` của buổi hẹn bất ngờ của người kia → 404. Test ở Task 4, 6.
5. **Mèo hiện sai lúc hoặc quá nhiều.** Từng mốc T-8 … T+1, từng đoạn của P51, "một lần mỗi ngày", "dừng hẳn sau khi chốt", và hai tab gọi `/cat/next` cùng lúc chỉ hiện **một** lần. Test ở Task 1 (unit) và Task 7 (tích hợp, `FakeClock`, `tokio::join!`).
6. **Chọn sai quà.** Mỗi dòng của bảng §7.4 có test unit với số tính tay, cả dự phòng, giá trung bình và −3. Test ở Task 2.
7. **Làm mới ghi chú không xóa lịch sử.** Test ở Task 5.
8. **Luật giới tính và Thất tịch.** Nam không được nhắc 19/11, Nữ không được nhắc 8/3 và 20/10; Thất tịch 2027 là 08/08. Test ở Task 1.

---

## Phiên bản và phụ thuộc

Không có phụ thuộc mới (P64). Bảng Thất tịch 2026-2035 (Phụ lục A) do subagent `researcher` đối chiếu ngày 2026-12-12 giữa lịch âm Việt Nam (xemlicham.com, vov.vn, baolamdong.vn) và lịch của Đài Thiên văn Hồng Kông (HKO, `T{năm}e.txt`): 10/10 năm khớp, không năm nào có tháng 7 nhuận. Task 1 Step 3 tra lại năm 2033 trên trang âm lịch của Hồ Ngọc Đức trước khi đưa vào code (nguồn tham khảo ghi tháng nhuận của năm đó không thống nhất, dù không ảnh hưởng ngày 01/08/2033).

Biến môi trường mới (đều có mặc định, không bắt buộc): `GIFT_WEIGHT_VERY_WANTED`, `GIFT_WEIGHT_TAG`, `GIFT_WEIGHT_OCCASION`, `GIFT_WEIGHT_PRICE_FIT`, `GIFT_WEIGHT_REPEAT` (số nguyên 0-100, mặc định 3/2/1/1/3; spec §7.4 "trọng số cấu hình được"; giá trị sai thì server không chạy và báo tên biến, như `PLACE_WEIGHT_*`). Thêm vào `backend/.env.example` (dòng chú thích) và `test_config()`.

---

## Bản đồ file

```text
backend/
├── seeds/dev_gift_ideas.sql                              # P56, nạp bằng tay
├── migrations/
│   ├── 20261212000001_create_gift_ideas.sql
│   └── 20261212000002_create_gift_occasions_and_history.sql
├── src/
│   ├── main.rs                                           # vòng dọn thứ hai: gift_occasions cũ (P62); cảnh báo bảng Thất tịch
│   ├── config/mod.rs                                     # GIFT_WEIGHT_*
│   ├── routes.rs, state.rs, shared/openapi.rs
│   └── modules/
│       ├── gifts/
│       │   ├── domain/{mod.rs, entities/{gift_idea.rs, occasion_state.rs},
│       │   │          value_objects/{occasion_key.rs, gift_idea_fields.rs, gift_key.rs},
│       │   │          enums/{holiday.rs, occasion_kind.rs, gift_answer.rs, reason_kind.rs},
│       │   │          services/{calendar.rs, qixi.rs, cat_timing.rs, selection.rs},
│       │   │          repositories/{gift_idea_repository.rs, gift_occasion_repository.rs}}
│       │   ├── application/{mod.rs, error.rs, test_support.rs, occasion_context.rs,
│       │   │          list_gift_ideas_admin/, get_gift_idea_admin/, create_gift_idea/, update_gift_idea/,
│       │   │          set_gift_idea_hidden/, list_gift_types/,
│       │   │          list_occasions/, set_occasion_budget/, suggest_gift/, answer_gift/, next_cat_bubble/}
│       │   ├── infrastructure/{repositories/{pg_gift_idea_repository.rs, pg_gift_occasion_repository.rs},
│       │   │          cleanup.rs (*_in_tx, delete_stale_occasions, run_occasion_sweep)}
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}
│       ├── wishes/application/get_wishes_for_giver/      # thay get_analyzed_wishes/
│       ├── partner_notes/application/get_partner_facts/
│       ├── date_plans/application/{list_gift_plans/, get_gift_plan/}
│       ├── couples/infrastructure/repositories/pg_couple_repository.rs   # refresh + unlink gọi gifts *_in_tx
│       ├── text_analysis/{application/list_gift_names/, domain/repositories/keyword_repository.rs,
│       │                  infrastructure/…/pg_keyword_repository.rs, application/test_support.rs}
│       ├── auth/application/services/attempt_limiter.rs  # CAT_NEXT_*, GIFT_SUGGEST_*
│       └── admin/presentation/routes.rs                  # route kho quà
└── tests/
    ├── common/mod.rs                                     # FakeClock::set, helper tạo mong muốn/ghi chú/cặp
    └── integration/
        ├── gift_ideas_admin.rs, gifts_wishes_access.rs, gifts_suggestions.rs,
        ├── cat_next.rs, gifts_refresh_unlink.rs, dev_gift_ideas_seed.rs,
        └── privacy_sweep.rs, openapi.rs, couples_unlink_prompts.rs (sửa)
frontend/
├── e2e/gifts.spec.ts
└── src/
    ├── shared/{api/types.ts, money.ts}
    ├── app/router.tsx
    └── features/
        ├── cat/{CatSprite.tsx, CatBubble.tsx, CatHost.tsx, GiftCat.tsx, giftFlow.ts, catLines.ts,
        │        occasions.ts, api.ts, cat-sprite.svg, *.module.css, *.test.ts(x)}   # NotePromptCat giữ nguyên
        ├── home/HomePage.tsx                             # CatHost + nút "Gợi ý quà"
        ├── date-plans/{DatePlanPage.tsx, TogetherPlan.tsx, SurprisePlan.tsx, NewDatePlanPage.tsx, format.ts}
        ├── admin/placeForm.ts                            # parseVnd chuyển sang shared/money.ts
        └── admin/{giftIdeasApi.ts, giftIdeaForm.ts, GiftIdeasPage.tsx, GiftIdeaFormPage.tsx, AdminHomePage.tsx}
```

Mỗi module theo CLAUDE.md §4.1: mỗi use case một thư mục `{mod.rs, command.rs | query.rs, handler.rs}`. Test unit của domain nằm trong file (`#[cfg(test)]`). Test use case dùng repository giả viết tay (theo `date_plans/application/test_support.rs`). Test API và repository dùng PostgreSQL thật qua `#[sqlx::test]`.

---

## Task 0: Chuẩn bị (không viết code)

- [x] **Step 1:** (Xong 2026-12-13: PR #4 đã merge; nhánh tạo từ `origin/main` `0fd7498` trong worktree `.claude/worktrees/plan-4`, không có upstream; file kế hoạch chép sang, chưa commit.) (Theo O9.) Khi PR #4 đã merge: từ `origin/main` mới nhất, tạo `feat/plan-4-gifts-occasions-cat` trong một worktree riêng, rồi chép file kế hoạch này sang. Không đổi nhánh của thư mục mà session khác đang dùng.
- [x] **Step 2:** (Xong 2026-12-13: DECISIONS #50-#57; ghi chú sửa đổi trong spec §7.3 và §7.4; `.claude/CLAUDE.md` §0.2; lộ trình.) Ghi các đề xuất P49-P66 đã được duyệt và câu trả lời O9-O13 vào `docs/DECISIONS.md` (#50 trở đi), kèm mục bị sửa hoặc từ chối. Thêm ghi chú sửa đổi vào spec §7.3 (P50 khoảng ngày nhắc; P51 đoạn kết thúc ở giờ hẹn và cách chọn thời điểm; O11; P62 mở rộng #39) và §7.4 (P54 giá ước tính, khóa món, đi tiếp sang kho). Sửa `.claude/CLAUDE.md` §0.2 (kế hoạch 4 đã duyệt).
- [x] **Step 3:** (Xong 2026-12-13: như kế hoạch 3, mỗi task một session; chủ dự án đồng ý trước bước Commit của mọi task, push vẫn cần duyệt riêng; DECISIONS #58.) Hỏi chủ dự án chọn cách thực thi (subagent-driven như #10, #22, #40). Ghi vào DECISIONS.
- [x] **Step 4:** (Xong 2026-12-13, xanh hết: `cargo fmt --check`, `clippy -D warnings`, `check`, `build`, `sqlx prepare --check` exit 0; `cargo test` 550 unit + 411 tích hợp đạt; `npm ci`, `lint`, `format:check`, `typecheck`, `build` exit 0; `npm test` 48 tệp, 479 test đạt.) Chạy toàn bộ kiểm tra của kế hoạch 3 trên nhánh mới để có mốc xuất phát (backend §15 + `sqlx prepare --check`; frontend lint, format, typecheck, test, build). Phải xanh.
- [x] **Step 5: Commit** (khi được đồng ý): `docs: add plan 4 (gifts, occasions and the cat)`

---

## Task 1: Lịch dịp và thời điểm mèo xuất hiện (domain thuần)

**Files:**
- Create: `backend/src/modules/gifts/{mod.rs, domain/mod.rs, domain/value_objects/occasion_key.rs, domain/enums/{holiday.rs, occasion_kind.rs}, domain/services/{calendar.rs, qixi.rs, cat_timing.rs}}`
- Modify: `backend/src/modules/mod.rs`, `backend/src/main.rs` (`warn!` lúc khởi động khi năm sau không còn trong bảng Thất tịch, Phụ lục A)
- Test: unit test trong từng file

**Interfaces:**
- `Holiday { Valentine, WhiteValentine, WomensDay, VnWomensDay, MensDay, Christmas, Qixi }`, mã `valentine`, `white_valentine`, `womens_day`, `vn_womens_day`, `mens_day`, `christmas`, `qixi` (`code_enum!` như `PlanStatus`).
- `OccasionKind { Holiday(Holiday), Birthday, Anniversary, Plan(Uuid), Casual }`.
- `OccasionKey`: `parse(&str) -> Result<OccasionKey, InvalidKey>` và `Display`: `{holiday}-YYYY-MM-DD`, `birthday-YYYY-MM-DD`, `anniversary-YYYY-MM-DD`, `plan-{uuid}`, `casual-YYYY-MM-DD`; tối đa 60 ký tự; `date() -> Option<NaiveDate>` (`None` với `plan`). `Debug` viết tay, không in ngày (ngày sinh là dữ liệu riêng tư).
- `qixi::date(year: i32) -> Option<NaiveDate>`: bảng Phụ lục A, `None` ngoài 2026-2035.
- `calendar`:

  ```rust
  pub struct CalendarInput {
      pub today: NaiveDate,                     // giờ VN
      pub gender: Option<Gender>,               // users::domain::Gender
      pub holidays_eligible: bool,              // O11, tính bằng eligible_for_holidays
      pub partner_birthday: Option<(u32, u32)>, // (ngày, tháng) từ "Về người ấy" của chính người dùng
      pub anniversary_on: Option<NaiveDate>,    // chỉ khi đang liên kết
  }
  pub struct CalendarOccasion { pub key: OccasionKey, pub kind: OccasionKind, pub date: NaiveDate }
  pub fn eligible_for_holidays(linked: bool, has_notes_or_birthday: bool) -> bool;   // O11(b)
  pub fn holiday_allowed_for(holiday: Holiday, gender: Option<Gender>) -> bool;      // luật giới tính
  /// Lần tới của mỗi dịp trong [today, today + days], sắp theo ngày rồi theo mã.
  /// `for_reminders = true`: áp luật giới tính và `holidays_eligible` (lời nhắc, O11).
  /// `false`: mọi ngày lễ (danh sách tự chọn, O12(a)); sinh nhật, kỷ niệm như nhau ở cả hai.
  pub fn upcoming(input: &CalendarInput, days: u32, for_reminders: bool) -> Vec<CalendarOccasion>;
  pub fn yearly_on(day: u32, month: u32, year: i32) -> NaiveDate; // 29/2 → 28/2 năm không nhuận
  pub fn matches_plan_date(occasion: &CalendarOccasion, plan_date: NaiveDate) -> bool; // Giáng sinh: 24 hoặc 25/12
  ```
- `cat_timing`:

  ```rust
  pub enum ReminderStage { Early, Late }
  /// Some(stage) khi `today` nằm trong T-7..T-4 (Early) hoặc T-3..T-1 (Late).
  pub fn reminder_stage(occasion_date: NaiveDate, today: NaiveDate) -> Option<ReminderStage>;
  pub struct ReminderState { pub prepared: bool, pub dismissed: bool, pub early_shown: bool, pub late_shown: bool }
  pub enum Reminder { Early { days_left: u32 }, LatePrepared { days_left: u32 }, LateUnprepared { days_left: u32 } }
  pub fn due_reminder(occasion_date, today, state: &ReminderState) -> Option<Reminder>;
  /// P51: [created_at, starts_at), chia 3 đoạn bằng nhau (sửa đổi spec: kết thúc ở giờ hẹn).
  pub fn appearance_windows(created_at: DateTime<Utc>, starts_at: DateTime<Utc>) -> [Window; 3];
  pub struct Window { pub start: DateTime<Utc>, pub end: DateTime<Utc> }
  pub fn window_moment(window: &Window, plan_id: Uuid, user_id: Uuid, index: u8) -> DateTime<Utc>; // SHA-256
  pub struct AppearanceState { pub next_window: u8 /* 0..=3 */, pub last_on: Option<NaiveDate>, pub resolved: bool }
  /// Some(index) khi mèo nên hiện lúc `now`: có đoạn i chứa `now`, `now >= moment(i)`,
  /// i >= next_window, chưa hiện hôm nay (giờ VN), chưa trả lời, now < starts_at.
  pub fn due_appearance(plan_id, user_id, created_at, starts_at, now, state: &AppearanceState) -> Option<u8>;
  ```

  `next_window` là "đoạn sớm nhất còn được dùng", không phải số lần đã hiện: hiện ở đoạn i thì đặt `next_window = i + 1`, nên đoạn bị bỏ lỡ không dồn sang sau (spec §7.3) và tổng số lần không bao giờ quá 3.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-13: đủ mọi tên test dưới đây, thêm 16 test biên: ngày VN khác ngày UTC, khóa sai ngày lễ, UUID viết hoa, khóa quá 60 ký tự, đoạn rỗng, SHA-256 tính tay bằng Python; tổng 45 test.)

```rust
// occasion_key.rs
fn keys_round_trip_and_reject_garbage()            // "valentine-2027-02-14", "plan-<uuid>", "casual-2026-12-12"; "birthday-2027-02-30" → lỗi
fn debug_does_not_print_the_date()
// qixi.rs
fn qixi_table_matches_appendix_a()                 // 10 năm, đúng từng ngày
fn qixi_outside_table_is_none()
// calendar.rs
fn fixed_holidays_fall_on_their_dates()
fn christmas_is_one_occasion_on_24_12_and_matches_plans_on_24_or_25()
fn male_never_gets_mens_day_female_never_gets_8_3_or_20_10()
fn other_prefer_not_and_unset_get_all_three()
fn manual_list_shows_every_holiday_regardless_of_gender_and_eligibility()  // O12(a)
fn birthday_on_29_02_falls_on_28_02_in_non_leap_years()
fn anniversary_starts_the_year_after_and_needs_a_couple()
fn upcoming_rolls_over_to_next_year_after_the_date()   // today 15/02 → Valentine năm sau
fn no_holidays_when_not_eligible_but_birthday_still_listed()  // O11(b)
fn eligibility_follows_o11()
// cat_timing.rs: mốc ngày (đồng hồ giả = tham số today/now)
fn no_reminder_at_t_minus_8()
fn early_reminder_from_t_minus_7_to_t_minus_4_when_unprepared()
fn no_early_reminder_when_prepared_or_dismissed_or_already_shown()
fn late_reminder_from_t_minus_3_to_t_minus_1()
fn late_reminder_says_ready_when_prepared_and_last_call_when_not()
fn nothing_after_dismiss_even_in_late_window()
fn nothing_on_the_day_and_after()
fn days_left_is_the_real_count()                   // mở app lần đầu ở T-5 → 5
fn windows_split_creation_to_start_time_in_three()       // ví dụ: thứ 2 8:00 → thứ 7 19:00 = 131 giờ, ≈ 44 giờ mỗi đoạn
fn window_moment_is_deterministic_inside_its_window_and_differs_per_user()
fn appears_once_per_window_after_its_moment()
fn missed_window_is_skipped_not_carried_over()
fn at_most_once_per_vn_day()                       // hẹn trong ngày → tối đa 1 lần
fn at_most_three_and_none_after_answer_or_start_time()
fn changed_start_time_recomputes_windows_but_keeps_count()
```

- [x] **Step 2:** (Xong: `cargo test --lib gifts` FAIL, 221 lỗi biên dịch vì chưa có code.) Chạy `cargo test gifts`. Kết quả mong đợi: FAIL (chưa có module).
- [x] **Step 3:** (Xong: trang của Hồ Ngọc Đức trả 404, nên chạy lại thuật toán âm lịch đã công bố của ông (UTC+7): Thất tịch 2033 = 01/08/2033, mùng 1 tháng 7 = 26/07, nhuận tháng 11; cả 10 năm 2026-2035 khớp Phụ lục A; HKO `T2033e.txt` và xemlicham.com cũng cho 01/08. Bảng giữ nguyên. Sai khác có chủ ý: `yearly_on` trả `Option<NaiveDate>` (không được panic); `OccasionKey::holiday(h, năm)` trả `Option`, nên khóa ngày lễ luôn đúng ngày; `code_enum!` chép từ `date_plans` (dời sang `shared` để sau); `CalendarInput` không có `Debug`, còn `OccasionKey`, `OccasionKind`, `CalendarOccasion` viết `Debug` tay. Để lại cho Task 6: ngày 25/12 `upcoming` đã chuyển sang Giáng sinh năm sau, nên buổi hẹn tối 25/12 phải tự đối chiếu Giáng sinh năm nay; `parse` nhận mọi ngày hợp lệ cho `casual`/`birthday`/`anniversary`, nên Task 6 phải kiểm `casual` = hôm nay và khóa lịch nằm trong `upcoming(…, 365, false)`.) Tra lại năm 2033 (Phụ lục A) trên trang âm lịch Hồ Ngọc Đức; khác bảng thì dừng lại báo chủ dự án. Viết code. Không dùng `unwrap` trong code chạy thật; phép cộng ngày dùng `checked_*`.
- [x] **Step 4:** (Xong: 45 test gifts đạt; toàn bộ `cargo test` 595 unit + 411 tích hợp đạt; `fmt --check`, `clippy -D warnings`, `sqlx prepare --check` exit 0. Review `code-reviewer`: 0 lỗi chặn; đã sửa `Debug` của `OccasionKind`, test "tối đa 3 lần" chặt thành `[0, 1, 2]`, doc luật giới tính, ghi chú không log `Reminder` cạnh dịp.) Chạy `cargo test gifts`, fmt, clippy. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(gifts): add occasion calendar and cat timing rules`

---

## Task 2: Chọn quà theo §7.4 (domain thuần)

**Files:**
- Create: `gifts/domain/{entities/gift_idea.rs, value_objects/{gift_idea_fields.rs, gift_key.rs}, enums/reason_kind.rs, services/selection.rs}`
- Test: unit test trong từng file

**Interfaces:**
- `GiftIdeaFields::validate(input) -> Result<GiftIdeaFields, FieldErrors>` (P56): mã lỗi `required`, `too_long`, `out_of_range`, `min_above_max`, `too_many_tags`, `invalid_tag` (thẻ là `text_analysis::domain::Phrase`), `invalid_occasion`. `GiftIdea { id, fields, hidden: bool }`. `Debug` bình thường (dữ liệu của admin, không riêng tư).
- `OccasionTag`: `Holiday(Holiday) | Birthday | Anniversary`, mã đúng như cột `gift_ideas.occasions` (P56); `OccasionKind::tag() -> Option<OccasionTag>` (`Plan`, `Casual` → `None`, trừ khi buổi hẹn trùng ngày một dịp lịch, P49).
- `GiftKey`: `Type(String)` (tên loại quà đã chuẩn hóa NFC, so không phân biệt hoa thường) hoặc `Idea(Uuid)`; `as_stored() -> String` (`type:Nến thơm`, `idea:<uuid>`).
- Dịch vụ:

  ```rust
  pub struct GiftWeights { pub very_wanted: i32, pub tag: i32, pub occasion: i32, pub price_fit: i32, pub repeat: i32 } // mặc định 3/2/1/1/3 (repeat bị trừ); Task 6 đọc từ GIFT_WEIGHT_*
  pub struct WishCandidate { pub gift_name: String, pub tags: BTreeSet<String>, pub very_wanted: bool, pub price_vnd: Option<i64> }
  pub struct SelectionInput<'a> {
      pub budget_vnd: i64,
      pub occasion: Option<OccasionTag>,        // mã dịp của gift_ideas.occasions; None = date thường
      pub liked: &'a BTreeSet<String>,
      pub disliked: &'a BTreeSet<String>,
      pub wishes: &'a [WishCandidate],          // rỗng khi chưa liên kết
      pub ideas: &'a [GiftIdea],                // chỉ ý tưởng đang hiện
      pub chosen_before: &'a BTreeSet<GiftKey>, // lịch sử cùng người tặng + cùng cặp, dịp khác
      pub weights: GiftWeights,
  }
  pub struct Scored { pub key: GiftKey, pub gift_name: String, pub price_min_vnd: i64, pub price_max_vnd: i64,
                      pub score: i32, pub reason: Reason, pub from_wish: bool } // from_wish chỉ dùng nội bộ
  pub struct Reason { pub kind: ReasonKind /* VeryWanted | LikedTag | Occasion | BudgetFit */, pub tag: Option<String> }
  /// Danh sách xếp hạng đầy đủ: mong muốn trước (nếu có ứng viên còn lại), rồi kho ý tưởng (P54).
  pub fn rank(input: &SelectionInput) -> Vec<Scored>;
  /// Món tiếp theo chưa hiện; None khi hết hoặc đã hiện 10 món (O13).
  pub fn next(ranked: &[Scored], shown: &[GiftKey]) -> Option<&Scored>;
  pub fn estimated_price(gift_name: &str, ideas: &[GiftIdea]) -> Option<i64>; // §7.2 bước 5
  pub fn fits_occasion(gift_name: &str, occasion, ideas) -> bool;              // qua gift_type
  ```

  `from_wish` không bao giờ ra khỏi tầng application (P59). Thứ tự trong `rank`: dựng ứng viên mong muốn (bỏ món không có giá) → bước 1 → bỏ trùng "không thích" → tính điểm → xếp (điểm giảm, |ngân sách − giá| tăng, tên, khóa); dựng ứng viên ý tưởng theo cùng cách (không có "rất muốn") rồi nối vào sau. Hai ứng viên mong muốn cùng khóa món (hai câu cùng nói "son") chỉ giữ cái điểm cao hơn.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-13: đủ mọi tên test dưới đây, thêm test cho `GiftKey`, `ReasonKind`, `OccasionTag`/`OccasionKind::tag()`, 10 test kiểm tra trường ý tưởng, `next_skips_ideas_that_share_a_shown_type_key` và mốc 80 % với ngân sách lẻ 333 333; số tính tay ghi trong chú thích.)

```rust
// gift_idea_fields.rs
fn price_min_above_max_rejected()
fn unknown_occasion_code_rejected()
fn more_than_ten_tags_rejected()
// selection.rs: một test cho mỗi dòng của bảng §7.4, số tính tay, không chỉnh trọng số để test qua
fn step1_drops_wishes_over_budget()
fn wish_without_price_uses_catalogue_average_rounded_to_1000()   // ý tưởng 200-400k và 300-500k cùng loại → 350k
fn wish_without_any_price_is_dropped()
fn very_wanted_adds_3()
fn each_liked_tag_adds_2_using_item_and_context_tags()
fn occasion_fit_adds_1_through_gift_type_and_is_skipped_for_casual()
fn price_at_least_80_percent_adds_1()               // 400k / 500k → +1; 399k → 0
fn chosen_at_previous_occasion_subtracts_3()
fn disliked_tag_excludes()
fn tie_goes_to_price_closer_to_budget_then_name()
fn item_without_any_criterion_gets_the_budget_fit_reason()   // P55 lý do mặc định
fn idea_occasion_fit_uses_its_own_occasions_column()
fn falls_back_to_ideas_when_not_linked()
fn falls_back_to_ideas_when_no_wish_survives_step_1_or_dislikes()
fn ideas_never_get_very_wanted_and_hidden_ideas_never_appear()
fn idea_fits_when_min_price_fits_and_uses_min_of_max_and_budget()
fn next_skips_shown_continues_into_ideas_and_stops_after_ten()
fn main_reason_prefers_largest_points_then_very_wanted_tag_occasion_price()
fn worked_example_of_p54()                          // nến thơm 5 điểm trước son 1 điểm; năm sau 2 điểm
fn zero_budget_returns_nothing()
fn duplicate_gift_keys_from_two_wishes_keep_the_best()
```

- [x] **Step 2:** (Xong: hàm viết tạm bằng `unimplemented!()`, `cargo test --lib gifts` 54 đạt, 33 FAIL.) `cargo test gifts`: FAIL.
- [x] **Step 3:** (Xong. Thêm ngoài giao diện: `WishCandidate::from_analysis` (thẻ = thẻ món ∪ thẻ ngữ cảnh), `MAX_SHOWN = 10`, `GiftWeights::default()`. Cách hiểu đã chốt: `min_above_max` ở `price_max_vnd`; mọi lỗi `Phrase` của thẻ → `invalid_tag`; `gift_type` có ký tự điều khiển → `invalid`; lý do chính chỉ xét tiêu chí được cộng điểm (−3 không đổi lý do); chỉ bỏ trùng khóa giữa các mong muốn, ý tưởng cùng loại bị `next` bỏ qua theo khóa; tên so theo byte; `GiftKey` so không phân biệt hoa thường sau NFC, `as_stored` giữ chữ hoa nên Task 5 phải so khóa bằng `GiftKey`, không bằng chuỗi; giá trung bình cộng bằng `i128` rồi về `i64`.) Viết code (so số bằng `i32`/`i64`, không có số thực).
- [x] **Step 4:** (Xong: toàn bộ `cargo test` 637 unit + 411 tích hợp đạt; `fmt --check`, `clippy -D warnings`, `sqlx prepare --check` exit 0. Review `code-reviewer`: 0 lỗi chặn; đã thêm test ý tưởng cùng loại bị bỏ qua sau khi mong muốn đã hiện, test mốc 80 % ngân sách lẻ, ghi chú "không log" trên `WishCandidate`/`SelectionInput`/`Scored`, `as_stored` luôn NFC. Để lại có chủ ý: `too_many_tags` đếm thẻ trước khi bỏ trùng (như từ điển); `visible_of_type` duyệt lại kho cho mỗi mong muốn, chấp nhận với vài trăm ý tưởng.) `cargo test gifts`, fmt, clippy: PASS.
- [x] **Step 5: Commit:** `feat(gifts): add rule-based gift selection`

---

## Task 3: Kho ý tưởng quà: bảng, repository, API quản trị

**Files:**
- Create: `migrations/20261212000001_create_gift_ideas.sql`, `gifts/domain/repositories/gift_idea_repository.rs`, `gifts/infrastructure/repositories/pg_gift_idea_repository.rs`, `gifts/application/{error.rs, list_gift_ideas_admin/, get_gift_idea_admin/, create_gift_idea/, update_gift_idea/, set_gift_idea_hidden/, list_gift_types/}`, `gifts/presentation/*`, `text_analysis/application/list_gift_names/`, `tests/integration/gift_ideas_admin.rs`
- Modify: `text_analysis/domain/repositories/keyword_repository.rs` (thêm `gift_names()`), `text_analysis/infrastructure/repositories/pg_keyword_repository.rs`, `text_analysis/application/test_support.rs` (`FakeKeywords`), `admin/presentation/routes.rs`, `routes.rs`, `state.rs`, `shared/openapi.rs`, `tests/integration/{main.rs, privacy_sweep.rs}` (route vào `ADMIN_ROUTES`, body POST/PATCH)

**Interfaces:**
- Migration:

  ```sql
  CREATE TABLE gift_ideas (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
    gift_type TEXT NULL CHECK (char_length(gift_type) BETWEEN 1 AND 60),  -- tên loại quà của từ điển (NFC)
    price_min_vnd BIGINT NOT NULL CHECK (price_min_vnd >= 0),
    price_max_vnd BIGINT NOT NULL CHECK (price_max_vnd <= 100000000),
    tags TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 10),
    occasions TEXT[] NOT NULL DEFAULT '{}' CHECK (occasions <@ ARRAY['valentine','white_valentine','womens_day',
      'vn_womens_day','mens_day','christmas','qixi','birthday','anniversary']::text[]),
    hidden_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (price_min_vnd <= price_max_vnd)
  );
  CREATE INDEX idx_gift_ideas_gift_type ON gift_ideas (gift_type) WHERE hidden_at IS NULL;
  ```

  `gift_type` không có khóa ngoại tới `keywords` (một tên loại quà có thể ứng với nhiều dòng từ điển, ví dụ "son" và "son môi" cùng là "Son"); admin chọn trong danh sách nên hiếm khi lệch. Admin đổi tên loại quà trong từ điển thì ý tưởng cũ không khớp nữa: trang sửa ý tưởng hiện nhãn "Loại quà không còn trong từ điển" (Task 9).
- `GiftIdeaRepository` (trait): `list_admin(q, hidden, page)`, `get(id)`, `create`, `update`, `set_hidden(id, bool)`, `visible() -> Vec<GiftIdea>` (cho chọn quà; một truy vấn).
- `list_gift_names` (text_analysis): `SELECT DISTINCT gift_name FROM keywords WHERE kind = 'gift' ORDER BY gift_name` (qua `KeywordRepository`), chỉ admin.
- API (mọi use case gọi `actor.require_admin()?` đầu tiên):

| Method và đường dẫn | Body / query | Phản hồi |
|---|---|---|
| `GET /api/v1/admin/gift-ideas` | `?q&hidden=true\|false&page&per_page` | 200 `Paged<AdminGiftIdea>` = `{"id","name","gift_type","price_min_vnd","price_max_vnd","tags","occasions","hidden"}`; `q` tìm không dấu trong tên (như P39) |
| `POST /api/v1/admin/gift-ideas` | `{"name","gift_type"?,"price_min_vnd","price_max_vnd","tags","occasions"}` | 201 / 422 theo trường |
| `GET /api/v1/admin/gift-ideas/{id}` | | 200 / 404 |
| `PATCH /api/v1/admin/gift-ideas/{id}` | như POST (thay toàn bộ) | 200 / 404 / 422 |
| `POST /api/v1/admin/gift-ideas/{id}/hide`, `…/unhide` | | 200 (gọi lại vẫn 200) / 404 |
| `GET /api/v1/admin/gift-types` | | 200 `{"items":["Bánh kem", …]}` |

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-16: đủ mọi tên test dưới đây, thêm test unit cho kiểm tra dữ liệu, 404, lọc danh sách, `list_gift_names`; thêm `openapi_lists_every_gift_idea_admin_path`; `privacy_sweep.rs` có các route mới.)

```rust
// unit
async fn every_gift_idea_admin_use_case_rejects_non_admin_actor()
// tests/integration/gift_ideas_admin.rs
async fn non_admin_gets_403_and_anonymous_401_on_every_gift_admin_route(pool: PgPool)
async fn admin_creates_reads_updates_and_lists_gift_ideas(pool: PgPool)
async fn create_validates_fields(pool: PgPool)          // min > max, dịp lạ, 11 thẻ, tên 61 ký tự
async fn hide_and_unhide_are_idempotent(pool: PgPool)
async fn list_filters_hidden_searches_without_accents_and_paginates(pool: PgPool)
async fn gift_types_lists_distinct_dictionary_gift_names(pool: PgPool)  // "son" và "son môi" → một "Son"
```

- [x] **Step 2:** (Xong: test unit không biên dịch vì thiếu use case, trait và `gift_names`; 10 test tích hợp mới FAIL.) `cargo test`: FAIL.
- [x] **Step 3:** (Xong. Khác SQL trên có chủ ý: thêm cột `search_text TEXT NOT NULL` (`GiftIdeaFields::search_text()`), tìm không dấu bằng `LIKE … ESCAPE` như `places`; `contains_pattern` chuyển sang `shared::sql` để `gifts` không dùng phần riêng của `places`; lệnh nhận `GiftIdeaDraft` (thiếu giá → `required`, như `PlaceDraft`); `visible()` bỏ qua và ghi log theo id dòng lưu sai luật, như `places`; `ListGiftTypesHandler` gói `ListGiftNamesHandler`, cả hai kiểm tra admin. 8 tệp `.sqlx` mới.) Viết code, `ApiDoc`, `cargo sqlx prepare -- --all-targets`.
- [x] **Step 4:** (Xong: `cargo test` 654 unit + 419 tích hợp đạt; `fmt --check`, `clippy -D warnings`, `sqlx prepare --check` exit 0. Review `code-reviewer`: 0 lỗi chặn; đã sửa: tên có ký tự điều khiển (U+0000 làm PostgreSQL trả 500) → 422 `invalid`, test `updated_at` không đổi khi ẩn/hiện lại, chú thích về backfill `search_text`, chú thích test `%`; thêm test `visible_skips_hidden_and_broken_rows`. Để lại: `clean_user_line` vẫn giữ U+0000 cho tên địa điểm, mong muốn, ghi chú (cần quyết định riêng); dòng lưu sai luật làm trang quản trị trả 500 như `places`.) Đủ kiểm tra backend: PASS.
- [x] **Step 5: Commit:** `feat(gifts): add gift idea catalogue and admin api`

---

## Task 4: Đọc dữ liệu từ module khác, có kiểm tra quyền

**Files:**
- Create: `wishes/application/get_wishes_for_giver/` (thay `get_analyzed_wishes/`, giữ nguyên test cũ và thêm test quyền), `partner_notes/application/get_partner_facts/`, `date_plans/application/{list_gift_plans/, get_gift_plan/}`, `tests/integration/gifts_wishes_access.rs`
- Modify: `wishes/application/mod.rs`, `date_plans/domain/repositories/date_plan_repository.rs` + `pg_date_plan_repository.rs` (`gift_plans_for_user`, `gift_plan_for_user`), `state.rs` (kiểu `GetWishesForGiver` thay `GetAnalyzedWishes`), `tests/integration/main.rs`

**Interfaces:**
- `GetWishesForGiverHandler<R: WishRepository, K, U, C: CoupleRepository>::execute(GetWishesForGiverQuery { giver_id }) -> Result<Vec<AnalyzedWish>, WishesError>`: gọi `partner_of(giver_id)`; không có cặp → `vec![]`; có → phân tích mong muốn của `partner_id` (như handler cũ). `AnalyzedWish` vẫn chỉ có `wish_id` và `analysis` (không `body`); `wish_id` **không bao giờ** rời tầng application của `gifts`. Doc comment ghi lại nghĩa vụ: không trả gì trích từ câu.
- `GetPartnerFactsHandler::execute(author_id) -> Result<PartnerFacts, PartnerNotesError>`, `PartnerFacts { birthday: Option<(u32, u32)> /* ngày, tháng; năm không cần */, has_notes: bool /* PartnerNoteRepository::count > 0, cho O11 */ }`.
- `date_plans`: `GiftPlan { plan_id, mode, couple_id, starts_at, created_at, my_gift_budget_vnd: Option<i64> }`. `ListGiftPlansHandler::execute(user_id, now) -> Vec<GiftPlan>`: các buổi hẹn **người dùng thấy được** (cùng điều kiện SQL "được thấy" của Task 4 kế hoạch 3), `status = 'active' AND starts_at > now`, ngân sách quà **của chính người dùng** (`LEFT JOIN date_plan_gift_budgets b ON b.plan_id = p.id AND b.user_id = $1`). `GetGiftPlanHandler::execute(plan_id, user_id, now) -> Option<(GiftPlan, Phase)>`: người dùng không thấy buổi hẹn → `None` (gọi trả 404); thấy được thì trả cả buổi hẹn đã qua hoặc đã hủy, kèm `Phase`, để bên gọi trả 409 `plan_closed`. Một truy vấn mỗi handler, không N+1.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-17: đủ mọi tên test dưới đây; thêm `gift_plan_is_none_when_hidden_and_keeps_history_with_its_phase`, `gift_plans_follow_unlinking_and_relinking` (hủy liên kết rồi liên kết với người khác, cả admin), test Debug của `GiftPlan` và `PartnerFacts`; test mong muốn có người tặng, chủ sở hữu, người lạ, admin, sau hủy liên kết và sau liên kết lại.)

```rust
// unit (wishes)
async fn giver_gets_linked_partners_analyzed_wishes_only()
async fn owner_stranger_and_unlinked_giver_get_nothing()   // lộ trình: chủ sở hữu, người ấy, người lạ
async fn analysis_has_no_wish_text()                       // AnalyzedWish không có trường body (kiểm tra bằng Debug không chứa câu)
// unit (date_plans)
async fn gift_plans_include_only_visible_upcoming_plans_with_my_budget()
// tests/integration/gifts_wishes_access.rs
async fn after_unlinking_the_former_partner_reads_no_wishes(pool: PgPool)
async fn gift_plans_never_include_partners_surprise_plan_or_partners_budget(pool: PgPool)
async fn partner_facts_are_read_from_the_givers_own_notes(pool: PgPool)
```

- [x] **Step 2:** (Xong: không biên dịch, thiếu `gift_plans_for_user`, `gift_plan_for_user`.) `cargo test`: FAIL.
- [x] **Step 3:** (Xong. Khác giao diện trên có chủ ý: `GiftPlan` có thêm `status` và `phase(now)` (quy tắc tách ra `phase_at`, dùng chung với `DatePlan::phase`); `couple_id: Option<Uuid>` như `DatePlan`; các handler trả `Result<…, DatePlansError | PartnerNotesError>`; `gift_plan_for_user` áp lại luật domain (`viewer_of`, tách từ `visibility`) lên dòng đọc được, như `get_for_viewer`; `CoupleRepoError` → `WishesError::Internal`. Hai test tích hợp cũ (`admin_keywords.rs`, `wishes.rs`) chuyển sang đọc qua người tặng đã liên kết. Trường trong `state.rs`: `wishes.for_giver`, `partner_notes.get_facts`, `date_plans.{list_gift_plans, get_gift_plan}`. 2 tệp `.sqlx` mới.) Viết code, `cargo sqlx prepare -- --all-targets`. Xóa `get_analyzed_wishes/` (không còn ai gọi; chuyển test cũ sang handler mới).
- [x] **Step 4:** (Xong: `cargo test` 663 unit + 423 tích hợp đạt; `fmt --check`, `clippy -D warnings`, `sqlx prepare --check` exit 0. Review `code-reviewer`: 0 lỗi chặn; đã sửa: áp lại luật domain trong `gift_plan_for_user`, test liên kết lại cho mong muốn và buổi hẹn, kiểm tra mong muốn vẫn còn sau hủy liên kết, chú thích "không ghi log" trên `AnalyzedWish`. Chấp nhận: kiểm tra liên kết và đọc mong muốn là hai lần đọc riêng (người kia hủy liên kết đúng lúc đó thì người tặng nhận phân tích thêm một lần, không có câu gốc; ghi trong doc comment); `Debug` của `GiftPlan` in id buổi hẹn như kế hoạch 3.) Đủ kiểm tra backend: PASS.
- [x] **Step 5: Commit:** `feat(gifts): read wishes only through the linked giver`

---

## Task 5: Trạng thái dịp, lịch sử "đã chốt", làm mới ghi chú và hủy liên kết

**Files:**
- Create: `migrations/20261212000002_create_gift_occasions_and_history.sql`, `gifts/domain/{entities/occasion_state.rs, enums/gift_answer.rs, repositories/gift_occasion_repository.rs}`, `gifts/infrastructure/{repositories/pg_gift_occasion_repository.rs, cleanup.rs}`, `tests/integration/gifts_refresh_unlink.rs`
- Modify: `couples/infrastructure/repositories/pg_couple_repository.rs` (`refresh_notes_in_tx` và `unlink` gọi `gifts::infrastructure::*_in_tx`; bỏ comment "Plan 4: …"), `main.rs` (spawn vòng dọn thứ hai `run_occasion_sweep`, cùng kiểu và cùng cách dừng với `run_location_sweep`; `date_plans` không đổi), `tests/integration/{main.rs, couples_unlink_prompts.rs}`

**Interfaces:**
- Migration:

  ```sql
  CREATE TABLE gift_occasions (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    occasion_key TEXT NOT NULL CHECK (char_length(occasion_key) BETWEEN 1 AND 60),
    occasion_on DATE NULL,                          -- NULL với dịp buổi hẹn (ngày nằm ở date_plans)
    plan_id UUID NULL REFERENCES date_plans(id) ON DELETE CASCADE,
    budget_vnd BIGINT NULL CHECK (budget_vnd BETWEEN 0 AND 100000000),
    early_shown_at TIMESTAMPTZ NULL,
    late_shown_at TIMESTAMPTZ NULL,
    dismissed_at TIMESTAMPTZ NULL,
    answer TEXT NULL CHECK (answer IN ('chosen','self','none','ready')),
    answered_at TIMESTAMPTZ NULL,
    next_window SMALLINT NOT NULL DEFAULT 0 CHECK (next_window BETWEEN 0 AND 3),  -- đoạn sớm nhất còn dùng được (P51)
    last_appearance_on DATE NULL,
    shown_keys TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(shown_keys) <= 10),
    current_key TEXT NULL,                          -- khóa món đang hiện, để "Chốt món này" (P59)
    PRIMARY KEY (user_id, occasion_key),
    CHECK ((plan_id IS NULL) = (occasion_on IS NOT NULL)),
    CHECK (plan_id IS NULL OR budget_vnd IS NULL),  -- ngân sách buổi hẹn chỉ ở date_plan_gift_budgets (P32, P58)
    CHECK ((answer IS NULL) = (answered_at IS NULL))
  );
  CREATE INDEX idx_gift_occasions_occasion_on ON gift_occasions (occasion_on);
  CREATE TABLE gift_history (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    giver_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    couple_id UUID NULL REFERENCES couples(id),
    gift_key TEXT NOT NULL CHECK (char_length(gift_key) BETWEEN 1 AND 80),
    occasion_key TEXT NOT NULL,
    chosen_at TIMESTAMPTZ NOT NULL
  );
  CREATE INDEX idx_gift_history_giver ON gift_history (giver_id, couple_id);
  CREATE INDEX idx_gift_history_couple ON gift_history (couple_id) WHERE couple_id IS NOT NULL;
  ```

- `GiftOccasionRepository` (trait). Mọi thao tác ghi trong một transaction: `INSERT … ON CONFLICT DO NOTHING` rồi `SELECT … FOR UPDATE` dòng `(user_id, occasion_key)`, nên hai request cùng lúc của cùng người chạy lần lượt:
  - `state(user_id, keys) -> Vec<OccasionState>` (đọc, không khóa);
  - `mark_reminder(user_id, key, occasion_on, stage, now) -> bool` (`false` nếu đã nhắc; dùng `UPDATE … WHERE early_shown_at IS NULL`);
  - `record_appearance(user_id, key, plan_id, window_index, today) -> bool` (`UPDATE … SET next_window = $idx + 1, last_appearance_on = $today WHERE next_window <= $idx AND (last_appearance_on IS NULL OR last_appearance_on < $today) AND answer IS NULL`);
  - `set_budget(user_id, key, occasion_on, amount)` (chỉ dịp lịch và casual);
  - `show(user_id, key, plan_id?, occasion_on?, gift_key, restart: bool)` (restart xóa `shown_keys` trước; thêm khóa vào `shown_keys`, đặt `current_*`);
  - `answer(user_id, key, answer, couple_id, now) -> Result<(), NoCurrent>`: `chosen` cần `current_key` (không có → `NoCurrent`), ghi một dòng `gift_history` trong cùng transaction; `dismiss` đặt `dismissed_at`;
  - `chosen_before(giver_id, couple_id: Option<Uuid>, except_key) -> BTreeSet<GiftKey>` (`couple_id IS NOT DISTINCT FROM $2`).
- `cleanup.rs`:
  - `delete_for_refresh_in_tx(conn, user_id)`: `DELETE FROM gift_history WHERE couple_id IN (SELECT couple_id FROM couple_members WHERE user_id = $1 AND left_at IS NOT NULL) OR (giver_id = $1 AND couple_id IS NULL)` (P62: cặp cũ, không đụng cặp đang liên kết; không xóa `gift_occasions`).
  - `delete_occasions_for_users_in_tx(conn, &[Uuid])` (hủy liên kết, cả hai người).
  - `run_occasion_sweep(pool, clock, period, shutdown)`: vòng lặp như `run_location_sweep`, gọi `delete_stale_occasions`.
  - `delete_stale_occasions(pool, today)`: `DELETE FROM gift_occasions WHERE occasion_on < $1 - 30` cùng các dòng buổi hẹn đã qua hơn 30 ngày (`JOIN date_plans … starts_at < now - 30 days`).
  - Mỗi hàm có comment `// Lock order: … → gift_* (P62).`

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-18: đủ 11 test dưới đây; sau review thêm `a_new_answer_replaces_the_gift_chosen_earlier`, `show_keeps_at_most_ten_gift_keys`, `show_drops_stored_gift_keys_that_cannot_be_read`, `sweep_counts_days_in_vietnam_time`; test unit cho `GiftAnswer`, `OccasionState` (cả `Debug`) và `GiftKey::from_stored`.)

```rust
// tests/integration/gifts_refresh_unlink.rs
async fn refresh_deletes_own_history_and_the_old_couples_history(pool: PgPool)  // cả dòng của người kia trong cặp cũ
async fn refresh_keeps_history_of_other_couples_of_the_partner(pool: PgPool)    // Bình đã có cặp mới với Chi: lịch sử Bình-Chi giữ nguyên
async fn refresh_after_relinking_keeps_the_current_couples_history_and_states(pool: PgPool)  // X liên kết với C rồi mới bấm làm mới
async fn refresh_deletes_own_unlinked_era_history(pool: PgPool)
async fn refresh_without_pending_prompt_deletes_nothing(pool: PgPool)
async fn unlink_deletes_both_members_occasion_states_but_keeps_history(pool: PgPool)
async fn concurrent_record_appearance_counts_once(pool: PgPool)       // tokio::join!; Review Focus 5
async fn mark_reminder_is_once(pool: PgPool)
async fn plan_occasion_row_rejects_a_budget(pool: PgPool)             // CHECK (P58)
async fn chosen_needs_a_current_suggestion_and_writes_history(pool: PgPool)
async fn sweep_deletes_occasions_older_than_30_days_only(pool: PgPool)
```

- [x] **Step 2:** (Xong: không biên dịch, thiếu `GiftAnswer`, `GiftOccasionRepository`, `PgGiftOccasionRepository`, `delete_stale_occasions`, `run_occasion_sweep`, `GiftKey::from_stored`.) `cargo test`: FAIL.
- [x] **Step 3:** (Xong. Khác plan có chủ ý: `occasion_on`/`plan_id` suy ra từ `OccasionKey`; "Không" là thao tác riêng `dismiss`, không phải giá trị `answer`; `set_budget` với dịp buổi hẹn và `record_appearance` với đoạn > 2 trả lỗi lưu trữ, không chạy query; `state()` trả theo thứ tự khóa đầu vào; thêm `OccasionState::new`; vòng dọn xóa bằng `FOR UPDATE OF g SKIP LOCKED` theo thứ tự khóa (không deadlock với hủy liên kết); `insert_and_lock` chạy lại một lần nếu hủy liên kết xóa dòng giữa chừng; mỗi câu trả lời mới xóa món đã chốt trước đó của cùng người tặng, cặp, dịp (P52: nút mới thay câu trả lời cũ), nên bấm hai lần chỉ ghi một dòng; `show` bỏ khóa không đọc được và từ chối khóa thứ 11. `couples_unlink_prompts.rs` không cần sửa. 16 tệp `.sqlx` mới.) Viết code, `cargo sqlx prepare -- --all-targets`. Sửa test `couples_unlink_prompts.rs` cũ nếu nó đếm số câu SQL hay bảng.
- [x] **Step 4:** (Xong: `cargo test` 673 unit + 440 tích hợp đạt; `fmt --check`, `clippy -D warnings`, `sqlx prepare --check` exit 0. Review `code-reviewer` hai lượt: 0 lỗi chặn; đã sửa: lịch sử khi trả lời lại, lỗi 500 khi hủy liên kết chen giữa, giới hạn 10 khóa, `display_chain`, comment migration tiếng Anh, test mốc ngày giờ VN. Để lại cho Task 6: lệnh ghi gắn với cặp khóa `couples … FOR SHARE` và kiểm tra `unlinked_at IS NULL` trước `insert_and_lock`. Câu hỏi mở cho chủ dự án: trạng thái dịp ghi lúc chưa liên kết vẫn còn khi liên kết với người mới.) Đủ kiểm tra backend: PASS.
- [x] **Step 5: Commit:** `feat(gifts): store occasion state and chosen-gift history`

---

## Task 6: API gợi ý quà: dịp, ngân sách, gợi ý, câu trả lời

**Files:**
- Create: `gifts/application/{occasion_context.rs, list_occasions/, set_occasion_budget/, suggest_gift/, answer_gift/}`, `tests/integration/gifts_suggestions.rs`
- Modify: `gifts/presentation/*`, `state.rs`, `routes.rs`, `shared/openapi.rs`, `config/mod.rs` (`GIFT_WEIGHT_*` → `GiftWeights`), `.env.example`, `tests/common/mod.rs` (`test_config()`), `auth/application/services/attempt_limiter.rs` (`GIFT_SUGGEST_ACTION = "gift_suggest"`, 30 / 10 phút / người; thêm vào test `policies_match_…`), `tests/integration/{main.rs, privacy_sweep.rs}`

**Interfaces:**
- `GiftsError::{Validation(FieldErrors), NotFound, PlanClosed, BudgetRequired, NoSuggestion, RateLimited{retry_after_secs}, Internal(..)}` → 422 / 404 / 409 `plan_closed` / 409 `budget_required` / 409 `no_suggestion` / 429 / 500.
- Hai buổi hẹn trùng ngày một dịp lịch: buổi có giờ bắt đầu sớm nhất, rồi theo id (P49). Trong `GET /gifts/occasions`, dòng của dịp đó trả `my_budget_vnd` của **buổi hẹn** đó.
- `occasion_context.rs` (dùng chung cho mọi use case): từ `(actor, OccasionKey, now)` dựng `OccasionContext { key, kind, date, plan: Option<GiftPlan>, budget_vnd: Option<i64>, couple_id: Option<Uuid>, occasion_tag }` hoặc `NotFound`:
  - `plan-{id}` → `GetGiftPlanHandler`; không thấy → `NotFound`; không còn sắp tới → `PlanClosed`. Ngân sách = `my_gift_budget_vnd`. Ngày lịch trùng ngày buổi hẹn (giờ VN) → `occasion_tag` của dịp đó (P49).
  - dịp lịch → phải nằm trong `calendar::upcoming(…, 365, for_reminders = false)` của chính người gọi (nên `birthday-…` với ngày khác ngày đã ghi → `NotFound`); nếu có buổi hẹn sắp tới rơi đúng ngày → **chuyển sang dịp của buổi hẹn đó** (P49).
  - `casual-{d}` → chỉ khi `d` là hôm nay (giờ VN).
  - `couple_id` = cặp đang liên kết hoặc `None`.
- API (mọi route cần đăng nhập, `no-store`, mã dịp trong body):

| Method và đường dẫn | Body | Phản hồi |
|---|---|---|
| `GET /api/v1/gifts/occasions` | | 200 `{"items":[{"key","kind":"holiday"\|"birthday"\|"anniversary","holiday":"valentine"\|null,"date":"2027-02-14","days_left":64,"my_budget_vnd":null}]}`; 365 ngày tới, theo O12 |
| `PUT /api/v1/gifts/budget` | `{"occasion","amount_vnd": 500000 \| null}` | 200 `{"amount_vnd"}`; dịp buổi hẹn → gọi `SetGiftBudgetHandler` (cùng lỗi 404/409/422, **không phát sự kiện**); dịp khác → `gift_occasions` |
| `POST /api/v1/gifts/suggestion` | `{"occasion","restart": bool}` | 200 `{"suggestion": GiftSuggestion \| null}` (`null` = không có món nào hoặc đã hết 10 món); chưa có ngân sách → 409 `budget_required`; giới hạn `gift_suggest` (ghi lần thử trước khi tính) |
| `POST /api/v1/gifts/answer` | `{"occasion","answer":"chosen"\|"self"\|"none"\|"dismiss"\|"ready"}` | 204; `chosen` mà chưa có món đang hiện → 409 `no_suggestion`; `dismiss`/`ready` chỉ cho dịp lịch (dịp khác → 422 `answer`: `invalid`) |

  `GiftSuggestion` = `{"gift_name","price":{"min_vnd","max_vnd"},"reason":{"kind":"very_wanted"|"liked_tag"|"occasion"|"budget_fit","tag": "thư giãn"|null}}` (P59). `SuggestGiftHandler`: dựng `OccasionContext` → giới hạn → lấy `GetWishesForGiver { giver_id: actor }`, `GetPartnerTags { author_id: actor }`, `ideas.visible()`, `chosen_before(actor, couple_id, except = key)` → `selection::rank` → `next(shown)` (restart thì `shown = []`) → `show(…)` → trả. Không gọi `PlanEvents`.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-19: đủ các test dưới đây; thêm sau review: `writes_refuse_a_couple_that_changed_and_recreate_nothing`, `a_write_waiting_for_an_unlink_finds_the_couple_changed`, `a_write_waiting_for_a_link_finds_the_couple_changed`, `linking_deletes_both_users_occasion_states_but_keeps_history` (#60), `answers_follow_the_occasion_kind`, `restart_with_nothing_fitting_clears_the_round`, `a_plan_and_the_holiday_on_its_day_are_one_occasion_for_history`, unit `a_plan_evening_holds_every_calendar_occasion_on_its_day`, `a_changed_couple_builds_the_request_again_once`, và trong `openapi.rs` một test: route quà không có tham số đường dẫn hay query, `GiftSuggestion` chỉ có `gift_name`/`price`/`reason`.)

```rust
// unit (repo giả, FakeClock)
async fn suggestion_reads_wishes_for_the_actor_as_giver_and_tags_from_actors_notes()
async fn suggest_without_budget_is_budget_required()
async fn gift_actions_never_notify_plan_events()                // RecordingPlanEvents rỗng
async fn calendar_key_not_in_the_callers_calendar_is_not_found()
async fn calendar_key_on_a_plan_day_uses_the_plan()             // P49
// tests/integration/gifts_suggestions.rs
async fn linked_giver_gets_a_wish_based_suggestion_without_wish_text(pool: PgPool)   // Review Focus 1
async fn unlinked_giver_gets_catalogue_ideas(pool: PgPool)
async fn next_suggestion_skips_shown_and_restart_starts_over(pool: PgPool)
async fn chosen_gift_gets_minus_3_at_the_next_occasion(pool: PgPool)
async fn plan_budget_set_through_gifts_is_the_plan_gift_budget(pool: PgPool)   // GET /date-plans/{id} của An thấy my_gift_budget_vnd
async fn partners_view_is_unchanged_after_a_suggestion_is_chosen(pool: PgPool) // Review Focus 2: so từng phản hồi của Bình trước/sau
async fn partners_surprise_plan_key_is_404_on_every_gift_route(pool: PgPool)
async fn casual_key_only_for_today(pool: PgPool)
async fn thirty_first_suggestion_in_ten_minutes_is_429(pool: PgPool)
async fn occasions_list_is_ordered_and_ignores_gender_for_manual_asks(pool: PgPool)  // O12(a)
async fn routes_require_token_and_are_no_store(pool: PgPool)
async fn two_plans_on_a_holiday_pick_the_earliest(pool: PgPool)
fn config_rejects_negative_gift_weight()
```

- [x] **Step 2:** (Xong: không biên dịch, thiếu `Config::gift_weights`, `GIFT_SUGGEST_ACTION`, `GiftOccasionRepoError::CoupleChanged`, tham số cặp của các lệnh ghi; route chưa có.) `cargo test`: FAIL.
- [x] **Step 3:** (Xong. Thêm #60: `redeem` xóa `gift_occasions` của cả hai người, giữ `gift_history`. Mọi lệnh ghi `gift_occasions` nhận `couple_id` của ngữ cảnh, khóa `users … FOR SHARE` rồi cặp hiện tại `FOR SHARE OF c` (`unlinked_at IS NULL`) trước `insert_and_lock`; cặp khác → `CoupleChanged`, handler dựng lại ngữ cảnh và thử lại một lần, lần hai → 500; lần thử của giới hạn chỉ ghi một lần. Khác plan có chủ ý: `ready` không thay câu trả lời đã có và không đụng lịch sử (`UPDATE … WHERE answer IS NULL`, đổi repository của Task 5); `dismiss`/`ready` luôn theo mã dịp lịch kể cả khi có buổi hẹn trùng ngày (trả lời lời nhắc, P50), còn `chosen`/`self`/`none`, ngân sách, gợi ý theo buổi hẹn (P49); `restart` không bắt buộc (mặc định `false`); kiểm tra đầu vào trước mọi lần đọc (mã sai → 422 `occasion: invalid`, câu trả lời lạ → 422 `answer: invalid_choice`); kiểm tra ngân sách trước giới hạn (409 `budget_required` không tính lần thử); `restart` mà không còn món nào thì xóa `current_key` và `shown_keys` (sau đó "Chốt" → 409 `no_suggestion`); một buổi tối là một dịp (P49): với dịp buổi hẹn, mọi mã dịp lịch rơi đúng ngày buổi hẹn được tính là "dịp này" khi trừ −3 và khi câu trả lời mới thay món đã chốt; không handler quà nào giữ `PlanEvents` (WebSocket im lặng được kiểm ở test tích hợp); `privacy_sweep` thêm dữ liệu dò ngân sách Valentine `6 666 666` của An. Giới hạn đã biết: buổi hẹn đã bắt đầu hoặc bị hủy thì mã dịp lịch của ngày đó đứng riêng, nên món đã chốt bằng mã buổi hẹn bị tính là "dịp khác"; `answer(chosen)` lúc chưa liên kết chạy cùng lúc với "làm mới ghi chú" có thể để lại một dòng lịch sử `couple_id NULL`; `shown_keys` đọc ngoài khóa, hai yêu cầu gợi ý cùng lúc về lý thuyết có thể trả 500.) Viết code, `ApiDoc`, `cargo sqlx prepare -- --all-targets`. Cập nhật `privacy_sweep.rs`:
  - Dời `SURPRISE_STARTS_AT` (hiện `2027-02-14T12:34:00Z`) sang một ngày **không phải dịp lễ nào**, ví dụ `2027-03-27T12:34:00Z`, và sửa chuỗi tương ứng trong `FORBIDDEN_TEXT`: `GET /gifts/occasions` của Bình và Chi liệt kê Valentine `2027-02-14` một cách hợp lệ, nên chuỗi dò cũ sẽ làm test đỏ.
  - `GET /gifts/occasions` của Bình và Chi → 200 (không dữ liệu của An).
  - Vòng quét lệnh ghi bỏ qua route không có tham số đường dẫn (`has_path_param`), nên thêm hằng `BODY_KEYED_ROUTES` (mọi route `/gifts/*` và `/cat/next` ghi), một test khẳng định danh sách này khớp đúng các route đó trong OpenAPI, và với mỗi route: body dùng mã dịp `plan-{id buổi hẹn bất ngờ của An}` (hoặc `plan_id` cho `/cat/next`) → Bình và Chi nhận 404.
- [x] **Step 4:** (Xong: xem kết quả trong commit; review `code-reviewer` hai lượt, 0 lỗi chặn; đã sửa: xóa vòng khi `restart` không ra món, một buổi tối là một dịp (cả sinh nhật trùng ngày lễ), test chờ khóa thật với hủy liên kết và liên kết, kiểu `CalendarKind` cho danh sách dịp, bỏ biến `RecordingPlanEvents` không nối vào đâu.) Đủ kiểm tra backend: PASS.
- [x] **Step 5: Commit:** `feat(gifts): suggest gifts for an occasion with private budgets`

---

## Task 7: `POST /cat/next`: lời nhắc và gợi ý ngẫu nhiên

**Files:**
- Create: `gifts/application/next_cat_bubble/`, `tests/integration/cat_next.rs`
- Modify: `gifts/presentation/*`, `state.rs`, `routes.rs`, `shared/openapi.rs`, `attempt_limiter.rs` (`CAT_NEXT_ACTION = "cat_next"`, 60 / 10 phút / người), `tests/common/mod.rs` (`FakeClock::set(at)`), `tests/integration/{main.rs, privacy_sweep.rs}`

**Interfaces:**
- `POST /api/v1/cat/next` body `{"context":"home"}` hoặc `{"context":"date_plan","plan_id"}` → 200 `{"bubble": Bubble | null}`:
  - `{"kind":"reminder","stage":"early"|"late","prepared":bool,"days_left":n,"occasion":OccasionDto}`;
  - `{"kind":"gift","occasion":OccasionDto,"budget_required":bool,"suggestion":GiftSuggestion|null}` (có ngân sách thì server chọn luôn món đầu, như gọi `suggestion` với `restart: true`, để không tốn thêm một lượt giới hạn `gift_suggest`).
  - `OccasionDto` = `{"key","kind":"holiday"|"birthday"|"anniversary"|"date_plan","holiday":…|null,"date":"YYYY-MM-DD"|null,"plan_id":uuid|null}`.
- Thứ tự quyết định (P57; một bong bóng mỗi lần gọi):
  - `home`: (1) lời nhắc **muộn** của dịp lịch gần nhất đang tới hạn; (2) lời nhắc **sớm** gần nhất; (3) gợi ý ngẫu nhiên của buổi hẹn sắp tới có `due_appearance` sớm nhất; (4) `null`.
  - `date_plan`: chỉ gợi ý ngẫu nhiên của buổi hẹn đó (không thấy buổi hẹn → 404 như mọi route).
  - Lời nhắc: `prepared` = có buổi hẹn trùng ngày (`ListGiftPlansHandler` + `matches_plan_date`) hoặc `budget_vnd` của dịp; ghi `mark_reminder`; nếu `false` (tab khác vừa nhắc) thì xét ứng viên tiếp theo.
  - Gợi ý ngẫu nhiên: ghi `record_appearance`; nếu `false` thì ứng viên tiếp theo.
- Giới hạn `cat_next` ghi lần thử trước. Không gọi `PlanEvents`.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-19: đủ các test dưới đây; thêm: `reminder_days_left_is_the_real_count_when_first_opened_at_t_minus_5`, `reminders_follow_vietnam_day_boundaries`, `gift_bubble_with_a_budget_does_not_spend_the_suggestion_limit`, `a_gift_chosen_for_the_holiday_stops_the_plan_on_its_day`, `a_changed_start_time_recomputes_windows_without_reopening_used_ones`, `a_missed_window_is_skipped`, `bad_bodies_are_refused_before_counting_and_the_61st_call_is_429`, `route_requires_a_token_and_is_no_store`; unit: thứ tự quyết định, thử lại khi cặp đổi, "tab khác ghi trước" với repo giả, `Debug` không in tên món, ngày, id buổi hẹn; `openapi_documents_cat_next`.) Mỗi test đặt đồng hồ bằng `FakeClock::set` tới từng mốc (giờ VN), lộ trình: "test với đồng hồ giả để kiểm tra từng mốc ngày".

```rust
// tests/integration/cat_next.rs
async fn valentine_reminders_follow_every_milestone(pool: PgPool)   // T-8 null, T-7 early, T-6 null (đã nhắc), T-3 late, T-2 null, T null
async fn dismiss_stops_all_reminders_for_that_occasion_only(pool: PgPool)
async fn creating_a_plan_on_the_day_makes_late_reminder_say_ready(pool: PgPool)
async fn setting_an_occasion_budget_counts_as_prepared(pool: PgPool)
async fn birthday_and_anniversary_are_reminded_like_holidays(pool: PgPool)
async fn gender_rule_applies_to_reminders(pool: PgPool)             // Nam: không 19/11; Nữ: không 8/3, 20/10
async fn single_user_without_notes_gets_no_holiday_reminder(pool: PgPool)  // O11(b)
async fn plan_gift_bubbles_appear_once_per_window_at_most_three_times(pool: PgPool)  // dùng window_moment để đặt giờ
async fn first_plan_bubble_asks_budget_when_missing(pool: PgPool)
async fn answering_stops_plan_bubbles(pool: PgPool)                 // chosen / self / none
async fn together_plan_partners_have_independent_schedules(pool: PgPool)
async fn partners_surprise_plan_never_produces_a_bubble_for_partner(pool: PgPool)
async fn two_tabs_at_once_never_show_the_same_occasion_twice(pool: PgPool)   // tokio::join!; tab thứ hai có thể nhận bong bóng của dịp khác hoặc null; Review Focus 5
async fn date_plan_context_only_shows_that_plan(pool: PgPool)
async fn cat_next_never_notifies_the_plan_socket(pool: PgPool)      // client WebSocket của Bình không nhận gì
```

- [x] **Step 2:** (Xong: lib không biên dịch, thiếu `CAT_NEXT_ACTION` và `next_cat_bubble`; 20 test `cat_next` nhận 404 vì chưa có route.) `cargo test`: FAIL.
- [x] **Step 3:** (Xong. Lựa chọn có chủ ý: body sai → 422 `context: invalid_choice`, `plan_id: required | invalid | not_allowed`, JSON hỏng → 400; lần thử `cat_next` ghi sau khi kiểm body, trước mọi lần đọc; trang buổi hẹn đã qua hoặc đã hủy → 200 `{"bubble": null}`; trang chủ: nhắc muộn trước nhắc sớm, mỗi nhóm theo ngày rồi mã, rồi buổi hẹn theo thời điểm của đoạn tới hạn, giờ hẹn, id; lời nhắc luôn theo mã dịp lịch, lịch nhắc `upcoming(…, 7, true)` theo giới tính và O11; bong bóng `gift` gọi bước gợi ý của `SuggestGiftHandler` với `restart = true` mà không qua giới hạn `gift_suggest`; cặp đổi → quyết định lại một lần rồi 500. Thêm ngoài plan: lời nhắc có `has_plan` (P50 có hai câu "đã chuẩn bị": bằng buổi hẹn hay chỉ ngân sách); một buổi tối là một dịp (P49): câu trả lời kết thúc (`chosen`/`self`/`none`, không tính `ready`) lưu dưới mã dịp lịch của ngày buổi hẹn cũng dừng gợi ý ngẫu nhiên của buổi hẹn đó. Giới hạn đã biết: đoạn đã ghi lần hiện mà bước chọn quà lỗi (500) thì đoạn đó mất; món chốt dưới mã buổi hẹn không làm dịp lịch "đã chuẩn bị" khi buổi hẹn bị hủy; ngân sách đặt cho dịp lịch trước khi có buổi hẹn không thành ngân sách của buổi hẹn, nên bong bóng đầu vẫn hỏi ngân sách. Không truy vấn SQL mới, `.sqlx` giữ nguyên.) Viết code, `ApiDoc`, `cargo sqlx prepare -- --all-targets`, cập nhật `privacy_sweep.rs` (body `{"context":"date_plan","plan_id":<id buổi hẹn bất ngờ của An>}` của Bình → 404).
- [x] **Step 4:** (Xong: review `code-reviewer` hai lượt, 0 lỗi chặn; đã sửa cả hai lỗi quan trọng (`has_plan`, một buổi tối là một dịp) và các lỗi nhỏ (test ranh giới ngày VN, test tab khác ghi trước, test đổi giờ hẹn và đoạn bị bỏ lỡ, ghi chú đoạn bị mất, test `Debug` có tên món, đọc `same_evening` chỉ khi có đoạn tới hạn).) Đủ kiểm tra backend: PASS.
- [x] **Step 5: Commit:** `feat(gifts): decide when the cat reminds and suggests gifts`

---

## Task 8: Test quét quyền riêng tư, OpenAPI, seed và Docker

**Files:**
- Create: `backend/seeds/dev_gift_ideas.sql` (P56; mọi dòng qua `GiftIdeaFields::validate`), `tests/integration/dev_gift_ideas_seed.rs`
- Modify: `tests/integration/{privacy_sweep.rs, openapi.rs, main.rs}`

**Interfaces:**
- Dữ liệu dò thêm vào `privacy_sweep.rs`: Bình ghi mong muốn `"CANARYGIFTWISH rất muốn son 300k"`. An (người tặng) đặt ngân sách dịp Valentine Trắng (14/3, không có buổi hẹn nào trùng ngày, nên số này nằm ở `gift_occasions`) `6 666 666` qua `PUT /gifts/budget`, đặt ngân sách buổi hẹn cùng chọn `7 777 777` qua mèo, xin gợi ý và "Chốt món này".
- Với mọi `GET` trong `ApiDoc` và với `POST /cat/next`, `GET /gifts/occasions` gọi bằng token của An, Bình, Chi (admin): không phản hồi nào chứa `canarygiftwish`; không phản hồi nào của Bình hay Chi chứa `6666666`, `7777777`; không phản hồi nào của **Bình** có khóa `suggestion` khác `null`, khóa `gift_name`, hay khóa `history` ở bất kỳ độ sâu nào.
- `openapi_lists_every_plan_4_path`.
- `dev_gift_ideas_seed_is_valid`: nạp tệp seed vào DB test rồi `GET /admin/gift-ideas` → đủ 15.

- [x] **Step 1: Viết test.**

```rust
async fn giver_never_receives_wish_text_through_any_endpoint(pool: PgPool)
async fn recipient_and_admin_never_see_gift_state_or_budgets(pool: PgPool)
async fn sweep_covers_at_least_the_known_get_paths(pool: PgPool)          // thêm đường dẫn kế hoạch 4
async fn openapi_lists_every_plan_4_path(pool: PgPool)
async fn dev_gift_ideas_seed_is_valid(pool: PgPool)
```

- [x] **Step 2:** `cargo test`: PASS ngay. Nếu FAIL, đó là lỗ hổng thật: sửa ở use case, không sửa test.
- [x] **Step 3:** `docker compose build backend && docker compose up -d`; gọi `GET /api/v1/health`, `POST /api/v1/cat/next` không token (401). `cargo sqlx prepare --check -- --all-targets`.
- [x] **Step 4: Commit:** `test: extend the privacy sweep to gift suggestions and occasion budgets`

---

## Task 9: Frontend: kiểu dữ liệu, API, trang quản trị kho quà

**Files:**
- Create: `shared/money.ts` (chuyển `formatVnd` từ `date-plans/format.ts` và `parseVnd` từ `admin/placeForm.ts`, sửa mọi chỗ import; thêm `parseShortVnd`: "500k" → 500 000, "1tr" → 1 000 000, "1,5tr" → 1 500 000, số thường như `parseVnd`, còn lại từ chối), `features/cat/{api.ts (mở rộng), occasions.ts}`, `features/admin/{giftIdeasApi.ts, giftIdeaForm.ts, GiftIdeasPage.tsx, GiftIdeaFormPage.tsx}`, test cạnh file
- Modify: `shared/api/types.ts`, `app/router.tsx`, `features/admin/AdminHomePage.tsx` (link "Kho quà")

**Interfaces:**
- Kiểu: `OccasionDto`, `GiftSuggestionDto`, `CatBubbleDto` (hợp nhất có `kind`), `GiftOccasionsDto`, `AdminGiftIdeaDto`.
- `occasions.ts`: `HOLIDAY_LABELS` (P55), `occasionLabel(dto)` → "Valentine", "sinh nhật người ấy", "buổi hẹn tối thứ 7" (dùng `planTitle`), `occasionDate(dto)` → "14/02".
- Router: `/admin/gift-ideas`, `/admin/gift-ideas/new`, `/admin/gift-ideas/:id` trong `RequireAdmin`.
- `GiftIdeasPage`: ô tìm, lọc "Đang hiện / Đã ẩn / Tất cả", thẻ chồng (#29): tên, loại quà, giá, thẻ, dịp, nhãn "Đã ẩn"; "Sửa", "Ẩn"/"Hiện"; `Pagination`; "Thêm ý tưởng quà".
- `GiftIdeaFormPage`: tên; "Loại quà" (ô chọn từ `GET /admin/gift-types`, kèm "Không gắn loại"; giá trị cũ không còn trong danh sách → hiện kèm nhãn "Loại quà không còn trong từ điển"); giá min/max (nút nhanh như trang buổi hẹn); thẻ cách nhau bằng dấu phẩy; "Dịp phù hợp" là các ô chọn với tên của P55; lỗi trường như kế hoạch 2.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-25: đủ bảy tên test dưới đây, thêm test cho API, biểu mẫu, danh sách loại quà không tải được, thẻ rời trang đang lọc.)

```tsx
test('money helpers moved to shared keep their output')        // "500k", "1,5tr"
test('parseShortVnd reads k and tr and rejects garbage')        // "150k", "1tr", "1,5tr", "abc", "1.5"
test('occasion labels cover every holiday code')
test('gift idea routes require admin')
test('gift idea form shows field errors and saves occasions')
test('stale gift type is shown with a warning')
test('hide asks for confirmation and updates the card')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck. (Xong. Khác phần Interfaces có chủ ý: API không gửi giờ bắt đầu của buổi hẹn, nên `occasionLabel(dto, planStartsAt?)` nhận thêm giờ này, thiếu thì trả "buổi hẹn"; thêm `capitalizeFirst`, `formatVndRange`; `parseShortVnd` nhận tối đa hai chữ số sau dấu phẩy, từ chối "1,500k" vì có thể là 1 500 đ hoặc 1,5 triệu; loại quà chỉ khác hoa thường với từ điển không bị báo, vì backend so không phân biệt hoa thường. Trang sửa chờ dữ liệu mới của lần mở đó rồi mới điền biểu mẫu; `storeSavedGiftIdea` chỉ hủy lượt tải danh sách và của chính ý tưởng đó.)
- [x] **Step 3: Commit:** `feat(frontend): add gift api client and admin gift idea pages`

---

## Task 10: Frontend: sprite và hiệu ứng của mèo

**Files:**
- Create: `features/cat/{CatSprite.tsx, CatSprite.module.css, cat-sprite.svg}`, test cạnh file
- Modify: `features/cat/{CatBubble.tsx, CatBubble.module.css}` (dùng `CatSprite`; giữ hành vi thu gọn, Escape và con trỏ của kế hoạch 2), xóa `cat-placeholder.svg` khi không còn ai dùng

**Interfaces:**
- `cat-sprite.svg` (O10a): `viewBox="0 0 128 32"`, 4 khung 32×32 theo P57, mỗi ô pixel là một `<rect>` (màu kem, viền nâu đậm, mắt kiểu anime, ngón trỏ ☝️ ở khung 2); `shape-rendering="crispEdges"`. Ghi chú đầu tệp: "Placeholder by Claude; replace with the artist's sprite: one row of 4 frames, 32×32 each, same order."
- `CatSprite({ pose: 'idle' | 'peek' | 'point', animate: boolean })`: hiển thị 96×96 (`background-size: 384px 96px`, `image-rendering: pixelated`); `peek` chạy hiệu ứng trượt vào 400 ms; `idle` chớp mắt mỗi 4 s; `prefers-reduced-motion` → không trượt, không chớp. `alt`/`aria-hidden` như kế hoạch 2 (hình trang trí).
- `CatBubble` thêm prop `initiallyOpen` (mặc định `true`, giữ hành vi kế hoạch 2; `false` để mèo hiện thu gọn khi không có gì để nói, P52) và `pose` theo trạng thái (mở → `point`, thu gọn → `idle`, lần đầu hiện → `peek` rồi `point`).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('sprite shows the frame for each pose at 96px with pixelated rendering')
test('reduced motion turns off slide and blink')
test('bubble still collapses on text tap and Escape and reopens from the cat')   // hồi quy kế hoạch 2
test('bubble can start collapsed with initiallyOpen false')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck. Xem tay ở khung 375×812 (sáng/tối, giảm chuyển động): mèo thu gọn chiếm khoảng 84 px của mép trái như P26, bong bóng không che quá nửa màn hình (jsdom không đo được bố cục nên kiểm tra này làm bằng tay). (Xong. Đo bằng trình duyệt: mèo thu gọn 84 px, bong bóng câu hỏi ghi chú khoảng 18% màn hình. Ứng dụng chưa có giao diện tối nên sáng và tối giống nhau. Thêm ngoài plan: `src/test/moduleStyles.ts` để test đọc được CSS thật; góc trong suốt của mèo thu gọn không nhận chạm. Bong bóng mới muốn trượt vào lại thì bên gọi đổi `key`.)
- [x] **Step 3: Commit:** `feat(frontend): animate the pixel cat with a sprite sheet`

---

## Task 11: Frontend: mèo nhắc dịp và gợi ý quà

**Files:**
- Create: `features/cat/{CatHost.tsx, GiftCat.tsx, giftFlow.ts, catLines.ts, GiftCat.module.css}`, test cạnh file
- Modify: `features/home/HomePage.tsx` (`CatHost` thay `NotePromptCat`, nút "Gợi ý quà"), `features/date-plans/{DatePlanPage.tsx, TogetherPlan.tsx, SurprisePlan.tsx}` (`CatHost context="date_plan"`, nút "Gợi ý quà", ẩn mèo khi `PickOverlay` mở), `features/date-plans/NewDatePlanPage.tsx` (ngày điền sẵn từ `location.state.date`, giờ mặc định 19:00 giờ VN; không đọc ngày từ URL, P59)

**Interfaces:**
- `CatHost({ context })`: có câu hỏi ghi chú (kế hoạch 2) → `NotePromptCat` (chỉ ở trang chủ); không thì `GiftCat`. Gọi `POST /cat/next` **một lần** khi trang mở và tab đang hiện (`document.visibilityState === 'visible'`), chặn lần gọi thứ hai của `StrictMode` bằng `useRef`, không gọi lại khi bong bóng đang mở; lỗi mạng hay 429 → im lặng (mèo vẫn hiện thu gọn), không báo lỗi. Không có bong bóng → mèo thu gọn (`initiallyOpen={false}`); chạm mèo → luồng tự hỏi (P52).
- `giftFlow.ts` (`useReducer`): trạng thái `idle` → `askKind` ("Quà này cho dịp lễ hay đi date thường?") → `pickOccasion` / `pickPlan` → `askBudget` → `suggest` → `exhausted` / `none` → `done`. Hành động tương ứng các nút của P50, P52, P53. Test reducer thuần.
- `catLines.ts`: hàm thuần `reminderLine(bubble)`, `suggestionLine(suggestion, occasion)`, `budgetQuestion(occasion)` theo đúng câu của P50, P53, P55; giá dùng `formatVnd` ("tầm 300k", "tầm 200k-300k").
- `GiftCat`: bong bóng của `CatBubble`; nút theo P50/P53; "Tạo buổi hẹn" → `navigate('/date-plans/new', { state: { date } })`; "Gợi ý quà" từ lời nhắc → luồng gợi ý của dịp đó; ô ngân sách nhập "500k", "1tr", "1,5tr" hoặc số (`parseShortVnd` của `shared/money.ts`, viết ở Task 9), `readOnly` khi đang gửi, dòng "Chỉ mình bạn thấy"; vùng `aria-live="polite"` đọc câu thoại mới. Thao tác thành công không động tới query của buổi hẹn (trừ khi đặt ngân sách buổi hẹn: làm mới `['date-plan', id]` để ô "Ngân sách quà của bạn" cập nhật).
- Lỗi: `budget_required` → chuyển sang hỏi ngân sách; `no_suggestion` → tải lại gợi ý; `plan_closed`/404 → "Buổi hẹn này đã qua hoặc đã hủy." rồi đóng; 429 → "Mèo hơi mệt, bạn thử lại sau ít phút nhé."

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:** (Xong: 66 trên 71 test mới đỏ khi code còn là khung rỗng; 5 test còn lại giữ hành vi đã có. Thêm test cho focus, câu trả lời đến muộn, tab ẩn, từng loại lỗi, bấm đúp, mã dịp không vào URL hay console.)

```tsx
test('note prompts win over gift bubbles on the home page')
test('cat/next is called once per page visit, also under StrictMode, and not while a bubble is open')
test('with nothing to say the cat stays collapsed and tapping it starts a manual ask')
test('early reminder offers create plan, suggest gift and no')
test('create plan opens the new plan page with the occasion date')
test('late reminder for a prepared occasion asks if you are ready')
test('first plan bubble asks the budget then shows a suggestion')
test('suggestion line uses the reason template and never other text')   // chỉ tên món, thẻ, giá, dịp
test('another suggestion moves on and exhaustion offers change budget')
test('choose, self and no gift answer and close the bubble')
test('manual ask on home asks holiday or casual then lists occasions or plans')
test('manual ask on a date plan page skips the questions')
test('cat hides while the pick overlay is open')
test('new plan page prefills the date from router state and never puts it in the URL')
test('reducer: every transition of the gift flow')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck, build. (Xong. Lựa chọn có chủ ý: `CatBubble.tsx` thêm `open`, `onOpen`, `openLabel`, `focusRequestRef` để bên gọi mở/đóng mà không mất focus; các nút nằm trong `GiftActions.tsx`; `done` của luồng là quay về `idle`, thu gọn; thêm trạng thái `thinking` và `notice`. Chọn dịp xong luôn hỏi server, `budget_required` thì mới hỏi ngân sách. `/cat/next` gọi bằng promise thường, không `useMutation` (P65), vì phải bỏ câu trả lời đến muộn. Lượt nào đã có câu hỏi ghi chú thì không gọi `/cat/next` nữa. Buổi hẹn đã qua hoặc đã hủy: mèo vẫn hiện, nút "Gợi ý quà" thì không. Trang chủ lùi các liên kết sang phải 76 px ở màn hình dưới 640 px để mèo không che. Danh sách dịp cuộn trong bong bóng (tối đa 40vh). Giới hạn đã biết: câu trả lời của `/cat/next` đến sau khi người dùng đã tự hỏi thì bị bỏ, dù server đã tính là đã hiện; không biết số ngân sách thì mèo nói "vừa ngân sách của bạn"; "Date thường" chỉ liệt kê 20 buổi hẹn đầu.)
- [x] **Step 3: Commit:** `feat(frontend): let the cat remind occasions and suggest gifts`

---

## Task 12: Test end-to-end bằng Playwright

**Files:**
- Create: `frontend/e2e/gifts.spec.ts`
- Modify: `frontend/e2e/{global-setup.ts, helpers.ts}` (tạo 2 ý tưởng quà e2e cố định theo tên nếu chưa có; xóa mong muốn cũ của tài khoản e2e Bình ở bước chuẩn bị)

**Interfaces:**
- Kịch bản (P66): An và Bình liên kết; Bình ghi mong muốn "rất muốn nến thơm tầm 300k"; An mở trang chủ → "Gợi ý quà" → "Date thường" → "Không gắn với buổi hẹn nào" → 500k → bong bóng có "Nến thơm" và "tầm 300k", không có "rất muốn nến thơm tầm 300k" nguyên văn → "Chốt món này" → bong bóng đóng. Bình tải lại `/wishes`, `/`, `/date-plans`: trang không chứa "Nến thơm" ngoài chính dòng mong muốn của Bình, danh sách mong muốn giữ nguyên số dòng. Thêm: An tạo buổi hẹn cùng chọn, mở trang buổi hẹn, "Gợi ý quà" → hỏi ngân sách (vì chưa có) → nhập 400k → gợi ý; Bình mở cùng buổi hẹn: ô ngân sách quà của Bình vẫn trống.
- Lời nhắc (chạy được với đồng hồ thật): An ghi ngày sinh Bình là hôm nay + 5 ngày (giờ VN) → trang chủ hiện "Còn 5 ngày nữa là sinh nhật người ấy…" → "Không" → tải lại, không nhắc nữa. Lần chạy sau vẫn chạy được vì bước chuẩn bị hủy liên kết, mà hủy liên kết xóa trạng thái dịp của cả hai (P62). Gợi ý ngẫu nhiên và các mốc ngày khác cần đồng hồ giả: đã có ở Task 7.

- [x] **Step 1:** Viết kịch bản. Chạy `npm run e2e` với backend đang chạy. Kết quả mong đợi: 4 file PASS (3 cũ + `gifts.spec.ts`). Không thêm `waitForTimeout` cố định.
  - Ghi chú khi làm: mèo chỉ hỏi "Quà cho buổi hẹn nào?" khi có buổi hẹn sắp tới (P52), nên kịch bản đầu tạo một buổi hẹn trước (Bình tạo). Bước chuẩn bị xóa mong muốn và ngày sinh người ấy của cả An, Bình, Chi, trả lời các câu hỏi ghi chú đang chờ. WebSocket không phát `changed` khi thao tác quà: giữ ở test backend (Task 6), không lặp lại ở e2e. Chạy cả bộ quá khoảng 4 lần trong 10 phút sẽ chạm giới hạn `cat_next` (429).
- [x] **Step 2:** Lint, format:check, typecheck, `npm test`.
- [x] **Step 3: Commit:** `test(e2e): add gift suggestion privacy scenario`

---

## Task 13: Kiểm tra toàn bộ, tài liệu và review

**Files:**
- Modify: `README.md` (nạp `dev_gift_ideas.sql`, cách thay sprite mèo, mèo chỉ hiện khi có dịp: cách thử bằng tay — tạo ghi chú sinh nhật 5 ngày tới, hoặc tạo buổi hẹn rồi chờ đoạn đầu), `.claude/CLAUDE.md` (§0.2 trạng thái), `docs/DECISIONS.md` (quyết định phát sinh), lộ trình (kế hoạch 4 đã viết chi tiết và đã làm)

- [x] **Step 1:** Chạy đủ kiểm tra backend (`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo check`, `cargo test`, `cargo build`, `cargo sqlx prepare --check -- --all-targets`) và frontend (`npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test`, `npm run build`, `npm run e2e`). `cargo tree -d` và `npm ls`: không có gì mới so với `main`. Ghi output; lệnh nào lỗi thì báo nguyên văn.
  - Kết quả (2026-12-30, chạy lại sau bản sửa ở Step 3): mọi lệnh backend đạt, 692 test unit và 494 test tích hợp. Frontend: lint, format:check, typecheck, build đạt; 666/666 test, chạy dạng `npm test -- --shard=N/3 --maxWorkers=3` (không chạy `npm test` thường); `npm run e2e` 6/6. `cargo tree -d` giống `main`; `Cargo.lock` và `package-lock.json` không đổi.
- [x] **Step 2: Kiểm tra tay** ở khung 375×812 với hai trình duyệt (An và Bình), sau khi nạp `dev_gift_ideas.sql`:
  1. Admin thêm một ý tưởng quà, gắn loại "Nến thơm", dịp Valentine; ẩn rồi hiện lại.
  2. An ghi ngày sinh Bình là 5 ngày sau hôm nay → mở trang chủ → mèo ló ra, giơ tay, nhắc "Còn 5 ngày nữa là sinh nhật người ấy…"; tải lại → không nhắc lại.
  3. "Gợi ý quà" → nhập 500k → gợi ý theo mong muốn của Bình; "Gợi ý khác" vài lần tới khi hết; "Chốt món này".
  4. Bình mở mọi trang: không thấy dấu vết; trang buổi hẹn chung không đổi, không tự tải lại.
  5. Thu gọn bong bóng, chạm mèo mở lại; bật "giảm chuyển động": mèo không trượt, không chớp.
  6. Mèo thu gọn chiếm một góc nhỏ ở mép trái; chạm vào thì mở luồng "Gợi ý quà". (Việc làm mới ghi chú xóa lịch sử được chứng minh bằng test tích hợp ở Task 5, không kiểm tra tay được vì sau hủy liên kết −3 vốn đã không áp dụng cho cặp mới.)
  - Kết quả (2026-12-30): cả 6 điểm đạt, bằng Chromium do kịch bản Playwright điều khiển, hai phiên riêng, xem lại bằng ảnh chụp. Không thử trên điện thoại thật, Safari hay Firefox. Đã xóa dữ liệu thử.
- [x] **Step 3:** Nhờ subagent `code-reviewer` review toàn bộ nhánh, chú trọng: câu gốc mong muốn không lộ cho người tặng; người nhận không biết gì về gợi ý; ngân sách không lộ; `GetWishesForGiverHandler` và mã dịp `plan-{id}` kiểm tra quyền đúng; thứ tự khóa và transaction của làm mới ghi chú/hủy liên kết; `record_appearance` chịu được hai tab; lịch dịp và Thất tịch đúng; không có sự kiện WebSocket. Sửa lỗi tìm được, kèm test.
  - Kết quả (2026-12-30): 0 lỗi chặn, 1 quan trọng, 4 nhỏ; không thấy đường lộ câu gốc, ngân sách hay gợi ý. Đã sửa: hai tab cùng hỏi món thứ 10 thì trả 500 (giờ là "hết ý", test đỏ trước). Đã thêm: test so nguyên văn mọi câu trả lời GET của người nhận và admin trước và sau khi "Chốt món này" (điểm M2 của Task 8). Không sửa, chủ dự án đã chấp nhận (#64): mở hai tab thì "Chốt món này" có thể ghi món tab kia đang hiện (hệ quả của P59). Đã sửa ngày 2026-12-31 (#63, sửa P62): mã dịp sinh nhật còn lại sau "Làm mới ghi chú" nếu được tạo giữa lúc hủy liên kết và lúc trả lời.
  - Thêm theo ý chủ dự án (#62): ở màn hình dưới 640 px, các nút và form của trang buổi hẹn lùi sang phải để mèo không che; `gifts.spec.ts` kiểm tra vị trí và chiều cao nút (đỏ trước khi sửa).
- [x] **Step 4: Commit** (khi được đồng ý): `docs: record plan 4 state and run instructions`
- [x] **Step 5:** Báo cáo chủ dự án theo mẫu global CLAUDE.md §14. Hỏi có push hoặc mở PR không.

---

## Phụ lục A: Bảng Thất tịch 2026-2035 (P49, P64)

Ngày 7 tháng 7 âm lịch Việt Nam (UTC+7), quy ra dương lịch. Subagent `researcher` đối chiếu ngày 2026-12-12: lịch âm Việt Nam (vov.vn, xemlicham.com, baolamdong.vn) và lịch của Đài Thiên văn Hồng Kông (`https://www.hko.gov.hk/en/gts/time/calendar/text/files/T{năm}e.txt`, UTC+8). Cả 10 năm hai bên trùng nhau; không năm nào có tháng 7 nhuận (2028 nhuận tháng 5, 2031 nhuận tháng 3, đều trước tháng 7). Năm 2033: các nguồn ghi tháng nhuận khác nhau (tháng 11 theo HKO), nhưng mọi nguồn đều cho mùng 1 tháng 7 là 26/07/2033, nên ngày Thất tịch không đổi; Task 1 Step 3 tra lại trên trang âm lịch Hồ Ngọc Đức.

| Năm | Thất tịch | Năm | Thất tịch |
|---|---|---|---|
| 2026 | 19/08/2026 | 2031 | 24/08/2031 |
| 2027 | 08/08/2027 | 2032 | 12/08/2032 |
| 2028 | 26/08/2028 | 2033 | 01/08/2033 |
| 2029 | 16/08/2029 | 2034 | 20/08/2034 |
| 2030 | 05/08/2030 | 2035 | 10/08/2035 |

Sau 2035: thêm dòng vào bảng (`qixi.rs`) và vào phụ lục này. Khi khởi động, backend ghi `warn!` nếu năm sau không còn trong bảng (không dùng test phụ thuộc đồng hồ thật, vì test đó sẽ tự đỏ vào một ngày bất kỳ).

## Phụ lục B: Việc cố ý để lại cho sau

- Sprite của họa sĩ pixel (spec §6.7): thay `cat-sprite.svg` đúng hợp đồng P57, không sửa code.
- Gợi ý cửa hàng mua quà, thông báo đẩy, email nhắc dịp: ngoài phạm vi bản đầu (spec §2).
- Các việc còn treo của kế hoạch 3 (ghi chú `handoff-2026-12-12-plan-3-task-19-done.md`, mục "Owner list"): chuỗi tiếng Việt Claude tự soạn, lựa chọn giao diện, test chập chờn, các món nợ kỹ thuật (feature nhập từ feature khác: Task 9 của kế hoạch này chỉ dọn phần tiền tệ), `e2e/node.d.ts`, mã lỗi `not_allowed`/`exactly_one`, index khóa ngoại của `date_plan_*`, giới hạn `POST /date-plans`, hook WebSocket khi đã đăng xuất. Các mục này **ngoài phạm vi** kế hoạch 4. Nếu chủ dự án muốn xử lý, chúng thành một kế hoạch hoặc PR riêng; làm trước Task 1 thì đỡ xung đột hơn, vì vài mục (index, giới hạn) chạm cùng tệp với kế hoạch này.
- Lịch âm sau 2035 (Phụ lục A).
