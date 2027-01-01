# Kế hoạch 6: Quyền riêng tư và xóa tài khoản — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Nếu plugin Superpowers không có, chạy cùng mô hình bằng tay như `docs/DECISIONS.md` #10 (addendum).

**Goal:** Ai cũng đọc được app giữ gì về mình, trước khi đăng ký. Không ai dùng được app khi chưa đồng ý rõ ràng, và app chứng minh được họ đã đồng ý bản nào, lúc nào. Người dùng tự xóa được tài khoản: dữ liệu của họ biến mất khỏi cơ sở dữ liệu ngay (ngoại lệ nêu rõ ở "Số phận dữ liệu"), người ấy chỉ thấy như một lần hủy liên kết bình thường. Người dùng tự tải được dữ liệu của mình và rút lại được đồng ý về vị trí.

**Architecture:**
- Module mới `privacy` đứng trên các module khác: thông tin chính sách, đồng ý, tải dữ liệu, xóa tài khoản. Không module nào khác phụ thuộc vào nó: hằng số phiên bản và hàm so phiên bản nằm ở `users::domain`, vì đăng ký, `UserResponse`, extractor và WebSocket đều cần.
- Xóa tài khoản là **một giao dịch PostgreSQL**. Nó dùng lại đúng bước hủy liên kết đang có, xóa phần riêng, rồi `DELETE FROM users`; khóa ngoại `ON DELETE CASCADE` dọn phần còn lại.
- Mỗi request đã đăng nhập đọc lại dòng `users`. Một lần đọc này trả lời hai câu: tài khoản còn không, và đã đồng ý bản chính sách hiện tại chưa.
- Lời chính sách nằm trong frontend (`/privacy`). Tên người vận hành, địa chỉ liên hệ và nơi đặt máy chủ đến từ biến môi trường, vì repo public.

**Tech Stack:** giữ nguyên `.claude/CLAUDE.md` §2. **Không thêm phụ thuộc** (P102).

**Spec:** `docs/superpowers/specs/2026-11-23-datenaow-design.md` §2, §6.1, §6.2, §6.5, §8. Bối cảnh: `docs/DECISIONS.md` #63, #66-#69, #71; kế hoạch 5, P80 và Phụ lục A.

**Review:** subagent `reviewer` đã review bản nháp ngày 2027-01-01, có đối chiếu code (2 lỗi chặn, 11 quan trọng, 12 nhỏ). Bản này đã sửa hết; bản đã sửa **chưa** được review lại. Chỉ đọc code: **chưa** chạy PostgreSQL hay biên dịch SQL mẫu, nên phần khóa là suy luận và phải được chứng minh bằng test ở Task 4.

**Trạng thái:** chủ dự án đã trả lời O22-O32 theo phương án Claude khuyên và duyệt cả bảng P85-P103 (2027-01-01, "Duyệt tất cả"). Đã ghi vào `docs/DECISIONS.md` #72-#83. Chưa có dòng code nào.

---

## Cách đọc kế hoạch này

- **Quyết định đã có**, không bàn lại: spec, `.claude/CLAUDE.md`, `docs/DECISIONS.md` #1-#71.
- **O22-O32:** câu hỏi chỉ chủ dự án trả lời được. Kế hoạch viết theo phương án Claude khuyên; chọn khác thì sửa ở task ghi trong câu hỏi.
- **P85-P103:** đề xuất kỹ thuật. Duyệt kế hoạch là duyệt các đề xuất này.
- **Phụ lục A** là nguyên văn trang chính sách. **Phụ lục B** là kết quả tra cứu pháp lý: **không phải tư vấn pháp lý**, chưa đọc được văn bản chính thức nào.
- Tên trong ví dụ: **An** xóa tài khoản, **Bình** là người ấy, **Chi** là admin.

## Việc cần biết ngay, không chờ kế hoạch 6

Theo bản sao không chính thức của luật (Phụ lục B), hai bộ hồ sơ phải nộp **trong 60 ngày**: đánh giá tác động xử lý dữ liệu (tính từ lúc bắt đầu xử lý) và đánh giá tác động chuyển dữ liệu ra nước ngoài (tính từ lần chuyển đầu tiên). Nếu đúng, đồng hồ chạy từ **người dùng thật đầu tiên của lần chạy thử** (kế hoạch 5, Task 9), không phải từ lúc mở rộng. Đặt máy chủ ở Việt Nam không bỏ được hồ sơ thứ hai, vì Resend và B2 vẫn ở nước ngoài. Xem O30.

## Câu hỏi cần chủ dự án trả lời

| Mã | Câu hỏi | Các lựa chọn | Claude khuyên |
|---|---|---|---|
| **O22** | **Ai đứng tên và liên hệ qua đâu?** Trang chính sách phải nói ai quyết định việc xử lý dữ liệu và nhận yêu cầu ở địa chỉ nào. | (a) Tên thật của bạn và một **địa chỉ email riêng cho việc này**, trên tên miền của app. (b) Tên thật và email cá nhân. (c) Chỉ tên app và một email. | **(a)**. Luật đòi cho biết bên kiểm soát dữ liệu là ai; (c) có thể không đủ. Địa chỉ riêng giữ email cá nhân khỏi Internet và chuyển giao được. Ba giá trị nằm trong `deploy/.env`, không vào repo (P86). Cần bạn cho biết trước Task 11, không cần để bắt đầu code. |
| **O23** | **Tuổi tối thiểu.** App hẹn hò, có địa điểm loại `bar`, và chưa hỏi tuổi. | (a) **18**, người dùng tự xác nhận bằng ô đánh dấu. (b) 16. (c) Không giới hạn. | **(a)**: tránh các quy định riêng về dữ liệu trẻ em và sự đồng ý của người đại diện. App chỉ lưu việc đã xác nhận (chung một dòng bằng chứng với đồng ý chính sách, P87), không hỏi ngày sinh. Hạn chế: người khai gian vẫn vào được. Chọn khác thì sửa một câu ở Task 7 và Phụ lục A. |
| **O24** | **Buổi hẹn cùng chọn trong quá khứ** sau khi An xóa tài khoản. Đó cũng là lịch sử của Bình (spec §6.2). Hiện khóa ngoại `date_plans.creator_id` là `CASCADE`: không sửa gì thì mọi buổi hẹn **do An tạo** biến mất khỏi lịch sử của Bình. | (a) **Giữ cho Bình**, gỡ An khỏi dữ liệu. Địa điểm An tự gõ vẫn còn trong khung chat. (b) Giữ buổi hẹn nhưng xóa mọi dòng chat của An, trừ chỗ đã chốt. (c) Xóa hẳn khỏi cả hai phía. | **(a)**: đó là thứ Bình đã thấy, và lịch sử không đổi nên Bình không biết An đã xóa tài khoản. Cái giá: nếu An từng gõ địa chỉ nhà làm địa điểm, dòng đó còn lại; hộp xác nhận nói rõ điều này. (b) sạch hơn nhưng Bình thấy chat hụt đi. (c) trái spec §6.2. Chọn khác thì sửa Task 4. |
| **O25** | **Xóa ngay hay cho thời gian chờ?** | (a) **Xóa ngay**, không khôi phục được, không gửi email. (b) Khóa tài khoản 7 ngày rồi mới xóa. | **(a)**: lời hứa đơn giản, không có trạng thái "đang chờ xóa" mà mọi truy vấn phải tính tới. Gõ lại mật khẩu đã chặn bấm nhầm. Không gửi email vì spec §2 chỉ cho email đặt lại mật khẩu. Hạn chế: kẻ biết mật khẩu xóa được tài khoản và chủ tài khoản không được báo. |
| **O26** | **Người đã có tài khoản, và khi chính sách đổi.** | (a) **Chặn bằng một màn hình** ở lần mở app kế tiếp: đồng ý thì dùng tiếp; không thì vẫn tải dữ liệu, xóa tài khoản và đăng xuất được. (b) Chỉ hiện thông báo. | **(a)**: im lặng không phải đồng ý, nên (b) không tạo ra sự đồng ý nào. Chỉ thay đổi **có ý nghĩa** mới tăng phiên bản; sửa lỗi chính tả thì không. |
| **O27** | **Bao nhiêu ô đồng ý?** Luật đòi đồng ý theo từng mục đích, không gộp, không đánh dấu sẵn. | (a) **Hai ô khi đăng ký** (tài khoản và các tính năng chính; đủ tuổi) và **vị trí hỏi riêng lúc dùng lần đầu**. (b) Một ô cho tất cả. (c) Mỗi kho dữ liệu một ô. | **(a)**: ghi chú, mong muốn và buổi hẹn cùng phục vụ một mục đích là gợi ý chỗ đi và quà; không có chúng thì app không làm được gì. Vị trí thì không bắt buộc và nhạy cảm, nên tách. **Cần luật sư xác nhận** cách gộp này. |
| **O28** | **Tự tải dữ liệu của mình: có làm không?** | (a) **Có**, một nút trong Cài đặt, ra một tệp JSON. (b) Không; ai cần thì gửi email và bạn lấy bằng SQL. | **(a)**: luật cho quyền yêu cầu cung cấp dữ liệu, hạn 10 ngày. Với (b), **bạn phải đọc ghi chú riêng của họ** để gửi, tệ hơn hẳn. Chi phí vừa phải: một endpoint, chủ yếu gọi lại use case có sẵn. Chọn (b) thì bỏ Task 6 và nút ở Task 8. |
| **O29** | **Rút lại đồng ý về vị trí: có làm không?** | (a) **Có**: công tắc trong Cài đặt; tắt là xóa ngay mọi vị trí đã lưu và server từ chối nhận vị trí mới. (b) Không; người dùng tắt ở trình duyệt. | **(a)**: vị trí có vẻ là dữ liệu nhạy cảm, và rút lại phải làm được. (b) không xóa vị trí đã lưu và không lưu lại việc rút. Chọn (b) thì bỏ phần rút ở Task 3 và công tắc ở Task 8. |
| **O30** | **Ai xác nhận phần pháp lý, và khi nào?** Ba câu cần người có chuyên môn: (1) hai bộ hồ sơ 60 ngày có áp dụng cho một cá nhân không, nộp thế nào; (2) **ghi chú về một người chưa dùng app**, người đó chưa đồng ý; (3) O27 và O32. | (a) **Hỏi luật sư trước Task 9 của kế hoạch 5** (người dùng thật đầu tiên). (b) Hỏi trước khi mở rộng. (c) Không hỏi. | **(a)**, vì đồng hồ 60 ngày có thể chạy từ lần chạy thử. Ít nhất phải xong trước khi mở rộng. Không khuyên (c): nguồn thứ cấp ghi mức phạt hàng chục triệu đồng. Câu (2) có thể làm thay đổi tính năng "Về người ấy". Chi phí luật sư cần bạn duyệt riêng. |
| **O31** | **Thời gian giữ bản sao lưu.** Kế hoạch 5 ghi dữ liệu đã xóa còn khoảng 38 ngày. Bản sao luật ghi hạn thực hiện yêu cầu xóa là 20 ngày, hoặc **30 ngày khi có bên xử lý tham gia**. Không tìm thấy quy định nào về bản sao lưu. Review còn thấy P80 **không bảo đảm** được con số 38: `restic prune` mặc định cho phép giữ tới 5% dữ liệu thừa, nên một phần dữ liệu đã xóa có thể nằm lại không thời hạn. | (a) **Tối đa 30 ngày**: `--keep-within 21d` và `--max-unused 0` (sửa P80). (b) Giữ `30d`, tối đa 39 ngày, và nói rõ trong chính sách. (c) Tối đa 20 ngày: `11d`. | **(a)**: khớp hạn 30 ngày vì Backblaze là bên xử lý. Cách tính: 21 ngày + 1 ngày chờ lượt sao lưu kế + 7 ngày ẩn + 1 ngày chờ lượt dọn của B2. Cái giá: lỗi dữ liệu phát hiện sau 21 ngày thì không còn bản để lấy lại. **`--max-unused 0` cần cho cả ba phương án.** Chọn (b) hoặc (c) thì sửa số ở Phụ lục A. |
| **O32** | **Bằng chứng đồng ý sau khi tài khoản bị xóa.** Bên kiểm soát phải chứng minh được sự đồng ý; không tìm thấy thời hạn giữ. | (a) **Xóa cùng tài khoản**. (b) Giữ một dòng tối thiểu (mã băm email, phiên bản, thời điểm) trong một thời hạn. | **(a)**: "xóa hết" là lời hứa thật, và mã băm email vẫn nhận ra được một người. Cái giá: sau khi xóa, bạn không chứng minh được người đó từng đồng ý. Hỏi luật sư cùng O30; chọn (b) thì thêm một bảng ở Task 4. |

## Đề xuất cần duyệt cùng kế hoạch

### Nhóm A: chính sách và đồng ý

| Mã | Đề xuất | Lý do |
|---|---|---|
| **P85** | **Module `privacy`** (sửa đổi spec §8 và `.claude/CLAUDE.md` §3.1). Nó gọi các hàm `*_in_tx` của `couples`, `date_plans`, `gifts`, `users`. | Xóa tài khoản chạm gần như mọi module. Đặt trong `users` hay `auth` thì hai module nền đó phải phụ thuộc ngược lên trên. |
| **P86** | **Trang `/privacy`** mở được khi chưa đăng nhập, có link ở trang đăng ký, đăng nhập, Cài đặt và màn hình đồng ý. Lời nằm trong frontend, kèm hằng số `POLICY_VERSION` dạng ngày. Backend có `CURRENT_POLICY_VERSION`. `GET /api/v1/privacy-policy` (công khai) trả `version`, `operator_name`, `contact_email`, `server_location`, đọc từ `PRIVACY_OPERATOR_NAME`, `PRIVACY_CONTACT_EMAIL`, `PRIVACY_SERVER_LOCATION`. Phát triển có giá trị mặc định; khi `COOKIE_SECURE=true` mà còn dùng mặc định thì server **không khởi động**. Tải thông tin này lỗi thì trang vẫn hiện toàn bộ lời, chỉ báo lỗi ở chỗ ba giá trị. | Không để tên, email hay tên miền trong repo public. Cùng cách chặn với secret mẫu. Hai hằng số lệch nhau thì không ai đăng ký được, và e2e bắt được ngay. |
| **P87** | **Lưu đồng ý ở hai chỗ, trong cùng giao dịch.** Trạng thái hiện tại: `users.policy_version` và `users.location_consent`. Một dòng `account` có nghĩa là **cả hai** ô đã được đánh dấu: chính sách và đủ tuổi. Bằng chứng: bảng `consent_events` chỉ thêm, không sửa: mục đích (`account`, `location`), `granted`, phiên bản, thời điểm. Không lưu IP hay thiết bị. | Mọi request cần trạng thái, nên nó nằm ngay trên dòng đã đọc. Lịch sử cần cho việc chứng minh. |
| **P88** | **Đăng ký** nhận thêm `policy_version` và `age_confirmed`. Thiếu: 422 `required`. Phiên bản khác bản hiện tại: 422 `outdated`. `age_confirmed` không phải `true`: 422 `required`. Tài khoản và dòng bằng chứng được tạo trong **một câu lệnh**. Hai ô không đánh dấu sẵn. | Người dùng đồng ý đúng bản họ đã đọc; tab cũ mở từ trước phải tải lại. |
| **P89** | **Cổng kiểm tra ở mỗi request.** `CurrentUser` đọc dòng `users` theo id. Không còn tài khoản: 401 `unauthorized`. Chưa đồng ý bản hiện tại: 403 `policy_not_accepted`. Extractor mới `SignedInUser` chỉ đòi tài khoản còn tồn tại, dùng cho đúng các đường cần khi chưa đồng ý: `GET /me`, `POST /me/policy-acceptance`, `PUT /me/location-consent` (**chỉ để tắt**; bật thì vẫn 403 `policy_not_accepted`), `POST /me/export`, `POST /me/deletion`. WebSocket kiểm tra y như vậy: mất tài khoản → `4401`, chưa đồng ý → `4404`. | Access token sống 15 phút và hiện không được đối chiếu với DB. Không có cổng này, sau khi xóa, tab khác vẫn đọc được (rỗng) và ghi thì lỗi 500 do khóa ngoại. Giá: một truy vấn theo khóa chính mỗi request. |
| **P90** | **Màn hình đồng ý** thay nội dung của mọi trang cần đăng nhập khi `policy_accepted` là `false`. Có hai ô như đăng ký, **Đồng ý và tiếp tục**, **Tải dữ liệu**, **Xóa tài khoản**, **Đăng xuất**. Mọi 403 `policy_not_accepted` cũng mở màn hình này. | O26. |
| **P91** | **Đồng ý về vị trí** hỏi ngay trong khung vị trí của buổi hẹn, trước lần đầu dùng GPS **hoặc** chọn quận. Server từ chối `PUT …/my-location` khi chưa đồng ý: 403 `location_consent_required`. Tăng phiên bản chính sách **không** tự tắt đồng ý này; nếu bản mới đổi cách dùng vị trí thì migration đi kèm đặt lại `false` cho mọi người. **Migration xóa mọi dòng `date_plan_locations` đang có**, vì chúng được thu trước khi có bước đồng ý. | Một luật cho cả hai cách nhập, dễ hiểu và dễ kiểm tra. Bảng này chỉ giữ vị trí của buổi hẹn sắp tới; người dùng nhập lại được trong vài giây. |

### Nhóm B: xóa tài khoản

| Mã | Đề xuất | Lý do |
|---|---|---|
| **P92** | **`POST /api/v1/me/deletion`** với `{"password"}`. Sai: **422** `password: incorrect`. Đúng: 204 và xóa cookie `dn_refresh`. Giới hạn `password_check`: 5 lần mỗi 15 phút mỗi tài khoản, dùng chung với tải dữ liệu; đúng mật khẩu thì xóa bộ đếm. Admin xóa được như mọi người. | Không dùng 401: `apiFetch` coi 401 là hết phiên, sẽ làm mới token rồi gửi lại. Không chặn admin: `make_admin` cấp lại được quyền cho tài khoản khác. |
| **P93** | **Số phận từng bảng** như mục "Số phận dữ liệu". Sáu khóa ngoại đang chặn việc xóa chuyển sang `ON DELETE CASCADE`; `date_plan_picks.proposer_id` chuyển sang `SET NULL`. Một test đọc `pg_constraint` bắt buộc mọi khóa ngoại tới `users` có hành vi khi xóa. | Bảng mới trong tương lai không thể âm thầm làm hỏng việc xóa. `CASCADE` còn dọn cả dòng được ghi ngay trước lúc xóa. |
| **P94** | **Thứ tự khóa và chạy đua** như mục cùng tên. Giao dịch bị PostgreSQL hủy vì deadlock (`40P01`) được thử lại, tối đa 3 lần. | Giữ luật khóa của #27, P41, P62. |
| **P95** | **Phiên và kết nối.** Refresh token mất theo `CASCADE`. Access token hết tác dụng ngay nhờ P89. Sau khi commit, báo `cancelled` cho WebSocket của mọi buổi hẹn bị hủy và buổi hẹn bất ngờ bị xóa. | Một tiến trình, hub nằm trong bộ nhớ (spec §8). |
| **P96** | **Với Bình, xóa tài khoản trông y như hủy liên kết**: buổi hẹn sắp tới "Đã hủy" với lý do `unlinked`, mèo hỏi làm mới ghi chú, lịch sử giữ nguyên. Dòng chat mất tác giả và lượt chọn mất người đề nghị (NULL) được trả về là `partner`. Cờ "đã chia sẻ vị trí" chỉ tính cho buổi hẹn sắp tới. | Hiện frontend đổi "Người ấy đã đổi giờ hẹn" thành "Giờ hẹn đã được đổi" khi tác giả mất, nên Bình nhận ra. Người đang xem chắc chắn còn tài khoản, nên tác giả đã mất luôn là người kia. Lượt chọn còn chờ vẫn hiện trên buổi hẹn **đã qua**, nên xóa nó đi cũng làm lộ. |
| **P97** | **Không đụng tới từ chưa nhận ra.** `unrecognized_keyword_users` giữ mã băm có khóa bí mật của (cụm từ, người dùng), không giữ id. | Xóa đi thì số người của một cụm giảm, có thể tụt khỏi ngưỡng 3: admin so danh sách trước và sau sẽ **đoán được An đã viết cụm nào**. Giữ lại thì không nối được về An sau khi id của An biến khỏi log và bản sao lưu (cần cả id lẫn `KEYWORD_USER_SECRET` để tính lại). Chính sách nói rõ. |
| **P98** | **Lệnh `delete_account`** cho người vận hành, nằm cạnh `make_admin` trong image: `delete_account <email>` hoặc `delete_account --id <uuid>`. In những gì sẽ xóa dưới dạng số đếm, đòi gõ lại email hoặc id, rồi gọi đúng repository của P94. | Cho người mất mật khẩu lẫn email, và để chạy lại việc xóa sau khi khôi phục (P99). Tiến trình riêng nên WebSocket không được báo; lần tải lại kế tiếp vẫn đúng. |
| **P99** | **Khôi phục bản sao lưu không được làm sống lại tài khoản đã xóa.** Quy trình: lấy danh sách id từ dữ liệu **mới nhất** còn đọc được (DB hiện tại hoặc bản sao lưu mới nhất), khôi phục bản cũ hơn, rồi chạy `delete_account --id` cho id có trong bản cũ mà không có trong danh sách. Khôi phục bản **không phải mới nhất** thì thêm: đặt `location_consent = false` và xóa `date_plan_locations` cho mọi người, rồi báo người dùng rằng ghi chú và mong muốn xóa sau ngày đó đã hiện lại. Làm trước khi mở lại `web`. | Không cần bảng "đã xóa" lưu dấu người dùng. Giới hạn: mất máy chủ thì các lần xóa sau bản sao lưu cuối (tối đa 24 giờ) không biết được; chính sách nói rõ. |

### Nhóm C: tải dữ liệu, vận hành

| Mã | Đề xuất | Lý do |
|---|---|---|
| **P100** | **`POST /api/v1/me/export`** với `{"password"}` trả JSON, `no-store`. Chỉ có dữ liệu **của chính người hỏi**: email, giới tính, ngày tạo, lịch sử đồng ý, ghi chú, ngày sinh người ấy, mong muốn, biệt danh mình đặt, ngày liên kết, ngày kỷ niệm, buổi hẹn mình thấy (giờ, ngân sách đi chơi, trạng thái, chỗ đã chốt, dòng chat **của mình**, ngân sách quà **của mình**, vị trí **của mình** nếu còn), ngân sách quà mình nhập cho từng dịp. Không có email của người ấy, dòng chat hay cờ vị trí của người ấy. Địa điểm đã chốt được kèm dù người ấy là người gõ, vì nó là kết quả chung. **Không kèm lịch sử gợi ý quà và trạng thái nhắc dịp**; tệp ghi rõ điều đó. | Hỏi mật khẩu vì một máy để quên sẽ lộ toàn bộ ghi chú trong một lần bấm. Lịch sử quà là nội bộ theo `.claude/CLAUDE.md` §0.3. |
| **P101** | **`docs/privacy-operations.md`**: nhận yêu cầu qua email (trả lời trong 2 ngày làm việc), yêu cầu của người không dùng app, sự cố lộ dữ liệu (72 giờ), đổi chính sách, danh sách kiểm tra trước khi mở rộng. | Các hạn này có người phải làm, không phải code. |
| **P102** | **Không thêm phụ thuộc** backend hay frontend. | |
| **P103** | **Bắt đầu sau khi Task 3-8 của kế hoạch 5 đã vào `main`**, nhánh `feat/plan-6-privacy`. Cả hai cùng sửa `config/mod.rs`, `.env.example`, `state.rs` hoặc `main.rs`, `backend/Dockerfile`, `deploy/docker-compose.yml`, `smoke.sh` và `docs/deployment.md`. | Tránh xung đột. Không phụ thuộc máy chủ thật (Task 9 kế hoạch 5). |

## Số phận dữ liệu khi An xóa tài khoản

Đối chiếu với mọi migration trong `backend/migrations/` ngày 2027-01-01. "Chặn" nghĩa là khóa ngoại hiện không có `ON DELETE`, nên `DELETE FROM users` đang báo lỗi.

| Bảng | Khóa tới `users` hiện tại | Số phận |
|---|---|---|
| `users` | | Xóa: email, mã băm mật khẩu, vai trò, giới tính. Email dùng đăng ký lại được ngay, thành tài khoản mới trống. |
| `refresh_tokens`, `password_reset_tokens` | `CASCADE` | Xóa. |
| `consent_events` (mới) | `CASCADE` | Xóa (O32). |
| `auth_attempts` | không có | Để nguyên: chỉ có mã băm của nhãn chứa email, IP hoặc id. Dòng quá 60 phút bị xóa ở lần thử kế tiếp của bất kỳ ai. |
| `partner_notes`, `partner_birthdays` | **Chặn** → `CASCADE` | Xóa của An. Ghi chú Bình viết **về An** là của Bình và ở lại; An không được cho biết chúng có tồn tại hay không. |
| `wishes` | **Chặn** → `CASCADE` | Xóa. |
| `couple_invites`, `note_prompts` | **Chặn** → `CASCADE` | Xóa của An. |
| `couple_members` | **Chặn** → `CASCADE` | Xóa dòng của An, kèm biệt danh An đặt. Dòng của Bình ở lại (nó cho Bình thấy lịch sử); biệt danh Bình đặt cho An đã bị xóa ở bước hủy liên kết. |
| `couples` | không có | Kết thúc (`unlinked_at`), xóa ngày kỷ niệm. Xóa cả dòng khi không còn thành viên nào. |
| `date_plans`, bất ngờ | `CASCADE` | Xóa mọi buổi do An tạo, kể cả đã qua và đã hủy. Buổi bất ngờ của Bình là của Bình: buổi sắp tới tạo lúc đang liên kết bị hủy như P41, còn lại giữ. |
| `date_plans`, cùng chọn | `CASCADE` → gỡ trước | Sắp tới: hủy, lý do `unlinked`. Mọi buổi: `creator_id` của An thành NULL và ở lại cho Bình (O24). Xóa khi Bình cũng đã xóa tài khoản. |
| `date_plan_items` | `SET NULL` | Xóa theo buổi bất ngờ. Ở buổi cùng chọn: dòng ở lại, mất tác giả. |
| `date_plan_picks` | `CASCADE` → `SET NULL` | Xóa theo buổi bất ngờ. Ở buổi cùng chọn: lượt ở lại, mất người đề nghị. Nếu xóa, dòng "Người ấy muốn đi chỗ này" trên một buổi đã qua sẽ biến mất trước mắt Bình. |
| `date_plan_gift_budgets`, `date_plan_locations` | `CASCADE` | Xóa của An. Của Bình: ngân sách ở lại; vị trí ở các buổi bị hủy bị xóa như khi hủy liên kết. |
| `gift_occasions` | `CASCADE` | Xóa của An. Của Bình cũng bị xóa nếu đang liên kết, như P62. |
| `gift_history` | `CASCADE` | Xóa của An, **và của Bình trong các cặp từng có An**: tên món ở đó có thể lấy từ mong muốn của An. Chúng chỉ được đọc cho cùng một cặp, nên Bình không mất gì. Cùng phạm vi với "làm mới ghi chú". |
| `unrecognized_keywords`, `unrecognized_keyword_users` | không có | Để nguyên (P97). |
| `keywords`, `places`, `place_opening_hours`, `gift_ideas`, tệp ảnh | không có | Không có dữ liệu người dùng, không ghi ai tạo. |
| Log của container | | Có id người dùng và id buổi hẹn trong đường dẫn, không có email, IP hay nội dung. Mất khi log xoay vòng (P76 kế hoạch 5: 10 MB × 5), **không có hạn theo ngày**. |
| Bản sao lưu | | Mất sau tối đa 30 ngày (O31), **nếu** sao lưu vẫn chạy hằng ngày: restic tính hạn từ bản mới nhất, nên sao lưu ngừng thì bản cũ không hết hạn. |
| Resend | | Giữ địa chỉ và nội dung thư 30 ngày, bản sao lưu của họ thêm 7 ngày. |

## Thứ tự khóa và chạy đua

Luật chung giữ nguyên: `users` → `couples`/`couple_members` → `note_prompts` → `date_plans` → `date_plan_*` → `gift_*`. Xóa tài khoản chạy đúng thứ tự này:

1. `users` của An, **`FOR NO KEY UPDATE`**, và so mã băm mật khẩu với mã vừa kiểm tra.
2. Mọi `couples` An từng thuộc về, theo id, `FOR UPDATE`.
3. Xóa `note_prompts` của An.
4. Bước hủy liên kết có sẵn (nó có thể thêm lại một dòng `note_prompts` cho An; `CASCADE` dọn).
5. Xóa buổi bất ngờ của An; gỡ An khỏi buổi cùng chọn.
6. `gift_history` của các cặp đó.
7. `DELETE FROM users`.
8. Dọn cặp và buổi hẹn không còn ai.

**Vì sao không khóa `FOR UPDATE` ngay ở bước 1:** một request khác của An có thể đang giữ `couples` và `date_plans`, sắp thêm dòng chat. Thêm dòng chat cần `FOR KEY SHARE` trên `users` (khóa ngoại `author_id`). `FOR UPDATE` chặn nó, trong khi bước 2 chờ nó: deadlock. `FOR NO KEY UPDATE` không chặn `FOR KEY SHARE`.

**Vì sao xóa buổi bất ngờ trước bước 7:** cùng lý do. Bước 7 giữ khóa mạnh nhất trên `users`; nếu lúc đó mới chờ `date_plans`, một request đang ghi buổi bất ngờ sẽ chờ ngược lại.

**Vì sao `note_prompts` đứng giữa bước 2 và 4:** "làm mới ghi chú" bắt đầu bằng dòng này rồi mới xóa ghi chú và `gift_occasions`. Nếu để sau bước hủy liên kết, việc xóa đã giữ `gift_occasions` và chờ `note_prompts`, trong khi request kia chờ ngược lại. Nếu để trước bước 2, nó deadlock với lúc Bình hủy liên kết (Bình giữ `couples` và đang thêm câu hỏi cho An).

**Vì sao khóa mọi cặp ở bước 2:** nếu An và Bình cùng xóa tài khoản sau khi đã hủy liên kết, mỗi giao dịch đều thấy thành viên kia còn và không ai dọn cặp. Khóa chung bắt họ chạy lần lượt.

| Chạy cùng lúc với | Kết quả |
|---|---|
| Bình hủy liên kết | Bên nào giữ `couples` trước thì hủy; bên kia thấy cặp đã kết thúc. |
| Bình xóa tài khoản | Chạy lần lượt ở `couples`. Bên sau dọn cặp và các buổi hẹn. |
| Ai đó nhập mã mời của An, hoặc An nhập mã | `redeem` khóa `users` của cả hai trước. Nó xong trước: việc xóa hủy liên kết luôn cặp mới. Nó chờ: mã của An không còn → `invalid_or_expired`. An là người nhập: dòng `users` mất nên khóa ngoại chặn, 500. |
| An đăng nhập hoặc làm mới token | `INSERT … SELECT FROM users FOR SHARE` chờ rồi không thấy dòng → `invalid_credentials`. `rotate` không thấy token → 409; lần thử lại nhận 401. |
| An đặt lại mật khẩu | Đặt lại xong trước: mã băm khác → 422 `incorrect`, không xóa gì. |
| An viết ghi chú, mong muốn, tạo buổi bất ngờ | Commit trước bước 7: `CASCADE` dọn. Sau: khóa ngoại chặn, không để lại gì. |
| An "làm mới ghi chú" | Cả hai lấy `note_prompts` trước `gift_*`, nên chạy lần lượt. |
| Bình "làm mới ghi chú" của cặp cũ | Cả hai xóa nhiều dòng `gift_history`; có thể deadlock. Việc xóa tài khoản thử lại (P94). Nếu PostgreSQL chọn hủy request của Bình, Bình nhận 500 và bấm lại được; rủi ro này đã có sẵn giữa hai người cũ. |
| Gợi ý quà của An hoặc Bình | Ghi quà khóa `users` rồi `couples` `FOR SHARE`, nên xong trước hoặc thấy cặp đã đổi. |
| Hai vòng dọn mỗi giờ | Chúng dùng `SKIP LOCKED`, không bao giờ chờ. |

Request đã qua cổng P89 ngay trước khi việc xóa commit mà còn ghi thì nhận 500 (khóa ngoại, hoặc dòng `couples` không còn) và không để lại dữ liệu. Hai bảng không có khóa ngoại (`auth_attempts`, từ chưa nhận ra) có thể nhận thêm một dòng băm. Chấp nhận cả hai.

## Bình có suy ra được gì không?

| Bình có thể thử | Kết quả |
|---|---|
| So mọi trang trước và sau, khi đã hủy liên kết từ trước | Giống từng chữ. Test ở Task 5. |
| So với một lần hủy liên kết thường | Không khác (P96). |
| Tìm dấu vết buổi hẹn bất ngờ, mong muốn, ngân sách của An | Không có: không route nào đổi, sự kiện WebSocket chỉ tới người đang mở đúng buổi hẹn mình thấy được. |
| **Đăng ký bằng email của An** | **Biết được tài khoản còn hay không**: trước khi xóa nhận `email_taken`, sau thì đăng ký được. Việc dò này đã có từ kế hoạch 1, giới hạn 10 lần mỗi giờ mỗi IP. Nó chỉ cho biết tài khoản tồn tại. Kế hoạch này **không** sửa; muốn kín phải xác minh email khi đăng ký (Phụ lục C). |

## Global Constraints

Các ràng buộc của kế hoạch 1-5 vẫn giữ nguyên.

- Repo public: không ghi tên thật, email, tên miền, IP hay secret vào code, test, tài liệu hay commit. Ví dụ dùng `example.test`.
- **Lời chính sách phải đúng với code.** Task nào đổi dữ liệu được giữ, người thấy được hoặc thời hạn thì sửa Phụ lục A và trang `/privacy` trong cùng task.
- Không phản hồi, log hay tệp tải về nào để lộ dữ liệu của người kia (`.claude/CLAUDE.md` §0.3).
- Không log email, mật khẩu, nội dung, hay **id của tài khoản vừa xóa**. Chỉ log "account deleted".
- Xóa tài khoản không có chế độ "xóa một phần": hoặc cả giao dịch commit, hoặc không gì đổi.
- Ô đồng ý không bao giờ đánh dấu sẵn, và nút gửi không tự đánh dấu hộ.
- Quyền kiểm tra ở tầng Application, có test cho chủ dữ liệu, người ấy, người lạ và admin.
- Truy vấn dùng `query!`/`query_as!`; task thêm truy vấn commit luôn `backend/.sqlx/`. Endpoint mới vào `shared::openapi::ApiDoc`. Tệp test tích hợp mới thêm vào `tests/integration/main.rs`.
- Sau task chạm backend: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo build`, `cargo sqlx prepare --check -- --all-targets`. Sau task chạm frontend: `npm run lint`, `format:check`, `typecheck`, `npm test`, `npm run build`.
- Mỗi bước "Commit" chỉ chạy khi chủ dự án đã đồng ý. **Push và PR luôn cần duyệt riêng.**

## Review Focus

1. **Còn sót dữ liệu của An.** Test quét **mọi bảng** tìm id, email và các chuỗi dò. Task 4.
2. **Bình suy ra điều riêng tư**, hoặc mất lịch sử của mình. Task 5.
3. **Xóa nhầm**: thiếu mật khẩu, xóa tài khoản khác, hoặc xóa dở dang. Task 4, 5.
4. **Deadlock hoặc dòng mồ côi** khi chạy cùng hủy liên kết, redeem, hoặc hai người cùng xóa. Task 4.
5. **Vượt cổng đồng ý**: một route quên đổi extractor, hoặc route mở cho người chưa đồng ý nhiều hơn năm đường của P89. Task 3.
6. **Chính sách nói sai** so với code. Task 7 và review cuối.
7. **Tệp tải về chứa dữ liệu của người ấy.** Task 6.
8. **Khôi phục làm sống lại tài khoản đã xóa.** Task 10.

---

## Phiên bản và phụ thuộc

Không có phụ thuộc mới (P102). **Biến môi trường backend mới:** `PRIVACY_OPERATOR_NAME`, `PRIVACY_CONTACT_EMAIL`, `PRIVACY_SERVER_LOCATION`. Không biến nào bắt buộc khi phát triển; cả ba bắt buộc khi `COOKIE_SECURE=true`.

**Migration mới: hai.** Lần triển khai này cần `deploy.sh --with-migrations` và **không quay lui được** về bản trước (P79).

## Bản đồ file

```text
backend/
├── Dockerfile                                   # thêm delete_account (P98)
├── .env.example
├── migrations/
│   ├── <ngày>000001_add_consents.sql            # P87, P91
│   └── <ngày>000002_account_deletion.sql        # P93, O24
├── src/
│   ├── bin/delete_account.rs                    # P98
│   ├── config/mod.rs, state.rs, routes.rs, shared/openapi.rs
│   └── modules/
│       ├── privacy/
│       │   ├── domain/{mod.rs, repositories/account_repository.rs}
│       │   ├── application/{mod.rs, error.rs, test_support.rs, services/password_check.rs,
│       │   │                accept_policy/, set_location_consent/, export_my_data/, delete_account/}
│       │   ├── infrastructure/repositories/pg_account_repository.rs
│       │   └── presentation/{routes.rs, handlers.rs, dto.rs}
│       ├── auth/{presentation/extractors.rs, presentation/dto.rs, application/register/,
│       │         application/services/attempt_limiter.rs}
│       ├── users/{domain/{policy.rs, consent.rs, entities/user.rs, repositories/}, infrastructure/, presentation/dto.rs}
│       ├── admin/presentation/extractors.rs
│       ├── couples/infrastructure/…/pg_couple_repository.rs      # unlink_in_tx
│       ├── date_plans/{domain/entities/, application/plan_detail.rs, application/error.rs,
│       │               infrastructure/…, presentation/ws.rs}
│       └── gifts/infrastructure/cleanup.rs
└── tests/
    ├── common/mod.rs
    └── integration/{consents.rs, account_deletion.rs, account_deletion_races.rs, data_export.rs,
                     main.rs, privacy_sweep.rs, openapi.rs, …}
frontend/
├── e2e/{privacy.spec.ts, global-setup.ts, helpers.ts}
└── src/
    ├── app/{router.tsx, guards/RequireAuth.tsx}
    ├── shared/api/{types.ts, client.ts}
    └── features/
        ├── privacy/{PrivacyPolicyPage.tsx, policyVersion.ts, PolicyGate.tsx, ConsentFields.tsx,
        │            DeleteAccountForm.tsx, ExportDataForm.tsx, api.ts, messages.ts}
        ├── auth/{AuthProvider.tsx, useAuth.ts, api.ts, pages/SignUpPage.tsx, pages/SignInPage.tsx,
        │         pages/CredentialsForm.tsx}
        ├── settings/SettingsPage.tsx
        └── date-plans/LocationPrompt.tsx
deploy/{docker-compose.yml, .env.example, smoke.sh, backup.sh}      # env và smoke sửa ngay ở Task 1, 2
docs/{privacy-operations.md, deployment.md}
```

---

## Task 0: Chuẩn bị (không viết code)

- [x] **Step 1:** Ghi câu trả lời O22-O32 và việc duyệt P85-P103 vào `docs/DECISIONS.md`. Thêm dòng "*Sửa đổi …*" vào spec §2 (trang chính sách, đồng ý, xóa tài khoản vào phạm vi), §6.1, §6.2 (lịch sử khi một người xóa tài khoản) và §8 (module `privacy`). Sửa P80 trong kế hoạch 5 theo O31.
- [ ] **Step 2:** Khi Task 3-8 của kế hoạch 5 đã vào `main`: tách `feat/plan-6-privacy` từ `main` mới nhất trong một worktree riêng (P103).
- [ ] **Step 3:** Đối chiếu lại kế hoạch này với `main` lúc đó: `config/mod.rs`, `state.rs`, `backend/Dockerfile`, `deploy/`. So danh sách migration với bảng "Số phận dữ liệu"; có bảng hay cột mới thì bổ sung trước khi làm.
- [ ] **Step 4:** Chạy toàn bộ kiểm tra `.claude/CLAUDE.md` §15, ghi số test làm mốc.
- [ ] **Step 5: Commit** `docs: record plan 6 approval and baseline`

## Task 1: Thông tin chính sách và cấu hình

**Files:** tạo `users/domain/policy.rs`, `privacy/presentation/`; sửa `config/mod.rs`, `.env.example`, `state.rs`, `routes.rs`, `openapi.rs`, `tests/common/mod.rs`, `deploy/{docker-compose.yml, .env.example, smoke.sh}`.

- [ ] **Step 1: Viết test trước** (`config`, unit): thiếu ba biến thì dùng mặc định; `COOKIE_SECURE=true` với mặc định hoặc chuỗi rỗng → lỗi nêu đúng tên biến; `PRIVACY_CONTACT_EMAIL` không phải email → lỗi; khoảng trắng hai đầu bị cắt. Test config cũ dùng `COOKIE_SECURE=true` phải có thêm ba biến.
- [ ] **Step 2: Test tích hợp** (`consents.rs`): `GET /api/v1/privacy-policy` không cần token → 200 với đủ bốn trường, `no-store`.
- [ ] **Step 3:** Viết code. `policy.rs`:

```rust
/// Version of the privacy policy shown at `/privacy`: the day its text was
/// approved. Raise it only for a change of meaning (O26): every user is then
/// asked again. Must equal `POLICY_VERSION` in
/// `frontend/src/features/privacy/policyVersion.ts`.
pub const CURRENT_POLICY_VERSION: &str = "2027-01-01";

pub fn is_current(version: Option<&str>) -> bool {
    version == Some(CURRENT_POLICY_VERSION)
}
```

- [ ] **Step 4: Giữ CI xanh.** Ngay trong task này, thêm ba biến vào `deploy/docker-compose.yml` dạng `${…:?}`, `deploy/.env.example` (để trống) và tệp env tạm của `smoke.sh` (giá trị giả). Nếu không, job `smoke` đỏ vì backend không khởi động.
- [ ] **Step 5:** Chạy kiểm tra backend và `smoke.sh`. **Commit** `feat(privacy): serve the policy version and contact details`

## Task 2: Lưu đồng ý, đăng ký

**Files:** migration `add_consents`; sửa `users`, `auth/application/register`, `auth/presentation/dto.rs`, `tests/common/mod.rs`, `frontend/e2e/global-setup.ts`.

- [ ] **Step 1: Migration:**

```sql
-- Consent of each user (plan 6, P87). `users` holds the current state, read
-- on every request; `consent_events` is the append-only evidence. NULL
-- policy_version: the account predates the policy and was never asked.
ALTER TABLE users
  ADD COLUMN policy_version TEXT NULL CHECK (char_length(policy_version) BETWEEN 1 AND 20),
  ADD COLUMN location_consent BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE consent_events (
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  purpose TEXT NOT NULL CHECK (purpose IN ('account', 'location')),
  granted BOOLEAN NOT NULL,
  policy_version TEXT NOT NULL CHECK (char_length(policy_version) BETWEEN 1 AND 20),
  created_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_consent_events_user_id ON consent_events (user_id, id);

-- Collected before anyone was asked for location consent (P91). Holds only
-- locations of upcoming plans; users can enter them again.
DELETE FROM date_plan_locations;
```

- [ ] **Step 2: Viết test trước:**
  - đăng ký đúng → `users.policy_version` là bản hiện tại, `location_consent` là `false`, **đúng một** dòng `consent_events` (`account`, `true`);
  - thiếu `policy_version` hoặc `age_confirmed`, `age_confirmed: false` → 422 `required`, không có tài khoản, không tính vào giới hạn đăng ký;
  - phiên bản cũ → 422 `policy_version: outdated`;
  - lỗi email, mật khẩu và đồng ý được báo **cùng lúc**;
  - email trùng → 409, không thêm dòng bằng chứng nào.
- [ ] **Step 3:** `NewUser` thêm `policy_version`; `UserRepository::create` nhận `now` và ghi cả hai trong một câu lệnh:

```sql
WITH created AS (
    INSERT INTO users (email, password_hash, policy_version)
    VALUES ($1, $2, $3)
    RETURNING id, email, role, gender, created_at, policy_version, location_consent
), evidence AS (
    INSERT INTO consent_events (user_id, purpose, granted, policy_version, created_at)
    SELECT id, 'account', true, $3, $4 FROM created
)
SELECT id AS "id!", email AS "email!", role AS "role!", gender, created_at AS "created_at!",
       policy_version, location_consent AS "location_consent!" FROM created
```

  Các dấu `!` là dự phòng vì SQLx có thể coi cột đọc từ CTE là NULL được; chưa biên dịch thử.

- [ ] **Step 4:** `User` thêm `policy_version: Option<String>`, `location_consent: bool`. `UserResponse` thêm `policy_accepted` và `location_consent` (không trả phiên bản). Sửa mọi câu `SELECT`/`RETURNING` tạo ra `User`.
- [ ] **Step 5:** `RegisterRequest` nhận hai trường dạng `Option` để thiếu thì ra 422, không phải 400. Sửa `TestApp::register`, hai tệp test gọi thẳng `/auth/register` (`auth_register_login.rs`, `openapi.rs`) và `ensureAccount` trong `global-setup.ts` (đọc phiên bản từ `GET /privacy-policy`). Sửa luôn bước đăng ký trong `deploy/smoke.sh`, và thêm: đăng ký không kèm đồng ý → 422.
- [ ] **Step 6:** Kiểm tra backend. **Commit** `feat(privacy): record consent at sign-up`

## Task 3: Cổng kiểm tra, đồng ý lại, vị trí

**Files:** `auth/presentation/extractors.rs`, `admin/presentation/extractors.rs`, `date_plans/presentation/ws.rs`, `date_plans` (repository, lỗi), `privacy/application/{accept_policy, set_location_consent}`.

- [ ] **Step 1: Viết test trước** (`consents.rs`):
  - **Quét mọi route:** đọc `openapi.json` như `privacy_sweep`. Với tài khoản có `policy_version` NULL, mọi route cần token trả 403 `policy_not_accepted`, **trừ đúng năm đường** của P89. Route WebSocket bị loại khỏi phép quét như `is_websocket` (nó trả 403 vì thiếu `Origin`) và có test riêng. Route mới dùng nhầm extractor sẽ làm test đỏ;
  - cùng phép quét với token của tài khoản không còn: mọi route cần token, kể cả năm đường đó, trả 401;
  - admin chưa đồng ý → 403 `policy_not_accepted` ở route admin;
  - `POST /me/policy-acceptance` với bản hiện tại → 200, thêm một dòng bằng chứng, route khác mở lại; gọi lần hai → 200, **không** thêm dòng; bản cũ → 422 `outdated`; thiếu tuổi → 422;
  - WebSocket: tài khoản không còn → `4401`; chưa đồng ý → `4404`.
- [ ] **Step 2: Test vị trí.** `PUT /me/location-consent` nhận `{"granted": bool, "policy_version"}` và trả `UserResponse`; `policy_version` bắt buộc khi bật (thiếu → 422 `required`, cũ → `outdated`), bỏ qua khi tắt. Chưa đồng ý chính sách: bật → 403 `policy_not_accepted`, tắt → 200. Chưa đồng ý vị trí → `PUT …/my-location` (cả `lat`/`lng` lẫn `area`) trả 403 `location_consent_required`, không lưu gì. Bật → lưu được. Tắt → mọi dòng vị trí **của mình** mất, của người ấy còn; có dòng `granted = false`. Bật hoặc tắt hai lần liên tiếp chỉ ghi một dòng. Chạy tắt và `PUT my-location` cùng lúc bằng `tokio::join!` 20 lần: không lần nào còn vị trí sau khi đã tắt.
- [ ] **Step 3: Extractor:**

```rust
/// A signed-in user whose account still exists, whether or not they accepted
/// the current policy. Only for the five routes someone must reach without
/// accepting: read the account, accept, withdraw location (turning it on
/// still needs the policy), export, delete (P89).
pub struct SignedInUser(pub User);

/// A signed-in user who accepted the current policy. Every other route.
pub struct CurrentUser(pub Actor);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let SignedInUser(user) = SignedInUser::from_request_parts(parts, state).await?;
        if !policy::is_current(user.policy_version.as_deref()) {
            return Err(ApiError::ForbiddenCode("policy_not_accepted"));
        }
        Ok(Self(Actor { user_id: user.id, role: user.role }))
    }
}
```

  `SignedInUser` kiểm tra chữ ký token, rồi `users_repo.find_by_id`; không thấy → 401. Vai trò giờ đến từ DB, nên `AdminActor` chỉ còn gọi `require_admin()`, không đọc lần hai. `GET /me` dùng `SignedInUser`, `PATCH /me` dùng `CurrentUser`.

  Vài test cũ phát token cho id không có thật (`me_and_admin.rs`) hoặc tạo `users` bằng SQL. Sửa **dữ liệu chuẩn bị** của chúng, không nới điều kiện kiểm tra.

- [ ] **Step 4: Đồng ý vị trí.** `users::infrastructure::set_location_consent_in_tx` cập nhật `users` **trước** (khóa dòng), ghi bằng chứng khi giá trị thật sự đổi. Khi tắt, cùng giao dịch: khóa cặp hiện tại `FOR SHARE`, rồi `date_plans::infrastructure::delete_locations_of_user_in_tx`. `upsert_location` bắt đầu bằng:

```rust
// Lock order: users → couples → date_plans. `FOR SHARE` waits for a
// withdrawal in progress and keeps one from starting, so no location can be
// stored after consent was withdrawn (P91).
let consent = sqlx::query_scalar!(
    "SELECT location_consent FROM users WHERE id = $1 FOR SHARE",
    user_id,
)
```

  Câu SQL này nằm trong một hàm của `users::infrastructure`, vì bảng `users` thuộc module đó. Khóa cặp `FOR SHARE` khiến việc tắt không deadlock với hủy liên kết (hai bên cùng xóa nhiều dòng vị trí). Rút đồng ý **không** phát sự kiện WebSocket.

  Rủi ro còn lại, chấp nhận: ở buổi hẹn sắp tới, Bình có thể thấy dòng "Người ấy chưa chia sẻ vị trí" xuất hiện lại và đoán An đã rút.

- [ ] **Step 5:** Cập nhật `privacy_sweep.rs`, `openapi.rs`. Kiểm tra backend. **Commit** `feat(privacy): require the current policy and location consent`

## Task 4: Xóa tài khoản, tầng dữ liệu

**Files:** migration `account_deletion`; `privacy/{domain, infrastructure}`; `couples`, `date_plans`, `gifts` infrastructure; `date_plans/domain/entities`; tạo `account_deletion.rs`, `account_deletion_races.rs`.

- [ ] **Step 1: Migration:**

```sql
-- Deleting an account deletes the rows that belong to it (plan 6, P93).
ALTER TABLE partner_notes DROP CONSTRAINT partner_notes_author_id_fkey,
  ADD CONSTRAINT partner_notes_author_id_fkey
    FOREIGN KEY (author_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE partner_birthdays DROP CONSTRAINT partner_birthdays_author_id_fkey,
  ADD CONSTRAINT partner_birthdays_author_id_fkey
    FOREIGN KEY (author_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE wishes DROP CONSTRAINT wishes_owner_id_fkey,
  ADD CONSTRAINT wishes_owner_id_fkey
    FOREIGN KEY (owner_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE couple_members DROP CONSTRAINT couple_members_user_id_fkey,
  ADD CONSTRAINT couple_members_user_id_fkey
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE couple_invites DROP CONSTRAINT couple_invites_inviter_id_fkey,
  ADD CONSTRAINT couple_invites_inviter_id_fkey
    FOREIGN KEY (inviter_id) REFERENCES users (id) ON DELETE CASCADE;
ALTER TABLE note_prompts DROP CONSTRAINT note_prompts_user_id_fkey,
  ADD CONSTRAINT note_prompts_user_id_fkey
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;

-- A pick left pending on a past plan still shows in the partner's history, so
-- it stays without its proposer, like a chat line (P96).
ALTER TABLE date_plan_picks ALTER COLUMN proposer_id DROP NOT NULL,
  DROP CONSTRAINT date_plan_picks_proposer_id_fkey,
  ADD CONSTRAINT date_plan_picks_proposer_id_fkey
    FOREIGN KEY (proposer_id) REFERENCES users (id) ON DELETE SET NULL;

-- A together plan outlives its creator's account as the partner's history
-- (O24). The key stays ON DELETE CASCADE: the deletion first sets creator_id
-- to NULL on together plans, so the cascade only reaches surprise plans.
ALTER TABLE date_plans ALTER COLUMN creator_id DROP NOT NULL;
ALTER TABLE date_plans ADD CONSTRAINT ck_date_plans_surprise_creator
  CHECK (mode = 'together' OR creator_id IS NOT NULL);
```

  Tên khóa ngoại trên là tên PostgreSQL tự đặt. Kiểm tra bằng `\d` trước khi viết migration.

- [ ] **Step 2: Viết test trước** (`account_deletion.rs`, gọi thẳng repository):
  - **Không còn dấu vết.** Dựng An với dữ liệu ở **mọi** bảng có liên kết tới `users`, gồm hai cặp (một đã hủy, một đang liên kết), buổi bất ngờ đã qua, sắp tới và đã hủy, và các chuỗi dò kiểu `CANARY…`. Trước khi xóa, khẳng định từng chuỗi dò có thật trong DB. Sau khi xóa, với mỗi bảng trong `information_schema.tables` (schema `public`), đếm dòng có `t::text` chứa id, email hay chuỗi dò của An: **0**. Ngoại lệ duy nhất, liệt kê từng cái: địa điểm An tự gõ trong buổi cùng chọn (O24). Tên bảng ghép vào SQL qua `sqlx::AssertSqlSafe`, vì nó đến từ catalog, không từ người dùng;
  - **Mọi khóa ngoại tới `users`** trong `pg_constraint` có `confdeltype` khác `a` và `r`;
  - dữ liệu của Bình và của một cặp thứ ba không đổi, trừ những gì bảng "Số phận dữ liệu" nói;
  - buổi cùng chọn đã qua: còn, `creator_id` NULL, chỗ đã chốt còn; sắp tới: hủy, `unlinked`; của cặp cũ: còn;
  - buổi bất ngờ của Bình: sắp tới tạo lúc liên kết bị hủy, đã qua còn;
  - mã băm truyền vào khác mã trong DB → `CredentialsChanged`, không gì đổi;
  - tài khoản không có → `NotFound`;
  - cả hai lần lượt xóa → không còn dòng `couples`, `date_plans`, `couple_members` nào của họ;
  - lỗi ở bước cuối (ép bằng một trigger tạo trong test) → rollback, mọi thứ còn nguyên.
- [ ] **Step 3: Test chạy đua** (`account_deletion_races.rs`), mỗi ca lặp 20 lần với `tokio::join!`, theo bảng ở "Thứ tự khóa": Bình hủy liên kết; Bình xóa tài khoản (cả khi đang liên kết lẫn đã hủy); Bình nhập mã của An; An nhập mã của người khác; An thêm dòng chat; An ghi buổi bất ngờ; An viết mong muốn; An làm mới ghi chú (phải dựng đủ: An **đang liên kết**, còn câu hỏi `refresh` cũ, và có trạng thái `birthday-…`, nếu không test xanh giả); gợi ý quà của Bình; hai lần xóa cùng lúc. Sau mỗi lần: việc xóa thành công (hoặc `NotFound` ở lần thứ hai), không request nào treo quá 5 giây, không dòng mồ côi, và phép quét "không còn dấu vết" vẫn đạt.
- [ ] **Step 4: Tách hàm.** Trong `couples`: thân của `unlink` thành `pub async fn unlink_in_tx(conn, user_id, now) -> Result<Option<Vec<Uuid>>, CoupleRepoError>`; `unlink` chỉ mở và commit giao dịch. Mọi test hủy liên kết cũ phải xanh mà **không sửa**. Các hàm mới, mỗi hàm ở module sở hữu bảng:

| Module | Hàm | SQL chính |
|---|---|---|
| `couples` | `lock_all_couples_in_tx(conn, user_id) -> Vec<Uuid>` | `SELECT id … ORDER BY id FOR UPDATE` |
| `couples` | `delete_prompts_in_tx(conn, user_id)` | `DELETE FROM note_prompts …` |
| `couples` | `close_couples_in_tx(conn, couple_ids)` | xóa `anniversary_on`; xóa cặp không còn thành viên |
| `date_plans` | `forget_creator_in_tx(conn, user_id) -> Vec<Uuid>` | xóa buổi bất ngờ, trả id; đặt `creator_id` NULL ở buổi cùng chọn |
| `date_plans` | `delete_plans_without_members_in_tx(conn, couple_ids)` | `… NOT EXISTS (SELECT 1 FROM couple_members …)` |
| `gifts` | `delete_history_of_couples_in_tx(conn, couple_ids)` | `DELETE FROM gift_history WHERE couple_id = ANY($1)` |
| `users` | `lock_credentials_in_tx`, `delete_user_in_tx` | xem dưới |

- [ ] **Step 5: Giao dịch** (`pg_account_repository.rs`):

```rust
/// Deletes `user_id` and everything that is theirs in one transaction (P93,
/// P94). `verified_hash` is the password hash the caller just checked; `None`
/// only for the operator's command (P98). Returns the plans whose open
/// sockets must be told.
async fn delete_once(
    &self,
    user_id: Uuid,
    verified_hash: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Vec<Uuid>, AccountRepoError> {
    let mut tx = self.pool.begin().await.map_err(database)?;

    // 1. NO KEY UPDATE, never UPDATE: a chat line of this user being written
    //    holds the couple and needs FOR KEY SHARE on this row.
    let stored = users::infrastructure::lock_credentials_in_tx(&mut tx, user_id)
        .await?
        .ok_or(AccountRepoError::NotFound)?;
    if verified_hash.is_some_and(|hash| hash != stored) {
        return Err(AccountRepoError::CredentialsChanged);
    }

    // 2. Every couple they were ever in, so two former partners who delete
    //    at the same time run one after the other.
    let couple_ids = couples::infrastructure::lock_all_couples_in_tx(&mut tx, user_id).await?;

    // 3. "Refresh notes" locks this row, then the gift rows: take it before
    //    the unlink deletes those, and after the couples, like an unlink.
    couples::infrastructure::delete_prompts_in_tx(&mut tx, user_id).await?;

    // 4. For the partner this is an ordinary unlink (P96).
    let mut closed = couples::infrastructure::unlink_in_tx(&mut tx, user_id, now)
        .await?
        .unwrap_or_default();

    // 5. Before the user row: a write on a surprise plan needs that row.
    closed.extend(date_plans::infrastructure::forget_creator_in_tx(&mut tx, user_id).await?);

    // 6. Gifts chosen for this user may be named after their wishes.
    gifts::infrastructure::delete_history_of_couples_in_tx(&mut tx, &couple_ids).await?;

    // 7. Cascades to every other table that refers to the user.
    users::infrastructure::delete_user_in_tx(&mut tx, user_id).await?;

    // 8. What nobody can see any more.
    date_plans::infrastructure::delete_plans_without_members_in_tx(&mut tx, &couple_ids).await?;
    couples::infrastructure::close_couples_in_tx(&mut tx, &couple_ids).await?;

    tx.commit().await.map_err(database)?;
    Ok(closed)
}
```

  `delete` gọi `delete_once` tối đa 3 lần khi lỗi có SQLSTATE `40P01`. Lỗi của module khác được bọc như `CoupleRepoError::Database`, nên phải dò qua chuỗi `source()` để tìm mã này; viết test unit cho việc dò.

- [ ] **Step 6: Domain.** `DatePlan.creator_id`, `GiftPlanRow.creator_id`, tham số của `viewer_of` và `Pick.proposer_id` thành `Option<Uuid>`. Một lượt chọn không có người đề nghị chỉ có trên buổi đã đóng, nên `respond_pick` và `withdraw_pick` không bao giờ gặp nó; coi nó là của người kia. `None` không bao giờ là `Creator`; buổi bất ngờ không có người tạo thì không ai thấy (test unit cho cả hai). Sửa chú thích "Membership rows are never deleted" trong `lock_visible`: dòng thành viên giờ chỉ mất khi xóa tài khoản, sau đó khóa `couples` thấy cặp đã kết thúc và khóa ngoại chặn dòng chat.
- [ ] **Step 7:** Kiểm tra backend. **Commit** `feat(privacy): delete an account in one transaction`

## Task 5: Xóa tài khoản, API và góc nhìn của người ấy

**Files:** `privacy/application/{delete_account, services/password_check}`, `privacy/presentation`, `attempt_limiter.rs`, `date_plans/application/plan_detail.rs`, `bin/delete_account.rs`, `backend/Dockerfile`.

- [ ] **Step 1: Viết test trước, API:**
  - đúng mật khẩu → 204, cookie `dn_refresh` bị xóa (đúng `Path=/api/v1/auth`), access token cũ nhận 401 ở mọi route, refresh token cũ nhận 401, đăng nhập lại nhận 401, đăng ký lại cùng email được và tài khoản mới trống;
  - sai mật khẩu, mật khẩu rỗng hoặc quá dài → 422 `password: incorrect`, không gì đổi; lần sai thứ 6 → 429 kèm `Retry-After`; giới hạn tính theo tài khoản, người khác không bị ảnh hưởng;
  - không có token → 401; body chứa `user_id` → 400 (`deny_unknown_fields`);
  - chưa đồng ý chính sách vẫn xóa được; admin xóa được.
- [ ] **Step 2: Test WebSocket:** Bình đang mở buổi cùng chọn sắp tới nhận `cancelled` rồi `4410`; socket của An cũng vậy; Bình đang mở một buổi khác, không liên quan, không nhận gì.
- [ ] **Step 3: Test góc nhìn của Bình** (dùng `all_answers` của `privacy_sweep.rs`):
  - An và Bình đã hủy liên kết, có một buổi cùng chọn **đã qua** do An tạo, với dòng chat và một lượt chọn **còn chờ** do An đề nghị, và một buổi vừa qua chưa tới một giờ có vị trí của An. Ghi mọi câu trả lời `GET` của Bình và Chi, **kể cả `/date-plans?scope=past`** và chi tiết từng buổi (`all_answers` hiện chỉ gọi danh sách sắp tới, phải mở rộng). An xóa tài khoản. Ghi lại. **Giống từng chữ**;
  - xóa khi đang liên kết: Bình thấy không còn cặp, buổi sắp tới `cancelled` với `unlinked`, có câu hỏi `refresh`; không phản hồi nào chứa `null` ở `author` hay chuỗi dò của An;
  - số từ chưa nhận ra mà Chi thấy không đổi (P97).
- [ ] **Step 4:** Viết code. `PasswordCheck::verify(user_id, password)` dùng chung với Task 6: ghi lần thử trước, đếm sau (#17); mật khẩu sai định dạng cũng tính; đúng thì xóa bộ đếm và trả mã băm đã kiểm tra. Repository `users` thêm `find_credentials_by_id`. Sau commit, gọi `DatePlanEvents::plans_cancelled` **ngay**, không có `.await` nào ở giữa. `item_view` và `PendingPickView::of` trả `Author::Partner` khi id là NULL; `partner_location_set` là `false` khi buổi hẹn không còn sắp tới; giữ trường `author` nhận `null` trong API để không phá client cũ.
- [ ] **Step 5: `delete_account`** (P98), cùng khuôn `make_admin`. Test: email và `--id` cùng xóa đúng một tài khoản; xác nhận sai thì không xóa; không tìm thấy thì mã thoát 1. Phần đọc tham số và xác nhận tách thành hàm thuần để test. Thêm binary vào `backend/Dockerfile`.
- [ ] **Step 6:** Cập nhật `openapi.rs`, `privacy_sweep.rs`. Kiểm tra backend. **Commit** `feat(privacy): let users delete their account`

## Task 6: Tải dữ liệu của mình

**Files:** `privacy/application/export_my_data`, `privacy/presentation`, `data_export.rs`.

- [ ] **Step 1: Viết test trước:**
  - An có đủ mọi loại dữ liệu của P100 → tệp có từng mục, đúng giá trị;
  - **không có** email, mong muốn, ghi chú, dòng chat (trừ tên chỗ đã chốt), ngân sách, vị trí hay buổi bất ngờ của Bình (chuỗi dò), không có id người dùng nào, không có tên khóa `gift_history`, `shown_keys`, `password`;
  - Bình tải dữ liệu sau khi An chốt một món lấy từ mong muốn của Bình: tệp của Bình giống từng chữ với trước đó, trừ `exported_at`;
  - sai mật khẩu → 422; dùng chung giới hạn với xóa; chưa đồng ý chính sách vẫn tải được;
  - buổi hẹn nhiều hơn một trang vẫn đủ.
- [ ] **Step 2:** Viết code. Dùng lại use case liệt kê ghi chú, mong muốn, cặp và buổi hẹn. Buổi hẹn: lặp qua mọi trang. Giới tính, vai trò và ngày ở dạng mã của API. Cấu trúc:

```json
{
  "format": 1,
  "exported_at": "2027-02-01T03:00:00Z",
  "not_included": ["gift_suggestion_history", "reminder_state"],
  "account": {"email": "an@example.test", "gender": "female", "created_at": "…"},
  "consents": [{"purpose": "account", "granted": true, "policy_version": "2027-01-01", "at": "…"}],
  "partner_notes": [{"body": "…", "created_at": "…", "updated_at": "…"}],
  "partner_birthday": {"day": 3, "month": 5, "year": null},
  "wishes": [{"body": "…", "created_at": "…", "updated_at": "…"}],
  "couple": {"linked_at": "…", "anniversary_on": "2026-06-01", "my_nickname_for_partner": "…"},
  "occasion_gift_budgets": [{"occasion": "valentine-2027-02-14", "budget_vnd": 500000}],
  "date_plans": [{"mode": "together", "starts_at": "…", "outing_budget_vnd": 500000, "status": "active",
    "confirmed_place": "…", "partner_area": null, "my_gift_budget_vnd": 300000,
    "my_location": {"lat": 10.78, "lng": 106.7, "source": "gps"},
    "my_chat_lines": [{"kind": "quick_reply", "text": "…", "at": "…"}]}]
}
```

- [ ] **Step 3:** Kiểm tra backend. **Commit** `feat(privacy): let users download their data`

## Task 7: Trang chính sách và đăng ký (frontend)

**Files:** `features/privacy/{PrivacyPolicyPage.tsx, policyVersion.ts, ConsentFields.tsx, api.ts}`, `router.tsx`, `features/auth`.

- [ ] **Step 1: Viết test trước:**
  - `/privacy` hiện khi chưa đăng nhập và khi đã đăng nhập, có đủ tám đề mục của Phụ lục A, phiên bản, tên, email (link `mailto:`) và nơi đặt máy chủ;
  - API lỗi → lời vẫn hiện, chỗ ba giá trị báo "Chưa tải được thông tin liên hệ" kèm **Thử lại**;
  - phiên bản server khác `POLICY_VERSION` → dòng "Chính sách vừa được cập nhật. Bạn tải lại trang để đọc bản mới nhé.";
  - đăng ký: hai ô không đánh dấu sẵn; thiếu ô nào thì lỗi hiện ở ô đó và **không gửi**; đủ thì gửi đúng `policy_version`, `age_confirmed: true`; 422 `outdated` → dòng cập nhật ở trên;
  - link chính sách ở đăng ký mở tab mới, nên email đã gõ không mất;
  - trang đăng nhập không có ô nào, có link chính sách.
- [ ] **Step 2:** Viết code. Route `privacy` nằm ngoài cả hai guard, như `forgot-password`. Chữ của hai ô:
  - "Tôi đã đọc **Chính sách quyền riêng tư** và đồng ý để dateNaow lưu và dùng dữ liệu của tôi, kể cả dữ liệu nhạy cảm được nêu trong đó, để gợi ý chỗ đi và quà."
  - "Tôi đủ 18 tuổi trở lên."
- [ ] **Step 3:** Đối chiếu từng câu của Phụ lục A với code ở commit hiện tại, ghi tệp và dòng làm bằng chứng vào mô tả commit. Câu nào sai thì sửa lời, không sửa code.
- [ ] **Step 4:** Kiểm tra frontend, xem tay ở 375×812. **Commit** `feat(privacy): add the policy page and sign-up consent`

## Task 8: Màn hình đồng ý, Cài đặt, vị trí (frontend)

**Files:** `features/privacy/{PolicyGate.tsx, DeleteAccountForm.tsx, ExportDataForm.tsx, messages.ts}`, `RequireAuth.tsx`, `AuthProvider.tsx`, `useAuth.ts`, `client.ts`, `SettingsPage.tsx`, `LocationPrompt.tsx`.

- [ ] **Step 1: Viết test trước, màn hình đồng ý:** `policy_accepted: false` → mọi trang cần đăng nhập, kể cả `/admin`, hiện màn hình này và **không gọi API nào khác**; đồng ý xong thì hiện đúng trang đang định vào (gồm `/link?code=…`); 403 `policy_not_accepted` giữa chừng cũng mở nó; 422 `outdated` (bản app cũ gặp server mới) → dòng "tải lại trang" của Task 7; tải, xóa và đăng xuất dùng được ngay tại đó.
- [ ] **Step 2: Test xóa tài khoản:** nút **Xóa tài khoản** mở hộp nội tuyến, không xóa ngay; hộp có lời dưới đây, ô mật khẩu, **Xóa vĩnh viễn**, **Thôi**; 422 → "Mật khẩu chưa đúng."; 429 → số phút; thành công → token và bộ nhớ đệm bị xóa, sang trang đăng nhập với dòng "Đã xóa tài khoản của bạn."; lỗi mạng → "Chưa biết tài khoản đã được xóa chưa. Bạn tải lại trang để kiểm tra nhé." và không tự gửi lại; bấm hai lần chỉ gửi một.

  > **Xóa tài khoản vĩnh viễn?** Ghi chú, mong muốn, buổi hẹn bất ngờ và mọi thông tin của bạn sẽ bị xóa ngay và không lấy lại được. Nếu đang liên kết, hai bạn sẽ bị hủy liên kết và các buổi hẹn sắp tới bị hủy. Các buổi hẹn hai bạn cùng chọn, kể cả địa điểm bạn tự nhập, vẫn còn trong lịch sử của người ấy. Bạn nên tải dữ liệu của mình trước nếu cần.

- [ ] **Step 3: Test tải dữ liệu:** hỏi mật khẩu; tải tệp `datenaow-data-YYYY-MM-DD.json` qua `Blob` và `<a download>`; URL tạm được thu hồi; nội dung không nằm trong bộ nhớ đệm của TanStack Query.
- [ ] **Step 4: Test vị trí:** chưa đồng ý → bấm "Dùng vị trí hiện tại" hoặc "Chọn quận" thì hiện lời dưới đây **trước khi** trình duyệt hỏi quyền; **Đồng ý** → lưu đồng ý rồi làm tiếp việc đang làm; **Thôi** → không gọi gì; 403 `location_consent_required` (rút ở tab khác) → hiện lại lời này. Cài đặt có công tắc "Cho phép dùng vị trí"; tắt → "Đã xóa vị trí của bạn."

  > Mèo dùng vị trí của bạn **chỉ để gợi ý chỗ gần cả hai**. Đây là dữ liệu nhạy cảm. App làm tròn vị trí tới khoảng 1 km và xóa khi buổi hẹn qua hoặc bị hủy. Người ấy không thấy vị trí, nhưng biết bạn đã chia sẻ và **có thể đoán được khu vực của bạn** qua các gợi ý. Bạn rút lại được trong Cài đặt.

- [ ] **Step 5:** Viết code. `AuthProvider` thêm `endSession(reason)`: tăng `generation`, chờ `waitForPendingRefresh`, xóa token và bộ nhớ đệm. `client.ts` thêm người nghe cho `policy_not_accepted`, cùng khuôn `onSessionExpired`. Giữ các bài học cũ: không `mutation.reset()` khi đang chờ, `aria-disabled` kèm chặn trong handler, vùng `aria-live` luôn render.
- [ ] **Step 6:** Kiểm tra frontend, xem tay ở 375×812. **Commit** `feat(privacy): add consent gate, deletion and export to the app`

## Task 9: e2e

**Files:** `frontend/e2e/privacy.spec.ts`, `global-setup.ts`, `helpers.ts`, `location.spec.ts`.

- [ ] **Step 1:** `global-setup.ts` gọi `POST /me/policy-acceptance` cho bốn tài khoản cố định (chúng có thể được tạo trước migration), và bật đồng ý vị trí cho tài khoản mà `together.spec.ts` cần. Với tài khoản CHI mà `location.spec.ts` dùng, `global-setup` **tắt** đồng ý vị trí ở mỗi lượt, để kịch bản luôn đi qua lời hỏi.
- [ ] **Step 2: Kịch bản chính:** mở `/privacy` khi chưa đăng nhập → đăng ký một tài khoản dùng một lần qua giao diện → liên kết với tài khoản cố định ở trình duyệt thứ hai → tạo buổi cùng chọn; trình duyệt thứ hai đang mở nó → tải dữ liệu, tệp có mong muốn của mình → xóa tài khoản → trình duyệt thứ hai thấy buổi hẹn bị hủy, không có chữ nào về việc xóa → đăng nhập lại thất bại.
- [ ] **Step 3:** Ghi vào README: mỗi lượt chạy dùng thêm 1 trong 10 lần đăng ký mỗi giờ mỗi IP và 1 lần nhập mã. Email của tài khoản dùng một lần được ghi vào một tệp cạnh `e2e/.state.json` trước khi đăng ký. Kịch bản hỏng giữa chừng thì `global-setup` của lượt sau đăng nhập tài khoản đó và gọi `POST /me/deletion`.
- [ ] **Step 4:** Chạy cả bộ hai lần liên tiếp. **Commit** `test(e2e): cover consent, export and account deletion`

## Task 10: Triển khai và vận hành

**Files:** `deploy/{docker-compose.yml, .env.example, smoke.sh, backup.sh}`, `docs/{deployment.md, privacy-operations.md}`, `README.md`.

- [ ] **Step 1:** `smoke.sh` thêm: `/privacy` trả 200; `GET /api/v1/privacy-policy` trả đúng giá trị giả; `docker compose exec backend delete_account` không tham số thoát mã 1 và in cách dùng.
- [ ] **Step 2:** `backup.sh`: `restic forget --tag datenaow --group-by host,tags --keep-within 21d --prune --max-unused 0` (O31). Sửa mọi chỗ ghi 38 ngày trong `docs/deployment.md`, và thêm: sao lưu ngừng quá 2 ngày thì phải sửa ngay, vì hạn xóa cũng ngừng. **Thử trên máy** với kho cục bộ: sao lưu một tệp riêng rồi sao lưu khi không còn tệp đó, `forget` bản đầu, `prune`; `restic stats --mode raw-data` bằng một kho mới chỉ có bản sau.
- [ ] **Step 3: Khôi phục** (P99). Thêm vào mục "Khôi phục thật" của `docs/deployment.md` các lệnh: lấy danh sách id mới nhất, khôi phục khi `web` đang tắt, so hai danh sách, xóa từng id; với bản không phải mới nhất thì tắt đồng ý vị trí và báo người dùng (P99). **Thử thật trên máy** với stack của `smoke.sh --keep`: tạo hai tài khoản, sao lưu, xóa một, khôi phục, chạy quy trình → chỉ còn một.
- [ ] **Step 4: `docs/privacy-operations.md`** (tiếng Anh):
  1. **Yêu cầu qua email:** bảng hạn theo Phụ lục B; cách xác minh người yêu cầu (trả lời từ đúng địa chỉ đã đăng ký); hướng họ tự làm trong app trước; `delete_account` khi họ không vào được. Ghi ngày nhận và ngày xong ở nơi riêng tư, **không** trong repo.
  2. **Người không dùng app** hỏi về ghi chú của người khác: không xác nhận có hay không; chuyển luật sư (O30).
  3. **Sự cố lộ dữ liệu:** người quyết định, việc phải làm trong 72 giờ, xoay secret, ai phải được báo.
  4. **Đổi chính sách:** khi nào tăng phiên bản, sửa hai hằng số và lời trong cùng commit.
  5. **Trước khi mở rộng** (điều kiện của #69): luật sư đã trả lời O30; hồ sơ đã nộp nếu cần; `SELECT count(*) FROM users WHERE policy_version IS NULL` bằng 0, còn ai thì liên hệ họ hoặc xóa theo yêu cầu; đã thử xóa một tài khoản trên bản thật.
- [ ] **Step 5: Commit** `docs: add privacy operations and restore rules`

## Task 11: Kiểm tra toàn bộ và review

- [ ] **Step 1:** Toàn bộ kiểm tra §15, e2e, `smoke.sh`.
- [ ] **Step 2:** `code-reviewer` review cả nhánh theo "Review Focus". Sửa rồi chạy lại.
- [ ] **Step 3:** Subagent `reviewer` so Phụ lục A (bản cuối trên trang) với code và với `deploy/`: mỗi câu đúng, sai hoặc không kiểm chứng được.
- [ ] **Step 4:** Tìm trong diff: tên thật, email, tên miền, secret.
- [ ] **Step 5: [Chủ dự án]** Cung cấp ba giá trị của O22 trong `deploy/.env`, đọc và duyệt lời chính sách. Lời đổi thì `POLICY_VERSION` là ngày duyệt.
- [ ] **Step 6:** Cập nhật `.claude/CLAUDE.md` (§0.2; §0.3 thêm "xóa tài khoản không để lộ gì cho người ấy"; §3.1 module `privacy`), lộ trình và README. Báo cáo theo `CLAUDE.md` toàn cục §14.

**Xong khi:** không đăng ký được nếu chưa đồng ý; tài khoản cũ bị hỏi lại; sau khi xóa, phép quét mọi bảng không thấy dấu vết ngoài ngoại lệ của O24; câu trả lời của người ấy giống từng chữ; quy trình khôi phục đã thử; lời chính sách đã được đối chiếu và chủ dự án duyệt. **Mở rộng người dùng** còn cần danh sách ở Task 10 Step 4 mục 5.

---

## Phụ lục A: Lời trang chính sách (`/privacy`)

`{…}` là ba giá trị từ máy chủ (P86), không phải chỗ trống. `{server_location}` gồm cả tên nhà cung cấp máy chủ, ví dụ "Singapore (tên nhà cung cấp)". Con số 30 ngày ở mục 6 theo O31 (a).

> # Chính sách quyền riêng tư
> Phiên bản 2027-01-01
>
> ## 1. Ai chịu trách nhiệm
> dateNaow do **{operator_name}** vận hành và quyết định việc xử lý dữ liệu của bạn. Liên hệ: **{contact_email}**.
>
> ## 2. App giữ gì và để làm gì
> - **Tài khoản:** email và mật khẩu (chỉ lưu dạng băm, không ai đọc lại được). Để đăng nhập và gửi link đặt lại mật khẩu.
> - **Giới tính** (không bắt buộc): để biết nên nhắc bạn vào ngày lễ nào.
> - **Ghi chú "Về người ấy" và ngày sinh người ấy:** để gợi ý chỗ đi, quà và nhắc dịp.
> - **Mong muốn của bạn:** để gợi ý quà cho người ấy.
> - **Liên kết:** bạn liên kết với ai, từ khi nào, ngày kỷ niệm, biệt danh bạn đặt, mã mời.
> - **Buổi hẹn:** ngày giờ, ngân sách, khu vực người ấy mà bạn chọn, địa điểm, các câu nhắn nhanh.
> - **Quà và dịp:** ngân sách quà, dịp nào đã nhắc và bạn trả lời gì, món đã được gợi ý và món bạn đã chốt, để không nhắc hay gợi ý lặp lại.
> - **Từ app chưa hiểu:** cụm 1-3 tiếng trong ghi chú và mong muốn, tách khỏi câu và không ghi tên bạn, để bổ sung từ điển.
> - **Vị trí** (chỉ khi bạn đồng ý riêng): vị trí đã làm tròn tới khoảng 1 km, hoặc quận bạn chọn. Chỉ để gợi ý chỗ gần cả hai.
> - **Việc đồng ý của bạn:** phiên bản chính sách và thời điểm.
> - **Kỹ thuật:** mã phiên đăng nhập và mã đặt lại mật khẩu, dạng băm; số lần thử gần đây, lưu dạng mã băm của email, địa chỉ mạng hoặc mã tài khoản, để chặn dò mật khẩu và dùng quá mức; nhật ký máy chủ.
>
> App dùng **một cookie** để giữ đăng nhập, tối đa 30 ngày kể từ lần dùng cuối. Không có cookie quảng cáo hay theo dõi. App không bán dữ liệu và không dùng AI để đọc những gì bạn viết.
>
> **Dữ liệu nhạy cảm.** Vị trí là dữ liệu nhạy cảm. Ghi chú, mong muốn, giới tính và việc bạn liên kết với ai cũng có thể cho biết đời sống riêng, nên chúng tôi coi chúng như vậy. Bạn đừng ghi thông tin sức khỏe, đời sống tình dục hay giấy tờ của người khác.
>
> ## 3. Ai thấy gì
> - **Chỉ bạn thấy:** ghi chú, ngày sinh người ấy, danh sách mong muốn, giới tính, biệt danh bạn đặt, ngân sách quà, buổi hẹn bất ngờ.
> - **Người ấy thấy:** email của bạn, ngày liên kết, ngày kỷ niệm, các buổi hẹn hai bạn cùng chọn và những gì bạn gửi trong đó, và việc bạn **đã chia sẻ vị trí hay chưa** (không thấy vị trí ở đâu). Gợi ý địa điểm được tính từ vị trí của cả hai, nên người ấy có thể đoán được khu vực của bạn. **Sau khi hủy liên kết,** người đó vẫn xem lại được các buổi hẹn hai bạn đã cùng chọn.
> - **Từ mong muốn của bạn,** người ấy có thể nhận gợi ý gồm tên món, giá ước tính, việc bạn rất muốn món đó, hoặc một sở thích mà họ đã ghi và khớp với mong muốn của bạn (ví dụ "thư giãn"). Họ không thấy câu bạn viết, và app không báo cho bạn món nào đã được gợi ý.
> - **Quản trị viên** không có trang nào để xem dữ liệu của bạn. Họ thấy các cụm 1-3 tiếng app chưa hiểu khi có từ 3 người khác nhau cùng viết, không biết ai viết.
> - **Người vận hành máy chủ** có quyền kỹ thuật để đọc cơ sở dữ liệu. Nội dung bạn viết **không** được mã hóa riêng với họ. Họ chỉ truy cập khi cần sửa lỗi hoặc xử lý yêu cầu của bạn.
>
> ## 4. Bên thứ ba và nơi lưu dữ liệu
> - **Máy chủ** đặt tại **{server_location}**.
> - **Resend (Mỹ)** gửi email đặt lại mật khẩu: nhận địa chỉ email và nội dung thư, giữ khoảng 30 ngày và thêm 7 ngày trong bản sao lưu của họ.
> - **Backblaze B2 (ngoài Việt Nam)** giữ bản sao lưu đã được mã hóa. Họ không đọc được nội dung.
> - Khi bạn bấm "Dùng vị trí hiện tại", trình duyệt hoặc điện thoại xác định vị trí theo chính sách của hãng đó.
>
> Như vậy một phần dữ liệu của bạn được chuyển ra ngoài Việt Nam.
>
> ## 5. Về người mà bạn ghi chú
> Ghi chú của bạn nói về một người khác. Bạn chỉ nên ghi điều người đó sẽ không phiền. Nếu bạn nghĩ ai đó đã ghi về mình ở đây, hãy liên hệ chúng tôi.
>
> ## 6. Giữ bao lâu
> - Phần lớn dữ liệu được giữ **tới khi bạn xóa nó hoặc xóa tài khoản**. Hủy liên kết không xóa ghi chú và mong muốn; app sẽ hỏi bạn có muốn xóa không.
> - Vị trí: bị xóa khi buổi hẹn bị hủy, hoặc trong khoảng một giờ sau giờ hẹn.
> - Trạng thái nhắc dịp và ngân sách quà của dịp: 30 ngày sau dịp đó.
> - Số lần thử: một giờ; sau đó bị xóa ở lần tiếp theo app cần đếm lượt thử của bất kỳ ai.
> - Cụm từ app chưa hiểu: khoảng 90 ngày nếu chưa đủ 3 người viết; đủ 3 người thì giữ tới khi quản trị viên xử lý. Chúng không gắn với tên hay email của bạn, và không bị xóa theo tài khoản.
> - Nhật ký máy chủ: mã số tài khoản và thời điểm dùng, không có email hay nội dung; bị ghi đè dần khi đầy.
> - **Bản sao lưu:** dữ liệu bạn đã xóa còn trong bản sao lưu mã hóa **tối đa khoảng 30 ngày**, rồi mất hẳn.
>
> ## 7. Quyền của bạn
> - **Xem và sửa** ghi chú, mong muốn, ngày sinh người ấy, giới tính, biệt danh và ngày kỷ niệm ngay trong app. Phần khác, ví dụ email, bạn liên hệ chúng tôi.
> - **Tải dữ liệu** của bạn: Cài đặt → Tải dữ liệu. Tệp không kèm lịch sử gợi ý quà và trạng thái nhắc dịp.
> - **Rút lại đồng ý về vị trí:** Cài đặt → Cho phép dùng vị trí. Vị trí đã lưu bị xóa ngay.
> - **Xóa tài khoản,** cũng là rút lại toàn bộ đồng ý: Cài đặt → Xóa tài khoản. Dữ liệu bị xóa ngay và không lấy lại được. Các buổi hẹn hai bạn cùng chọn, kể cả địa điểm bạn tự nhập, **vẫn còn trong lịch sử của người ấy** nhưng không còn gắn với bạn. Ghi chú người khác viết về bạn là của họ.
> - Nếu máy chủ hỏng và phải dùng lại bản sao lưu, những gì bạn xóa sau lúc sao lưu (thường là trong vòng một ngày) có thể hiện lại. Khi đó bạn cần xóa lại; nếu phải dùng bản cũ hơn, chúng tôi sẽ báo và tự xóa lại các tài khoản đã xóa mà chúng tôi biết được.
> - Không tự làm được, hoặc muốn phản đối hay hạn chế việc xử lý: gửi email tới **{contact_email}**. Chúng tôi trả lời trong 2 ngày làm việc. Bạn cũng có quyền khiếu nại với cơ quan nhà nước có thẩm quyền.
>
> ## 8. Tuổi và thay đổi
> dateNaow chỉ dành cho người **từ 18 tuổi**. Khi chính sách đổi về nội dung, app sẽ hỏi bạn đồng ý lại trước khi dùng tiếp. Nếu dữ liệu của bạn bị lộ và có thể gây hại cho bạn, chúng tôi sẽ báo cho bạn và cơ quan có thẩm quyền theo luật.

## Phụ lục B: Tra cứu pháp lý

**Không phải tư vấn pháp lý.** Subagent `researcher` tra ngày 2027-01-01. **Chưa đọc được văn bản chính thức nào**: thuvienphapluat từ chối truy cập, vbpl không phân giải được, tệp Công báo tải được nhưng không đọc được chữ. Các điều dưới đây đọc ở [lawplayer.com](https://lawplayer.com/vn/act/vn-vbpl-179252), một bản sao không chính thức, qua công cụ tóm tắt. Luật sư phải đối chiếu nguyên văn.

| Nội dung | Điều | Mức tin cậy |
|---|---|---|
| Luật 91/2025/QH15 và [Nghị định 356/2025/NĐ-CP](https://lawplayer.com/vn/act/vn-vbpl-187276) có hiệu lực từ 2026-01-01. | Luật 38 | Bản sao; ngày của nghị định theo PwC, EY |
| [Nghị định 392/2026/NĐ-CP](https://lawplayer.com/vn/act/vn-congbao-470847) **có thật**, hiệu lực 2026-11-15, sửa thủ tục hồ sơ của Nghị định 356; giữ hạn 60 ngày. | NĐ 392: 42-47 | Bản sao |
| Đồng ý: tự nguyện, rõ ràng, theo từng mục đích, chứng minh được ai, khi nào, điều gì. Không mặc định. Im lặng không phải đồng ý. Dữ liệu nhạy cảm thì phải nói là nhạy cảm. | Luật 9, 11; NĐ 356: 6 | Bản sao |
| Hạn: trả lời trong 2 ngày làm việc. Cung cấp dữ liệu 10 ngày (15 khi có bên thứ ba). Rút đồng ý 15 (20). **Xóa 20 (30)**. Gia hạn một lần. | NĐ 356: 5 | Bản sao; vài trang thứ cấp ghi số khác |
| Nhạy cảm: **vị trí từ dịch vụ định vị**, đời sống riêng tư, đời sống tình dục, xu hướng tính dục, sức khỏe. Không thấy ngưỡng độ chính xác. Giới tính là dữ liệu cơ bản. | NĐ 356: 3, 4 | Bản sao; giới tính theo tóm tắt thứ cấp |
| Hồ sơ đánh giá tác động xử lý: 60 ngày từ lúc bắt đầu xử lý. | Luật 21; NĐ 356: 19 | Bản sao |
| Hồ sơ chuyển dữ liệu ra nước ngoài: 60 ngày từ lần chuyển đầu. Máy chủ, email và bản sao lưu ở nước ngoài đều có vẻ thuộc diện này. | Luật 20; NĐ 356: 17, 18 | Bản sao; áp dụng vào app là suy luận |
| Miễn trừ cho doanh nghiệp nhỏ, hộ kinh doanh không nhắc tới **cá nhân**, mất khi trực tiếp xử lý dữ liệu nhạy cảm, và không gồm Điều 20. | Luật 38; NĐ 356: 41 | Bản sao |
| Luật áp dụng cho cả cá nhân. Không thấy ngoại lệ cho hoạt động cá nhân hay gia đình. | Luật 1, 2 | Bản sao; "không thấy" chưa phải là "không có" |
| Lộ dữ liệu: báo cơ quan chuyên trách trong 72 giờ; lộ vị trí thì báo cả người bị ảnh hưởng trong 72 giờ. | Luật 23; NĐ 356: 28, 29 | Bản sao |
| Mức phạt theo Nghị định 330/2026/NĐ-CP: nhiều lỗi ở mức 30-70 triệu đồng với tổ chức, cá nhân bằng một nửa. | | [Thứ cấp](https://luatvietnam.vn/linh-vuc-khac/10-diem-dang-chu-y-nghi-dinh-330-2026-nd-cp-ve-bao-ve-du-lieu-ca-nhan-883-113163-article.html) |
| Resend lưu tài khoản, log và nội dung thư **ở Mỹ**, giữ [30 ngày](https://resend.com/security/gdpr), bản sao lưu 7 ngày. Chọn vùng gửi không đổi nơi lưu. | | Trang của hãng |
| B2 chọn vùng lúc tạo tài khoản, không đổi được: [Mỹ, Canada hoặc Hà Lan](https://www.backblaze.com/docs/cloud-storage-data-regions), không có châu Á. | | Trang của hãng |

**Chưa biết, cần luật sư:** cơ sở pháp lý cho ghi chú về người chưa dùng app; một cá nhân nộp hồ sơ và điền phần người phụ trách bảo vệ dữ liệu thế nào; thời hạn giữ bằng chứng đồng ý; quy định về bản sao lưu; app có bị coi là mạng xã hội hay nền tảng ứng dụng di động không (Luật 29, 31); gộp các tính năng chính vào một mục đích có được không.

## Phụ lục C: Việc cố ý để lại cho sau

- **Xác minh email khi đăng ký.** Đóng được việc dò "email này có tài khoản không", và chặn đăng ký bằng email người khác. Cần sửa spec §2 (email chỉ để đặt lại mật khẩu).
- **Mã hóa ghi chú và mong muốn với người vận hành.** Server phải đọc chúng để gợi ý, nên chỉ giảm được một phần rủi ro.
- **Đổi email, đổi mật khẩu khi đang đăng nhập.** Chưa có trong app.
- **Dọn refresh token và token đặt lại mật khẩu đã hết hạn.** Hiện chúng nằm lại tới khi xóa tài khoản, dạng băm.
- **Xóa tài khoản bỏ không lâu ngày.** Cần quyết định thời hạn và cách báo trước.
- **Hạn theo ngày cho log máy chủ.** Hiện chỉ giới hạn theo dung lượng.
- **Trang yêu cầu cho người không dùng app.** Hiện qua email.
