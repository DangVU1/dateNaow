# Kế hoạch 3: Địa điểm, buổi hẹn, khung chat chọn địa điểm — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Nếu plugin Superpowers không có, chạy cùng mô hình bằng tay như `docs/DECISIONS.md` #10 (addendum).

**Goal:** Quản trị viên nhập kho địa điểm (thêm, sửa, ẩn, tải ảnh, giờ mở cửa). Người dùng tạo buổi hẹn ở hai chế độ: **cùng chọn** (hai người chọn địa điểm trong một khung chat chỉ dùng để chọn chỗ, có lựa chọn đang chờ, màn hình mờ, thẻ nảy lên và hiệu ứng "Chốt kèo! 🎉") và **bất ngờ** (chỉ người tạo thấy). Gợi ý địa điểm theo đúng các bước lọc và xếp hạng của spec §7.1. Ngân sách quà là của riêng từng người. Hủy liên kết thì hủy các buổi hẹn chưa diễn ra. Luồng chính có test end-to-end bằng Playwright trên hai "điện thoại".

**Architecture:**
- Thêm hai module vào modular monolith: `places` (kho địa điểm, ảnh, dịch vụ gợi ý thuần) và `date_plans` (buổi hẹn, ngân sách quà, vị trí, khung chat, lựa chọn, WebSocket), cùng route quản trị địa điểm trong `admin` (`.claude/CLAUDE.md` §3.1).
- Dịch vụ gợi ý `places::domain::services::recommend` là hàm thuần: nhận danh sách địa điểm và đầu vào, trả danh sách đã xếp hạng. Không phụ thuộc DB, HTTP hay tokio, nên mỗi bước của §7.1 có test unit riêng.
- **Mọi thao tác đi qua REST**; WebSocket chỉ là kênh **báo hiệu** "có gì đó đổi rồi, tải lại đi". Tin nhắn WebSocket không mang dữ liệu, nên không thể làm lộ dữ liệu. PostgreSQL luôn là nguồn sự thật (spec §8).
- Quyền riêng tư kiểm tra ở tầng Application: buổi hẹn bất ngờ chỉ người tạo thấy, ngân sách quà chỉ chủ thấy, tọa độ của người kia không bao giờ rời server.

**Tech Stack:** giữ nguyên kế hoạch 1 và 2 (`.claude/CLAUDE.md` §2.4). Cần duyệt: bật thêm feature của crate đã có, một dev-dependency backend và Playwright (P45, mục "Phiên bản và phụ thuộc").

**Spec:** `docs/superpowers/specs/2026-11-23-datenaow-design.md` §2, §6.5, §6.6, §6.8 (phần địa điểm), §7.1, §8 (phần WebSocket và phân quyền), §9. Lộ trình: `docs/superpowers/plans/2026-11-25-datenaow-roadmap.md`, mục "Kế hoạch 3". Việc kế hoạch 2 để lại: Phụ lục B của kế hoạch 2.

**Review:** subagent `reviewer` đã review bản nháp ngày 2026-12-01 (4 lỗi chặn, 12 lỗi quan trọng, 9 lỗi nhỏ), có đối chiếu code thật. Bản này đã sửa hết: test quét quyền riêng tư được cập nhật ngay trong task thêm route (không đợi Task 11) và không dùng chuỗi dò "quận 12" nữa; điểm đánh giá lưu `rating_x10 SMALLINT` (sqlx chưa bật kiểu số thập phân); hạn chờ xác thực WebSocket đọc từ `Config` thay cho `tokio::time::pause`; vị trí làm tròn 2 chữ số kèm giới hạn số lần cập nhật và ghi rõ rủi ro còn lại (P33); dòng hệ thống ghi người thực hiện; bảng sự kiện WebSocket theo từng use case (đổi ngân sách quà không phát sự kiện); giới hạn ảnh đếm đúng từng byte; WebSocket giới hạn kích thước tin, không cần tách khỏi `TimeoutLayer`; e2e dùng tài khoản cố định; `apiFetch` nhận `FormData`; ràng buộc khóa ngoại giữa dòng chat và buổi hẹn; O6 thêm lựa chọn (d); nói rõ trọng số là "xu hướng mạnh", không phải thứ tự tuyệt đối.

---

## Cách đọc kế hoạch này

- **Quyết định của chủ dự án**, không bàn lại: spec đã duyệt, `.claude/CLAUDE.md`, và `docs/DECISIONS.md` từ #1 đến #31.
- **Câu hỏi cho chủ dự án (O4-O8):** những chỗ chỉ chủ dự án quyết được, vì thay đổi điều người dùng thấy hoặc thêm phụ thuộc lớn. Mỗi câu có phương án Claude khuyên. Kế hoạch viết theo phương án được khuyên; nếu bạn chọn khác, task nào phải sửa được ghi ngay trong câu hỏi.
- **Đề xuất của Claude (P31-P48):** những gì spec để ngỏ (spec §9) hoặc không nói tới. Duyệt kế hoạch tức là duyệt các đề xuất này. Chúng được ghi vào `docs/DECISIONS.md` (#32 trở đi) ngay khi được duyệt (Task 0).
- Mã code viết bằng tiếng Anh. Chữ trên giao diện viết bằng tiếng Việt, ghi sẵn trong từng task.

## Câu hỏi cần chủ dự án trả lời

| Mã | Câu hỏi | Các lựa chọn | Claude khuyên |
|---|---|---|---|
| **O4** | **Nhánh làm kế hoạch 3.** Kế hoạch 2 đang ở PR #3, chưa merge. | (a) Chờ PR #3 merge vào `main`, rồi tách `feat/plan-3-places-date-plans` từ `main`. (b) Tách ngay từ `feat/plan-2-couples-notes-wishes`, sau này rebase lên `main`. | **(a)**: kế hoạch 3 sửa `couples` (Task 8, 10), nên tách từ `main` đã có kế hoạch 2 tránh rebase có xung đột. **Chủ dự án đã chọn (a) trong chat ngày 2026-12-01.** |
| **O5** | **Thẻ "không thích" khi gợi ý địa điểm.** Spec §7.1 chỉ dùng thẻ "thích" rút từ "Về người ấy". Ghi chú "dị ứng hải sản" tạo thẻ "không thích" (kế hoạch 2) nhưng spec không dùng nó cho địa điểm. | (a) Bỏ qua, đúng spec. (b) **Trừ điểm**: địa điểm có thẻ người ấy không thích bị xếp thấp hơn, nhưng vẫn có thể hiện. (c) Loại hẳn. | **(b)**. Ví dụ: ghi chú "Người ấy dị ứng hải sản" → quán có thẻ `hải sản` tụt xuống cuối danh sách thay vì đứng đầu vì điểm cao. Không loại hẳn vì từ điển có thể hiểu nhầm. Chọn (b) hoặc (c) là **thêm vào spec §7.1** (ghi DECISIONS). Chọn (a) thì bỏ trọng số `dislike` ở Task 1 và Task 6. |
| **O6** | **Tên người ấy trên thanh chat** (spec §6.6 mockup; P24 để kế hoạch 3 quyết). App chưa có "tên hiển thị". | (a) Thêm `display_name` vào hồ sơ, người kia thấy. (b) **Biệt danh riêng**: mỗi người tự đặt biệt danh cho người ấy (ví dụ "Gấu", "Bình"), lưu ở dòng `couple_members` của chính mình, chỉ mình thấy; chưa đặt thì hiện "Người ấy". (c) Phần trước `@` của email người ấy (P24 đã cho thấy email). (d) Luôn hiện chữ "Người ấy", không làm thêm gì. | **(b)**: không lộ thêm dữ liệu nào cho người kia, tự mất khi hủy liên kết, không đổi P24, và tên thân mật hợp không khí của app. Đây là **tính năng nhỏ ngoài lộ trình** (một migration, một API, một ô nhập: Task 10 và phần biệt danh của Task 17). (d) là phạm vi nhỏ nhất: bỏ Task 10 và phần biệt danh của Task 17. (c) không lộ thêm gì nhưng trông máy móc ("dangvu.1998"). (a) thêm một trường hồ sơ người kia thấy (sửa spec §6.1 và P24). |
| **O7** | **Cách WebSocket xác thực.** Trình duyệt không gắn được header `Authorization` khi mở WebSocket. | (a) **Tin nhắn đầu tiên**: mở kết nối xong, trình duyệt gửi `{"type":"auth","token":"<access token>"}` trong 5 giây. (b) Vé dùng một lần: gọi REST lấy vé 30 giây rồi mở `…/ws?ticket=…`. (c) Token trong URL (`?token=`). | **(a)**: token không nằm trong URL nên không vào log của proxy; không cần bảng vé. (b) an toàn tương đương nhưng thêm một endpoint và bảng. (c) **không nên**: URL hay bị ghi log. Spec §8 "xác thực bằng JWT lúc mở kết nối" vẫn đúng với (a), vì server chưa gửi gì trước khi xác thực xong. |
| **O8** | **Ảnh địa điểm và dữ liệu EXIF.** Ảnh chụp bằng điện thoại thường chứa EXIF (tọa độ GPS nơi chụp, đời máy, giờ chụp). | (a) **Giữ nguyên tệp** admin tải lên, chỉ kiểm tra định dạng. (b) Giải mã rồi mã hóa lại ảnh bằng crate `image =0.25.10` (bỏ hết EXIF, nhưng thêm khoảng 7 crate trực tiếp và nhiều crate gián tiếp, build chậm hơn). | **(a)** cho bản đầu: ảnh là ảnh quán, chụp tại quán, nên GPS trong EXIF chỉ là vị trí công khai của quán. Rủi ro còn lại: ảnh chụp ở nhà rồi tải lên. Task 13 nhắc admin trên trang tải ảnh: "Nên dùng ảnh đã xuất lại hoặc chụp màn hình; ảnh gốc từ điện thoại có thể chứa vị trí nơi chụp." Chọn (b) thì Task 3 thêm crate và bước mã hóa lại. |

## Đề xuất cần duyệt cùng kế hoạch

Bạn có thể đồng ý cả bảng hoặc phản đối từng mục. Mục nào bị từ chối thì mình sửa kế hoạch rồi trình lại phần đó.

### Nhóm A: ảnh hưởng tới người dùng

| Mã | Đề xuất | Lý do / ví dụ | Nếu bạn không đồng ý |
|---|---|---|---|
| **P31** | **Vòng đời và ai thấy buổi hẹn.** Ngày giờ phải ở tương lai và không quá 1 năm tới. Buổi hẹn "sắp tới" khi chưa tới giờ hẹn; tới giờ thì thành **lịch sử**: chỉ xem, mọi thao tác trả 409 `plan_closed`, WebSocket từ chối. Chế độ **cùng chọn** cần đang liên kết lúc tạo (không thì 409 `not_linked`); chế độ **bất ngờ** dùng được cả khi chưa liên kết. Buổi hẹn cùng chọn: cả hai người trong cặp đều xem, sửa giờ hoặc ngân sách đi chơi, và hủy được (khung chat có dòng hệ thống "Người ấy đã đổi giờ hẹn" chẳng hạn). Buổi hẹn bất ngờ: chỉ người tạo. Người khác gọi tới buổi hẹn mình không được thấy nhận **404** (không phải 403), để không lộ là buổi hẹn đó có tồn tại. Hủy buổi hẹn không xóa: nó vào lịch sử với nhãn "Đã hủy". Sau khi hủy liên kết, buổi hẹn cùng chọn **đã diễn ra** vẫn ở lịch sử của cả hai. | Ví dụ: An tạo buổi hẹn bất ngờ tối 14/2. Bình gọi `GET /date-plans/{id}` bằng đúng id đó → 404, giống hệt id không tồn tại. Giới hạn 1 năm để chặn dữ liệu rác. | Cho phép sửa buổi hẹn đã qua (ví dụ ghi lại chỗ đã đi). |
| **P32** | **Ngân sách.** Ngân sách đi chơi: 50 000 - 100 000 000 VND, bắt buộc, của chung buổi hẹn (spec §6.5). Ngân sách quà: 0 - 100 000 000 VND, không bắt buộc, **mỗi người một số riêng** cho mỗi buổi hẹn, lưu ở bảng riêng `date_plan_gift_budgets` và chỉ trả về trong trường `my_gift_budget_vnd` của chính người hỏi. Trang tạo buổi hẹn ghi rõ "Chỉ mình bạn thấy". Kế hoạch 4 dùng con số này để gợi ý quà. | Bảng riêng nghĩa là không truy vấn nào đọc buổi hẹn mà vô tình kéo theo ngân sách của người kia. Test quét quyền riêng tư (Task 11) đặt ngân sách quà "lạ" của An (ví dụ 4 444 444) và chứng minh Bình không nhận được số đó qua bất kỳ đường nào. | Đổi các con số. |
| **P33** | **Vị trí và quyền riêng tư.** Trang buổi hẹn hiện dòng "Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai" với nút **[Dùng vị trí hiện tại]** và **[Chọn quận]**: trình duyệt chỉ hỏi quyền định vị khi người dùng bấm, không tự bật lên lúc mở trang. Tọa độ được **làm tròn 2 chữ số thập phân** (khoảng 1,1 km, đủ cho bán kính 5 km) trước khi lưu, gửi trong body của `PUT /date-plans/{id}/my-location`, không bao giờ nằm trong URL hay log. Mỗi người chỉ có **một** vị trí gần nhất cho mỗi buổi hẹn (ghi đè, không lưu lịch sử, spec §7.1). Vị trí bị xóa khi buổi hẹn bị hủy và khi buổi hẹn đã qua (một tác vụ dọn chạy mỗi giờ). **Không API nào trả tọa độ hay quận của người kia, cũng không trả điểm giữa**: chỉ có cờ `partner_location_set: true/false`. Thẻ địa điểm chỉ hiện quận, không hiện khoảng cách. Không cho định vị thì chọn quận trong danh sách cố định (Phụ lục A); chế độ bất ngờ thì người tạo chọn quận của người ấy, không hỏi người ấy. | Vì sao không trả điểm giữa: biết điểm giữa M và vị trí của mình A thì tính ra ngay vị trí người kia B = 2M − A. Ví dụ An ở Quận 7, điểm giữa ở Quận 1 → Bình ở khoảng Bình Thạnh. Khoảng cách tới từng quán cũng cho phép đoán ngược, nên cũng không hiện. Hỏi quyền khi người dùng bấm nút, vì trình duyệt khuyên vậy và người dùng hiểu vì sao app cần vị trí. Spec nói "lấy từ định vị khi người kia mở buổi hẹn": vẫn đúng, chỉ thêm một lần bấm. **Giới hạn chống dò**: mỗi người cập nhật vị trí tối đa 10 lần mỗi giờ cho mỗi buổi hẹn, và gọi gợi ý tối đa 30 lần mỗi 10 phút (vượt: 429). **Rủi ro còn lại (bạn cần chấp nhận rõ):** gợi ý xoay quanh điểm giữa, nên một người cố tình dò (đổi vị trí của mình nhiều lần rồi xem quán nào vào hoặc ra khỏi danh sách) vẫn có thể đoán ra khu vực của người kia. Làm tròn 1,1 km và giới hạn số lần làm việc này chậm và thô đi rất nhiều (sai số cỡ vài km), nhưng không chặn hẳn được, vì bản chất "gợi ý chỗ ở giữa hai người" đã chứa thông tin về cả hai. Người kia chỉ bị dò khi họ đã tự bấm chia sẻ vị trí cho buổi hẹn đó. | Tự hỏi quyền định vị ngay khi mở trang; hoặc bỏ hẳn vị trí của người kia (chỉ gợi ý quanh người xem: hết rủi ro nhưng sai spec §7.1 bước 1). |
| **P34** | **Chi tiết luật gợi ý §7.1** (Task 1, Task 6). (1) **Điểm giữa**: chế độ cùng chọn dùng vị trí của người xem và của người kia nếu người kia đã chia sẻ, không thì chỉ vị trí người xem; người xem chưa có vị trí → 409 `location_required`. Chế độ bất ngờ: vị trí người tạo và tâm quận của người ấy (nếu đã chọn). Điểm giữa là trung bình cộng lat/lng (sai số không đáng kể trong một thành phố). (2) **Bán kính** 5 km; nếu sau **mọi bước lọc** còn dưới 3 chỗ thì làm lại với 10 km. Khoảng cách tính bằng haversine, viết tay. (3) **Ngân sách**: giữ chỗ có `giá tối thiểu × 2 ≤ ngân sách đi chơi`. (4) **Giờ mở cửa** tại giờ hẹn (giờ Việt Nam); khoảng giờ qua nửa đêm (ví dụ 18:00-02:00) được hiểu đúng; chỗ chưa nhập giờ mở cửa thì không bị lọc. (5) **Ngưỡng đánh giá**: nếu còn ≥ 3 chỗ có điểm ≥ 4.0 thì chỉ giữ các chỗ đó. (6) **Điểm xếp hạng** = tổng có trọng số của bốn phần, mỗi phần đã quy về 0-1: đánh giá `(rating − 1) / 4`, thẻ `số thẻ khớp / số thẻ thích` (0 khi không có thẻ thích), gần `1 − khoảng cách / bán kính`, giá `1 − |ngân sách − (giá min + giá max)| / ngân sách` (cắt về 0-1; "min + max" là giá trung bình cho hai người). Trọng số mặc định **đánh giá 4, thẻ 3, gần 2, giá 1**, cấu hình bằng biến môi trường. Lưu ý: cộng điểm có trọng số cho ra **xu hướng mạnh** theo thứ tự ưu tiên của spec, không phải thứ tự tuyệt đối. Ví dụ: chỗ 4.0★ khớp 1/3 thẻ thích được `0,75 × 4 + 1/3 × 3 = 4,0` điểm, bằng chỗ 5.0★ không khớp thẻ nào (`1 × 4 = 4,0`); khi đó chỗ gần hơn đứng trước. Theo O5(b): trừ `3 × (số thẻ không thích khớp / số thẻ không thích)`. Hòa điểm thì chỗ gần hơn đứng trước, rồi theo tên. Trả **10** chỗ đầu. Chỗ bị ẩn không bao giờ được gợi ý. Thẻ thích lấy từ "Về người ấy" **của chính người xem** (spec §7.1), không bao giờ của người kia. | Ví dụ: ngân sách 500k. Quán A giá 200-300k/người: `200 × 2 = 400 ≤ 500` → giữ; quán B giá 300-400k: `600 > 500` → loại. Lọc rồi mới đếm "dưới 3 chỗ", vì đếm trước khi lọc ngân sách có thể còn 5 chỗ trong 5 km nhưng không chỗ nào hợp túi tiền. Mỗi bước có một test unit (lộ trình: "có test unit cho từng bước"). | Đổi bán kính, trọng số, số chỗ trả về. |
| **P35** | **Khung chat chỉ để chọn chỗ.** Có ba loại dòng: **thẻ địa điểm** (từ gợi ý, từ ô tìm trong kho, hoặc **tự nhập** tên 1-100 ký tự và địa chỉ 1-200 ký tự), **câu nhắn nhanh** (chỉ gửi mã, không có ô chữ tự do) và **dòng hệ thống**. Dòng hệ thống ghi ai đã làm, nên mỗi người đọc đúng góc nhìn của mình: An đổi giờ thì An thấy "Bạn đã đổi giờ hẹn", Bình thấy "Người ấy đã đổi giờ hẹn". Bộ câu nhắn nhanh: "Chỗ này xa quá" · "Đắt quá nè" · "Đi chỗ khác nha" · "Chỗ này được đó!" · "Để mình xem thêm" · "Để hôm khác đi chỗ này nha". Mỗi buổi hẹn tối đa **300** dòng (vượt: 409 `limit_reached`), danh sách trả về đầy đủ. Mỗi người tối đa **60** lần thêm dòng hoặc đề nghị chọn trong 10 phút (vượt: 429). Thẻ của chỗ đã bị admin ẩn vẫn hiện trong chat nhưng mờ, ghi "Chỗ này tạm ngưng" và không chọn được. | Câu nhắn nhanh chỉ gửi mã (`too_far`…), chữ hiển thị nằm ở frontend, nên không có đường nào để chat tự do (spec §6.6, §2 ngoài phạm vi "chat tự do"). Trần 300 giống P21: chống lạm dụng, không phải luật nghiệp vụ. | Sửa câu nhắn nhanh; đổi các con số. |
| **P36** | **Luồng chọn** (spec §6.6). A bấm "Chọn chỗ này" trên một thẻ → có **một** lựa chọn đang chờ; ai bấm "Chọn" thêm (kể cả B bấm cùng lúc) nhận 409 `pick_pending` và giao diện khóa nút "Chọn". Chỉ **người kia** trả lời được: ♥ → địa điểm được chốt (`confirmed`), dòng hệ thống "Chốt kèo!"; ✕ → dòng hệ thống "Người ấy muốn xem chỗ khác", cả hai lại chọn được. A hủy được lựa chọn của mình. "Chọn lại" sau khi chốt là chọn một thẻ khác; chỗ đã chốt giữ nguyên tới khi vòng mới được chốt. Nếu B không mở app, lựa chọn nằm chờ trong DB; màn hình mờ và thẻ nảy lên xuất hiện khi B mở buổi hẹn. Bấm Escape hoặc ra khỏi trang **không** tính là trả lời: lựa chọn vẫn chờ. Buổi hẹn bất ngờ không có chat: người tạo xem gợi ý rồi bấm "Chốt chỗ này" (hoặc tự nhập chỗ) là xong. | Ví dụ: An và Bình cùng bấm "Chọn" trên hai thẻ khác nhau trong cùng một giây → DB chỉ nhận một (index unique một phần), người còn lại thấy "Người ấy vừa chọn một chỗ, bạn xem nhé." | Cho phép người đề nghị cũng tự chốt. |
| **P37** | **Hiệu ứng** (spec §9 để lại). Màn hình mờ: 200 ms `ease-out`. Thẻ nảy lên: 350 ms `cubic-bezier(0.34, 1.56, 0.64, 1)` (vượt quá đích một chút rồi về, cảm giác "nảy"). Tim bay: 8 trái tim, mỗi trái 1200 ms `ease-out`, bay lên và mờ dần, xuất phát lệch nhau 0-300 ms. "Chốt kèo! 🎉" hiện 1,6 giây rồi mờ đi trong 300 ms. Người dùng bật "giảm chuyển động" (`prefers-reduced-motion`) thì chỉ còn mờ dần, không nảy, không tim bay. Khung thẻ nảy lên là hộp thoại (`role="alertdialog"`), dòng "Người ấy muốn đi chỗ này 💕", hai nút **✕ Không** và **♥ Chọn**; khi mở, con trỏ bàn phím đặt ở ✕ (nút an toàn, theo quy ước xác nhận của kế hoạch 2). | Chỉ dùng CSS (`@keyframes`), không thêm thư viện hiệu ứng. | Đổi thời gian hoặc đường cong. |
| **P38** | **Trang mới.** `/date-plans` (danh sách "Sắp tới" và "Đã qua", nút "Tạo buổi hẹn"), `/date-plans/new`, `/date-plans/:id` (cùng chọn: thanh trên ghi "{tên người ấy} · Buổi hẹn tối thứ 7 · ngân sách 500k", thẻ xếp ngang cuộn được (**sửa theo DECISIONS #48:** khung chat dọc, chỉ hàng câu nhắn nhanh cuộn ngang), câu nhắn nhanh, nút "Thêm chỗ"; bất ngờ: gợi ý và nút chốt). Quản trị: `/admin/places`, `/admin/places/new`, `/admin/places/:id`. Trang chủ có link "Buổi hẹn". Mèo giữ như kế hoạch 2; mèo trên trang buổi hẹn để kế hoạch 4 (spec §6.7: mèo không gợi ý địa điểm). | | |
| **P39** | **Quản lý địa điểm và ảnh.** Admin thêm, sửa, ẩn/hiện địa điểm; không xóa hẳn (chỗ cũ còn nằm trong lịch sử chat). Trường: tên 1-100, địa chỉ 1-200, quận (chọn trong danh sách Phụ lục A, hoặc gõ tên khác 1-50 ký tự), vĩ độ 10.3-11.2 và kinh độ 106.3-107.1 (khung bao quanh TP.HCM), giá mỗi người min ≤ max (0 - 100 000 000), điểm 1.0-5.0 bước 0.1 (lưu dạng số nguyên ×10, ví dụ 4.3 → 43, để DB tự chặn số lẻ như 4.25), loại hình (`food` quán ăn, `cafe` cà phê, `bar` quán bar, `activity` hoạt động, `other` khác), tối đa 10 thẻ (dùng chung chữ thẻ với từ điển, ví dụ `lãng mạn`, `yên tĩnh`), giờ mở cửa theo từng thứ (không nhập = không rõ). Tọa độ admin dán vào (spec §6.8); không làm nút đổi địa chỉ thành tọa độ ở bản đầu. **Ảnh**: một ảnh mỗi chỗ, JPEG/PNG/WebP, tối đa **2 MiB**, nhận dạng định dạng bằng các byte đầu tệp (không tin đuôi tệp hay header), lưu tên ngẫu nhiên `{uuid}.{jpg|png|webp}` trong thư mục `UPLOAD_DIR`, phục vụ ở `/media/places/{tên}` kèm `X-Content-Type-Options: nosniff` và cache 1 năm (tên tệp đổi mỗi lần tải, nên cache dài an toàn). Ảnh cũ bị xóa sau khi lưu ảnh mới thành công. Admin tải ảnh qua mạng chậm (dưới khoảng 1,2 Mbit/s) có thể chạm giới hạn 15 giây của mỗi request (P9): khi đó thu nhỏ ảnh rồi tải lại. | Ví dụ: admin đổi tên `quan-ngon.php.jpg` vẫn bị kiểm tra theo nội dung; tệp không phải ảnh → 422 `unsupported_type`. Tên ngẫu nhiên tránh trùng và tránh đoán đường dẫn. Spec §8: ảnh lưu ở thư mục backend phục vụ trong bản đầu. | Đổi giới hạn 2 MiB; cho nhiều ảnh mỗi chỗ. |

### Nhóm B: quy ước kỹ thuật (người dùng không thấy)

| Mã | Đề xuất | Lý do / ví dụ |
|---|---|---|
| **P40** | **Bảng** (đầy đủ ở Task 2 và 4): `places`, `place_opening_hours`, `date_plans`, `date_plan_gift_budgets`, `date_plan_locations`, `date_plan_items`, `date_plan_picks`. Một lựa chọn đang chờ mỗi buổi hẹn do index unique một phần `uq_date_plan_picks_pending ON date_plan_picks (plan_id) WHERE status = 'pending'` bảo đảm. `couple_members` thêm cột `partner_nickname` (O6b). Giữ quy ước P1/P16 (id `uuidv7()`, `TIMESTAMPTZ`, `CHECK` cho mọi giới hạn). Tiền là `BIGINT` VND, tọa độ `DOUBLE PRECISION`, điểm `rating_x10 SMALLINT` (10-50; sqlx của dự án không bật kiểu số thập phân, và số nguyên ép đúng bước 0.1). Dòng chat và lựa chọn trỏ về buổi hẹn bằng khóa ngoại kép `(plan_id, item_id)`, nên không thể chọn hay chốt một dòng của buổi hẹn khác. | Ràng buộc nằm trong DB nên đúng cả khi hai request chạy cùng lúc. 50-100 địa điểm thì lọc trong bộ nhớ sau một truy vấn là đủ nhanh; không cần PostGIS (spec §7.1). |
| **P41** | **Hủy liên kết hủy buổi hẹn sắp tới** (Phụ lục B của kế hoạch 2). Trong transaction hủy liên kết, `pg_couple_repository::unlink` gọi hàm hạ tầng `date_plans::infrastructure::cancel_upcoming_for_couple_in_tx` (theo mẫu P29): hủy mọi buổi hẹn của cặp đó có giờ hẹn sau `now` (cả bất ngờ có `couple_id`), hủy lựa chọn đang chờ, xóa vị trí. Buổi hẹn đã qua giữ nguyên. Repository trả danh sách id đã hủy; sau khi commit, `UnlinkHandler` báo cho hub WebSocket qua trait nhỏ `DatePlanEvents` định nghĩa trong `couples::application` (hub của `date_plans` hiện thực trait đó), để tầng Application của `couples` không phụ thuộc `date_plans` (ở tầng hạ tầng thì hai module đã gọi nhau theo mẫu P29). **Thứ tự khóa** (mở rộng #27): `users` → `couples`/`couple_members` → `date_plans` → các dòng `date_plan_*`. Mọi transaction thao tác buổi hẹn cùng chọn: đọc `couple_id` của buổi hẹn **không khóa** (cột này không bao giờ đổi), rồi `SELECT … FROM couples WHERE id = $1 AND unlinked_at IS NULL FOR SHARE`, rồi mới `SELECT … FROM date_plans … FOR UPDATE`. Tạo buổi hẹn (cả bất ngờ khi đang liên kết) cũng khóa `couples … FOR SHARE` trước khi ghi, để không có buổi hẹn mới "lọt" sau khi cặp vừa hủy; hủy liên kết `UPDATE couples` trước rồi mới sửa `date_plans`. Cùng một thứ tự nên không deadlock, và một lựa chọn không thể được chốt sau khi cặp đã hủy. | Ví dụ: Bình bấm ♥ đúng lúc An bấm "Hủy liên kết". Hoặc ♥ thắng (chốt xong rồi buổi hẹn bị hủy), hoặc hủy liên kết thắng (♥ nhận 409 `plan_closed`, vì Bình vẫn thấy buổi hẹn đã hủy như lịch sử theo P31; sửa theo #43). Không bao giờ có buổi hẹn "đã chốt" của một cặp đã tách mà vẫn sắp tới. Test bằng `tokio::join!` ở Task 8. |
| **P42** | **Giao thức WebSocket.** `GET /api/v1/date-plans/{id}/ws`. Server kiểm tra `Origin` trùng origin của `APP_BASE_URL` (khác hoặc thiếu → 403 trước khi nâng cấp kết nối; chặn trang web lạ mở WebSocket nhân danh người dùng). Kích thước tin và khung tối đa 4 KiB đặt ngay ở `WebSocketUpgrade` (mặc định của axum là 64 MiB). Xác thực theo O7(a): tin nhắn đầu tiên trong 5 giây (`WS_AUTH_TIMEOUT_SECS`, test đặt ngắn hơn), không có → đóng mã `4408`; token sai → `4401`; buổi hẹn không tồn tại, không được thấy, đã qua hoặc đã hủy → `4404` (cùng một mã cho mọi trường hợp). Server → client: `{"type":"ready"}`, `{"type":"changed"}`, `{"type":"cancelled"}` rồi đóng `4410`. Client nhận `changed` (hoặc vừa kết nối lại) thì tải lại `GET /date-plans/{id}`. Server gửi ping mỗi 30 giây. Hub: `std::sync::Mutex<HashMap<Uuid, broadcast::Sender<PlanEvent>>>`, sức chứa 16; client tụt lại (`Lagged`) thì nhận `changed`; không còn ai nghe thì bỏ kênh. Client chỉ gửi được tin `auth`; tin khác → đóng `1008`. **Sự kiện theo từng thao tác:** thêm dòng, đề nghị, trả lời, rút lại, sửa giờ/ngân sách đi chơi → `changed`; hủy buổi hẹn (người dùng hoặc hủy liên kết) → `cancelled`; đặt ngân sách quà, cập nhật vị trí, xem gợi ý → **không phát gì** (nếu phát, màn hình người kia tải lại mà không thấy gì khác, tức là lộ "người ấy vừa làm gì đó riêng tư"). `TimeoutLayer` 15 giây chỉ áp cho bước bắt tay (tới phản hồi 101), không cắt kết nối đã nâng cấp, nên route WebSocket vẫn nằm chung các lớp middleware. | Tin nhắn không mang dữ liệu, nên dù có lỗi phân quyền ở WebSocket thì cũng không lộ được gì; mọi dữ liệu đi qua REST đã được kiểm tra quyền. Ví dụ: Bình mất sóng 2 phút, có lại sóng → kết nối lại → tải lại toàn bộ → thấy ngay lựa chọn An vừa gửi (spec §8). `Mutex` của std vì khóa chỉ giữ vài micro giây và không qua `await` (lý do rõ theo CLAUDE.md §16). |
| **P43** | **Quy tắc API.** Mọi route mới có `Cache-Control: no-store`, trừ `/media`. Phản hồi buổi hẹn ghi tác giả của dòng chat là `"me"`/`"partner"`/`null`, không trả id người dùng. Không ghi vào log: tọa độ, quận, ngân sách, tên và địa chỉ tự nhập, query string. Kiểu lỗi mới (`PlacesError`, `DatePlansError`) viết `Debug` bằng tay và dùng `display_chain`. Test quét quyền riêng tư của kế hoạch 2 được mở rộng với dữ liệu "lạ" của buổi hẹn bất ngờ, ngân sách quà và vị trí (Task 11). | Test quét tự động bao luôn mọi endpoint mới. |
| **P44** | **Ghép module.** `date_plans` gọi `couples` qua `GetPartnerHandler` (đã có) và `partner_notes` qua `GetPartnerTagsHandler` (đã có, luôn gọi với id **của người xem**). `date_plans` gọi `places` qua struct `PlaceCatalog` của `places::application` (đọc danh sách chỗ đang hiện, tìm, lấy theo id), không tạo trait. Trọng số gợi ý đọc từ biến môi trường `PLACE_WEIGHT_RATING`, `PLACE_WEIGHT_TAGS`, `PLACE_WEIGHT_DISTANCE`, `PLACE_WEIGHT_PRICE`, `PLACE_WEIGHT_DISLIKE` (không bắt buộc, mặc định 4/3/2/1/3, mỗi số 0-100). Giới hạn dùng `AttemptLimiter` với ba action: `date_plan_chat` (60 / 10 phút / người), `date_plan_location` (10 / 60 phút / người / buổi hẹn) và `date_plan_suggest` (30 / 10 phút / người); mọi cửa sổ ≤ 60 phút (`PRUNE_AFTER`). Route quản trị địa điểm gom trong `admin/presentation/routes.rs` như kế hoạch 2. | Không tạo trait khi không cần (CLAUDE.md §16). Trait duy nhất mới là `DatePlanEvents` (P41), có lý do: tránh vòng phụ thuộc. |
| **P45** | **Phụ thuộc mới** (chi tiết ở mục "Phiên bản và phụ thuộc"): bật feature `ws`, `multipart` của `axum`; `fs`, `set-header` của `tower-http`; `fs` của `tokio`; dev-dependency `tokio-tungstenite =0.29.0` cho test WebSocket; dev-dependency frontend `@playwright/test 1.65.1` và trình duyệt Chromium của Playwright. | Không thêm crate tính khoảng cách (haversine chỉ khoảng 10 dòng). Không thêm thư viện hiệu ứng hay bản đồ. |
| **P46** | **Test end-to-end bằng Playwright.** Thư mục `frontend/e2e/`, chỉ Chromium, khung điện thoại `Pixel 7`. Chạy tại máy (repo chưa có CI): backend và DB bằng `docker compose up -d`, Vite bằng `npm run dev`; `webServer` của Playwright dùng lại server đang chạy. Bước chuẩn bị đăng ký admin qua API, cấp quyền admin bằng `cargo run --bin make_admin`, rồi tạo 3 địa điểm qua API quản trị. Hai người dùng là hai `browser.newContext()` (hai "điện thoại"), mỗi context có `geolocation` riêng. Dùng **tài khoản e2e cố định** (đăng nhập nếu đã có, hủy liên kết cũ ở bước chuẩn bị) và địa điểm e2e cố định (tìm theo tên trước khi tạo), vì giới hạn đăng ký là 10 tài khoản mỗi giờ mỗi IP và để kho địa điểm dev không phình ra sau mỗi lần chạy. Lệnh: `npm run e2e`. | Lộ trình yêu cầu "hai người cùng chọn được trên hai điện thoại, kể cả khi một người mở app sau". Test chạy trên DB dev, mỗi lần chạy dùng email ngẫu nhiên nên không đụng dữ liệu cũ. |
| **P48** | **Tác vụ nền đầu tiên của app: dọn vị trí mỗi giờ.** Một vòng lặp `tokio` trong tiến trình backend, mỗi giờ xóa vị trí của các buổi hẹn đã qua hoặc đã hủy (P33). Spec §7.3 nói app không cần lịch chạy định kỳ (nói về mèo nhắc quà); đây là ngoại lệ nhỏ có lý do: spec §7.1 "chỉ giữ vị trí gần nhất gắn với buổi hẹn", nên vị trí không được nằm lại trong DB khi buổi hẹn đã xong mà không ai mở app. | Không cần thêm công cụ hay crate; tắt server thì vòng lặp dừng theo. Nếu bạn không muốn tác vụ nền: chỉ dọn khi có người dùng buổi hẹn, và chấp nhận vị trí có thể nằm lại lâu hơn. |
| **P47** | **Không seed địa điểm bằng migration.** Dữ liệu địa điểm thật là của chủ dự án (spec §6.8: 50-100 chỗ). Test tự tạo địa điểm qua repository hoặc API quản trị. Có thêm tệp `backend/seeds/dev_places.sql` với 12 chỗ mẫu (tên giả, tọa độ thật ở Quận 1, 3, Bình Thạnh, Phú Nhuận) để chạy thử bằng tay, nạp bằng `psql` theo hướng dẫn trong README; không chạy tự động. | Không để dữ liệu giả lọt vào môi trường thật. |

## Global Constraints

Mọi task đều phải tuân theo các ràng buộc sau, dù task đó không nhắc lại. Các ràng buộc của kế hoạch 1 và 2 vẫn giữ nguyên.

- **Buổi hẹn bất ngờ chỉ người tạo thấy**, kể cả ngày giờ (spec §6.5, CLAUDE.md §0.3). Không đường REST nào và không kết nối WebSocket nào cho người kia biết buổi hẹn đó tồn tại: người kia nhận 404 hoặc `4404`, giống hệt id không tồn tại.
- **Ngân sách quà là của từng người** và không bao giờ có trong phản hồi cho người kia (spec §6.5, §0.3).
- **Vị trí chỉ dùng để gợi ý địa điểm** (§0.3). Chỉ giữ vị trí gần nhất mỗi người mỗi buổi hẹn, xóa khi buổi hẹn bị hủy hoặc đã qua. Không API nào trả tọa độ, quận của người kia hay điểm giữa (P33).
- Khung chat **chỉ để chọn địa điểm**: không có trường chữ tự do nào ngoài tên và địa chỉ của chỗ tự nhập (spec §6.6, §2).
- Mỗi buổi hẹn có tối đa **một lựa chọn đang chờ**, bảo đảm bằng index trong DB (spec §6.6).
- Mọi kiểm tra quyền nằm ở tầng Application, có test cho người tạo, người trong cặp, người lạ và admin (CLAUDE.md §8). Id người dùng luôn lấy từ token, không bao giờ từ client.
- WebSocket xác thực bằng JWT trước khi gửi bất cứ gì, và kiểm tra người dùng được thấy buổi hẹn đó (spec §8). Sau khi kết nối lại, client tải lại toàn bộ trạng thái từ API (CLAUDE.md §18).
- **Thứ tự khóa**: `users` → `couples`/`couple_members` → `date_plans` → `date_plan_*` (P41, mở rộng #27).
- Dịch vụ gợi ý (`places::domain`) không phụ thuộc SQLx, Axum hay tokio (CLAUDE.md §3.1).
- Không ghi vào log: tọa độ, quận, ngân sách, tên/địa chỉ tự nhập, query string, token. Kiểu lỗi mới viết `Debug` bằng tay và dùng `display_chain` (theo `users/application/error.rs`).
- Lỗi query string theo #28 (`QueryParams`). Phân trang theo `shared::pagination` (mặc định 50, tối đa 100), trừ danh sách dòng chat (trần 300, P35).
- Truy vấn dùng `query!`/`query_as!`. Mỗi task thêm truy vấn chạy `cargo sqlx prepare -- --all-targets` và commit `backend/.sqlx/` cùng task đó. Nếu lệnh này chỉ đổi kiểu xuống dòng của tệp `.sqlx` cũ, chạy `git checkout -- backend/.sqlx/<tệp cũ>` để bỏ thay đổi đó.
- Sau mỗi task backend, trong `backend/`: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo sqlx prepare --check -- --all-targets`. Sau mỗi task frontend, trong `frontend/`: `npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test`.
- Frontend (bài học kế hoạch 2): không gọi `mutation.reset()` khi đang chờ (chỉ `if (m.isError) m.reset()`); ô nhập `readOnly` khi đang gửi; nút dùng `aria-disabled` kèm chặn trong handler thay cho `disabled`; `onSuccess` theo thứ tự `cancelQueries → setQueryData → invalidateQueries`; xác nhận dạng `role="alertdialog"` tại chỗ (con trỏ ở nút an toàn, Escape để hủy, trả con trỏ về chỗ cũ); 404 khi xóa/hủy coi như thành công; vùng `aria-live` luôn được render; test trạng thái chờ bằng promise không bao giờ resolve.
- Mỗi endpoint mới được thêm vào `shared::openapi::ApiDoc`. **Cùng task đó** cập nhật `tests/integration/privacy_sweep.rs` (test này đọc mọi đường dẫn từ OpenAPI lúc chạy, nên route mới làm nó đỏ ngay): mã mong đợi cho từng (route, loại id, người gọi) trong `expected_get_status` và bảng tương ứng cho lệnh ghi; route quản trị mới vào danh sách `ADMIN_ROUTES` (đổi tên từ `ADMIN_DICTIONARY_ROUTES` ở Task 2); body hợp lệ cho mọi `POST`/`PUT`/`PATCH` mới (`patch_body` và hàm tương tự cho POST/PUT). Task 11 chỉ thêm dữ liệu dò.
- Mỗi tệp test tích hợp mới thêm dòng `mod <tên>;` vào `tests/integration/main.rs` **trong cùng task**; nếu không, bước "chạy thấy FAIL" chạy 0 test và trông như PASS.
- Thư mục tạm cho ảnh trong test: `std::env::temp_dir().join(format!("datenaow-test-{}", Uuid::new_v4()))`, tự xóa cuối test; không thêm crate `tempfile`.
- Chỉ thêm phụ thuộc đã được duyệt ở P45; cần thêm gì khác thì dừng lại hỏi.
- Làm trên nhánh theo O4. Mỗi bước "Commit" chỉ chạy khi chủ dự án đã đồng ý; chủ dự án có thể đồng ý một lần cho cả kế hoạch lúc chọn cách thực thi. Không push khi chưa được duyệt riêng.

## Review Focus

Bảy tình huống dễ làm người dùng thật gặp lỗi nhất, xếp theo khả năng xảy ra. Mỗi tình huống có test ở task được ghi kèm.

1. **Buổi hẹn bất ngờ bị lộ.** An tạo buổi hẹn bất ngờ khi đã liên kết với Bình. Bình gọi mọi endpoint (kể cả với id buổi hẹn của An) và mở WebSocket tới buổi hẹn đó. Kết quả mong đợi: không phản hồi nào chứa ngày giờ, ngân sách hay id của buổi hẹn; WebSocket đóng `4404`. Test ở Task 5, 9, 11 và e2e Task 18.
2. **Lộ vị trí của người kia.** Không phản hồi nào chứa tọa độ, quận hay điểm giữa của người kia; log request không chứa tọa độ. Test ở Task 5, 6, 11.
3. **Hai người bấm "Chọn" cùng lúc.** Một 201, một 409 `pick_pending`; không bao giờ có hai lựa chọn đang chờ. Test ở Task 7.
4. **Người kia mở app sau.** An đề nghị khi Bình offline; tối đó Bình mở buổi hẹn → thấy ngay màn hình mờ và thẻ nảy lên. Test ở Task 16 và e2e Task 18.
5. **Hủy liên kết đúng lúc đang chọn.** An hủy liên kết trong lúc Bình bấm ♥ (chạy song song): không deadlock, không có buổi hẹn sắp tới "đã chốt" của cặp đã tách; WebSocket của cả hai nhận `cancelled`. Test ở Task 8 và 9.
6. **Mất kết nối và server khởi động lại.** Client tự kết nối lại (chờ tăng dần), tải lại trạng thái, không mất lựa chọn đang chờ. Test ở Task 16 (hook, WebSocket giả) và kiểm tra tay ở Task 19 bước 4-5 (e2e không khởi động lại server được vì dùng chung Docker dev).
7. **Gợi ý sai bước.** Mỗi bước lọc và xếp hạng của §7.1 có test unit riêng, kể cả giờ mở cửa qua nửa đêm và việc nới bán kính. Test ở Task 1.

---

## Phiên bản và phụ thuộc

Phiên bản do subagent `researcher` kiểm tra ngày 2026-12-01 từ nguồn chính (crates.io, docs.rs, npm). Task 0 chạy lại `cargo info` / `npm view` để xác nhận trước khi thêm.

| Thay đổi | Phiên bản | Vì sao cần | Kéo theo |
|---|---|---|---|
| `axum` thêm feature `ws` | giữ `=0.8.9` | WebSocket (spec §8) | `tokio-tungstenite ^0.29`, `sha1`, `base64` (`futures-util` đã có sẵn vì axum luôn cần) |
| `axum` thêm feature `multipart` | giữ `=0.8.9` | tải ảnh địa điểm (P39) | `multer ^3` |
| `tower-http` thêm feature `fs`, `set-header` | giữ `=0.7.1` | `ServeDir` phục vụ `/media`; header `nosniff` và cache | `http-range-header`, `mime_guess`, `httpdate`… (`set-header` không kéo gì) |
| `tokio` thêm feature `fs` | giữ `=1.54.1` | ghi và xóa tệp ảnh bất đồng bộ | không (feature của tokio) |
| dev: `tokio-tungstenite` | `=0.29.0` (bản mới nhất là 0.30.0, nhưng axum 0.8.9 dùng `^0.29`; chọn 0.29.0 để không có hai bản trong cây phụ thuộc) | client WebSocket trong test tích hợp | không thêm crate mới (đã có qua feature `ws`) |
| frontend dev: `@playwright/test` | `1.65.1` (Chromium 159) | test end-to-end (lộ trình) | `playwright`, `playwright-core` cùng bản; trình duyệt tải bằng `npx playwright install chromium` (vài trăm MB, vào `%USERPROFILE%\AppData\Local\ms-playwright`) |

Không thêm: crate tính khoảng cách, crate xử lý ảnh (trừ khi O8 chọn (b): `image =0.25.10`, `default-features = false`, features `jpeg`, `png`, `webp`), thư viện hiệu ứng, bản đồ, Redis.

Biến môi trường mới (đều có mặc định, không bắt buộc): `UPLOAD_DIR` (mặc định `./uploads`; trong Docker là `/app/uploads`, gắn volume `uploads`; thêm `backend/uploads/` vào `.gitignore`), `PLACE_WEIGHT_RATING`/`_TAGS`/`_DISTANCE`/`_PRICE`/`_DISLIKE`, `WS_AUTH_TIMEOUT_SECS` (mặc định 5; `test_config()` dùng giá trị nhỏ, ví dụ dạng mili giây qua trường `Duration` của `Config`, để test chạy bằng giờ thật mà không cần feature `test-util` của tokio). Thêm vào `backend/.env.example` (dòng chú thích) và `test_config()` (test dùng thư mục tạm riêng cho mỗi test).

Lưu ý khi thử trên điện thoại thật: trình duyệt chỉ cho định vị trên `https://` hoặc `localhost`. Mở `http://192.168.x.x:5173` trên điện thoại thì nút "Dùng vị trí hiện tại" sẽ báo lỗi và người dùng phải chọn quận; đồng thời `Origin` không còn trùng `APP_BASE_URL` nên WebSocket bị từ chối và trang không tự cập nhật (P42). Muốn thử định vị trên điện thoại, dùng chuyển cổng USB (`chrome://inspect` → Port forwarding `5173`) hoặc một đường hầm HTTPS. README ghi lại điều này (Task 19).

---

## Bản đồ file

```text
backend/
├── Cargo.toml                                           # features ws, multipart, fs, set-header; dev tokio-tungstenite
├── Dockerfile                                           # tạo /app/uploads thuộc user datenaow
├── seeds/dev_places.sql                                 # P47, nạp bằng tay
├── migrations/
│   ├── 20261201000001_create_places.sql                 # places, place_opening_hours
│   ├── 20261201000002_create_date_plans.sql             # date_plans, date_plan_gift_budgets, date_plan_locations
│   ├── 20261201000003_create_date_plan_chat.sql         # date_plan_items, date_plan_picks
│   └── 20261201000004_couple_members_partner_nickname.sql
├── src/
│   ├── config/mod.rs                                    # UPLOAD_DIR, PLACE_WEIGHT_*
│   ├── main.rs                                          # tác vụ dọn vị trí mỗi giờ
│   ├── routes.rs                                        # /media, route mới
│   ├── state.rs
│   ├── shared/openapi.rs
│   └── modules/
│       ├── places/
│       │   ├── domain/{mod.rs, entities/place.rs, value_objects/{place_fields.rs, opening_hours.rs, geo.rs},
│       │   │          enums/category.rs, services/recommend.rs, repositories/place_repository.rs}
│       │   ├── application/{mod.rs, error.rs, services/place_catalog.rs, photo_format.rs,
│       │   │          search_places/, list_places_admin/, get_place_admin/, create_place/,
│       │   │          update_place/, set_place_hidden/, set_place_photo/}
│       │   ├── infrastructure/{repositories/pg_place_repository.rs, photo_store.rs}
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}
│       ├── date_plans/
│       │   ├── domain/{mod.rs, entities/{date_plan.rs, chat_item.rs, pick.rs},
│       │   │          value_objects/{budget.rs, location.rs, custom_place.rs, areas.rs},
│       │   │          enums/{mode.rs, quick_reply.rs, system_event.rs},
│       │   │          repositories/date_plan_repository.rs}
│       │   ├── application/{mod.rs, error.rs, ports.rs (PlanEvents),
│       │   │          create_plan/, list_plans/, get_plan/, update_plan/, cancel_plan/,
│       │   │          set_gift_budget/, set_location/, get_suggestions/, add_item/,
│       │   │          propose_pick/, respond_pick/, withdraw_pick/, confirm_surprise/}
│       │   ├── infrastructure/{repositories/pg_date_plan_repository.rs (+ cancel_upcoming_for_couple_in_tx,
│       │   │          delete_stale_locations), realtime/hub.rs}
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs, ws.rs}
│       ├── couples/                                     # unlink trả id buổi hẹn đã hủy; ports.rs (DatePlanEvents);
│       │                                                # set_partner_nickname/
│       ├── auth/application/services/attempt_limiter.rs # DATE_PLAN_CHAT_*
│       └── admin/presentation/routes.rs                 # route quản trị địa điểm
└── tests/
    ├── common/{mod.rs, ws.rs}                           # helper server TCP thật + client WebSocket
    └── integration/
        ├── places_admin.rs, places_search.rs, place_photos.rs,
        ├── date_plans.rs, date_plan_suggestions.rs, date_plan_chat.rs,
        ├── date_plans_unlink.rs, date_plan_ws.rs, couple_nickname.rs,
        └── privacy_sweep.rs, openapi.rs (sửa)
docker-compose.yml                                       # volume uploads
frontend/
├── package.json                                         # @playwright/test, script e2e
├── playwright.config.ts
├── e2e/{global-setup.ts, helpers.ts, together.spec.ts, surprise.spec.ts, location.spec.ts}
├── vite.config.ts                                       # proxy /media
└── src/
    ├── shared/api/types.ts
    ├── app/router.tsx
    └── features/
        ├── date-plans/{api.ts, messages.ts, quickReplies.ts, format.ts,
        │               DatePlansPage.tsx, NewDatePlanPage.tsx, DatePlanPage.tsx,
        │               TogetherPlan.tsx, SurprisePlan.tsx, ChatBar.tsx, PlaceCard.tsx,
        │               AddPlaceSheet.tsx, LocationPrompt.tsx, PickOverlay.tsx, MatchCelebration.tsx,
        │               useDatePlanSocket.ts, useGeolocation.ts, *.module.css, *.test.ts(x)}
        ├── couple/CouplePage.tsx                        # ô biệt danh người ấy
        ├── home/HomePage.tsx                            # link "Buổi hẹn"
        └── admin/{placesApi.ts, PlacesPage.tsx, PlaceFormPage.tsx, OpeningHoursField.tsx,
                   PlacePhotoField.tsx, *.test.tsx}
```

Mỗi module theo CLAUDE.md §4.1: mỗi use case một thư mục `{mod.rs, command.rs | query.rs, handler.rs}`. Test unit của domain nằm trong file (`#[cfg(test)]`). Test use case dùng repository giả viết tay (theo `couples/application/test_support.rs`). Test API và repository dùng PostgreSQL thật qua `#[sqlx::test]`.

---

## Task 0: Chuẩn bị (không viết code)

- [x] **Step 1:** (Xong 2026-12-01: nhánh tạo từ `origin/main` `8c445de`, chưa có upstream, file kế hoạch mang theo chưa commit.) (Theo O4.) Khi PR #3 đã merge: từ `main` mới nhất, `git switch -c feat/plan-3-places-date-plans`, rồi chép file kế hoạch này sang nhánh mới. Chỉ đổi nhánh khi không có session nào khác đang dùng thư mục này.
- [x] **Step 2:** (Xong 2026-12-01: mọi phiên bản và feature khớp bảng; `ws` của axum 0.8.9 kéo `tokio-tungstenite` 0.29.0, `multipart` kéo `multer` 3.0.0.) Xác nhận phiên bản: `cargo info axum@0.8.9` (có feature `ws`, `multipart`), `cargo info tower-http@0.7.1` (`fs`, `set-header`), `cargo info tokio-tungstenite@0.29.0`, `npm view @playwright/test@1.65.1 version`. Khác bảng "Phiên bản và phụ thuộc" thì dừng lại báo chủ dự án.
- [x] **Step 3:** (Xong 2026-12-01: DECISIONS #32-#39, hai ghi chú sửa đổi trong spec §7.1, CLAUDE.md §0.2 và §2.4.) Ghi các đề xuất P31-P48 đã được duyệt và câu trả lời O4-O8 vào `docs/DECISIONS.md` (#32 trở đi), kèm mục bị sửa hoặc từ chối. Nếu O5 chọn (b) hoặc (c), thêm một dòng ghi chú vào spec §7.1 trỏ về DECISIONS. Ghi chú P33 (hỏi quyền định vị khi bấm nút) vào spec §7.1 bước 1. Sửa `.claude/CLAUDE.md` §0.2 (kế hoạch 3 đã duyệt) và §2.4 (feature mới, `tokio-tungstenite`, `@playwright/test`, theo kết quả Step 2).
- [x] **Step 4:** (Xong 2026-12-02: subagent-driven, DECISIONS #40; chủ dự án đồng ý trước bước Commit của mọi task, push vẫn cần duyệt riêng.) Hỏi chủ dự án chọn cách thực thi (subagent-driven như #10 và #22, hay một session làm hết). Ghi lựa chọn vào DECISIONS.
- [x] **Step 5:** (Xong 2026-12-02: backend fmt, clippy, `cargo test` 630 test, `sqlx prepare --check` xanh; frontend lint, format, typecheck, 198 test, build xanh.) Chạy toàn bộ kiểm tra của kế hoạch 2 trên nhánh mới để có mốc xuất phát: backend và frontend phải xanh.
- [x] **Step 6: Commit** (Xong 2026-12-02: `94daceb`.) (khi được đồng ý): `docs: add plan 3 (places, date plans, place-picking chat)`

---

## Task 1: Địa điểm và dịch vụ gợi ý (domain thuần)

**Files:**
- Create: `backend/src/modules/places/{mod.rs, domain/mod.rs, domain/entities/place.rs, domain/value_objects/{place_fields.rs, opening_hours.rs, geo.rs}, domain/enums/category.rs, domain/services/recommend.rs}`
- Modify: `backend/src/modules/mod.rs`
- Test: unit test trong từng file

**Interfaces:**
- Produces:
  - `Category { Food, Cafe, Bar, Activity, Other }`, serde `snake_case`, `as_str()`, `FromStr`.
  - `GeoPoint { lat: f64, lng: f64 }`; `GeoPoint::new(lat, lng) -> Result<GeoPoint, GeoError>` (phải là số hữu hạn, trong khung TP.HCM: lat 10.3-11.2, lng 106.3-107.1, P39); `rounded_2dp(self) -> GeoPoint` (P33); `haversine_km(a, b) -> f64` (bán kính Trái Đất 6371.0088 km); `midpoint(points: &[GeoPoint]) -> Option<GeoPoint>` (trung bình cộng).
  - `OpeningHours { ranges: Vec<DayRange> }`, `DayRange { weekday: u8 /* 0 = thứ Hai … 6 = Chủ nhật */, opens_at: NaiveTime, closes_at: NaiveTime }`. `closes_at <= opens_at` nghĩa là đóng cửa sau nửa đêm của ngày hôm sau; `opens_at == closes_at` không hợp lệ (dùng 00:00-23:59 cho "mở cả ngày"). `is_open_at(&self, local: NaiveDateTime) -> Option<bool>`: `None` khi không có dòng nào (không rõ). Một thứ tối đa 2 khoảng (ví dụ nghỉ trưa).
  - `PlaceFields::validate(input) -> Result<PlaceFields, FieldErrors>`: luật của P39; mã lỗi `required`, `too_long`, `out_of_range`, `min_above_max`, `too_many_tags`, `invalid_tag` (thẻ là `text_analysis::domain::Phrase`), `invalid_hours`, `overlapping_hours`.
  - `Place { id, fields: PlaceFields, photo_file: Option<String>, hidden: bool }`.
  - Dịch vụ gợi ý:

    ```rust
    pub struct Weights { pub rating: f64, pub tags: f64, pub distance: f64, pub price: f64, pub dislike: f64 }
    pub struct RecommendInput<'a> {
        pub origin: GeoPoint,                 // điểm giữa đã tính (bước 1 nằm ở application)
        pub outing_budget_vnd: i64,
        pub starts_at_local: NaiveDateTime,   // giờ Việt Nam
        pub liked_tags: &'a BTreeSet<String>,
        pub disliked_tags: &'a BTreeSet<String>,
        pub weights: Weights,
    }
    pub struct Ranked { pub place_id: Uuid, pub score: f64, pub distance_km: f64 } // distance_km chỉ dùng nội bộ, không ra API
    pub fn recommend(places: &[Place], input: &RecommendInput) -> Vec<Ranked>; // tối đa 10
    // các bước tách hàm riêng để test riêng:
    pub fn within_radius(places, origin, km) -> Vec<(&Place, f64)>;
    pub fn fits_budget(place, budget) -> bool;
    pub fn open_at(place, local) -> bool;           // None → true
    pub fn apply_rating_threshold(cands) -> Vec<…>; // ≥ 3 chỗ có rating ≥ 4.0 thì chỉ giữ các chỗ đó
    pub fn score(place, distance_km, radius_km, input) -> f64;
    ```
  - Thứ tự trong `recommend`: bỏ chỗ ẩn → bán kính 5 km → ngân sách → giờ mở cửa → nếu còn dưới 3 chỗ thì làm lại từ bán kính 10 km → ngưỡng đánh giá → tính điểm → sắp xếp (điểm giảm dần, rồi gần hơn, rồi tên, rồi id) → lấy 10.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.** (Xong 2026-12-02: 39 test đỏ với thân `todo!()`.)

```rust
// geo.rs
fn haversine_ben_thanh_to_notre_dame_is_about_0_8_km()   // hai tọa độ thật, sai số ±0.1 km
//   (sửa 2026-12-02: đường chim bay giữa hai tọa độ thật là 0,82 km; con số 1,2 km cũ là quãng đường đi bộ)
fn haversine_is_zero_for_same_point()
fn rejects_points_outside_saigon_box_and_nan()
fn rounds_to_two_decimals()
fn midpoint_of_two_points_is_their_average()
// opening_hours.rs
fn open_inside_daytime_range()
fn closed_before_opening_and_at_closing_time()
fn overnight_range_is_open_after_midnight_on_next_day()  // thứ Bảy 18:00-02:00 → Chủ nhật 01:30 mở
fn no_rows_means_unknown()
fn rejects_equal_open_and_close_and_overlaps()
// place_fields.rs
fn price_min_above_max_is_rejected()
fn rating_outside_1_to_5_is_rejected()
fn more_than_ten_tags_is_rejected()
// recommend.rs: một test cho mỗi bước (lộ trình)
fn step2_keeps_only_places_within_5_km()
fn step2_widens_to_10_km_when_fewer_than_3_survive_all_filters()
fn step3_keeps_place_when_twice_min_price_fits_budget()  // 200k×2 = 400k ≤ 500k giữ; 300k×2 > 500k loại
fn step4_filters_by_opening_hours_at_start_time_in_vietnam_time()
fn step4_keeps_place_without_hours()
fn step5_rating_threshold_applies_only_with_three_good_places()
fn step5_higher_rating_wins_over_one_tag_with_default_weights()
//   dữ liệu cố định: cùng khoảng cách và giá, 1 thẻ thích; A = 4.8★ không khớp thẻ (3,8 + 0 = 3,8; sửa 2026-12-02, bản cũ ghi nhầm 3,2),
//   B = 4.0★ khớp 1/1 thẻ (3,0 + 3,0 = 6,0) → B đứng trước; C = 5.0★ không khớp (4,0) đứng trước A.
//   Test ghi rõ con số mong đợi; không chỉnh trọng số để test qua.
fn step5_scores_match_hand_computed_values()             // một chỗ, mỗi phần tính tay, sai số 1e-9
fn step5_more_matching_tags_ranks_higher_at_equal_rating()
fn step5_disliked_tag_lowers_rank_but_does_not_exclude()  // O5(b)
fn step5_price_closer_to_budget_ranks_higher_all_else_equal()
fn ties_break_by_distance_then_name()
fn hidden_places_are_never_recommended()
fn returns_at_most_ten()
fn empty_catalogue_returns_empty()
```

- [x] **Step 2:** Chạy `cargo test places`. Kết quả mong đợi: FAIL (chưa có module).
- [x] **Step 3:** Viết code. Không dùng `unwrap` trên phép so sánh số thực: sắp xếp bằng `f64::total_cmp`.
- [x] **Step 4:** (Xong 2026-12-02: 44 test places, toàn bộ 674 test xanh; review `code-reviewer` không có lỗi blocking, đã thêm test bán kính 10 km, test nới do giờ mở cửa, so giờ theo giây và ẩn `distance_km` khỏi `Debug`.) Chạy `cargo test places`. Kết quả mong đợi: PASS. Chạy fmt và clippy.
- [x] **Step 5: Commit:** `feat(places): add place rules and pure recommendation service`

---

## Task 2: Bảng địa điểm, repository, API quản trị và tìm kiếm

**Files:**
- Create: `migrations/20261201000001_create_places.sql`, `places/domain/repositories/place_repository.rs`, `places/infrastructure/repositories/pg_place_repository.rs`, `places/application/{error.rs, services/place_catalog.rs, search_places/, list_places_admin/, get_place_admin/, create_place/, update_place/, set_place_hidden/}`, `places/presentation/*`
- Modify: `admin/presentation/routes.rs`, `routes.rs`, `state.rs`, `shared/openapi.rs`, `tests/integration/main.rs`, `tests/integration/privacy_sweep.rs` (đổi `ADMIN_DICTIONARY_ROUTES` thành `ADMIN_ROUTES`, thêm route quản trị địa điểm, body PATCH; `GET /admin/places/{id}` với id không phải địa điểm → 404 cho admin; theo Global Constraints)
- Test: unit test use case, `tests/integration/{places_admin.rs, places_search.rs}`

**Interfaces:**
- Migration:

  ```sql
  CREATE TABLE places (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    address TEXT NOT NULL CHECK (char_length(address) BETWEEN 1 AND 200),
    district TEXT NOT NULL CHECK (char_length(district) BETWEEN 1 AND 50),
    lat DOUBLE PRECISION NOT NULL CHECK (lat BETWEEN 10.3 AND 11.2),
    lng DOUBLE PRECISION NOT NULL CHECK (lng BETWEEN 106.3 AND 107.1),
    price_min_vnd BIGINT NOT NULL CHECK (price_min_vnd >= 0),
    price_max_vnd BIGINT NOT NULL CHECK (price_max_vnd <= 100000000),
    rating_x10 SMALLINT NOT NULL CHECK (rating_x10 BETWEEN 10 AND 50),  -- 4.3★ = 43; API vẫn nhận/trả số 4.3
    category TEXT NOT NULL CHECK (category IN ('food','cafe','bar','activity','other')),
    tags TEXT[] NOT NULL DEFAULT '{}' CHECK (cardinality(tags) <= 10),
    search_text TEXT NOT NULL,          -- không dấu, chữ thường: tên + địa chỉ + quận (app tính khi ghi)
    photo_file TEXT NULL,
    hidden_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (price_min_vnd <= price_max_vnd)
  );
  CREATE TABLE place_opening_hours (
    place_id UUID NOT NULL REFERENCES places(id) ON DELETE CASCADE,
    weekday SMALLINT NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    opens_at TIME NOT NULL, closes_at TIME NOT NULL,
    CHECK (opens_at <> closes_at),
    PRIMARY KEY (place_id, weekday, opens_at)
  );
  ```

- `PlaceCatalog` (struct, P44): `visible_places() -> Vec<Place>` (một truy vấn cho places, một cho giờ mở cửa, ghép trong bộ nhớ: không N+1), `visible_by_id(id) -> Option<Place>`, `by_ids(ids) -> Vec<Place>` (kể cả chỗ ẩn, cho thẻ trong chat).
- Tìm kiếm: chuỗi `q` 1-60 ký tự được `normalize` + `strip_accents` của `text_analysis` rồi so `search_text LIKE '%' || $q || '%'`, với `%`, `_`, `\` trong `q` được escape (`ESCAPE '\'`). Gõ "pho" ra "Phở Hòa".
- API:

| Method và đường dẫn | Body / query | Phản hồi |
|---|---|---|
| `GET /api/v1/places` (cần đăng nhập) | `?q=pho&district=Quận 1&page&per_page` | 200 `Paged<PlaceCard>`; chỉ chỗ đang hiện. `PlaceCard` = `{"id","name","address","district","price_min_vnd","price_max_vnd","rating","category","tags","photo_url"}` (không có tọa độ) |
| `GET /api/v1/admin/places` | `?q&hidden=true\|false&page&per_page` | 200 `Paged<AdminPlace>` (`PlaceCard` + `lat`, `lng`, `hidden`, `opening_hours`) |
| `POST /api/v1/admin/places` | `{"name","address","district","lat","lng","price_min_vnd","price_max_vnd","rating","category","tags","opening_hours":[{"weekday","opens_at":"18:00","closes_at":"02:00"}]}` | 201 `AdminPlace`; 422 theo trường |
| `GET /api/v1/admin/places/{id}` | | 200 / 404 |
| `PATCH /api/v1/admin/places/{id}` | như POST (thay toàn bộ, giờ mở cửa thay trong cùng transaction) | 200 / 404 / 422 |
| `POST /api/v1/admin/places/{id}/hide`, `…/unhide` | | 200 `AdminPlace` (gọi lại vẫn 200) / 404 |

  Mỗi use case quản trị gọi `actor.require_admin()?` trước mọi việc khác (P29). `photo_url` = `/media/places/{photo_file}` hoặc `null`.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
async fn every_admin_place_use_case_rejects_non_admin_actor()
// tests/integration/places_admin.rs
async fn non_admin_gets_403_and_anonymous_401_on_every_admin_place_route(pool: PgPool)
async fn admin_creates_place_with_overnight_hours_and_reads_it_back(pool: PgPool)
async fn create_validates_fields(pool: PgPool)                 // giá min > max, ngoài khung tọa độ, 11 thẻ, giờ trùng
async fn update_replaces_opening_hours_atomically(pool: PgPool)
async fn hide_and_unhide_are_idempotent(pool: PgPool)
async fn admin_list_filters_hidden_and_paginates(pool: PgPool)
// tests/integration/places_search.rs
async fn search_matches_without_accents(pool: PgPool)          // "pho" → "Phở Hòa"
async fn search_escapes_like_wildcards(pool: PgPool)           // q = "%" không trả mọi chỗ
async fn hidden_places_are_not_searchable(pool: PgPool)
async fn place_card_has_no_coordinates(pool: PgPool)
async fn invalid_query_uses_decision_28_errors(pool: PgPool)   // per_page=0 → 422 invalid
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare -- --all-targets`.
- [x] **Step 4:** (Xong 2026-12-02: 430 unit + 278 integration test xanh, clippy, fmt, `sqlx prepare --check` sạch; review `code-reviewer` không có lỗi blocking.) Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(places): add place catalogue, admin api and accent-insensitive search`

---

## Task 3: Ảnh địa điểm và phục vụ `/media`

**Files:**
- Create: `places/application/{photo_format.rs, set_place_photo/}`, `places/infrastructure/photo_store.rs`, `tests/integration/place_photos.rs`, `tests/fixtures/{tiny.jpg, tiny.png, tiny.webp}` (ảnh 1×1 do test tự tạo bằng byte cố định, ghi chú nguồn trong test)
- Modify: `Cargo.toml` (P45: axum `multipart`, tower-http `fs` + `set-header`, tokio `fs`), `config/mod.rs` (`upload_dir: PathBuf`), `tests/integration/{main.rs, privacy_sweep.rs}` (route ảnh vào `ADMIN_ROUTES`; `PUT …/photo` của người không phải admin → 403 trước khi đọc multipart), `.gitignore` (`backend/uploads/`), `routes.rs` (`/media/places`), `admin/presentation/routes.rs`, `Dockerfile`, `docker-compose.yml`, `.env.example`, `tests/common/mod.rs` (`test_config()` dùng thư mục tạm riêng)

**Interfaces:**
- `photo_format::sniff(bytes: &[u8]) -> Option<PhotoFormat>`: JPEG `FF D8 FF`; PNG `89 50 4E 47 0D 0A 1A 0A`; WebP `"RIFF"` + 4 byte + `"WEBP"`. `PhotoFormat::extension()` → `jpg`/`png`/`webp`.
- `PhotoStore` (struct, hạ tầng): `save(bytes, format) -> Result<String /* tên tệp */>` ghi vào tệp tạm `{uuid}.tmp` rồi đổi tên (không bao giờ để lại tệp ghi dở); `delete(name)` (bỏ qua lỗi "không tồn tại", log lỗi khác bằng `?error`, không log tên tệp của người dùng vì tên do server sinh).
- `PUT /api/v1/admin/places/{id}/photo`: `multipart/form-data`, đúng một phần tên `photo`. Route này có `DefaultBodyLimit::max(2 * 1024 * 1024 + 16 * 1024)` (thêm chỗ cho phần đầu multipart) đặt **riêng trên route**, còn giới hạn 64 KiB toàn cục giữ nguyên. Vì giới hạn của route lớn hơn 2 MiB một chút, handler **tự đếm byte** của phần `photo` khi đọc từng đoạn và trả 413 ngay khi vượt `2 * 1024 * 1024`. Lỗi `MultipartError` (kể cả 413 của axum) đổi sang `ApiError` có phong bì JSON chuẩn. Không phải JPEG/PNG/WebP → 422 `{"photo":["unsupported_type"]}`; thiếu phần `photo` → 422 `required`; chỗ không tồn tại → 404. Thứ tự: kiểm tra quyền → đọc và nhận dạng → lưu tệp → transaction: `SELECT photo_file FROM places WHERE id = $1 FOR UPDATE` (lấy tên tệp cũ dưới khóa, để hai lần tải đồng thời không xóa nhầm tệp mới của nhau) rồi `UPDATE` → **sau khi commit** xóa tệp cũ. Cập nhật DB lỗi thì xóa tệp mới. Trả 200 `AdminPlace`.
- `DELETE /api/v1/admin/places/{id}/photo` → 200 `AdminPlace` với `photo_url: null`; xóa tệp sau commit.
- `/media/places/*`: `ServeDir::new(upload_dir.join("places"))`, không có `no_store`, thêm `SetResponseHeaderLayer::overriding` cho `X-Content-Type-Options: nosniff` và `Cache-Control: public, max-age=31536000, immutable`. Không cần đăng nhập (ảnh quán là công khai; tên ngẫu nhiên). Tệp không có → 404.
- Docker: `Dockerfile` chạy `mkdir -p /app/uploads/places && chown -R datenaow /app/uploads` trước dòng `USER datenaow`, để volume mới tạo thừa hưởng quyền. `docker-compose.yml` thêm volume `uploads:/app/uploads` và `UPLOAD_DIR=/app/uploads` cho backend. Vite thêm proxy `'/media': 'http://localhost:8080'` (ở Task 12).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// photo_format.rs
fn sniffs_jpeg_png_webp_by_magic_bytes()
fn rejects_gif_svg_html_and_short_input()
// tests/integration/place_photos.rs
async fn admin_uploads_png_and_it_is_served_with_nosniff_and_cache_headers(pool: PgPool)
async fn upload_of_exactly_2_mib_is_accepted(pool: PgPool)
async fn upload_of_2_mib_plus_one_byte_is_413_with_json_error(pool: PgPool)
async fn concurrent_uploads_leave_exactly_the_winning_file(pool: PgPool)   // tokio::join!; tệp trên đĩa khớp photo_file trong DB
async fn upload_over_2_mib_is_413(pool: PgPool)
async fn global_64_kib_limit_still_applies_to_other_routes(pool: PgPool)
async fn html_renamed_to_jpg_is_rejected(pool: PgPool)
async fn replacing_photo_deletes_old_file(pool: PgPool)
async fn delete_photo_removes_file_and_url(pool: PgPool)
async fn non_admin_cannot_upload(pool: PgPool)
async fn media_rejects_path_traversal(pool: PgPool)            // /media/places/..%2F..%2Fetc → 404
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Thêm feature theo P45 (`cargo add axum@=0.8.9 --features ws,multipart`, `cargo add tower-http@=0.7.1 --features fs,set-header`, `cargo add tokio@=1.54.1 --features fs`; bật luôn `ws` ở đây để chỉ sửa `Cargo.toml` một lần). Chạy `cargo tree -d` và ghi lại: không được có crate trùng mới. Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare -- --all-targets`. *Đã làm (2026-12-02): feature `ws` **chưa** bật ở task này, vì nó kéo thêm bản trùng (`sha1` → `digest 0.10`; `tungstenite` → `rand 0.9`/`getrandom 0.3`); bật ở Task 9, nơi cần quyết chuyện bản trùng. `multipart`, `fs`, `set-header`, tokio `fs` không thêm bản trùng nào.*
- [x] **Step 4:** Chạy đủ kiểm tra backend. `docker compose build backend && docker compose up -d`, tải một ảnh bằng `curl` với token admin, mở `/media/places/...` (qua cổng 8080). Kết quả mong đợi: PASS, ảnh hiện, `docker compose restart backend` xong ảnh vẫn còn.
- [x] **Step 5: Commit:** `feat(places): upload place photos and serve them from /media`

---

## Task 4: Bảng buổi hẹn và repository

**Files:**
- Create: `migrations/20261201000002_create_date_plans.sql`, `migrations/20261201000003_create_date_plan_chat.sql`, `date_plans/{mod.rs, domain/**}` (trừ gợi ý), `date_plans/infrastructure/repositories/pg_date_plan_repository.rs`
- Modify: `modules/mod.rs`
- Test: unit test domain, test repository trong `tests/integration/date_plans.rs` (phần repository)

**Interfaces:**
- Migration:

  ```sql
  CREATE TABLE date_plans (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    creator_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    couple_id UUID NULL REFERENCES couples(id),
    mode TEXT NOT NULL CHECK (mode IN ('together','surprise')),
    starts_at TIMESTAMPTZ NOT NULL,
    outing_budget_vnd BIGINT NOT NULL CHECK (outing_budget_vnd BETWEEN 50000 AND 100000000),
    partner_area TEXT NULL CHECK (char_length(partner_area) BETWEEN 1 AND 50),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','cancelled')),
    cancel_reason TEXT NULL CHECK (cancel_reason IN ('by_user','unlinked')),
    cancelled_at TIMESTAMPTZ NULL,
    confirmed_item_id UUID NULL,       -- FK thêm ở migration 3 (bảng items chưa có)
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (mode = 'surprise' OR couple_id IS NOT NULL),
    CHECK (mode = 'surprise' OR partner_area IS NULL),
    CHECK ((status = 'cancelled') = (cancelled_at IS NOT NULL)),
    CHECK ((status = 'cancelled') = (cancel_reason IS NOT NULL))
  );
  CREATE INDEX ix_date_plans_creator ON date_plans (creator_id, starts_at);
  CREATE INDEX ix_date_plans_couple ON date_plans (couple_id, starts_at) WHERE couple_id IS NOT NULL;
  CREATE TABLE date_plan_gift_budgets (
    plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    amount_vnd BIGINT NOT NULL CHECK (amount_vnd BETWEEN 0 AND 100000000),
    PRIMARY KEY (plan_id, user_id)
  );
  CREATE TABLE date_plan_locations (
    plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    lat DOUBLE PRECISION NOT NULL CHECK (lat BETWEEN 10.3 AND 11.2),
    lng DOUBLE PRECISION NOT NULL CHECK (lng BETWEEN 106.3 AND 107.1),
    source TEXT NOT NULL CHECK (source IN ('gps','area')),
    updated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (plan_id, user_id)
  );
  -- migration 3
  CREATE TABLE date_plan_items (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
    seq INT NOT NULL,                                   -- 1, 2, 3… trong một buổi hẹn
    kind TEXT NOT NULL CHECK (kind IN ('place','quick_reply','system')),
    author_id UUID NULL REFERENCES users(id) ON DELETE SET NULL, -- cả dòng hệ thống: người đã làm (P35)
    place_id UUID NULL REFERENCES places(id),
    custom_name TEXT NULL CHECK (char_length(custom_name) BETWEEN 1 AND 100),
    custom_address TEXT NULL CHECK (char_length(custom_address) BETWEEN 1 AND 200),
    quick_code TEXT NULL, system_code TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (plan_id, seq),
    UNIQUE (plan_id, id),                               -- đích của khóa ngoại kép bên dưới
    CHECK ((kind = 'place') = (place_id IS NOT NULL OR custom_name IS NOT NULL)),
    CHECK (place_id IS NULL OR custom_name IS NULL),
    CHECK ((custom_name IS NULL) = (custom_address IS NULL)),
    CHECK ((kind = 'quick_reply') = (quick_code IS NOT NULL)),
    CHECK ((kind = 'system') = (system_code IS NOT NULL))
  );
  ALTER TABLE date_plans ADD CONSTRAINT fk_date_plans_confirmed_item
    FOREIGN KEY (id, confirmed_item_id) REFERENCES date_plan_items(plan_id, id);
    -- confirmed_item_id NULL thì khóa ngoại không kiểm tra (MATCH SIMPLE)
  CREATE TABLE date_plan_picks (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    plan_id UUID NOT NULL REFERENCES date_plans(id) ON DELETE CASCADE,
    item_id UUID NOT NULL,
    FOREIGN KEY (plan_id, item_id) REFERENCES date_plan_items(plan_id, id) ON DELETE CASCADE,
    proposer_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('pending','accepted','declined','withdrawn','cancelled')),
    created_at TIMESTAMPTZ NOT NULL, resolved_at TIMESTAMPTZ NULL,
    CHECK ((status = 'pending') = (resolved_at IS NULL))
  );
  CREATE UNIQUE INDEX uq_date_plan_picks_pending ON date_plan_picks (plan_id) WHERE status = 'pending';
  ```

  `seq` = `COALESCE(MAX(seq), 0) + 1` tính trong transaction đã khóa dòng `date_plans` (`FOR UPDATE`), nên không trùng. Mã câu nhắn nhanh và mã hệ thống được kiểm tra ở domain (enum), không bằng `CHECK`, để thêm câu mới không cần migration.
- Domain:
  - `Mode { Together, Surprise }`; `QuickReply { TooFar, TooPricey, SomewhereElse, LooksGood, LetMeLook, NextTime }` (mã `too_far`, `too_pricey`, `somewhere_else`, `looks_good`, `let_me_look`, `next_time`); `SystemEvent { TimeChanged, BudgetChanged, PickDeclined, PickWithdrawn, Confirmed }`.
  - `Budget::outing(i64)`, `Budget::gift(i64)`; `CustomPlace::parse(name, address)` dùng `clean_user_line` (#26); `Areas`: danh sách quận cố định với tâm gần đúng (Phụ lục A), `Areas::centre(name) -> Option<GeoPoint>`.
  - `DatePlan { id, creator_id, couple_id, mode, starts_at, outing_budget_vnd, partner_area, status, cancel_reason, confirmed_item_id }`, `DatePlan::phase(now) -> Phase { Upcoming, Past, Cancelled }`.
  - `Viewer` (kết quả kiểm tra quyền): `Creator` hoặc `CouplePartner`. Hàm thuần `visibility(plan, user_id, member_of_plan_couple: bool) -> Option<Viewer>`: surprise → chỉ `creator_id`; together → mọi người từng ở trong `couple_id` (còn hay đã rời). Mọi use case gọi hàm này trước; `None` → 404.
- `DatePlanRepository` (trait) gồm: `create`, `get_for_viewer(plan_id, user_id) -> Option<(DatePlan, Viewer)>` (truy vấn có điều kiện quyền ngay trong SQL, xem dưới), `list_for_user(user_id, scope, now, page)`, `update`, `cancel`, `set_gift_budget`, `my_gift_budget`, `upsert_location`, `locations(plan_id)`, `items(plan_id)`, `pending_pick(plan_id)`, `add_item`, `propose_pick`, `respond_pick`, `withdraw_pick`, `confirm_surprise`, `delete_stale_locations(now)`. Truy vấn "được thấy" luôn có dạng:

  ```sql
  WHERE p.id = $1 AND (
    (p.mode = 'surprise' AND p.creator_id = $2)
    OR (p.mode = 'together' AND EXISTS (
        SELECT 1 FROM couple_members m WHERE m.couple_id = p.couple_id AND m.user_id = $2)))
  ```

  Danh sách `scope=upcoming`: `status = 'active' AND starts_at > now`, sắp tăng dần; `scope=past`: còn lại, sắp giảm dần.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// domain
fn surprise_is_visible_only_to_creator()
fn together_is_visible_to_current_and_former_members()
fn phase_is_past_from_start_time_and_cancelled_wins()
fn quick_reply_codes_round_trip()
fn custom_place_is_cleaned_and_length_checked()
fn every_area_centre_is_inside_the_saigon_box()
// tests/integration/date_plans.rs (repository)
async fn repo_get_for_viewer_hides_surprise_from_partner(pool: PgPool)
async fn repo_seq_increments_per_plan(pool: PgPool)
async fn repo_second_pending_pick_violates_unique_index(pool: PgPool)
async fn repo_location_upsert_keeps_one_row_per_user(pool: PgPool)
async fn repo_delete_stale_locations_removes_only_past_and_cancelled(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Kiểm tra từng tâm quận của Phụ lục A trên OpenStreetMap (sai lệch dưới khoảng 1 km; riêng Quận 8 có vẻ lệch về phía tây, xem kỹ), sửa bảng trong kế hoạch nếu sai, rồi mới đưa vào `areas.rs`. Viết code, chạy `cargo sqlx prepare -- --all-targets`. *Đã làm (2026-12-02): OSM qua Overpass (tâm khung bao, không phải trọng tâm); sửa Quận 8, Bình Tân, Thủ Đức, Nhà Bè (lệch 1,4-5 km), các quận khác giữ nguyên (lệch ≤ 1 km).*
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(date-plans): add date plan tables, rules and repository`

---

## Task 5: API buổi hẹn: tạo, xem, sửa, hủy, ngân sách quà, vị trí

**Files:**
- Create: `date_plans/application/{error.rs, ports.rs, create_plan/, list_plans/, get_plan/, update_plan/, cancel_plan/, set_gift_budget/, set_location/}`, `date_plans/presentation/{routes.rs, handlers.rs, dto.rs}`, `date_plans/application/test_support.rs`
- Modify: `state.rs`, `routes.rs`, `shared/openapi.rs`, `auth/application/services/attempt_limiter.rs` (`DATE_PLAN_LOCATION_*`), `tests/integration/{main.rs, privacy_sweep.rs}` (theo Global Constraints: Bình nhận 404 với id ghi chú/mong muốn của An trên `/date-plans/{id}`; body cho POST/PUT/PATCH mới)
- Test: unit test use case, `tests/integration/date_plans.rs`

**Interfaces:**
- `DatePlansError::{Validation(FieldErrors), NotFound, NotLinked, PlanClosed, WrongMode, PickPending, PlaceUnavailable, LocationRequired, LimitReached, NotYourTurn, RateLimited{retry_after_secs}, Internal(..)}` → 422 / 404 / 409 `not_linked` / 409 `plan_closed` / 409 `wrong_mode` / 409 `pick_pending` / 409 `place_unavailable` / 409 `location_required` / 409 `limit_reached` / 403 `not_your_turn` (chỉ dùng khi người dùng **đã thấy** buổi hẹn) / 429 / 500.
- `ports.rs`: `trait PlanEvents: Send + Sync { fn changed(&self, plan_id: Uuid); fn cancelled(&self, plan_ids: &[Uuid]); }`. Use case gọi **sau khi commit**, đúng theo bảng sự kiện của P42: `update_plan` → `changed`; `cancel_plan` → `cancelled`; `set_gift_budget`, `set_location`, `get_suggestions` → **không gọi gì**. Task 9 cắm hub thật; tới lúc đó dùng `NoopPlanEvents`. Test unit dùng `RecordingPlanEvents` (ghi lại các lần gọi).
- Tạo buổi hẹn together: trong transaction, `SELECT couple_id FROM couple_members m JOIN couples c … WHERE m.user_id = $1 AND m.left_at IS NULL AND c.unlinked_at IS NULL FOR SHARE OF c`; không có → `NotLinked`. Surprise khi đang liên kết thì lưu `couple_id` (để P41 hủy khi tách), khi chưa liên kết thì `NULL`.
- Mọi thao tác ghi kiểm tra `phase(now) == Upcoming`, không thì `PlanClosed`. Buổi hẹn together: transaction khóa `couples … FOR SHARE` (cặp còn sống) rồi `date_plans … FOR UPDATE` (P41); cặp đã hủy → `PlanClosed` (thực tế đã bị P41 hủy).
- API:

| Method và đường dẫn | Body / query | Phản hồi |
|---|---|---|
| `POST /api/v1/date-plans` | `{"mode","starts_at","outing_budget_vnd","gift_budget_vnd"?,"partner_area"?}` (`partner_area` chỉ với surprise, phải nằm trong Phụ lục A) | 201 `PlanDetail` |
| `GET /api/v1/date-plans` | `?scope=upcoming\|past&page&per_page` | 200 `Paged<PlanSummary>` = `{"id","mode","starts_at","outing_budget_vnd","status","confirmed_place_name"}` (Task 14 thêm `"cancel_reason"`, #47) |
| `GET /api/v1/date-plans/{id}` | | 200 `PlanDetail` / 404 |
| `PATCH /api/v1/date-plans/{id}` | `{"starts_at"?,"outing_budget_vnd"?,"partner_area"?}` | 200 `PlanDetail`; together thì thêm dòng hệ thống `time_changed`/`budget_changed` |
| `DELETE /api/v1/date-plans/{id}` | | 204 (hủy, `cancel_reason = by_user`, xóa vị trí, hủy lựa chọn đang chờ); đã hủy rồi → 204; đã qua → 409 `plan_closed` |
| `PUT /api/v1/date-plans/{id}/my-gift-budget` | `{"amount_vnd": 300000 \| null}` | 200 `{"amount_vnd"}`; `null` xóa |
| `PUT /api/v1/date-plans/{id}/my-location` | `{"lat","lng"}` hoặc `{"area":"Quận 3"}` | 204; tọa độ làm tròn 2 chữ số; giới hạn `date_plan_location` 10 lần / giờ / buổi hẹn (429); `area` lấy tâm quận (Phụ lục A) |
| `GET /api/v1/areas` | | 200 `["Quận 1", …]` (chỉ tên, không có tọa độ) |

  `PlanDetail` = `{"id","mode","starts_at","outing_budget_vnd","status","cancel_reason","my_gift_budget_vnd","partner_label","partner_area" (chỉ surprise, chỉ người tạo),"my_location_set","partner_location_set" (chỉ together),"items":[ChatItem],"pending_pick":{"id","item_id","proposed_by":"me"|"partner"}|null,"confirmed_item_id"}`. `ChatItem` = `{"id","seq","kind","author":"me"|"partner"|null,"place":PlaceCard+{"available":bool}|null,"custom":{"name","address"}|null,"quick_code","system_code","created_at"}`. `partner_label` là biệt danh (Task 10) hoặc `null` (frontend hiện "Người ấy"). Không bao giờ có `creator_id`, `couple_id`, id người dùng, tọa độ hay ngân sách quà của người kia.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit (repo giả, FakeClock)
async fn create_together_without_couple_is_not_linked()
async fn create_rejects_past_time_and_more_than_one_year_ahead()
async fn every_write_on_past_plan_is_plan_closed()
async fn partner_area_only_for_surprise_and_must_be_known()
// tests/integration/date_plans.rs (API)
async fn single_user_creates_surprise_plan(pool: PgPool)
async fn linked_user_creates_together_plan_and_partner_sees_it(pool: PgPool)
async fn surprise_plan_is_404_for_partner_on_every_route(pool: PgPool)       // Review Focus 1
async fn stranger_and_admin_get_404_for_together_plan(pool: PgPool)
async fn gift_budget_is_never_returned_to_partner(pool: PgPool)              // An đặt 4444444; mọi GET của Bình không chứa số đó
async fn each_partner_has_own_gift_budget(pool: PgPool)
async fn partner_location_is_only_a_flag(pool: PgPool)                       // Review Focus 2
async fn location_is_rounded_to_two_decimals(pool: PgPool)
async fn location_is_not_written_to_request_log(pool: PgPool)                // theo mẫu tests/integration/request_log.rs
async fn either_partner_edits_time_and_a_system_item_appears(pool: PgPool)  // An đổi: item author "me" với An, "partner" với Bình
async fn gift_budget_and_location_changes_emit_no_event()                   // unit, RecordingPlanEvents rỗng; cancel phát cancelled
async fn eleventh_location_update_in_an_hour_is_rate_limited(pool: PgPool)
async fn cancel_is_idempotent_and_deletes_locations(pool: PgPool)
async fn list_splits_upcoming_and_past_with_cancelled_in_past(pool: PgPool)
async fn routes_require_token_and_are_no_store(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare -- --all-targets`. *Đã làm (2026-12-03): thêm DECISIONS #41 (PATCH có thay đổi tính vào giới hạn `date_plan_chat`; gộp dòng hệ thống cùng loại trong chuỗi dòng hệ thống cuối của cùng người, trừ `confirmed`) và #42 (tâm Thủ Đức, Nhà Bè). Repository `update` trả `UpdateOutcome { plan, changed }`; thêm `ApiError::ForbiddenCode` cho `not_your_turn`.*
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(date-plans): add date plan api with private gift budgets and locations`

---

## Task 6: Gợi ý địa điểm cho buổi hẹn

**Files:**
- Create: `date_plans/application/get_suggestions/`
- Modify: `config/mod.rs` (`PLACE_WEIGHT_*` → `places::domain::Weights`), `state.rs`, `date_plans/presentation/*`, `shared/openapi.rs`, `.env.example`, `attempt_limiter.rs` (`DATE_PLAN_SUGGEST_*`, 30 / 10 phút / người), `tests/integration/{main.rs, privacy_sweep.rs}` (Bình gọi `/suggestions` của buổi hẹn cùng chọn khi chưa có vị trí → 409 `location_required`; với id lạ → 404)
- Test: unit test use case, `tests/integration/date_plan_suggestions.rs`

**Interfaces:**
- `GET /api/v1/date-plans/{id}/suggestions` → 200 `{"items":[PlaceCard]}` (tối đa 10, đã xếp hạng, không có điểm số hay khoảng cách). Lỗi: 404 (không thấy), 409 `plan_closed`, 409 `location_required` (người xem chưa có vị trí).
- `GetSuggestionsHandler` làm bước 1 của §7.1 (P34): đọc vị trí (together: của người xem + người kia nếu có; surprise: người tạo + tâm `partner_area` nếu có), tính `midpoint`; đọc thẻ bằng `GetPartnerTags { author_id: <id người xem> }`; đọc `PlaceCatalog::visible_places()`; gọi `recommend`; ghép `PlaceCard` theo thứ tự. Giờ hẹn đổi sang giờ VN bằng `chrono::FixedOffset` +07:00 (như `shared::time`).
- `Config`: năm biến `PLACE_WEIGHT_*`, số thực 0-100, mặc định 4/3/2/1/3; giá trị sai → server không chạy, báo tên biến (giống cách kiểm tra biến của kế hoạch 1).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
async fn uses_only_viewer_location_when_partner_has_none()
async fn uses_midpoint_when_both_shared()
async fn surprise_uses_partner_area_centre()
async fn reads_tags_from_viewers_own_notes_only()        // repo giả ghi lại author_id được hỏi
async fn missing_viewer_location_is_location_required()
// tests/integration/date_plan_suggestions.rs
async fn suggestions_follow_budget_hours_and_rating_rules(pool: PgPool)   // 6 chỗ dựng sẵn, kết quả đúng thứ tự
async fn hidden_place_never_suggested(pool: PgPool)
async fn suggestions_response_has_no_distance_or_coordinates(pool: PgPool)
async fn partner_notes_change_viewers_ranking_not_partners(pool: PgPool) // An ghi "người ấy thích lãng mạn" → gợi ý của An đổi, của Bình không đổi
async fn custom_weights_from_config_change_order(pool: PgPool)
fn config_rejects_negative_weight()
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL.
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`. *Đã làm (2026-12-05): bản nháp hỏng của phiên trước được viết lại (chủ dự án đồng ý). Thẻ gợi ý dùng lại `PlaceCardResponse` của tìm kiếm (không tọa độ). Thứ tự kiểm tra: 404 → 409 `plan_closed` → giới hạn `date_plan_suggest` → 409 `location_required`, nên lần gọi bị `location_required` vẫn tính một lượt. Privacy sweep thêm test riêng `suggestions_answer_by_plan_visibility` thay vì thêm buổi hẹn together vào dữ liệu chung. Review: trước Task 8, cặp đã hủy liên kết vẫn lấy được gợi ý (buổi hẹn chưa bị hủy); Task 8 thêm test cho việc này.*
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS.
- [x] **Step 5: Commit:** `feat(date-plans): suggest places for a date plan`

---

## Task 7: Khung chat, lựa chọn đang chờ và chốt chỗ

**Files:**
- Create: `date_plans/application/{add_item/, propose_pick/, respond_pick/, withdraw_pick/, confirm_surprise/}`
- Modify: `auth/application/services/attempt_limiter.rs` (`DATE_PLAN_CHAT_ACTION = "date_plan_chat"`, `DATE_PLAN_CHAT_PER_USER = 60 / 10 phút`, thêm vào test `policies_match_decisions_13_and_17_and_fit_the_prune_window`), `pg_date_plan_repository.rs`, `date_plans/presentation/*`, `shared/openapi.rs`
- Test: unit test use case, `tests/integration/date_plan_chat.rs`

**Interfaces:**
- API (chỉ buổi hẹn **together**, trừ `confirm`; sai chế độ → 409 `wrong_mode`):

| Method và đường dẫn | Body | Phản hồi |
|---|---|---|
| `POST /api/v1/date-plans/{id}/items` | `{"place_id"}` hoặc `{"custom_name","custom_address"}` hoặc `{"quick_code"}` | 201 `ChatItem`; chỗ ẩn hoặc không có → 409 `place_unavailable`; mã nhanh lạ → 422 `quick_code`: `invalid`; ≥ 300 dòng → 409 `limit_reached`; vượt giới hạn → 429 + `Retry-After` |
| `POST /api/v1/date-plans/{id}/picks` | `{"item_id"}` | 201 `{"id","item_id","proposed_by":"me"}`; đang có lựa chọn chờ → 409 `pick_pending`; dòng không phải thẻ địa điểm hoặc không thuộc buổi hẹn → 422 `item_id`: `invalid`; thẻ của chỗ đã ẩn → 409 `place_unavailable` |
| `POST /api/v1/date-plans/{id}/picks/{pick_id}/respond` | `{"accept": true\|false}` | 200 `PlanDetail`; người đề nghị tự trả lời → 403 `not_your_turn`; lựa chọn không còn chờ → 404 |
| `DELETE /api/v1/date-plans/{id}/picks/{pick_id}` | | 204 (chỉ người đề nghị; người kia → 403 `not_your_turn`); không còn chờ → 204 |
| `POST /api/v1/date-plans/{id}/confirm` (chỉ **surprise**) | `{"place_id"}` hoặc `{"custom_name","custom_address"}` | 200 `PlanDetail` (thêm một dòng `place` rồi đặt `confirmed_item_id`) |

- Chấp nhận: trong một transaction (khóa theo P41) đặt `status = 'accepted'`, `confirmed_item_id = item_id`, thêm dòng hệ thống `confirmed`. Từ chối: `declined` + dòng `pick_declined`. Rút lại: `withdrawn` + dòng `pick_withdrawn`. Thêm dòng và đề nghị đều tính vào `date_plan_chat`, ghi lần thử **trước** khi kiểm tra dữ liệu. Lỗi vi phạm `uq_date_plan_picks_pending` đổi thành `PickPending` (không phải 500). Mỗi thao tác thành công gọi `PlanEvents::changed(plan_id)` sau commit. Dòng hệ thống luôn ghi `author_id` = người vừa làm (người trả lời, người rút lại, người sửa). Task này thêm các route mới vào `privacy_sweep.rs` và `mod date_plan_chat;` vào `main.rs`; `{pick_id}` được thay bằng một id riêng (không dùng chung id với `{id}`).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
async fn proposer_cannot_respond_to_own_pick()
async fn accept_sets_confirmed_item_and_adds_system_item()
async fn decline_keeps_previous_confirmation()            // "chọn lại": chỗ cũ giữ tới khi vòng mới chốt
async fn add_item_counts_attempt_before_validation()
async fn successful_actions_notify_plan_events_after_commit()
// tests/integration/date_plan_chat.rs
async fn both_partners_add_cards_quick_replies_and_custom_places(pool: PgPool)
async fn quick_reply_only_accepts_known_codes(pool: PgPool)
async fn concurrent_picks_create_exactly_one_pending(pool: PgPool)          // tokio::join!, một 201 và một 409; Review Focus 3
async fn partner_accepts_and_both_see_confirmed_place(pool: PgPool)
async fn partner_declines_and_a_new_pick_is_allowed(pool: PgPool)
async fn proposer_withdraws_pending_pick(pool: PgPool)
async fn pending_pick_survives_until_partner_opens_plan(pool: PgPool)      // GET của Bình sau đó vẫn thấy pending_pick
async fn hidden_place_card_shows_unavailable_and_cannot_be_picked(pool: PgPool)
async fn item_cap_and_rate_limit(pool: PgPool)
async fn surprise_plan_has_no_chat_but_can_confirm(pool: PgPool)
async fn custom_place_text_is_not_logged(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL. *(13 test tích hợp đỏ vì chưa có route; test unit đỏ ở bước biên dịch, sau đó được kiểm chứng bằng cách cố ý làm hỏng code.)*
- [x] **Step 3:** Viết code, thêm vào `ApiDoc`, chạy `cargo sqlx prepare -- --all-targets`. *Đã làm (2026-12-05): repository của Task 4 giữ nguyên, không thêm truy vấn nên `.sqlx/` không đổi. Thứ tự kiểm tra: 404 → 409 `plan_closed` → 409 `wrong_mode` → giới hạn `date_plan_chat` → 422 nội dung, nên body bị 422 vẫn tính một lượt; body JSON sai (400) bị chặn trước, không tính. `confirm` của buổi hẹn bất ngờ cũng tính vào `date_plan_chat` vì nó thêm một dòng (P35); trả lời và rút lại không tính (#41). Body không đúng một dạng → 422 `content`: `exactly_one`. Review: không lỗi chặn; đã thêm test "pick của buổi hẹn khác → 404/204" và 5 route chat vào `surprise_plan_is_404_for_partner_on_every_route`. Để ý cho Task 16: ♥ trên thẻ của chỗ vừa bị admin ẩn trả 409 `place_unavailable` và lựa chọn vẫn chờ, tới khi người kia bấm ✕ hoặc người đề nghị rút lại.*
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS. *(515 unit + 366 integration xanh; fmt, clippy, check, build, `sqlx prepare --check` sạch.)*
- [x] **Step 5: Commit:** `feat(date-plans): add place-picking chat with one pending pick`

---

## Task 8: Hủy liên kết hủy buổi hẹn sắp tới; dọn vị trí cũ

**Files:**
- Create: `couples/application/ports.rs` (`DatePlanEvents`), `tests/integration/date_plans_unlink.rs`
- Modify: `couples/domain/repositories/couple_repository.rs` (`unlink -> Result<Option<Vec<Uuid>>, _>`: `None` = không có cặp), `pg_couple_repository.rs`, `couples/application/unlink/handler.rs` (+ `Arc<dyn DatePlanEvents>`), `couples/application/test_support.rs`, `pg_date_plan_repository.rs` (`pub async fn cancel_upcoming_for_couple_in_tx(tx, couple_id, now) -> Result<Vec<Uuid>, _>`, `delete_stale_locations`), `state.rs`, `main.rs`
- Test: unit test `UnlinkHandler`, `tests/integration/date_plans_unlink.rs`

**Interfaces:**
- Trong `unlink`, sau `UPDATE couples SET unlinked_at` (đã khóa dòng couples) và trước commit: gọi `cancel_upcoming_for_couple_in_tx`, gồm `UPDATE date_plans SET status='cancelled', cancel_reason='unlinked', cancelled_at=now WHERE couple_id=$1 AND status='active' AND starts_at > now RETURNING id`, đặt lựa chọn đang chờ của các buổi đó thành `cancelled` kèm `resolved_at = now` (bắt buộc theo `CHECK`), xóa vị trí của các buổi đó. Có comment `// Lock order: couples → date_plans (DECISIONS P41, #27).`
- `couples/application/ports.rs`: `pub trait DatePlanEvents: Send + Sync { fn plans_cancelled(&self, plan_ids: &[Uuid]); }` và `NoopDatePlanEvents` (dùng tới Task 9). `UnlinkHandler::new(couples, clock, events: Arc<dyn DatePlanEvents>)` gọi `events.plans_cancelled(&ids)` sau commit (danh sách rỗng thì không gọi). Hub (Task 9) hiện thực `DatePlanEvents` bằng cách gọi `PlanEvents::cancelled`.
- Tác vụ dọn trong `main.rs` (P48): `tokio::spawn` một vòng `interval(1 giờ)` (lần đầu chạy ngay khi khởi động) gọi `delete_stale_locations(now)` (đã viết ở Task 4); lỗi thì log `?error` rồi chạy tiếp; dừng khi server tắt (graceful shutdown).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// unit
async fn unlink_notifies_cancelled_plans_after_commit()
async fn unlink_without_couple_is_not_linked_and_notifies_nothing()
// tests/integration/date_plans_unlink.rs
async fn unlink_cancels_upcoming_together_and_surprise_plans_of_that_couple(pool: PgPool)
async fn unlink_keeps_past_plans_as_history_for_both(pool: PgPool)
async fn unlink_cancels_pending_pick_and_deletes_locations(pool: PgPool)
async fn suggestions_after_unlink_are_plan_closed_for_both(pool: PgPool)   // thêm sau review Task 6: trước Task 8, buổi hẹn together của cặp đã tách vẫn "active" nên /suggestions còn trả gợi ý quanh vị trí cũ của người kia
async fn unlink_does_not_touch_other_couples_or_single_surprise_plans(pool: PgPool)
async fn unlink_racing_accept_never_deadlocks_or_leaves_confirmed_upcoming_plan(pool: PgPool) // tokio::join! 20 vòng; Review Focus 5
async fn unlink_racing_propose_never_deadlocks(pool: PgPool)
async fn relinked_couple_does_not_see_old_couples_cancelled_plans_as_upcoming(pool: PgPool)
async fn stale_location_sweep_removes_past_plan_locations(pool: PgPool)
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL. *(9 test tích hợp đỏ đúng lý do; test unit đỏ ở bước biên dịch.)*
- [x] **Step 3:** Viết code, chạy `cargo sqlx prepare -- --all-targets`. Các test hủy liên kết cũ của kế hoạch 2 phải vẫn PASS mà không sửa nội dung kiểm tra. *Đã làm (2026-12-05): 3 tệp `.sqlx` mới. `couples_link.rs` chỉ đổi `true`/`false` thành `is_some()`/`is_none()` do kiểu trả về mới, ý nghĩa giữ nguyên. Vòng dọn nằm trong `date_plans/infrastructure/location_sweep.rs` (để test gọi đúng vòng thật), `main.rs` dừng nó bằng kênh `watch` chung với graceful shutdown và chờ tối đa 5 s. Sau review: ba test race (♥, đề nghị, tạo buổi hẹn) dùng một transaction "cổng" giữ dòng `couples` nên mỗi thứ tự chạy đúng 10/20 vòng, có kiểm tra bằng cách cố ý đảo thứ tự khóa (test đỏ vì deadlock). Hủy liên kết thắng thì ♥ nhận 409 `plan_closed` (theo P31), không phải 404 như ví dụ ở P41.*
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS. *(518 unit + 376 integration xanh; fmt, clippy, check, build, `sqlx prepare --check` sạch.)*
- [x] **Step 5: Commit:** `feat(couples): cancel upcoming date plans when a couple unlinks`

---

## Task 9: WebSocket báo thay đổi

**Files:**
- Create: `date_plans/infrastructure/realtime/hub.rs`, `date_plans/presentation/ws.rs`, `tests/common/ws.rs`, `tests/integration/date_plan_ws.rs`
- Modify: `tests/integration/{main.rs, privacy_sweep.rs}` (bỏ qua đường dẫn `/ws`: đã có test riêng), `Cargo.toml` (dev `tokio-tungstenite = "=0.29.0"`), `state.rs` (một `Arc<DatePlanHub>` dùng cho cả `PlanEvents` và `DatePlanEvents`), `date_plans/presentation/routes.rs`, `routes.rs`
- Test: unit test hub, `tests/integration/date_plan_ws.rs`

**Interfaces:**
- `DatePlanHub`: `subscribe(plan_id) -> broadcast::Receiver<PlanEvent>`; `PlanEvent { Changed, Cancelled }`; gửi khi không ai nghe thì bỏ qua; khi `receiver_count() == 0` thì xóa kênh khỏi map (dọn lúc gửi và lúc ngắt kết nối).
- `ws.rs`: handler `WebSocketUpgrade` kiểm tra `Origin` (P42) **trước khi** nâng cấp. Sau khi nâng cấp: chờ tin `auth` tối đa 5 giây (`tokio::time::timeout`), xác thực token bằng `JwtService` như `CurrentUser`, gọi use case `get_plan` để kiểm tra quyền và `phase == Upcoming`, đăng ký kênh **trước** khi gửi `ready` (để không lỡ sự kiện), rồi vòng `tokio::select!` trên `socket.recv()`, `rx.recv()` và `interval(30 s)` (ping). Lệnh `send` chỉ nằm trong thân nhánh, không nằm trong future của `select!`. `Lagged` → gửi `changed`. `Cancelled` → gửi `cancelled`, đóng `4410`. Không log nội dung tin nhắn của client.
- `WebSocketUpgrade::max_message_size(4096).max_frame_size(4096)`. Thiếu hoặc sai `Origin` → 403 trước khi nâng cấp. Hạn chờ tin `auth` lấy từ `config.ws_auth_timeout`.
- Route WebSocket nằm chung các lớp middleware như mọi route (`TimeoutLayer` chỉ áp tới phản hồi 101, không cắt kết nối đã nâng cấp); request log chỉ ghi đường dẫn.
- `tests/common/ws.rs`: `spawn_server(app_state) -> SocketAddr` (bind `127.0.0.1:0`, `axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())` trong `tokio::spawn`, vì extractor IP của app cần `ConnectInfo`), `connect(addr, path, origin) -> WebSocketStream`, `auth(ws, token)`, `next_json(ws, timeout)`.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
// hub.rs
fn send_without_receivers_is_ignored_and_channel_dropped()
fn lagged_receiver_gets_changed()
// tests/integration/date_plan_ws.rs
async fn member_gets_ready_then_changed_when_partner_adds_item(pool: PgPool)
async fn both_sockets_get_changed_after_pick_and_accept(pool: PgPool)
async fn no_auth_message_closes_with_4408(pool: PgPool)        // test_config: ws_auth_timeout 200 ms, giờ thật (không dùng tokio::time::pause)
async fn socket_outlives_request_timeout(pool: PgPool)         // request_timeout 1 s; sau 2 s vẫn nhận được changed
async fn missing_origin_is_rejected(pool: PgPool)
async fn oversized_client_message_closes_the_socket(pool: PgPool)
async fn user_cancel_sends_cancelled_to_partner_socket(pool: PgPool)
async fn gift_budget_change_sends_nothing_to_partner_socket(pool: PgPool) // chờ 300 ms, không có tin nào
async fn bad_token_closes_with_4401(pool: PgPool)
async fn partner_on_surprise_plan_and_stranger_get_4404(pool: PgPool)   // Review Focus 1
async fn past_or_cancelled_plan_gets_4404(pool: PgPool)
async fn wrong_origin_is_rejected_before_upgrade(pool: PgPool)
async fn unlink_sends_cancelled_and_closes_4410_for_both(pool: PgPool)  // Review Focus 5
async fn client_message_other_than_auth_closes_1008(pool: PgPool)
async fn events_carry_no_plan_data(pool: PgPool)                         // mọi tin nhận được chỉ có khóa "type"
```

- [x] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: FAIL. *(Gắn tạm hub Noop: 11 test tích hợp đỏ đúng lý do, 8 test về Origin, xác thực và 4404 vẫn xanh vì không phụ thuộc sự kiện.)*
- [x] **Step 3:** `cargo add --dev tokio-tungstenite@=0.29.0`, kiểm tra `cargo tree -d`: chỉ được có thêm đúng 7 bản trùng đã chấp nhận ở #44 (`digest` 0.10, `block-buffer` 0.10, `crypto-common` 0.1, `cpufeatures` 0.2, `rand` 0.9, `rand_core` 0.9, `getrandom` 0.3), không có bản trùng nào khác. Viết code; thêm `ws` vào `ApiDoc` dưới dạng mô tả (OpenAPI không mô tả được WebSocket, chỉ ghi đường dẫn và mã đóng). *Đã làm (2026-12-05): `cargo tree -d -e normal` chỉ thêm đúng 7 bản trùng của #44. Use case mới `watch_plan` (cùng kiểm tra `get_for_viewer` như `get_plan`, thêm kiểm tra phase) thay vì dựng cả `PlanDetail`. `subscribe` trả `PlanSubscription` (đổi `Lagged` thành `Changed`, bỏ kênh khi người cuối rời đi); socket đăng ký kênh **trước** khi kiểm tra quyền, nên không lỡ sự kiện hủy xảy ra giữa hai bước. Token kiểm tra qua `actor_from_token`, dùng chung với `CurrentUser`. Client test dùng client đồng bộ của `tungstenite` qua adapter không chặn, để không cần thêm `futures-util`. Bổ sung ngoài P42 (mã `1011`, 400 `websocket_required`, `APP_BASE_URL` phải là http(s)) ghi ở #45.*
- [x] **Step 4:** Chạy đủ kiểm tra backend. Kết quả mong đợi: PASS. *(534 unit + 398 integration xanh; fmt, clippy, check, build, `sqlx prepare --check` sạch.)*
- [x] **Step 5: Commit:** `feat(date-plans): notify plan changes over websocket`

---

## Task 10: Biệt danh của người ấy (O6b)

**Files:**
- Create: `migrations/20261201000004_couple_members_partner_nickname.sql`, `couples/application/set_partner_nickname/`, `tests/integration/couple_nickname.rs`
- Modify: `couples/domain/*`, `pg_couple_repository.rs`, `couples/application/get_my_couple/` (thêm `partner_nickname` vào dạng `linked`), `couples/presentation/*`, `date_plans/application/get_plan/` (đọc biệt danh bằng handler nội bộ mới `GetMyNicknameForPartnerHandler::execute(user_id) -> Option<String>` của `couples`; không sửa `PartnerLink`, vì struct đó là `Copy`), `shared/openapi.rs`, `tests/integration/{main.rs, privacy_sweep.rs}`

**Interfaces:**
- `ALTER TABLE couple_members ADD COLUMN partner_nickname TEXT NULL CHECK (char_length(partner_nickname) BETWEEN 1 AND 30);`
- `PUT /api/v1/couple/partner-nickname` `{"nickname": "Gấu" | null}` → 200 dạng `linked`; không có cặp → 404; dài quá → 422 `too_long`. Dùng `clean_user_line`. Ghi vào dòng `couple_members` **của người gọi**. Biệt danh không bao giờ xuất hiện trong phản hồi của người kia. Cặp mới thì dòng mới, biệt danh cũ không theo sang.
- `PlanDetail.partner_label` (together) = biệt danh người xem đặt; surprise → `null`.

- [ ] **Step 1: Viết test chạy trước, cho thấy lỗi.**

```rust
async fn each_partner_sets_own_nickname_and_never_sees_the_others(pool: PgPool)
async fn nickname_shows_on_plan_detail_for_its_author_only(pool: PgPool)
async fn nickname_is_gone_after_relinking(pool: PgPool)
async fn nickname_requires_couple_and_length(pool: PgPool)
```

- [ ] **Step 2-4:** FAIL → viết code, `ApiDoc`, `cargo sqlx prepare -- --all-targets` → đủ kiểm tra backend PASS.
- [ ] **Step 5: Commit:** `feat(couples): let each partner give the other a private nickname`

---

## Task 11: Test quét quyền riêng tư, OpenAPI và Docker

**Files:**
- Modify: `tests/integration/{privacy_sweep.rs, openapi.rs}`, `tests/integration/main.rs`

**Interfaces:**
- Các task trước đã đưa mọi route mới vào test quét với mã mong đợi và body hợp lệ (Global Constraints). Task này chỉ thêm **dữ liệu dò** và các kiểm tra theo cấu trúc.
- Dữ liệu dựng thêm trong `privacy_sweep.rs`: An và Bình đã liên kết. An tạo buổi hẹn **bất ngờ** lúc `2027-02-14T12:34:00Z` (giờ "lạ" để dò), ngân sách đi chơi `3 333 333`, ngân sách quà `4 444 444`, quận người ấy `"Quận 12"`, chốt chỗ tự nhập `"CANARYSURPRISE"`. An tạo thêm một buổi hẹn **cùng chọn** vào một ngày khác (không phải 14/02), đặt ngân sách quà `5 555 555`, vị trí `10.91, 106.43` (sau làm tròn vẫn là số này; mọi địa điểm của dữ liệu test đặt xa tọa độ đó), biệt danh `"CANARYNICK"`.
- Với mọi `GET` trong `ApiDoc` (bỏ qua `/ws`, có test riêng), gọi bằng token của Bình rồi của Chi (admin, không trong cặp). `{id}` lần lượt thay bằng id buổi hẹn bất ngờ, buổi hẹn cùng chọn, ghi chú và mong muốn của An; `{pick_id}` bằng một id riêng. Mã mong đợi theo bảng trong `expected_get_status`, ví dụ: Bình với buổi hẹn cùng chọn → 200, với buổi hẹn bất ngờ → 404, `/suggestions` cùng chọn khi Bình chưa có vị trí → 409 `location_required`; Chi với mọi buổi hẹn → 404; Bình với route quản trị → 403.
- Mọi phản hồi không chứa (so không phân biệt hoa thường): `canarysurprise`, `canarynick`, `3333333`, `4444444`, `5555555`, `2027-02-14`, id buổi hẹn bất ngờ, `10.91`, `106.43`. **Không** dò chuỗi `quận 12`, vì `GET /areas` trả tên quận đó một cách hợp lệ; thay vào đó kiểm tra theo cấu trúc: không phản hồi nào của Bình hay Chi có khóa `partner_area` khác `null` ở bất kỳ độ sâu nào, và không có khóa `my_gift_budget_vnd` mang giá trị của An.
- Với mọi `POST`/`PUT`/`PATCH`/`DELETE` có `{id}`: thay bằng id buổi hẹn bất ngờ, dùng body hợp lệ của route đó (để lỗi 422 không che lỗi 404); mọi lệnh của Bình và Chi trả 404 (route quản trị: Bình 403, Chi 404) và dữ liệu của An không đổi.
- `openapi_lists_every_plan_3_path`.

- [ ] **Step 1: Viết test.**

```rust
async fn partner_cannot_see_private_data_through_any_get_endpoint(pool: PgPool)   // mở rộng
async fn admin_cannot_see_private_data_through_any_get_endpoint(pool: PgPool)     // mở rộng
async fn partner_and_admin_cannot_modify_surprise_plan_by_id(pool: PgPool)
async fn sweep_covers_at_least_the_known_get_paths(pool: PgPool)                   // thêm đường dẫn kế hoạch 3
async fn openapi_lists_every_plan_3_path(pool: PgPool)
```

- [ ] **Step 2:** Chạy `cargo test`. Kết quả mong đợi: PASS ngay. Nếu FAIL, đó là lỗ hổng thật: sửa ở use case, không sửa test.
- [ ] **Step 3:** `docker compose build backend && docker compose up -d`; gọi `GET /api/v1/health`, `GET /api/v1/date-plans` (401). Chạy `cargo sqlx prepare --check -- --all-targets`.
- [ ] **Step 4: Commit:** `test: extend the privacy sweep to date plans, budgets and locations`

---

## Task 12: Frontend: kiểu dữ liệu, API, điều hướng và proxy

**Files:**
- Modify: `shared/api/types.ts`, `app/router.tsx`, `features/home/HomePage.tsx`, `features/admin/AdminHomePage.tsx`, `vite.config.ts` (`'/media': 'http://localhost:8080'`)
- Create: `features/date-plans/{api.ts, messages.ts, quickReplies.ts, format.ts}`, `features/admin/placesApi.ts`
- Modify: `shared/api/client.ts` (tùy chọn `formData`), test cạnh file
- Test: `app/router.test.tsx` (thêm case), `features/date-plans/{format.test.ts, messages.test.ts}`

**Interfaces:**
- Khóa query: `['date-plans', scope, page]`, `['date-plan', id]`, `['date-plan-suggestions', id]`, `['places', q, page]`, `['areas']`, `['admin-places', …]`. Khóa gợi ý **không** nằm dưới `['date-plan', id]` (#46): buổi hẹn được tải lại sau mọi thao tác và mọi tin WebSocket, còn mỗi lần gọi gợi ý bị tính vào giới hạn 30 lần / 10 phút. `suggestionsQueryOptions(id)`: `retry: false`, `refetchOnWindowFocus: false`, `staleTime` 5 phút; chỉ làm mới gợi ý khi đổi vị trí của mình, giờ hẹn, ngân sách đi chơi hoặc `partner_area`.
- `apiFetch` thêm tùy chọn `formData?: FormData`: gửi làm body, **không** đặt `Content-Type` (trình duyệt tự thêm `boundary`), vẫn giữ cơ chế làm mới token khi gặp 401 và gửi lại một lần. Không gọi `fetch` trực tiếp ở nơi khác. Danh sách quận lấy từ `GET /areas` (query `['areas']`, `staleTime: Infinity`); frontend không giữ bản sao.
- `quickReplies.ts`: `QUICK_REPLIES: { code, text }[]` đúng thứ tự P35. Mã lạ → không hiện (phòng khi server thêm mã mới).
- `format.ts`: `planTitle(startsAt)` → "Buổi hẹn tối thứ 7" (sáng < 11h, trưa 11-14h, chiều 14-18h, tối ≥ 18h; theo giờ VN); `formatVnd(500000)` → "500k", `1500000` → "1,5tr"; `priceRange(min, max)` → "200k-300k/người".
- `messages.ts`: `not_linked`: "Chế độ cùng chọn cần liên kết với người ấy trước."; `plan_closed`: "Buổi hẹn này đã qua hoặc đã hủy."; `pick_pending`: "Người ấy vừa chọn một chỗ, bạn xem nhé."; `place_unavailable`: "Chỗ này tạm ngưng, bạn chọn chỗ khác nhé."; `location_required`: "Cho mèo biết bạn đang ở đâu trước nhé."; `limit_reached`: "Khung chat đã đầy."; `not_your_turn`: "Đợi người ấy trả lời nhé."; `wrong_mode`: "Buổi hẹn này không dùng được thao tác đó."; 429 dùng `errorMessage` của kế hoạch 1; trả lời một lựa chọn nhận 404 (người ấy đã rút lại, hoặc đã có người trả lời) → không báo lỗi, đóng hộp thoại và tải lại buổi hẹn; lỗi trường như kế hoạch 2.
- Router: `/date-plans`, `/date-plans/new`, `/date-plans/:id` trong `RequireAuth`; `/admin/places`, `/admin/places/new`, `/admin/places/:id` trong `RequireAdmin`. Trang chủ thêm link "Buổi hẹn"; trang quản trị thêm "Địa điểm".

- [ ] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('plan title names the part of day and weekday in Vietnam time')
test('formats money as k and tr')
test('maps every server error code to a message')
test('apiFetch sends FormData without a content type and retries once after 401')
test('date plan routes require sign-in and admin place routes require admin')
test('home links to date plans')
```

- [ ] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [ ] **Step 3: Commit:** `feat(frontend): add date plan and place api clients and routes`

---

## Task 13: Frontend: trang quản trị địa điểm

**Files:**
- Create: `features/admin/{PlacesPage.tsx, PlaceFormPage.tsx, OpeningHoursField.tsx, PlacePhotoField.tsx}`, test cạnh file

**Interfaces:**
- `PlacesPage` (`/admin/places`): ô tìm, lọc "Đang hiện / Đã ẩn / Tất cả", danh sách dạng thẻ chồng (#29): ảnh nhỏ, tên, quận, giá, điểm, nhãn "Đã ẩn"; nút "Sửa", "Ẩn"/"Hiện"; `Pagination` của kế hoạch 2; nút "Thêm địa điểm".
- `PlaceFormPage` (`/admin/places/new`, `/admin/places/:id`): các trường P39; "Quận" là ô chọn danh sách Phụ lục A kèm "Khác…" mở ô chữ; "Tọa độ" là một ô dán `10.7769, 106.7009` (dạng Google Maps "lat, lng") tách thành hai số, kèm link "Mở Google Maps" để admin kiểm tra; thẻ cách nhau bằng dấu phẩy; `OpeningHoursField`: mỗi thứ một dòng "Đóng cửa" hoặc 1-2 khoảng giờ (`<input type="time">`), nút "Áp dụng cho mọi ngày"; ghi chú "Giờ đóng nhỏ hơn giờ mở nghĩa là đóng sau nửa đêm."
- `PlacePhotoField` (chỉ khi sửa): xem trước ảnh, `<input type="file" accept="image/jpeg,image/png,image/webp">`, kiểm tra ≤ 2 MiB ở trình duyệt trước khi gửi ("Ảnh lớn hơn 2 MB."), "Xóa ảnh". Dòng nhắc O8: "Nên dùng ảnh đã xuất lại hoặc chụp màn hình; ảnh gốc từ điện thoại có thể chứa vị trí nơi chụp." `unsupported_type`: "Chỉ nhận ảnh JPG, PNG hoặc WebP." 413: "Ảnh lớn hơn 2 MB."

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('pasting "10.7769, 106.7009" fills latitude and longitude')
test('shows min_above_max and out_of_range field errors from the server')
test('opening hours apply-to-all copies the range to every day')
test('photo over 2 MB is rejected before upload')
test('hide asks for confirmation and updates the card')
test('create then redirects to the edit page with the photo field')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add admin place management pages`

---

## Task 14: Frontend: danh sách và tạo buổi hẹn

**Files:**
- Modify (đã có trang tạm từ Task 12): `features/date-plans/{DatePlansPage.tsx, NewDatePlanPage.tsx}`; Create: `features/date-plans/*.module.css`, test cạnh file
- Backend (#47): `date_plans` thêm `cancel_reason` vào `PlanSummaryResponse` (và nguồn dữ liệu của nó: `PlanSummary`, truy vấn danh sách, `backend/.sqlx/`), OpenAPI, test `date_plans.rs`; frontend thêm `cancel_reason` vào `DatePlanSummaryDto`. Chạy cả bộ kiểm tra backend (§15 và `cargo sqlx prepare --check -- --all-targets`).

**Interfaces:**
- `GET /date-plans` (#47): mỗi dòng có thêm `"cancel_reason": "by_user" | "unlinked" | null` (luôn có trường, `null` khi chưa hủy), cùng giá trị như `cancel_reason` của `PlanDetail`. Không thêm gì khác: buổi hẹn bất ngờ vẫn chỉ hiện trong danh sách của người tạo.
- `DatePlansPage` (`/date-plans`): hai tab "Sắp tới" / "Đã qua"; mỗi dòng: tiêu đề `planTitle`, ngày `dd/MM HH:mm`, nhãn "Cùng chọn" hoặc "Bất ngờ 🤫", ngân sách, tên chỗ đã chốt nếu có, nhãn "Đã hủy" (kèm "vì đã hủy liên kết" khi `cancel_reason = unlinked`). Trống: "Chưa có buổi hẹn nào. Tạo một buổi nhé!" Nút "Tạo buổi hẹn". Phân trang bằng `Pagination` của kế hoạch 2 (`per_page` 20).
- `NewDatePlanPage` (`/date-plans/new`): "Ngày giờ" (`<input type="datetime-local">`, `min` = bây giờ; giá trị luôn được hiểu là **giờ Việt Nam** và gửi lên kèm `+07:00`, bất kể múi giờ của máy), "Ngân sách đi chơi (cho cả hai)" với nút nhanh 300k/500k/1tr, "Ngân sách quà của bạn (không bắt buộc)" với dòng "Chỉ mình bạn thấy, người ấy không bao giờ thấy số này.", chế độ: "Cùng chọn" ("Hai bạn cùng chọn chỗ trong khung chat") và "Bất ngờ" ("Chỉ mình bạn thấy buổi hẹn này, kể cả ngày giờ"). Chưa liên kết: "Cùng chọn" có `aria-disabled` kèm dòng "Liên kết với người ấy để dùng chế độ này" và link `/couple`. Chọn "Bất ngờ": thêm ô "Người ấy ở khu nào? (không bắt buộc)" (chọn quận). Tạo xong chuyển tới `/date-plans/:id`.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```rust
// backend/tests/integration/date_plans.rs (#47)
list_rows_carry_cancel_reason // null khi chưa hủy, "by_user" sau DELETE, "unlinked" sau hủy liên kết (cho cả hai người)
```

```tsx
test('lists upcoming and past plans with surprise and cancelled labels')
test('cancelled by unlinking says so in the list')
test('together mode is unavailable with a link when not linked')
test('gift budget field says only you can see it')
test('surprise mode shows the partner area select')
test('creating a plan navigates to its page')
test('inputs are read-only while creating')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add date plan list and create pages`

---

## Task 15: Frontend: trang buổi hẹn cùng chọn

**Files:**
- Create: `features/date-plans/{DatePlanPage.tsx, TogetherPlan.tsx, ChatBar.tsx, PlaceCard.tsx, AddPlaceSheet.tsx, LocationPrompt.tsx, useGeolocation.ts, *.module.css}`, test cạnh file

**Interfaces:**
- `DatePlanPage` (`/date-plans/:id`): đọc `['date-plan', id]`; 404 → "Không tìm thấy buổi hẹn này." (cùng một câu cho mọi trường hợp); chọn `TogetherPlan` hay `SurprisePlan` theo `mode`. Buổi hẹn đã qua hoặc đã hủy: chỉ xem, ẩn mọi nút.
- `ChatBar`: "{partner_label ?? 'Người ấy'} · {planTitle} · ngân sách {formatVnd}"; nút "Sửa" mở form giờ/ngân sách; "Ngân sách quà của bạn: {x} (chỉ mình bạn thấy)" kèm "Sửa"; nút "Hủy buổi hẹn" với xác nhận "Hủy buổi hẹn này? Người ấy cũng sẽ thấy buổi hẹn bị hủy."
- Khung chat: các dòng theo `seq`. Dòng của mình bên phải, của người ấy bên trái, dòng hệ thống ở giữa chữ nhỏ ("Người ấy đã đổi giờ hẹn", "Người ấy muốn xem chỗ khác", "Chốt kèo! 🎉 {tên chỗ}"…). Thẻ địa điểm (`PlaceCard`): ảnh (hoặc khung màu kem có biểu tượng theo loại hình), tên, quận, `priceRange`, điểm ★; nút "Chọn chỗ này" (`aria-disabled` khi đang có lựa chọn chờ, kèm chữ "Đang chờ người ấy…"); thẻ đã chốt có viền và nhãn "Đã chốt". Thẻ `available: false`: mờ, "Chỗ này tạm ngưng". Thẻ tự nhập: tên, địa chỉ, nhãn "Tự nhập".
- Thanh dưới: hàng câu nhắn nhanh cuộn ngang (`QUICK_REPLIES`) và nút "+ Thêm chỗ".
- `AddPlaceSheet` (tấm trượt từ dưới lên, `role="dialog"`): ba tab "Gợi ý" (gọi suggestions, mỗi thẻ có "Thêm vào chat"), "Tìm trong kho" (ô tìm, gọi `/places?q=` sau 300 ms ngừng gõ), "Tự nhập" (tên, địa chỉ). Gợi ý cần vị trí: nếu `location_required` thì hiện `LocationPrompt` ngay trong tab.
- `LocationPrompt` (P33): hiện khi `my_location_set = false`: "Cho mèo biết bạn đang ở đâu để gợi ý chỗ gần cả hai." [Dùng vị trí hiện tại] [Chọn quận]. `useGeolocation`: `getCurrentPosition({ enableHighAccuracy: false, timeout: 10000, maximumAge: 300000 })`; bị từ chối, lỗi hoặc trình duyệt không hỗ trợ → "Không lấy được vị trí. Bạn chọn quận nhé." và mở ô chọn quận. Có vị trí rồi: dòng nhỏ "Đã có vị trí của bạn · Cập nhật". Nếu `partner_location_set = false`: "Người ấy chưa chia sẻ vị trí, mèo gợi ý quanh chỗ bạn trước." Không bao giờ hiện tọa độ.
- Thao tác thành công làm mới `['date-plan', id]` theo quy ước `cancelQueries → setQueryData → invalidateQueries`. Gợi ý dùng `suggestionsQueryOptions(id)` và chỉ được làm mới riêng sau khi đổi vị trí, giờ hẹn hoặc ngân sách đi chơi (#46).

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi** (giả `navigator.geolocation` và `features/date-plans/api`):

```tsx
test('chat bar shows nickname or Người ấy, title and budget')
test('renders my, partner and system items in order')
test('quick reply sends only its code')
test('pick button is locked with a waiting label while a pick is pending')
test('unavailable place card cannot be picked')
test('add sheet adds a suggestion, a search result and a custom place')
test('location prompt sends rounded coordinates only after the button is pressed')
test('denied geolocation falls back to the area select')
test('past plan is read-only')
test('not found shows the same message for any id')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add together date plan page with place-picking chat`

---

## Task 16: Frontend: màn hình chọn, "Chốt kèo!" và WebSocket

**Files:**
- Create: `features/date-plans/{PickOverlay.tsx, MatchCelebration.tsx, useDatePlanSocket.ts, PickOverlay.module.css}`, test cạnh file
- Modify: `TogetherPlan.tsx`

**Interfaces:**
- `PickOverlay`: hiện khi `pending_pick.proposed_by === 'partner'` (kể cả khi vừa mở trang: tình huống người kia mở app sau, spec §6.6). Lớp mờ toàn màn hình + thẻ nảy lên giữa màn hình có viền sáng, dòng "Người ấy muốn đi chỗ này 💕", nút **✕ Không** và **♥ Chọn** (P37). `role="alertdialog"`, `aria-labelledby` dòng chữ, `aria-describedby` tên chỗ, con trỏ đặt ở ✕, Tab bị giữ trong hộp thoại, Escape đóng hộp thoại nhưng **không** trả lời (dòng "Bạn chưa trả lời" kèm nút "Xem lại" trên thẻ đó). Người đề nghị thấy "Đang chờ người ấy…" kèm nút "Rút lại".
- `MatchCelebration`: khi `confirmed_item_id` đổi sang một giá trị mới mà trước đó có lựa chọn đang chờ (theo dõi bằng giá trị trước của query), hiện "Chốt kèo! 🎉" và 8 trái tim (P37) cho **cả hai** người; `prefers-reduced-motion` → chỉ mờ dần. Có vùng `aria-live="polite"` đọc "Đã chốt {tên chỗ}".
- `useDatePlanSocket(planId, enabled)`: mở `new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/v1/date-plans/${id}/ws`)`; `onopen` gửi `{"type":"auth","token": getAccessToken()}`; nếu chưa có access token thì gọi `refreshAccessToken()` trước. `ready` hoặc `changed` → `invalidateQueries(['date-plan', id])`. `cancelled` → làm mới và ngừng kết nối lại. Đóng `4401` → làm mới token một lần rồi kết nối lại; `4404` → ngừng. Đóng vì lỗi khác → kết nối lại sau 1, 2, 4, 8, 16, tối đa 30 giây (cộng ngẫu nhiên 0-500 ms), đặt lại khi `ready`. `visibilitychange` sang hiện → làm mới query và kết nối lại ngay nếu đang đóng. Ngừng khi rời trang hoặc buổi hẹn không còn sắp tới.

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi** (WebSocket giả viết tay trong `src/test/fakeWebSocket.ts`, timer giả của Vitest):

```tsx
test('partner pending pick shows the overlay on first load')
test('overlay focuses the safe button and Escape does not answer')
test('heart accepts and both sides see the celebration')
test('cross declines and the overlay closes')
test('proposer sees waiting text and can withdraw')
test('reduced motion shows only a fade')
test('socket authenticates with the in-memory token as the first message')
test('changed message refetches the plan')
test('reconnects with growing delays and refetches after ready')
test('stops reconnecting after 4404 and after cancelled')
test('refreshes the token once after 4401')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck.
- [x] **Step 3: Commit:** `feat(frontend): add pick overlay, match celebration and live updates`

---

## Task 17: Frontend: buổi hẹn bất ngờ và biệt danh người ấy

**Files:**
- Create: `features/date-plans/SurprisePlan.tsx`, test cạnh file
- Modify: `features/couple/{CouplePage.tsx, api.ts}` (ô biệt danh), test cạnh file

**Interfaces:**
- `SurprisePlan`: tiêu đề "Buổi hẹn bất ngờ 🤫 · {planTitle}", dòng "Chỉ mình bạn thấy buổi hẹn này. Muốn báo trước thì bạn tự nhắn người ấy nhé." Khu "Người ấy ở khu nào?" (sửa `partner_area`). `LocationPrompt` cho vị trí của mình. Danh sách gợi ý (thẻ như Task 15) với nút "Chốt chỗ này"; tab "Tìm trong kho" và "Tự nhập" như `AddPlaceSheet`. Đã chốt: thẻ chỗ đã chốt ở đầu trang, nút "Đổi chỗ". Không có khung chat, không có WebSocket.
- `CouplePage` (đã liên kết): ô "Bạn gọi người ấy là gì? (chỉ mình bạn thấy)", tối đa 30 ký tự, "Lưu" / "Xóa".

- [x] **Step 1: Viết test chạy trước, cho thấy lỗi:**

```tsx
test('surprise plan explains that only you can see it')
test('confirming a suggestion shows it as the chosen place')
test('surprise plan never opens a websocket')
test('couple page saves and clears a private nickname')
```

- [x] **Step 2:** `npm test`: FAIL → viết code → PASS. Lint, format:check, typecheck, build.
- [x] **Step 3: Commit:** `feat(frontend): add surprise date plan page and partner nickname`

---

## Task 18: Test end-to-end bằng Playwright

**Files:**
- Create: `frontend/playwright.config.ts`, `frontend/e2e/{global-setup.ts, helpers.ts, together.spec.ts, surprise.spec.ts, location.spec.ts}`
- Modify: `frontend/package.json` (`@playwright/test` `1.65.1` `--save-exact`, script `"e2e": "playwright test"`), `frontend/eslint.config.js` và một `tsconfig.e2e.json` được tham chiếu trong `tsconfig.json` (để `npm run lint` và `npm run typecheck` kiểm tra cả `e2e/` và `playwright.config.ts`), `.gitignore` (`frontend/test-results/`, `frontend/playwright-report/`), `frontend/vite.config.ts` (Vitest bỏ qua `e2e/**`)

**Interfaces:**
- `playwright.config.ts`: `projects: [{ name: 'mobile-chromium', use: { ...devices['Pixel 7'] } }]`; `baseURL: 'http://localhost:5173'`; `webServer: [{ command: 'npm run dev', url: 'http://localhost:5173', reuseExistingServer: true }]`; backend không do Playwright khởi động: `global-setup.ts` gọi `GET http://localhost:8080/api/v1/health` và dừng với hướng dẫn "Chạy `docker compose up -d` trước" nếu không có. `retries: 0`, `workers: 1` (dùng chung DB dev).
- `global-setup.ts`: dùng **tài khoản cố định** `e2e-admin@example.test`, `e2e-an@example.test`, `e2e-binh@example.test`, `e2e-chi@example.test` (mật khẩu trong `e2e/accounts.ts`, chỉ dùng cho DB dev): đăng nhập nếu đã có, đăng ký nếu chưa (một lần chạy đầu tạo 4 tài khoản, các lần sau không tạo thêm, nên không chạm giới hạn 10 lần đăng ký mỗi giờ). Cấp quyền admin bằng tệp đã build sẵn (`cargo build --bin make_admin` một lần, rồi chạy `backend/target/debug/make_admin <email>` với `DATABASE_URL` từ `backend/.env`). Hủy liên kết cũ của An/Bình/Chi nếu có. Tìm 3 địa điểm e2e theo tên (`E2E Cà phê`, `E2E Quán ăn`, `E2E Rooftop`) và chỉ tạo khi chưa có; ghi id vào `e2e/.state.json` (bị `.gitignore`).
- `helpers.ts`: `newPhone(browser, { geolocation? })` → context riêng có `permissions: ['geolocation']` và `geolocation` nếu có; `signIn(page, account)`, `linkCouple(pageA, pageB)` qua giao diện. Mỗi kịch bản tạo buổi hẹn mới nên không phụ thuộc dữ liệu của lần chạy trước.
- Kịch bản:
  - `together.spec.ts`: An và Bình (hai context) liên kết; An tạo buổi hẹn cùng chọn; cả hai mở buổi hẹn, bấm "Dùng vị trí hiện tại"; An thêm một gợi ý và bấm "Chọn chỗ này" → trang của Bình (đang mở) hiện hộp thoại "Người ấy muốn đi chỗ này 💕" → Bình bấm ♥ → cả hai thấy "Chốt kèo! 🎉" và thẻ "Đã chốt". Vòng hai: Bình đóng trang; An chọn chỗ khác; Bình mở lại buổi hẹn → hộp thoại hiện ngay (Review Focus 4); Bình bấm ✕ → An thấy "Người ấy muốn xem chỗ khác", chỗ đã chốt cũ vẫn giữ.
  - `surprise.spec.ts`: An tạo buổi hẹn bất ngờ; danh sách buổi hẹn của Bình không có nó; Bình mở thẳng `/date-plans/{id}` → "Không tìm thấy buổi hẹn này."
  - `location.spec.ts`: context **không** cấp quyền định vị → bấm "Dùng vị trí hiện tại" → hiện chọn quận → chọn "Quận 3" → có gợi ý.
- README (Task 19) ghi các bước: `docker compose up -d`, `npm ci`, `npx playwright install chromium`, `npm run e2e`.

- [ ] **Step 1:** Cài đặt (đã duyệt ở P45): `npm install -D --save-exact @playwright/test@1.65.1`, `npx playwright install chromium`. Ghi lại `npx playwright --version` và in thông số `devices['Pixel 7']`.
- [ ] **Step 2:** Viết các kịch bản. Chạy `npm run e2e` với backend đang chạy. Kết quả mong đợi: 3 file PASS. Lỗi thì chẩn đoán gốc rễ (không thêm `waitForTimeout` cố định; chờ theo phần tử hoặc theo phản hồi mạng).
- [ ] **Step 3:** Chạy lint, format:check, typecheck, `npm test` (Vitest không chạy nhầm `e2e/`).
- [ ] **Step 4: Commit:** `test(e2e): add playwright scenarios for together and surprise date plans`

---

## Task 19: Kiểm tra toàn bộ, tài liệu và review

**Files:**
- Create: `backend/seeds/dev_places.sql` (P47). Mọi dòng phải qua được luật domain (`PlaceFields::validate`: thẻ là `Phrase`, giờ không trùng, tối đa 2 khoảng mỗi ngày), vì DB không chặn hết các luật này và repository coi dòng sai là lỗi 500 (review Task 2, 2026-12-02). Thêm test tích hợp `dev_places_seed_is_valid` nạp tệp này vào DB test rồi gọi `GET /places` và `GET /admin/places` → 200 với đủ 12 chỗ.
- Modify: `README.md` (biến mới, volume `uploads`, nạp seed bằng tay, chạy e2e, lưu ý định vị và WebSocket khi thử trên điện thoại qua IP mạng LAN, reverse proxy thật phải chuyển cả `/api` (kèm WebSocket) và `/media` sang backend), `.claude/CLAUDE.md` (§0.2 trạng thái, §2.4 nếu có thay đổi), `docs/DECISIONS.md` (quyết định phát sinh), lộ trình (đánh dấu kế hoạch 3 đã viết chi tiết)

- [ ] **Step 1:** Chạy đủ kiểm tra backend (`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo check`, `cargo test`, `cargo build`, `cargo sqlx prepare --check -- --all-targets`) và frontend (`npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test`, `npm run build`, `npm run e2e`). `cargo tree -d`: không có crate trùng mới so với `main`. `npm ls`: chỉ thêm `@playwright/test` và hai gói đi kèm. Ghi output; lệnh nào lỗi thì báo nguyên văn.
- [ ] **Step 2: Kiểm tra tay** ở khung 375×812 với hai trình duyệt (An và Bình), sau khi nạp `dev_places.sql`:
  1. Admin thêm một chỗ, tải ảnh, đặt giờ 18:00-02:00, ẩn rồi hiện lại.
  2. An tạo buổi hẹn cùng chọn tối thứ Bảy, ngân sách 500k, ngân sách quà 300k. Bình mở: thấy buổi hẹn nhưng không thấy "300k" ở đâu.
  3. Hai người chia sẻ vị trí (hoặc chọn quận); gợi ý thay đổi khi An sửa ngân sách xuống 200k.
  4. Chọn, từ chối, chọn lại, chốt; câu nhắn nhanh; tự nhập một chỗ. Tắt Wi-Fi máy Bình 30 giây rồi bật lại: trang tự cập nhật.
  5. `docker compose restart backend` trong lúc hai trang đang mở: cả hai tự kết nối lại, không mất lựa chọn đang chờ.
  6. An tạo buổi hẹn bất ngờ: Bình không thấy ở đâu. An hủy liên kết: buổi hẹn sắp tới của cả hai thành "Đã hủy vì đã hủy liên kết"; trang buổi hẹn đang mở ở máy Bình tự chuyển sang trạng thái đã hủy.
  7. Bật "giảm chuyển động" của hệ điều hành: hộp thoại chỉ mờ dần.
- [ ] **Step 3:** Nhờ subagent `code-reviewer` review toàn bộ nhánh, chú trọng: buổi hẹn bất ngờ và ngân sách quà không lộ qua REST hay WebSocket, tọa độ không rời server và không vào log, thứ tự khóa và transaction của chọn/hủy liên kết, kiểm tra tệp ảnh và đường dẫn `/media`, xác thực WebSocket và kết nối lại. Sửa lỗi tìm được, kèm test.
- [ ] **Step 4: Commit** (khi được đồng ý): `docs: record plan 3 state and run instructions`
- [ ] **Step 5:** Báo cáo chủ dự án theo mẫu global CLAUDE.md §14. Hỏi có push hoặc mở PR không, và có bắt đầu viết kế hoạch 4 không.

---

## Phụ lục A: Danh sách quận và tâm gần đúng (P33, P39)

Dùng cho ô "Chọn quận" (vị trí dự phòng, quận của người ấy trong chế độ bất ngờ) và ô "Quận" của địa điểm. Từ ngày 2025-07-01, TP.HCM đã bỏ cấp quận về mặt hành chính, nhưng người dân vẫn quen gọi theo quận cũ, nên app dùng tên quận cũ như một cách chỉ khu vực. Tọa độ dưới đây là **tâm gần đúng** do Claude ước lượng; Task 4 kiểm tra từng điểm trên OpenStreetMap (sai lệch dưới khoảng 1 km là đủ, vì chỉ dùng để tính điểm giữa) và sửa trước khi đưa vào code.

| Khu vực | lat, lng (gần đúng) | Khu vực | lat, lng (gần đúng) |
|---|---|---|---|
| Quận 1 | 10.776, 106.700 | Quận 11 | 10.763, 106.650 |
| Quận 3 | 10.784, 106.684 | Quận 12 | 10.867, 106.654 |
| Quận 4 | 10.759, 106.704 | Bình Thạnh | 10.810, 106.709 |
| Quận 5 | 10.756, 106.667 | Phú Nhuận | 10.800, 106.680 |
| Quận 6 | 10.748, 106.635 | Gò Vấp | 10.839, 106.665 |
| Quận 7 | 10.734, 106.722 | Tân Bình | 10.802, 106.652 |
| Quận 8 | 10.721, 106.644 | Tân Phú | 10.791, 106.628 |
| Quận 10 | 10.773, 106.668 | Bình Tân | 10.770, 106.592 |
| Thủ Đức (Quận 2, 9 cũ) | 10.850, 106.770 | Nhà Bè | 10.695, 106.740 |

Thủ Đức và Nhà Bè dùng tâm khu đông dân, không dùng tâm khung bao (DECISIONS #42).

## Phụ lục B: Việc cố ý để lại cho kế hoạch sau

- Mèo trên trang buổi hẹn và gợi ý quà sau khi buổi hẹn có ngày (spec §6.7, §7.3): kế hoạch 4. Kế hoạch 4 đọc `date_plan_gift_budgets` của **chính người đang được gợi ý quà** (P32: mỗi người một ngân sách).
- Nút đổi địa chỉ thành tọa độ (Goong/Nominatim, spec §6.8 "không bắt buộc"): không làm ở bản đầu.
- Chuyển ảnh sang object storage khi triển khai thật (spec §8).
- Nhiều ảnh mỗi địa điểm, xóa hẳn địa điểm: không làm ở bản đầu.
- Chạy Playwright trong CI: khi repo có CI.
- Thông báo đẩy khi người ấy chọn chỗ: ngoài phạm vi bản đầu (spec §2).
