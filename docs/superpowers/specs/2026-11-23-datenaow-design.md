# dateNaow: Thiết kế sản phẩm

*Ngày: 2026-11-23 · Trạng thái: đã duyệt (2026-11-25)*

Ghi chú cách đọc: chủ dự án đã duyệt toàn bộ tài liệu ngày 2026-11-25, kể cả các mục trước đây là đề xuất. Mọi nội dung trong tài liệu là quyết định đã chốt. Muốn thay đổi thì cần chủ dự án duyệt lại và ghi vào `docs/DECISIONS.md`.

---

## 1. Mục đích

dateNaow là trang web giúp **các cặp đôi đang yêu và các cặp mới quen** làm ba việc:

1. **Chọn địa điểm và hoạt động đi date** hợp với ngân sách, vị trí của cả hai và đặc điểm của người ấy.
2. **Chọn quà** hợp với ngân sách người tặng và mong muốn thật của người nhận, mà **vẫn giữ được bất ngờ**.
3. **Ghi lại đặc điểm** của người ấy, để các gợi ý ngày càng đúng hơn.

Hai câu hỏi trung tâm là "đi đâu?" và "tặng gì?". Lời đáp được đưa ra nhẹ nhàng qua một **chú mèo pixel** ló ra từ mép màn hình.

## 2. Mục tiêu, ngoài phạm vi, điều phải tránh

### Mục tiêu (bản đầu tiên)
- Tài khoản bằng email và mật khẩu. Liên kết hai tài khoản thành một cặp bằng mã mời.
- Hai kho thông tin riêng tư cho mỗi người: **"Về người ấy"** và **"Người kia muốn gì"**.
- Lập buổi hẹn theo hai chế độ:
  - **Cùng chọn:** chọn địa điểm trong khung chat, có hiệu ứng "match".
  - **Bất ngờ:** người lên kế hoạch chọn từ gợi ý của hệ thống.
- Gợi ý địa điểm từ **kho địa điểm tự chọn lọc ở Sài Gòn**.
- Gợi ý quà bằng chấm điểm theo luật. Mèo nói câu "Bạn có biết?" vào các dịp: buổi hẹn, ngày lễ của cặp đôi, sinh nhật.
- Trang quản trị để nhập địa điểm, kho ý tưởng quà và từ điển từ khóa.
- *Sửa đổi 2027-01-01 (`docs/DECISIONS.md` #72-#83):* trang chính sách quyền riêng tư, đồng ý khi đăng ký, tải dữ liệu của mình và tự xóa tài khoản (kế hoạch 6).

### Ngoài phạm vi (bản đầu)
- Gợi ý cửa hàng mua quà. Người tặng tự tìm chỗ mua.
- Chat tự do giữa hai người.
- Thông báo đẩy và email nhắc trước dịp. Chỉ gửi email khi đặt lại mật khẩu.
- Đăng nhập bằng Google hoặc OTP qua số điện thoại. Sẽ thêm Google sau.
- Dùng AI hay LLM để phân tích mong muốn hoặc viết câu thoại.
- Người dùng tự đề xuất địa điểm.
- Các thành phố ngoài Sài Gòn.
- Ứng dụng di động native và thanh toán.

### Điều phải tránh (dù code chạy đúng vẫn coi là thất bại)
- **Lộ bất ngờ:**
  - Người nhận thấy được ghi chú "Về người ấy" mà người kia viết về mình.
  - Người nhận biết món quà nào được gợi ý từ danh sách mong muốn của mình.
  - Người nhận thấy buổi hẹn bất ngờ.
- **Mèo che màn hình:** mèo và khung nói phải nhỏ, chỉ chiếm một góc.
- **Bắt người dùng điền form dài để ghi mong muốn:** mong muốn chỉ là một dòng chữ tự do.

## 3. Ràng buộc

- **Backend:** Rust bản stable, Axum, Tokio, PostgreSQL, SQLx (kèm SQLx Migrate), Serde, validator, JWT, Argon2, thiserror/anyhow, tracing, Utoipa, Docker.
- **Kiến trúc backend:** modular monolith theo Clean Architecture, xem `.claude/CLAUDE.md`. Chỉ dùng CQRS khi có lý do. Áp dụng các quy tắc chống over-engineering.
- **Frontend:** React, Vite và TypeScript. Ứng dụng web ưu tiên màn hình điện thoại.
- **Phạm vi địa lý:** chỉ Sài Gòn (TP.HCM) trước, sau này mở rộng sang nơi khác.
- **Tiền tệ:** VND.

## 4. Các hướng đã cân nhắc

| | Hướng 1: Google Places + luật | **Hướng 2: Kho tự chọn lọc + luật** ✅ | Hướng 3: Google Places + LLM |
|---|---|---|---|
| Địa điểm | Google Places API | Kho do quản trị viên tự nhập | Google Places API |
| Chọn quà | Chấm điểm theo luật | Chấm điểm theo luật | LLM chọn và viết thoại |
| Ưu | Phủ cả nước ngay | Giá đúng, gợi ý đúng chất "date", không tốn phí API | Nhập liệu tự nhiên nhất, thoại sinh động |
| Nhược | Tốn phí theo lượt gọi, thông tin giá ở Việt Nam hay bị thiếu | Phải tự nhập dữ liệu, ban đầu chỉ phủ Sài Gòn | Tốn phí, khó viết test, gửi dữ liệu riêng tư ra bên ngoài |

**Chọn hướng 2**, làm ở Sài Gòn trước. Phân tích mong muốn dạng câu tự do được giải quyết bằng **từ điển từ khóa** (mục 7.2), không dùng AI.

## 5. Khái niệm chính

| Khái niệm | Ý nghĩa |
|---|---|
| **Người dùng** | Một tài khoản. Có vai trò `user` hoặc `admin`. |
| **Cặp đôi** | Liên kết giữa hai người dùng, giữ nguyên cho đến khi một người hủy. Mỗi người tại một thời điểm chỉ thuộc tối đa một cặp. |
| **"Về người ấy"** | Ghi chú của người dùng A về người ấy: sở thích, đặc điểm, sinh nhật. **Chỉ A thấy**, kể cả khi đã liên kết. |
| **"Người kia muốn gì"** (mong muốn) | Các dòng mong muốn mà **chính người dùng tự ghi** về những gì mình muốn được tặng. Sửa và xóa được. Người kia **không bao giờ thấy** danh sách này, chỉ nhận một gợi ý đã chọn sẵn. |
| **Buổi hẹn** | Có ngày giờ, ngân sách đi chơi, ngân sách quà và chế độ (cùng chọn hoặc bất ngờ). |
| **Dịp tặng quà** | Buổi hẹn, ngày lễ của cặp đôi, sinh nhật người ấy hoặc ngày kỷ niệm. |
| **Địa điểm** | Một mục trong kho do quản trị viên nhập. |
| **Ý tưởng quà** | Một mục trong kho quà chọn lọc, dùng khi không có mong muốn nào phù hợp. |

## 6. Tính năng chi tiết

### 6.1 Tài khoản và đăng nhập
- Đăng ký và đăng nhập bằng email và mật khẩu. Mật khẩu được băm bằng Argon2. Phiên đăng nhập dùng JWT.
- Quên mật khẩu: gửi email chứa link đặt lại. Link dùng một lần và có hạn dùng.
- Access token sống ngắn (khoảng 15 phút). Refresh token sống dài (khoảng 30 ngày), được lưu trong cookie httpOnly và có thể thu hồi. Như vậy người dùng không phải đăng nhập lại thường xuyên.
- Gửi email bằng SMTP qua crate `lettre`. Môi trường phát triển dùng Mailpit trong docker-compose. Nhà cung cấp SMTP thật do người triển khai chọn.
- Giới hạn số lần đăng nhập sai theo IP và theo email.
- *Sửa đổi 2027-01-01 (`docs/DECISIONS.md` #73, #75-#79):* khi đăng ký phải đồng ý chính sách và xác nhận đủ 18 tuổi; chính sách đổi về nội dung thì hỏi lại; vị trí có đồng ý riêng và rút lại được. Người dùng tải được dữ liệu của mình và tự xóa tài khoản bằng cách gõ lại mật khẩu; xóa có hiệu lực ngay, không khôi phục được.
- Trong phần cài đặt tài khoản có mục **giới tính**, dùng để quyết định ai được gợi ý quà vào một số ngày lễ (xem 7.3).
  - Có các lựa chọn Nam, Nữ, Khác và Không muốn nói. Mục này không bắt buộc và đổi được bất cứ lúc nào. Giới tính không bao giờ hiện cho người kia.

### 6.2 Liên kết hai người
- A bấm "Liên kết người ấy" và nhận một mã ngắn, ví dụ `MEO-4827`, cùng một link. **Mã hết hạn sau 24 giờ** và chỉ dùng được một lần.
- B nhập mã hoặc mở link là hai tài khoản thành một cặp.
  - *Sửa đổi 2026-11-26 (`docs/DECISIONS.md` #19, #21 P14):* mã có dạng `MEO-` + 6 ký tự, ví dụ `MEO-7K3QXD`, kèm giới hạn số lần nhập mã. Mở link không tự liên kết: B phải bấm "Liên kết".
- Liên kết **giữ nguyên vĩnh viễn** cho đến khi một người bấm hủy. Hai người không phải liên kết lại khi đăng nhập lại hay đổi thiết bị.
- Mỗi người chỉ thuộc tối đa **một** cặp tại một thời điểm. Nếu đang thuộc một cặp thì không tạo được mã mời mới và không nhập được mã của người khác.
- **Một người hủy là hủy liên kết.** Ghi chú của mỗi bên vẫn là của riêng người đó.
- **Mỗi người chỉ có một bộ ghi chú đang dùng**, gồm "Về người ấy" và danh sách mong muốn của chính mình. Hệ thống không tạo nhiều hồ sơ cho nhiều người.
- **Khi hủy liên kết**, với **cả hai người**, mèo xuất hiện và hỏi: "Bạn có muốn làm mới ghi chú không?".
  - Nếu **có**: xóa toàn bộ "Về người ấy" và toàn bộ danh sách mong muốn của người đó.
  - Nếu **không**: giữ nguyên.
  - Hệ thống làm đúng theo lựa chọn.
  - Làm mới nghĩa là **xóa vĩnh viễn**, có bước xác nhận lần hai vì không hoàn tác được. Lịch sử "đã gợi ý" của cặp cũ cũng bị xóa theo.
- **Khi liên kết với người mới**, mèo xuất hiện và hỏi: "Bạn có muốn cập nhật ghi chú không?".
  - Bấm "Có" sẽ mở kho "Về người ấy" và danh sách mong muốn để người dùng sửa. Bấm "Không" thì giữ nguyên. Ghi chú đang có sẽ được dùng để gợi ý cho người mới.
- **Người chưa từng liên kết** tự quản lý ghi chú của mình. Hệ thống không hỏi gì.
- Khi hủy, các buổi hẹn chưa diễn ra của cặp đó bị hủy theo. Buổi hẹn đã diễn ra vẫn được giữ làm lịch sử của từng người.
  - *Sửa đổi 2027-01-01 (`docs/DECISIONS.md` #74):* khi một người xóa tài khoản, với người kia mọi thứ diễn ra như một lần hủy liên kết. Các buổi hẹn cùng chọn vẫn ở lại trong lịch sử của người kia, không còn gắn với người đã xóa.
- Khi liên kết, người dùng có thể nhập **ngày bắt đầu yêu nhau**, dùng cho dịp kỷ niệm.

### 6.3 Kho "Về người ấy"
- Gồm các ghi chú tự do về người ấy: thích gì, ghét gì, hay nói gì, dị ứng gì. Có thêm trường riêng cho **ngày sinh** của người ấy.
- Ghi chú được phân tích bằng cùng từ điển từ khóa ở mục 7.2 để rút ra **thẻ sở thích** (thư giãn, handmade, đồ ngọt, ngoài trời…). Thẻ này dùng cho cả gợi ý địa điểm lẫn gợi ý quà.
- Kho này dùng được **cả khi chưa liên kết**, ví dụ với người mới quen chưa dùng app.
- **Chỉ chủ của ghi chú thấy được.** Không có đường nào trên API trả ghi chú này cho người còn lại.

### 6.4 Kho "Người kia muốn gì" (mong muốn)
- Mỗi mong muốn là **một dòng chữ tự do, không theo form**. Ví dụ: *"Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k"*.
- Lưu ngay, **không hiện phần xem trước** kết quả phân tích.
- Hệ thống phân tích câu để rút ra: loại quà, các thẻ, giá ước tính, mức độ "rất muốn" (xem 7.2).
- Người dùng sửa hoặc xóa mong muốn bất cứ lúc nào. Khi sửa, câu được phân tích lại.
- Câu không nhận ra món quà nào vẫn được lưu nguyên văn, chỉ không tham gia chấm điểm.
- Mong muốn chỉ được dùng để gợi ý cho **người kia trong cặp hiện tại**. Khi chưa liên kết, mong muốn chỉ được lưu và chưa dùng vào việc gì.

### 6.5 Buổi hẹn
Một buổi hẹn gồm:
- ngày giờ;
- **ngân sách đi chơi**, dùng để lọc địa điểm;
- **ngân sách quà**, dùng để gợi ý quà cho người tạo buổi hẹn;
- chế độ: **cùng chọn** hoặc **bất ngờ**.

**Chế độ cùng chọn** (bắt buộc đã liên kết): xem 6.6.

**Chế độ bất ngờ:**
- Người lên kế hoạch xem gợi ý địa điểm (mục 7.1) rồi tự chốt.
- Người kia **không thấy gì** về buổi hẹn bất ngờ, kể cả ngày giờ. Muốn báo trước thì người lên kế hoạch tự báo bên ngoài app.

**Ngân sách quà là của từng người:** nếu cả hai cùng muốn tặng quà trong một buổi hẹn, mỗi người nhập ngân sách quà riêng. Ngân sách của người này không bao giờ hiện cho người kia.

### 6.6 Chọn địa điểm trong khung chat (chế độ cùng chọn)
- Mỗi buổi hẹn có một khung chat **chỉ dùng để chọn địa điểm**, không phải chat tự do.
- Trong khung chat có:
  - các **thẻ địa điểm** (ảnh, tên, quận, khoảng giá);
  - **thông báo của hệ thống**;
  - một bộ **câu nhắn nhanh có sẵn**, ví dụ "Chỗ này xa quá", "Đắt quá nè", "Đi chỗ khác nha".
- Cả hai đều thêm được địa điểm vào khung chat. Có thể chọn từ gợi ý của hệ thống (7.1), tìm trong kho, hoặc **tự nhập** một địa điểm ngoài kho (tên và địa chỉ dạng chữ).
- Luồng chọn:
  1. Người A bấm **"Chọn chỗ này"** trên một thẻ. Khung chat báo "Đang chờ người ấy…".
  2. Phía người B, **toàn màn hình mờ đi** và thẻ đó **nảy lên giữa màn hình**, có viền sáng và dòng "Người ấy muốn đi chỗ này 💕", kèm hai nút **✕ Không** và **♥ Chọn**.
  3. B bấm ♥: hiệu ứng **"Chốt kèo! 🎉"** với tim bay lên, giống lúc match trên Tinder. Địa điểm được chốt cho buổi hẹn và cả hai đều thấy.
  4. B bấm ✕: khung chat báo "Người ấy muốn xem chỗ khác", và cả hai lại chọn được.
- Mỗi lúc chỉ có **một lựa chọn đang chờ** trong một buổi hẹn. Trong lúc chờ, nút "Chọn" bị khóa.
- Nếu B đang không mở app, lựa chọn được lưu ở trạng thái chờ. Màn hình mờ và thẻ nảy lên sẽ xuất hiện **khi B mở buổi hẹn**.
- A được hủy lựa chọn mình đang chờ.
- Sau khi chốt, hai người vẫn có thể "chọn lại", tức là bắt đầu một vòng chọn mới. Chỗ đã chốt chỉ bị thay khi vòng mới được chốt.
- Bản mockup tham khảo (vẽ trong cuộc trao đổi): khung điện thoại; thanh trên cùng ghi tên người ấy và "Buổi hẹn tối thứ 7 · ngân sách 500k"; các thẻ địa điểm xếp ngang và cuộn được.

### 6.7 Chú mèo pixel và câu "Bạn có biết?"
- **Hình dáng:** mèo pixel màu kem, mắt kiểu anime, phong cách pixel art giống hình tham khảo mà chủ dự án đưa.
  - Ló ra **chéo từ mép trái màn hình**, ở **nửa trên** của mép, nghiêng khoảng 25°, thấy gần hết mặt.
  - Bàn chân **giơ ngón trỏ lên** kiểu ☝️, đặt cạnh mặt.
  - **Kích thước nhỏ**, khoảng 96px chiều ngang trên điện thoại, để không che nhiều màn hình.
- **Khung nói:** hình bầu dục viền đậm, có đuôi chỉ về phía mèo. Dòng đầu luôn là **"Bạn có biết?"**, bên dưới là gợi ý. Ví dụ: *"Người ấy từng nói thích thư giãn. Một hộp nến thơm tầm 300k là vừa đẹp!"*
- Hình vẽ cuối cùng do họa sĩ pixel làm, có vài khung hình động (ló ra, giơ tay). Mockup trong cuộc trao đổi chỉ để tham khảo bố cục.
- **Mèo làm những việc sau** (chi tiết thời điểm ở mục 7.3):
  - nhắc trước dịp: 7 ngày khi chưa chuẩn bị, 3 ngày khi đã chuẩn bị;
  - gợi ý quà ngẫu nhiên sau khi buổi hẹn đã có ngày;
  - trả lời khi người dùng tự hỏi gợi ý quà;
  - hỏi ngân sách quà;
  - hỏi làm mới hoặc cập nhật ghi chú khi hủy hoặc tạo liên kết (6.2).
- Mèo **không** gợi ý địa điểm.
- Mèo hiện ở trang chủ và trang buổi hẹn. Bấm vào khung nói thì khung thu gọn lại.

### 6.8 Trang quản trị
Chỉ người dùng có vai trò `admin` mới vào được. Trang quản trị cho phép:
- **Thêm, sửa, ẩn địa điểm.** Mỗi địa điểm có:
  - tên, địa chỉ, quận, tọa độ;
  - khoảng giá mỗi người (tối thiểu và tối đa, VND);
  - điểm đánh giá;
  - ảnh;
  - thẻ (lãng mạn, yên tĩnh, rooftop, ngoài trời, workshop…);
  - giờ mở cửa;
  - loại hình (quán ăn, cà phê, hoạt động…).
- **Quản lý kho ý tưởng quà:** tên, khoảng giá, thẻ, dịp phù hợp.
- **Quản lý từ điển từ khóa** (7.2) và xem **danh sách từ khóa chưa nhận ra**.
- Điểm đánh giá do quản trị viên nhập, thang 1-5, có thể tham khảo Google Maps. Tọa độ do quản trị viên dán vào. Có thể thêm nút đổi địa chỉ thành tọa độ bằng Goong hoặc Nominatim của OpenStreetMap, nhưng không bắt buộc.
- Bản đầu có khoảng **50-100 địa điểm** ở các quận trung tâm Sài Gòn.

## 7. Luật gợi ý

### 7.1 Gợi ý địa điểm
**Đầu vào:**
- ngân sách đi chơi;
- vị trí của hai người;
- thẻ sở thích rút ra từ "Về người ấy" của người đang xem;
- thời gian buổi hẹn.

**Các bước:**
1. **Điểm giữa:** lấy trung điểm tọa độ của hai người.
   - Vị trí của chính người đang xem lấy từ định vị của trình duyệt lúc lập kế hoạch. Nếu người dùng không cho phép định vị thì cho nhập khu vực hoặc quận.
   - Vị trí của người kia trong chế độ cùng chọn lấy từ định vị khi người kia mở buổi hẹn. Trong chế độ bất ngờ, người lên kế hoạch nhập khu vực hoặc quận của người ấy. Không hỏi người ấy, để giữ bất ngờ.
   - Vị trí **chỉ dùng để gợi ý địa điểm đi chơi**.
   - Không lưu lịch sử vị trí. Chỉ giữ vị trí gần nhất gắn với buổi hẹn.
   - *Sửa đổi 2026-12-01 (`docs/DECISIONS.md` #37 P33, #38, #39):* trình duyệt chỉ hỏi quyền định vị khi người dùng bấm "Dùng vị trí hiện tại", không tự hỏi lúc mở trang. Tọa độ được làm tròn 2 chữ số thập phân trước khi lưu. Không API nào trả vị trí, quận của người kia hay điểm giữa. Vị trí bị xóa khi buổi hẹn bị hủy hoặc đã qua (dọn mỗi giờ). Rủi ro dò khu vực còn lại đã được chấp nhận (#38).
2. **Lọc theo bán kính** quanh điểm giữa.
   - Bán kính mặc định 5km. Nếu tìm được ít hơn 3 kết quả thì nới lên 10km.
   - Tính khoảng cách bằng công thức haversine trên cột lat/lng thường, không cần PostGIS ở quy mô này.
3. **Lọc theo ngân sách:** chỉ giữ địa điểm có `giá tối thiểu mỗi người × 2 ≤ ngân sách đi chơi`.
4. **Lọc giờ mở cửa** theo thời gian buổi hẹn, nếu địa điểm có nhập giờ mở cửa.
5. **Xếp hạng**, ưu tiên theo thứ tự:
   - điểm đánh giá cao (giữ ngưỡng ≥ 4.0 khi có đủ kết quả);
   - khớp nhiều thẻ sở thích;
   - gần điểm giữa;
   - giá sát ngân sách.
   - Cụ thể là cộng điểm có trọng số, với trọng số được cấu hình được.
   - *Sửa đổi 2026-12-01 (`docs/DECISIONS.md` #33, #37 P34):* địa điểm khớp thẻ "không thích" rút từ "Về người ấy" của người đang xem bị trừ điểm (xếp thấp hơn nhưng không bị loại).

### 7.2 Phân tích câu tự do bằng từ điển từ khóa
Áp dụng cho cả mong muốn lẫn ghi chú "Về người ấy". Đây là một domain service thuần, không phụ thuộc hạ tầng nên dễ viết test.

1. **Chuẩn hóa:** chuyển sang chữ thường, tạo thêm bản không dấu, đổi teencode theo bảng quy đổi (mún→muốn, dc→được…).
2. **Dò từ điển.** Từ điển có 4 nhóm:

| Nhóm | Ví dụ | Rút ra |
|---|---|---|
| Món / loại quà | nến thơm, tinh dầu, son, hoa, gấu bông, sách | loại quà và các thẻ đi kèm |
| Ngữ cảnh / sở thích | mệt, stress, thư giãn, handmade, đọc sách | thêm thẻ |
| Mức độ muốn | rất muốn, ước gì, mê, thèm | đánh dấu "rất muốn" |
| Giá | 300k, 300 nghìn, 1tr, 1 triệu rưỡi, dưới 500k | giá ước tính, đọc bằng mẫu nhận dạng số tiền |

3. **Phủ định:** nếu có từ phủ định (không, chẳng, đừng, ghét) đứng ngay trước từ khóa thì từ khóa đó **không** được tính là mong muốn. Trong "Về người ấy", từ khóa đó được ghi thành thẻ "không thích".
4. **Một câu nhiều món** ("muốn son hoặc nước hoa") được tách thành nhiều mong muốn con.
5. **Thiếu giá:** dùng khoảng giá trung bình của loại quà đó trong kho ý tưởng quà.
6. Những từ có nghĩa nhưng không có trong từ điển được ghi vào **danh sách từ khóa chưa nhận ra** để quản trị viên bổ sung dần.
   - Để bảo vệ quyền riêng tư, danh sách này chỉ lưu **từng từ hoặc cụm 1-3 từ riêng lẻ, kèm số lần xuất hiện**. Không lưu câu gốc, không lưu ngữ cảnh xung quanh, không gắn với người dùng nào. Quản trị viên không bao giờ thấy được nội dung câu riêng tư của người dùng.
   - *Sửa đổi 2026-11-26 (`docs/DECISIONS.md` #20, #21 P15):* thay "số lần xuất hiện" bằng số người khác nhau đã viết cụm. Quản trị viên chỉ thấy cụm có từ 3 người trở lên; cụm chưa đủ 3 người bị xóa sau 90 ngày.

- Từ điển lưu trong cơ sở dữ liệu để quản trị viên sửa được mà không phải deploy lại. Từ điển được nạp vào bộ nhớ lúc khởi động và nạp lại khi quản trị viên sửa.
- Từ điển ban đầu cần **vài trăm từ khóa** cho các loại quà phổ biến.

### 7.3 Dịp tặng quà và lúc mèo xuất hiện
**Các dịp:**
- **Buổi hẹn** có ngày giờ.
- **Ngày lễ của cặp đôi Việt Nam:**
  - 14/2 (Valentine);
  - 14/3 (Valentine Trắng);
  - 8/3;
  - 20/10;
  - 24/12 và 25/12 (Giáng sinh);
  - **Thất tịch** (ngày 7/7 âm lịch);
  - 19/11 (Quốc tế Nam giới).
- **Sinh nhật người ấy**, lấy từ kho "Về người ấy".
- **Ngày kỷ niệm yêu nhau**, mỗi năm một lần.

**Quy tắc:**
- **"Đã chuẩn bị" cho một dịp** nghĩa là người dùng đã làm **ít nhất một** trong hai việc:
  - tạo buổi hẹn rơi vào đúng ngày của dịp;
  - nhập ngân sách quà cho dịp đó.
- **Nhắc trước 7 ngày (khi chưa chuẩn bị).**
  - Mèo nói: "Còn 7 ngày nữa là {dịp}, bạn muốn chuẩn bị gì không?".
  - Có ba nút: **Tạo buổi hẹn**, **Gợi ý quà**, **Không**. Bấm "Không" thì mèo không nhắc gì nữa cho dịp đó.
- **Nhắc trước 3 ngày.**
  - **Đã chuẩn bị:** mèo hỏi "Còn 3 ngày nữa, bạn đã sẵn sàng cho buổi date chưa?".
  - **Chưa chuẩn bị** và chưa bấm "Không": mèo nhắc lần cuối "Chỉ còn 3 ngày nữa thôi, bạn chưa chuẩn bị gì nè!".
- Sinh nhật và ngày kỷ niệm cũng được nhắc theo đúng cách này.
  - *Sửa đổi 2026-12-13 (`docs/DECISIONS.md` #57 P50):* nhắc sớm hiện một lần trong các ngày T-7 đến T-4, nhắc muộn một lần trong các ngày T-3 đến T-1 (không nhắc vào chính ngày đó); câu nói dùng số ngày thật còn lại. Nếu buổi hẹn rơi đúng ngày của dịp, gợi ý quà cho dịp đó đi theo buổi hẹn (#57 P49).
- **Gợi ý quà ngẫu nhiên sau khi đã có ngày đi date.**
  - Khi một buổi hẹn đã có ngày, mèo **xuất hiện ngẫu nhiên** trong lúc người dùng dùng app để gợi ý quà cho buổi hẹn đó.
  - Mèo **ngừng hẳn** khi người dùng đã chọn được quà, hoặc đã báo không chuẩn bị quà.
  - Khung nói có bốn nút:
    - **Chốt món này:** ghi nhận đã chọn quà, và món đó vào lịch sử "đã gợi ý";
    - **Gợi ý khác:** chuyển sang món có điểm cao tiếp theo;
    - **Mình tự lo quà rồi:** tính là đã chọn được quà;
    - **Không tặng quà lần này**.
  - **Tần suất:** mỗi buổi hẹn mèo gợi ý **tối đa 3 lần**, chia đều theo thời gian còn lại từ lúc buổi hẹn có ngày cho đến hết ngày diễn ra.
    - Cách chia: khoảng thời gian đó được chia thành 3 đoạn bằng nhau. Mỗi đoạn có một thời điểm ngẫu nhiên; mèo hiện ở lần mở app đầu tiên sau thời điểm đó, nếu vẫn còn trong đoạn. Ví dụ: tạo hẹn sáng thứ 2 cho tối thứ 7 thì có 3 đoạn khoảng 2 ngày, mèo hiện một lần trong mỗi đoạn. Người dùng không mở app trong một đoạn thì đoạn đó bỏ qua, không dồn sang đoạn sau.
    - Không quá một lần mỗi ngày. Vì vậy buổi hẹn còn dưới 3 ngày sẽ được gợi ý ít hơn 3 lần.
    - *Sửa đổi 2026-12-13 (`docs/DECISIONS.md` #55):* khoảng thời gian được chia tính từ lúc tạo buổi hẹn tới **giờ hẹn**, không tới hết ngày diễn ra, vì từ giờ hẹn buổi hẹn đã thành lịch sử.
  - Nếu buổi hẹn chưa có ngân sách quà thì lần đầu mèo hỏi ngân sách.
- **Tự hỏi gợi ý quà.**
  - Người dùng bấm vào mèo hoặc nút "Gợi ý quà" bất cứ lúc nào.
  - Mèo hỏi: "Quà này cho **dịp lễ** hay **đi date thường**?". Chọn dịp lễ thì mèo hỏi tiếp là dịp nào.
  - Đang ở trong một buổi hẹn hay một dịp cụ thể thì mèo không hỏi lại.
  - Dù là dịp lễ hay date thường, quà **luôn được gợi ý theo ngân sách** (7.4). Khác biệt duy nhất nằm ở tiêu chí "hợp với dịp".
- **Ngày lễ theo giới tính:**
  - 8/3 và 20/10 chỉ gợi ý cho tài khoản **Nam**.
  - 19/11 chỉ gợi ý cho tài khoản **Nữ**.
  - Tài khoản chưa chọn giới tính, hoặc chọn Khác hay Không muốn nói, vẫn được mèo hỏi vào cả ba ngày này để không bị bỏ sót.
  - Các dịp còn lại (14/2, 14/3, Giáng sinh, Thất tịch, sinh nhật, kỷ niệm, buổi hẹn) gợi ý cho cả hai người.
  - *Sửa đổi 2026-12-12 (`docs/DECISIONS.md` #52, #53):* luật giới tính áp cho lời nhắc; khi người dùng tự hỏi gợi ý thì danh sách dịp hiện mọi ngày lễ. Ngày lễ chỉ được nhắc cho người đang liên kết, hoặc người đã có ghi chú "Về người ấy" hay ngày sinh người ấy.
- Thất tịch dùng **bảng ngày dương lịch nhập sẵn** cho từng năm, ví dụ 2026 đến 2035, thay vì tự viết thuật toán đổi lịch âm.
- Mèo xuất hiện khi người tặng **mở app** trong khoảng thời gian trước dịp. Không có thông báo đẩy và không có email nhắc.
- Ngân sách quà nhập trong khung nói của mèo được lưu cho đúng dịp đó.
- Không cần tác vụ chạy nền theo lịch. Hệ thống tính dịp sắp tới ngay khi người dùng mở app. Như vậy không phải làm thêm phần lập lịch.
  - *Sửa đổi 2026-12-13 (`docs/DECISIONS.md` #56):* lời nhắc vẫn không dùng tác vụ nền; chỉ có một vòng dọn mỗi giờ xóa trạng thái của các dịp đã qua hơn 30 ngày.

### 7.4 Chọn quà
**Đầu vào:**
- ngân sách quà;
- dịp tặng;
- mong muốn của người nhận (chỉ có khi đã liên kết);
- thẻ rút ra từ "Về người ấy" của người tặng.

**Các bước:**
1. **Loại món vượt ngân sách.** Chỉ giữ mong muốn có giá ước tính ≤ ngân sách quà.
2. **Chấm điểm** những món còn lại. Trọng số mặc định dưới đây cấu hình được:

| Tiêu chí | Điểm |
|---|---|
| Người nhận ghi "rất muốn" | +3 |
| Mỗi thẻ trùng với "Về người ấy" | +2 |
| Hợp với dịp (thẻ dịp của loại quà; với date thường thì bỏ qua tiêu chí này) | +1 |
| Giá ≥ 80% ngân sách | +1 |
| Đã được gợi ý ở dịp trước | −3 |
| Trùng thẻ "không thích" | loại luôn |

3. **Chọn món có điểm cao nhất.** Nếu bằng điểm, chọn món có giá gần ngân sách hơn.
4. **Dự phòng:** nếu chưa liên kết, hoặc không mong muốn nào qua được bước 1, thì chấm điểm trên **kho ý tưởng quà** theo cùng cách, chỉ bỏ tiêu chí "rất muốn".
   - *Sửa đổi 2026-12-13 (`docs/DECISIONS.md` #57 P54):* mong muốn không có giá và không suy ra được giá từ kho bị loại; mong muốn trùng thẻ "không thích" bị loại trước khi xét dự phòng; "đã gợi ý ở dịp trước" là món cùng tên loại quà đã được chốt ở dịp khác, cùng người tặng và cùng cặp; "Gợi ý khác" đi tiếp sang kho ý tưởng khi hết mong muốn; trọng số đọc từ biến môi trường `GIFT_WEIGHT_*`.
5. **Câu thoại:** ghép từ mẫu câu có sẵn với lý do chính khiến món đó được nhiều điểm. Ví dụ: "Người ấy từng nói thích {thẻ}. {Món} tầm {giá} là vừa đẹp!"

**Giữ bất ngờ:**
- Người tặng thấy món được gợi ý và lý do, nhưng **không thấy câu gốc** của người nhận.
  - Câu thoại chỉ dùng tên món và thẻ, không trích nguyên văn câu người nhận đã ghi.
- Người nhận **không thấy** mong muốn nào của mình đã được gợi ý. Lịch sử "đã gợi ý" chỉ dùng nội bộ cho tiêu chí −3.

## 8. Kiến trúc (khung)

### Backend
Modular monolith theo Clean Architecture, cấu trúc như trong `.claude/CLAUDE.md`. Gồm các module sau:

| Module | Trách nhiệm |
|---|---|
| `auth` | đăng ký, đăng nhập, JWT, refresh token, đặt lại mật khẩu |
| `users` | hồ sơ người dùng, vai trò |
| `couples` | mã mời, liên kết, hủy liên kết, ngày kỷ niệm |
| `partner_notes` | kho "Về người ấy" |
| `wishes` | kho mong muốn |
| `text_analysis` | từ điển, bộ phân tích câu (7.2), danh sách từ chưa nhận ra |
| `places` | kho địa điểm, gợi ý địa điểm (7.1) |
| `date_plans` | buổi hẹn, khung chat chọn địa điểm, lựa chọn đang chờ, WebSocket |
| `gifts` | kho ý tưởng quà, dịp tặng (7.3), chọn quà (7.4), lịch sử gợi ý |
| `admin` | các API quản trị, chỉ gom route và kiểm tra quyền; logic nằm trong các module trên |
| `privacy` | thông tin chính sách, đồng ý, tải dữ liệu, xóa tài khoản (*thêm 2027-01-01, `docs/DECISIONS.md` #83*) |

**Cập nhật tức thì:**
- Dùng WebSocket sẵn có của Axum cho khung chat chọn địa điểm.
- Xác thực bằng JWT lúc mở kết nối, và kiểm tra người dùng thuộc cặp của buổi hẹn đó.
- Kết nối được quản lý trong bộ nhớ của tiến trình bằng `tokio::sync::broadcast` theo từng buổi hẹn. Không dùng Redis, vì chạy một instance là đủ.
- Trạng thái thật luôn nằm trong PostgreSQL. Khi kết nối lại, client tải lại toàn bộ trạng thái của buổi hẹn.

**Phân quyền** phải được kiểm tra ở tầng application, không chỉ ở middleware:
- ghi chú "Về người ấy" chỉ chủ ghi chú xem được;
- mong muốn chỉ chủ mong muốn xem được;
- buổi hẹn bất ngờ chỉ người tạo xem được;
- API quản trị chỉ `admin` gọi được.

### Frontend
- React, Vite và TypeScript, ưu tiên màn hình điện thoại.
- Trang quản trị nằm trong cùng ứng dụng, dưới đường dẫn `/admin`.
- Sprite mèo được vẽ ở chế độ pixel sắc nét (`image-rendering: pixelated`).

### Hạ tầng
- Dùng Docker Compose: backend, PostgreSQL, Mailpit (môi trường phát triển).
- Ảnh địa điểm lưu ở thư mục được backend phục vụ trực tiếp trong bản đầu. Chuyển sang object storage khi triển khai thật.
  - *Sửa đổi 2027-01-01 (`docs/DECISIONS.md` #67):* lần triển khai thật đầu tiên vẫn giữ ảnh trên đĩa máy chủ, có sao lưu ra ngoài. Chuyển sang object storage khi cần nhiều instance hoặc đĩa đầy.
- Frontend và API chạy **cùng một origin**. Một reverse proxy (ví dụ Caddy hoặc Nginx) phục vụ bản build của frontend và chuyển `/api` cùng WebSocket sang backend. Khi đó cookie refresh token dùng `SameSite=Strict` và không cần cấu hình CORS. Khi phát triển, Vite proxy `/api` sang backend.

## 9. Để lại cho người xây dựng
- Tên bảng, cột, index và constraint cụ thể.
- Hình dạng request và response của từng endpoint, cùng tài liệu OpenAPI bằng Utoipa.
- Cấu trúc thư mục và component của frontend, thư viện quản lý state, thư viện router.
- Bộ câu nhắn nhanh trong khung chat và bộ mẫu câu thoại của mèo.
- Nội dung ban đầu của từ điển từ khóa và kho ý tưởng quà. Chủ dự án hoặc quản trị viên sẽ soạn, người xây dựng chỉ cần seed một bộ nhỏ để test.
- Hiệu ứng chuyển động chi tiết (thời gian, đường cong easing).

## 10. Chưa biết

Chủ dự án chưa nói rõ thế nào là thành công (số người dùng, bao nhiêu cặp quay lại…). Điều này không ảnh hưởng đến cách xây bản đầu tiên.
