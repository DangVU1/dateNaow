# Kế hoạch 5: CI và triển khai thật — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Nếu plugin Superpowers không có, chạy cùng mô hình bằng tay như `docs/DECISIONS.md` #10 (addendum).

**Goal:** Mỗi PR được GitHub Actions tự kiểm tra (lint, test, e2e, build). App chạy được trên một máy chủ thật, có HTTPS, gửi được email đặt lại mật khẩu, được sao lưu hằng ngày và đã thử khôi phục. Chủ dự án triển khai phiên bản mới bằng một lệnh.

**Architecture:**
- Một VPS, một instance, Docker Compose: `web` (Caddy + bản build frontend), `backend`, `postgres`. Spec §8 đã chốt một instance (WebSocket quản lý trong bộ nhớ) và cùng một origin.
- `docker-compose.yml` ở gốc repo vẫn chỉ dùng để phát triển. Bản chạy thật nằm riêng trong `deploy/`.
- GitHub Actions kiểm tra, build image và đẩy lên GHCR. **Actions không có khóa vào máy chủ**: người triển khai tự chạy `deploy.sh` trên máy chủ.
- Secret chỉ nằm ở `/opt/datenaow/.env` trên máy chủ và trong trình quản lý mật khẩu của chủ dự án.

**Tech Stack:** giữ nguyên `.claude/CLAUDE.md` §2, thêm Caddy, GitHub Actions, GHCR, restic và ba feature TLS của `lettre` (xem "Phiên bản và phụ thuộc").

**Spec:** `docs/superpowers/specs/2026-11-23-datenaow-design.md` §6.1 (SMTP), §8 (hạ tầng). Lộ trình: mục "Ngoài bốn kế hoạch".

**Review:** subagent `reviewer` đã review bản nháp ngày 2027-01-01, có đối chiếu code và mã nguồn crate (3 lỗi chặn, 12 quan trọng, 13 nhỏ). Bản này đã sửa hết; bản đã sửa **chưa** được review lại. Đã thử khi viết: `deploy.sh` với `docker` và `curl` **giả** (8 kịch bản, kể cả quay lui, migration mới, DB lỗi); `bash -n` cho hai script; `docker compose config` cho file Compose. **Chưa** chạy: Caddyfile, `ci.yml`, smoke, sao lưu thật. Mỗi task có bước thử riêng.

**Trạng thái:** chủ dự án đã trả lời O14-O21 theo phương án Claude khuyên và duyệt cả bảng P67-P84 (2027-01-01, "Duyệt tất cả"), kể cả sửa đổi spec §8 ở O17. Đã ghi vào `docs/DECISIONS.md` #65-#71. Chưa có dòng code nào.

---

## Cách đọc kế hoạch này

- **Quyết định đã có**, không bàn lại: spec, `.claude/CLAUDE.md`, `docs/DECISIONS.md` #1-#64.
- **O14-O21:** câu hỏi chỉ chủ dự án trả lời được. Kế hoạch viết theo phương án Claude khuyên.
- **P67-P84:** đề xuất kỹ thuật. Duyệt kế hoạch là duyệt các đề xuất này.
- Kế hoạch có hai phần tách rời. **Phần 1 (Task 1-8)** chỉ cần repo, không tốn tiền, làm được ngay. **Phần 2 (Task 9)** cần tên miền, VPS, tài khoản SMTP và kho sao lưu; có thể làm sau.

## Câu hỏi cần chủ dự án trả lời

| Mã | Câu hỏi | Các lựa chọn | Claude khuyên |
|---|---|---|---|
| **O14** | **Repo `DangVU1/dateNaow` đang public** (kiểm tra 2027-01-01: đọc được không cần đăng nhập). Có chủ ý không? | (a) Giữ public. (b) Chuyển private. | **(a)** nếu bạn không ngại lộ code và tài liệu: Actions miễn phí, máy chủ kéo image không cần token. Ai cũng đọc được spec, quyết định và email tác giả commit. Chọn (b): phút Actions có hạn mức (xem "Chi phí"); gói Free **không** bắt buộc được job xanh trước khi merge vì "Protected branches" cho repo private cần [gói Pro](https://docs.github.com/en/get-started/learning-about-github/githubs-plans), nên P69 mất phần chính; máy chủ cần deploy key để đọc repo và token chỉ đọc để kéo image (Task 7, 8). |
| **O15** | **Máy chủ.** | (a) VPS nước ngoài gần Việt Nam (Singapore). (b) VPS đặt tại Việt Nam. (c) Chưa thuê, chỉ làm Phần 1. | **(c) bây giờ**, chốt (a) hay (b) trước Task 9. Phần 1 không cần máy chủ. Khi chọn: gói 2 vCPU/2 GB có lẽ đủ vì không build trên máy chủ (giả định, chưa đo). (a) giá và chất lượng dễ kiểm chứng hơn; (b) tránh được việc đặt cơ sở dữ liệu ở nước ngoài, một điểm có nghĩa vụ pháp lý (Phụ lục A). Nên đo độ trễ từ TP.HCM trước khi thuê. |
| **O16** | **Tên miền.** Bắt buộc có để dùng HTTPS, cookie `Secure`, định vị và gửi email. | Bạn chọn và mua. | Mua một tên miền, dùng `app.<tên miền>` hoặc chính tên miền đó cho app. Kế hoạch ghi là `APP_DOMAIN`. |
| **O17** | **Ảnh địa điểm.** Spec §8: "Chuyển sang object storage khi triển khai thật". | (a) **Giữ trên đĩa máy chủ**, có sao lưu (sửa đổi spec §8). (b) Chuyển sang object storage ngay. | **(a)**: chỉ admin tải ảnh, mỗi ảnh tối đa 2 MB, một instance. 1 000 ảnh tối đa khoảng 2 GB. (b) cần SDK S3 mới, khóa mới, thêm chỗ hỏng, và chưa giải quyết vấn đề nào đang có. Chuyển khi cần nhiều instance hoặc đĩa đầy. |
| **O18** | **Nhà cung cấp SMTP** cho email đặt lại mật khẩu. | Xem "Chi phí". | **Resend**, cổng 465 (`SMTP_TLS=implicit`): mức miễn phí đủ cho email đặt lại mật khẩu. Giới hạn 100 thư/ngày: vượt thì người dùng không nhận được thư cho tới hôm sau. |
| **O19** | **Nơi để bản sao lưu** (ngoài máy chủ, đã mã hóa bằng restic). | (a) Cloudflare R2. (b) Backblaze B2. (c) Chỉ snapshot của VPS. | **(b)**: 10 GB đầu miễn phí, và [tài liệu restic](https://restic.readthedocs.io/en/stable/030_preparing_a_new_repo.html) hướng dẫn rõ cách dùng B2 qua API S3. R2 cũng tương thích S3 nhưng tài liệu restic không nhắc tới. (c) không đủ: mất tài khoản VPS là mất cả hai. Với (b), P80 dùng khóa **không có quyền xóa**, nên kẻ chiếm được máy chủ không xóa hẳn được bản sao lưu. Chọn (a) thì phải thiết kế lại phần này. |
| **O20** | **Mở cho ai trong lần đầu?** App giữ dữ liệu nhạy cảm (ghi chú riêng, giới tính, ngày sinh người ấy, vị trí gần đúng) nhưng **chưa có trang chính sách quyền riêng tư, chưa có bước đồng ý, chưa có chức năng tự xóa tài khoản**. Xem Phụ lục A. | (a) **Chạy thử hẹp**: bạn và vài người quen đã được nói rõ; làm kế hoạch 6 (quyền riêng tư, xóa tài khoản) trước khi mở rộng. (b) Làm kế hoạch 6 trước, rồi mới triển khai. (c) Mở công khai ngay. | **(a)**. Không khuyên (c). Trang đăng ký vẫn mở với ai biết địa chỉ, vì app chưa có cơ chế mời; kế hoạch này thêm `X-Robots-Tag: noindex` để máy tìm kiếm không đưa app lên kết quả. Nếu cần chặn hẳn, chọn (b). Nghĩa vụ pháp lý cần người có chuyên môn xác nhận. |
| **O21** | **Cách triển khai.** | (a) **Chạy tay `deploy.sh` trên máy chủ**, image do CI build sẵn. (b) CI tự SSH vào máy chủ khi merge. | **(a)**: không phải để khóa máy chủ trên GitHub, và bạn chọn lúc triển khai (mỗi lần có vài giây gián đoạn). |

## Chi phí

Giá tra ngày 2027-01-01, chưa gồm thuế. Mức tin cậy trung bình: kiểm tra lại trước khi trả tiền. Phần 1 tốn 0 đồng nếu repo vẫn public.

| Khoản | Lựa chọn |
|---|---|
| **GitHub Actions** | Public: [miễn phí](https://docs.github.com/en/billing/concepts/product-billing/github-actions), runner 4 CPU/16 GB. Private, gói Free: $12 mỗi tháng, khoảng 2 000 phút theo giá hiện tại; runner 2 CPU/8 GB. GHCR hiện [miễn phí](https://docs.github.com/en/billing/concepts/product-billing/github-packages) lưu trữ container. |
| **VPS Singapore** | [Vultr](https://api.vultr.com/v2/plans?type=vc2&per_page=100) 2 vCPU: 2 GB $15, 4 GB $20. [Lightsail](https://aws.amazon.com/lightsail/pricing/) 2 vCPU: 2 GB $12, 4 GB $24. |
| **VPS Việt Nam** | [Vietnix](https://vietnix.vn/vps/) 2 vCPU/4 GB: khoảng 416 000-520 000 VND (**chưa xác nhận**, các trang ghi khác nhau). BizFly, VNG: chưa tra được giá. |
| **SMTP** | [Resend](https://resend.com/pricing): miễn phí 3 000 thư/tháng, 100 thư/ngày; cổng 465 (TLS) hoặc 587 (STARTTLS). [Brevo](https://www.brevo.com/free-smtp-server/): miễn phí 300 thư/ngày. [Amazon SES](https://aws.amazon.com/ses/pricing/): $0.10/1 000 thư, phải xin duyệt mới gửi được cho người lạ. |
| **Kho sao lưu** | [Backblaze B2](https://www.backblaze.com/cloud-storage/pricing): 10 GB đầu miễn phí. [Cloudflare R2](https://developers.cloudflare.com/r2/pricing/): 10 GB đầu miễn phí, sau đó $0.0185/GB mỗi tháng. |
| **Tên miền** | Chưa tra; tùy đuôi tên miền. |

Ước tính Phần 2: **khoảng $12-24 mỗi tháng** cộng tên miền, nếu SMTP và sao lưu nằm trong mức miễn phí. Đây là chi phí trên $1, nên cần bạn duyệt riêng trước khi mua.

## Đề xuất cần duyệt cùng kế hoạch

### Nhóm A: CI

| Mã | Đề xuất | Lý do |
|---|---|---|
| **P67** | **Một workflow `ci.yml`**, chạy khi có PR và khi `main` thay đổi. Job: `backend`, `frontend`, `frontend-test` (3 shard), `e2e`, `smoke` (dựng bản production thật và thử), `publish` (chỉ trên `main`, khi mọi job khác đã xanh; đẩy **đúng** image mà `smoke` đã thử). Trên `main` mỗi commit có nhóm chạy riêng, nên merge liên tiếp không làm commit nào mất image. | Chạy đúng các lệnh ở `.claude/CLAUDE.md` §15. Ba shard vì `npm test` chạy một lượt từng hết giờ 5 s (README). |
| **P68** | **Quyền tối thiểu.** `permissions: contents: read` cho cả workflow; chỉ `publish` có `packages: write`. Mọi action ghim bằng SHA đầy đủ. `persist-credentials: false`. Không dùng `pull_request_target`. Không có secret nào ngoài `GITHUB_TOKEN`. | Repo public: PR từ người lạ chạy được code trong CI, nên CI không được có gì để lấy. |
| **P69** | **Bật bằng tay trên GitHub** (chủ dự án làm, Task 2): bắt buộc các job xanh mới merge được vào `main`; cấm force push; bật Dependabot **alerts** và secret scanning. Không bật PR tự nâng phiên bản. | Phiên bản được ghim và cần duyệt (§2.4); cảnh báo lỗ hổng thì vẫn nên có. |

### Nhóm B: bản chạy thật

| Mã | Đề xuất | Lý do |
|---|---|---|
| **P70** | **`deploy/docker-compose.yml`**, tên project `datenaow-prod`. Chỉ `web` mở cổng (80, 443). `postgres` nằm trong mạng `internal`, không ra Internet, không mở cổng. `backend` chạy `read_only`, bỏ mọi capability. Thiếu biến bắt buộc thì Compose dừng ngay (`${VAR:?}`). | Tách hẳn khỏi bản phát triển, không thể vô tình dùng mật khẩu dev. |
| **P71** | **Image `web`**: build frontend bằng Node, chép `dist` vào Caddy. `/api/*` và `/media/*` chuyển sang backend; đường dẫn khác trả tệp tĩnh, không có thì trả `index.html`. `/assets/*` cache một năm (tên tệp có hash), và **trả 404 khi thiếu** thay vì `index.html`. `index.html` luôn `no-cache`. | Một image bất biến cho mỗi commit. Nếu `/assets` thiếu mà trả HTML, trang cũ đang mở sẽ hỏng với lỗi khó hiểu. |
| **P72** | **Header bảo mật** do Caddy gắn: CSP chỉ cho `'self'` (ảnh thêm `blob:` cho xem trước ảnh admin, `data:` cho ảnh nhỏ Vite nhúng), `frame-ancestors 'none'`, `nosniff`, `Referrer-Policy: same-origin` (link mời có mã trong query), `Permissions-Policy` chỉ cho `geolocation`, `X-Robots-Tag: noindex`. HSTS bắt đầu **1 ngày**, sau 2 tuần ổn định nâng lên 1 năm. Không `includeSubDomains`, không `preload`. | HSTS khó rút lại, nên tăng dần. |
| **P73** | **IP thật của người dùng.** `TRUST_PROXY=true`; Caddy là proxy duy nhất, không khai báo `trusted_proxies`. Không đặt Cloudflare proxy (đám mây cam) phía trước. Cổng chỉ mở IPv4 và **không tạo bản ghi AAAA**. Smoke test dùng **hai máy khách khác IP**: máy A bị chặn thì máy B vẫn thử được, và header giả không đổi được kết quả. | Giới hạn đăng nhập tính theo IP (#13, #17). Nếu IPv6 vào container IPv4 qua `docker-proxy`, mọi người dùng IPv6 có chung một IP và khóa lẫn nhau. |
| **P74** | **SMTP có TLS và đăng nhập.** Biến mới `SMTP_TLS` = `none` (mặc định, Mailpit) / `starttls` / `implicit`, `SMTP_USERNAME`, `SMTP_PASSWORD`. Server không khởi động khi: chỉ có một trong hai biến đăng nhập; có đăng nhập mà `SMTP_TLS=none`; hoặc `COOKIE_SECURE=true` mà `SMTP_TLS=none`. | Hiện `email.rs` chỉ gửi không mã hóa. Email chứa link đặt lại mật khẩu, nên không được gửi trần ngoài máy dev. `starttls` dùng `Tls::Required`: máy chủ không hỗ trợ thì báo lỗi, không tụt xuống gửi trần. |
| **P75** | **`make_admin` nằm trong image backend.** Cấp admin: `docker compose exec backend make_admin <email>` trong `/opt/datenaow/deploy`. | Hiện image chỉ có server, còn lệnh này là cách duy nhất tạo admin. |
| **P76** | **Không log dữ liệu nhạy cảm ở proxy.** Không bật access log của Caddy. Log lỗi bỏ query, header và IP. Log Docker xoay vòng 10 MB × 5. | Link mời `/link?code=…` và ô tìm kiếm nằm trong query; backend đã chỉ log đường dẫn (#30). |
| **P77** | **Tag image = SHA commit đầy đủ**, không dùng `latest`. Máy chủ giữ một bản clone của repo ở `/opt/datenaow`; triển khai là `git checkout` đúng commit rồi chạy `deploy.sh`. `deploy.sh` ghi `IMAGE_TAG` vào `deploy/.env`, nên mọi lệnh `docker compose` gõ tay sau đó chạy được. | Image, file Compose, script và danh sách migration luôn cùng một commit. |
| **P78** | **Mỗi lần triển khai: sao lưu trước, rồi mới đổi phiên bản.** `deploy.sh` so migration, kéo image, chạy `backup.sh`, `up --wait`, gọi `/api/v1/health` qua địa chỉ công khai. Chỉ khi bước cuối qua, commit đó mới được ghi vào `.last-good`. | Backend tự chạy migration khi khởi động. |
| **P79** | **Quay lui.** Nếu bản mới **không có migration mới**: checkout commit cũ rồi chạy `deploy.sh`. Nếu **có**: bản cũ sẽ **không khởi động** (SQLx 0.9.1 báo `VersionMissing` khi DB có migration mà binary không biết). Khi đó sửa tiếp bằng bản mới; chỉ khôi phục từ bản sao lưu khi chấp nhận mất dữ liệu từ lúc sao lưu. `deploy.sh` so danh sách migration của commit với DB **trước khi** đổi gì: có migration mới thì dừng và đòi `--with-migrations`; DB có migration mà commit không biết thì từ chối. | Đã đọc trong mã nguồn `sqlx-core` 0.9.1, `migrate/migrator.rs:367-375`. Không bật `ignore_missing`: bản cũ chạy trên bảng mới có thể ghi sai dữ liệu. |
| **P80** | ***Sửa đổi 2027-01-01 (`docs/DECISIONS.md` #81):** giữ **21 ngày** với `--keep-within 21d --prune --max-unused 0`; dữ liệu đã xóa mất hẳn sau **tối đa 30 ngày**. Số 30 và 38 ngày ở phần còn lại của dòng này không còn đúng.* **Sao lưu hằng ngày** 03:30 giờ Việt Nam bằng systemd timer: `pg_dump -Fc` rồi thư mục ảnh, mã hóa bằng restic, đẩy ra ngoài máy chủ. **Giữ 30 ngày** (`--keep-within 30d`), cộng 7 ngày B2 giữ tệp đã ẩn: dữ liệu đã xóa biến mất hẳn sau **khoảng 38 ngày**. Khóa B2 trên máy chủ không có `deleteFiles`; lifecycle của bucket là "xóa tệp ẩn sau 7 ngày". Dump tạm trên máy chủ bị xóa ngay. Mất tối đa 24 giờ dữ liệu. | App hứa xóa ghi chú vĩnh viễn (#63). Bản sao lưu vẫn còn dữ liệu đó, nên thời gian giữ phải ngắn và phải được nói rõ trong chính sách quyền riêng tư (kế hoạch 6). [Restic qua API S3 của B2 chỉ ẩn tệp](https://restic.readthedocs.io/en/stable/030_preparing_a_new_repo.html), nên thiếu lifecycle thì dữ liệu không bao giờ mất. 7 ngày là khoảng để cứu bản sao lưu nếu máy chủ bị chiếm. **Chưa chắc:** tài liệu B2 chỉ ngụ ý là xóa theo tên chạy được khi thiếu `deleteFiles`; Task 9 thử với khóa thật, không được thì hỏi lại chủ dự án. |
| **P81** | **Thử khôi phục là điều kiện hoàn thành.** `restore-drill.sh` khôi phục bản mới nhất vào một PostgreSQL tạm, kiểm tra phiên bản migration, và từng ảnh mà DB nhắc tới phải có tệp. Chạy khi triển khai lần đầu, rồi mỗi quý. | Bản sao lưu chưa thử khôi phục thì chưa phải bản sao lưu. |
| **P82** | **Theo dõi tối thiểu.** Một dịch vụ kiểm tra bên ngoài (bạn chọn) gọi `https://APP_DOMAIN/api/v1/health` mỗi 5 phút; `backup.sh` gọi `BACKUP_PING_URL` khi xong (không bắt buộc). Không cài Prometheus hay Grafana. | Đủ biết "app sập" và "sao lưu ngừng chạy". |
| **P83** | **Máy chủ**: Ubuntu 24.04 LTS, SSH chỉ bằng khóa, tường lửa chỉ mở 22/80/443, tự cập nhật bảo mật, swap 2 GB. Chủ dự án chạy các lệnh; Claude không giữ khóa hay mật khẩu. | |
| **P84** | **Không có staging.** Job `smoke` chạy đúng hai image sẽ được đẩy lên và đúng file Compose production trên runner. Không nạp `backend/seeds/dev_*.sql` lên bản thật. | Ít người dùng, một người vận hành. |

## Global Constraints

- Không commit secret, IP máy chủ, email cá nhân hay tên miền thật nếu chủ dự án chưa đồng ý. Repo đang public.
- Không task nào tự tạo tài khoản, mua dịch vụ, nhập mật khẩu hay chạy lệnh trên máy chủ thật. Các bước đó ghi **[Chủ dự án]**.
- Bản phát triển (`docker-compose.yml`, `backend/.env.example`, `npm run e2e`) phải chạy y như cũ: `SMTP_TLS` mặc định `none`.
- `SMTP_PASSWORD` không xuất hiện trong `Debug` của `Config`, log hay lỗi. Lỗi SMTP vẫn đi qua `failure_kind` (không kèm phản hồi của máy chủ).
- Mỗi script shell: `set -euo pipefail`, qua `bash -n`, xuống dòng LF (`.gitattributes` đã có `*.sh`; Task 4 thêm `Caddyfile` và `*.yml`).
- Sau task chạm backend: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo build`, `cargo sqlx prepare --check -- --all-targets`. Sau task chạm frontend: `npm run lint`, `format:check`, `typecheck`, `npm test`, `npm run build`.
- Mỗi bước "Commit" chỉ chạy khi chủ dự án đã đồng ý. **Push và PR luôn cần duyệt riêng.** CI chỉ chạy được sau khi push, nên Task 1, 2 và 7 có điểm dừng chờ duyệt push.

## Review Focus

1. **PR từ người lạ lấy được quyền ghi hoặc secret** (P68). Task 1.
2. **Giới hạn đăng nhập hỏng sau proxy** (P73): giả `X-Forwarded-For` để vượt, hoặc mọi người chung một IP. Smoke ở Task 5, kiểm tra thật ở Task 9.
3. **Email đặt lại mật khẩu đi trần** (P74). Test unit ở Task 3.
4. **Triển khai xong không quay lui được** (P79). Task 7.
5. **Sao lưu chạy "thành công" nhưng không khôi phục được** (P81). Task 6.
6. **CSP chặn tính năng thật**: mèo, xem trước ảnh, WebSocket, định vị. Kiểm tra tay ở Task 5.
7. **Postgres hoặc backend lộ ra Internet** (P70). Smoke ở Task 5, quét cổng ở Task 9.

---

## Phiên bản và phụ thuộc

Kiểm tra ngày 2027-01-01; Task 0 kiểm tra lại. Duyệt kế hoạch là duyệt thêm các mục sau.

| Action | Tag | SHA (khớp `git ls-remote` ngày 2027-01-01) |
|---|---|---|
| `actions/checkout` | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `actions/setup-node` | v7.2.0 | `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` |
| `actions/upload-artifact` | v7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `Swatinem/rust-cache` | v2.9.3 | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |
| `docker/setup-buildx-action` | v4.4.1 | `f87e5991a6d7451dcb8d9637bfbc97413f497069` |
| `docker/build-push-action` | v7.4.0 | `c3c9e263c25d99ce0380d002d59b67737d91b0dc` |
| `actions/download-artifact` | v8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |

| Image / máy chạy | Phiên bản | Ghi chú |
|---|---|---|
| `caddy` | `2.11.9-alpine` | Mới nhất là v2.11.9 (2026-11-05). Mặc định **bỏ** `X-Forwarded-For` do client tự gửi ([tài liệu](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy)). |
| `node` (chỉ lúc build) | `24.18.0-alpine` | Trùng phiên bản Node của dự án. |
| `restic/restic` | `0.20.0` | 2026-11-19. |
| `curlimages/curl` (chỉ trong smoke test) | `8.24.0` | Hai máy khách khác IP (P73). |
| Runner | `ubuntu-24.04` | Không dùng `ubuntu-latest` (đã chuyển sang 26.04). Runner có sẵn Rust 1.100.1, nên CI chọn rõ 1.100.0. |
| `sqlx-cli` (trong CI) | 0.9.1, feature `postgres` | Đã kiểm tra bằng `cargo info`. |

Bốn tag image trên đã kiểm tra bằng `docker manifest inspect`.

**`lettre` 0.11.24** (phiên bản giữ nguyên) thêm feature `tokio1-rustls`, `ring`, `webpki-roots`. Đã đọc trong `Cargo.toml` của crate. `rustls` chưa có trong `Cargo.lock`, nên các crate gián tiếp mới gồm `rustls`, `tokio-rustls`, `ring`, `webpki-roots` và phần đi kèm. Chọn `ring` thay `aws-lc-rs` vì cùng lý do với `jsonwebtoken` (#7, §2.4): không cần CMake trên Windows. Task 3 kiểm tra lại bằng build thật.

**Biến môi trường backend mới:** `SMTP_TLS`, `SMTP_USERNAME`, `SMTP_PASSWORD`. Không biến nào bắt buộc khi phát triển.

## Bản đồ file

```text
.github/workflows/ci.yml            # P67, P68
backend/
├── Cargo.toml, Cargo.lock          # feature TLS của lettre
├── Dockerfile                      # thêm make_admin (P75)
├── .env.example                    # SMTP_TLS, SMTP_USERNAME, SMTP_PASSWORD
└── src/
    ├── config/mod.rs               # SmtpTls, kiểm tra P74
    ├── infrastructure/email.rs     # TLS, đăng nhập
    └── main.rs                     # truyền cấu hình mới
frontend/
├── Dockerfile, .dockerignore, Caddyfile   # P71-P73, P76
deploy/
├── docker-compose.yml              # P70
├── .env.example
├── smoke.sh                        # thử bản production trên máy hoặc CI
├── deploy.sh                       # P78, P79
├── backup.sh, restore-drill.sh     # P80, P81
└── systemd/datenaow-backup.{service,timer}
docs/deployment.md                  # hướng dẫn vận hành
```

---

## Task 0: Chuẩn bị (không viết code)

- [x] **Step 1:** Ghi câu trả lời O14-O21 và việc duyệt P67-P84 vào `docs/DECISIONS.md` từ #65. Nếu chọn O17 (a), thêm dòng "*Sửa đổi …*" vào spec §8, phần Hạ tầng.
- [x] **Step 2:** Tách nhánh `feat/plan-5-ci-deployment` từ `main` mới nhất (`bbd38bd`). Tài liệu kế hoạch nằm luôn trên nhánh này (`1b23ffd`), không chờ merge riêng.
- [x] **Step 3:** Chạy toàn bộ kiểm tra ở `.claude/CLAUDE.md` §15, ghi số test làm mốc. **Mốc 2027-01-01, tất cả xanh:** backend 692 unit + 495 tích hợp; frontend 666 test (ba shard 224 + 230 + 212); e2e 6.
- [x] **Step 4:** Kiểm tra lại bảng phiên bản: `git ls-remote --tags https://github.com/<owner>/<action>` cho từng action, `docker manifest inspect <image>` cho từng image. SHA hoặc tag khác thì sửa bảng trước khi dùng.
- [x] **Step 5: Commit** `docs: record plan 5 baseline`

## Task 1: CI cho backend và frontend

**Files:** tạo `.github/workflows/ci.yml`.

- [x] **Step 1:** Viết workflow:

```yaml
name: CI

on:
  pull_request:
  push:
    branches: [main]

# Code from any pull request runs here: read-only token, no secrets (P68).
permissions:
  contents: read

concurrency:
  # One group per commit on main: a queued run must not be dropped, or that
  # commit would never get images.
  group: ci-${{ github.event_name == 'pull_request' && github.ref || github.sha }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}

env:
  CARGO_TERM_COLOR: always
  RUST_VERSION: 1.100.0

jobs:
  backend:
    runs-on: ubuntu-24.04
    timeout-minutes: 45
    defaults:
      run:
        working-directory: backend
    services:
      postgres:
        image: postgres:18.7
        env:
          POSTGRES_USER: datenaow
          POSTGRES_PASSWORD: datenaow
          POSTGRES_DB: datenaow
        ports: ['5432:5432']
        options: >-
          --health-cmd "pg_isready -h 127.0.0.1 -U datenaow -d datenaow"
          --health-interval 5s --health-timeout 5s --health-retries 10
    env:
      # Throwaway database of this job. `#[sqlx::test]` creates one per test.
      DATABASE_URL: postgres://datenaow:datenaow@127.0.0.1:5432/datenaow
      # Macros read the committed .sqlx data; `prepare --check` below
      # compares that data with the real schema.
      SQLX_OFFLINE: 'true'
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - run: |
          rustup toolchain install "$RUST_VERSION" --profile minimal --component clippy,rustfmt
          rustup default "$RUST_VERSION"
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
        with:
          workspaces: backend
          # Pull requests read the cache of main but do not fill the quota.
          save-if: ${{ github.ref == 'refs/heads/main' }}
      - run: cargo fmt --check
      - run: cargo clippy --locked --all-targets --all-features -- -D warnings
      - run: cargo test --locked
      - run: cargo build --locked
      - name: Check the committed query data
        env:
          SQLX_OFFLINE: 'false'
        run: |
          cargo install sqlx-cli --version 0.9.1 --locked --no-default-features --features postgres
          cargo sqlx migrate run
          cargo sqlx prepare --check -- --all-targets

  frontend:
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    defaults:
      run:
        working-directory: frontend
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version-file: frontend/.nvmrc
          cache: npm
          cache-dependency-path: frontend/package-lock.json
      - run: npm ci
      - run: npm run lint
      - run: npm run format:check
      - run: npm run typecheck
      - run: npm run build

  frontend-test:
    runs-on: ubuntu-24.04
    timeout-minutes: 20
    strategy:
      fail-fast: false
      matrix:
        shard: [1, 2, 3]
    defaults:
      run:
        working-directory: frontend
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version-file: frontend/.nvmrc
          cache: npm
          cache-dependency-path: frontend/package-lock.json
      - run: npm ci
      - run: npm test -- --shard=${{ matrix.shard }}/3 --maxWorkers=3
```

- [x] **Step 2:** Kiểm tra cú pháp YAML trên máy, rồi chạy lại từng lệnh `run` ở máy khi có thể. Nếu tên feature `postgres` của `sqlx-cli` 0.9.1 không đúng, xem `cargo info sqlx-cli@0.9.1`.
- [x] **Step 3: Commit** `ci: check backend and frontend on every pull request`
- [ ] **Step 4: [Chờ duyệt push]** Push nhánh, mở PR nháp. Mọi job phải xanh, và số test khớp mốc ở Task 0. *(2027-01-01: PR #9 đã merge, CI xanh trên PR và trên `main`; số test chưa đối chiếu vì log cần đăng nhập GitHub.)*
- [ ] **Step 5: Chứng minh CI bắt được lỗi.** Trên một nhánh tạm, **ba commit riêng**, vì job `backend` dừng ở lệnh đỏ đầu tiên (cần duyệt push riêng; xong thì xóa nhánh):
  1. làm hỏng một test backend và một test frontend → `cargo test` và một shard `frontend-test` đỏ;
  2. sửa một câu SQL mà không chạy `prepare` → `cargo clippy` đỏ (chế độ offline không tìm thấy câu đó);
  3. thêm migration tạm đổi NOT NULL của một cột đang được `query!` đọc, sao cho test vẫn xanh → đỏ ở "Check the committed query data". Đây là ca duy nhất mà riêng bước này bắt được.

## Task 2: CI cho e2e

**Files:** sửa `.github/workflows/ci.yml`.

- [x] **Step 1:** Thêm job:

```yaml
  e2e:
    runs-on: ubuntu-24.04
    timeout-minutes: 45
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce # v7.2.0
        with:
          node-version-file: frontend/.nvmrc
          cache: npm
          cache-dependency-path: frontend/package-lock.json
      - run: |
          rustup toolchain install "$RUST_VERSION" --profile minimal
          rustup default "$RUST_VERSION"
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
        with:
          workspaces: backend
          # Pull requests read the cache of main but do not fill the quota.
          save-if: ${{ github.ref == 'refs/heads/main' }}
      - run: cp backend/.env.example backend/.env # dev-only values
      - run: docker compose up --build -d --wait
      - run: cargo build --locked --bin make_admin
        working-directory: backend
        env:
          SQLX_OFFLINE: 'true'
      - run: npm ci
        working-directory: frontend
      - run: npx playwright install --with-deps chromium
        working-directory: frontend
      - name: Wait for the backend
        run: curl --fail --silent --show-error --retry 30 --retry-delay 2 --retry-all-errors http://127.0.0.1:8080/api/v1/health
      - run: npm run e2e
        working-directory: frontend
      - if: failure()
        run: docker compose ps -a && docker compose logs --no-color
      - if: failure()
        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: playwright-report
          path: frontend/playwright-report
          retention-days: 7
```

- [x] **Step 2:** Ghi trong README: `gifts.spec.ts` đếm ngày theo giờ Việt Nam, nên lượt CI chạy đúng 00:00 giờ VN (17:00 UTC) có thể đỏ; chạy lại job.
- [x] **Step 3: Commit** `ci: run the end-to-end suite`. Kèm một sửa nhỏ trong `docker-compose.yml`: healthcheck của Postgres đi qua TCP, để backend không khởi động khi DB trống còn đang được tạo.
- [ ] **Step 4: [Chờ duyệt push]** Chạy 3 lượt liên tiếp; cả ba phải xanh. Đỏ thì tìm nguyên nhân, **không** thêm `retries`.
- [ ] **Step 5: [Chủ dự án]** Sau khi PR merge, bật các mục của P69 trên GitHub. Tên job bắt buộc: `backend`, `frontend`, `frontend-test (1)`, `(2)`, `(3)`, `e2e`, và `smoke` sau Task 5.

## Task 3: SMTP có TLS và đăng nhập

**Files:** sửa `backend/Cargo.toml`, `Cargo.lock`, `src/config/mod.rs`, `src/infrastructure/email.rs`, `src/main.rs`, `tests/common/mod.rs`, `.env.example`.

**Interfaces:**

```rust
/// How the connection to the SMTP server is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTls {
    /// Plain SMTP: Mailpit in development only.
    None,
    /// STARTTLS, required: no fallback to plain text. Usually port 587.
    StartTls,
    /// TLS from the first byte. Usually port 465.
    Implicit,
}

#[derive(Clone)]
pub struct SmtpCredentials { pub username: String, pub password: String } // Debug by hand: "***"

pub struct SmtpSettings<'a> {
    pub host: &'a str,
    pub port: u16,
    pub from: &'a str,
    pub tls: SmtpTls,
    pub credentials: Option<&'a SmtpCredentials>,
}

impl SmtpEmailSender {
    pub fn new(settings: SmtpSettings<'_>) -> anyhow::Result<Self>;
}
```

`Config` thêm `smtp_tls: SmtpTls` và `smtp_credentials: Option<SmtpCredentials>`. `SMTP_PORT` vẫn phải đặt rõ khi dùng TLS; cổng mặc định 1025 chỉ hợp với Mailpit.

- [x] **Step 1: Test trước** (`config/mod.rs`):
  - không đặt gì → `SmtpTls::None`, không có đăng nhập;
  - `starttls`, `implicit`, không phân biệt hoa thường; giá trị lạ → lỗi nêu tên `SMTP_TLS`;
  - chỉ có username, hoặc chỉ có password → lỗi;
  - có đăng nhập và `SMTP_TLS=none` → lỗi;
  - `SMTP_TLS` khác `none` mà `SMTP_HOST` không phải tên miền hợp lệ (rỗng, có khoảng trắng, có `://` hoặc `:`) → lỗi lúc khởi động. Phải tự kiểm tra: lettre chỉ phân tích tên lúc kết nối;
  - `COOKIE_SECURE=true` và `SMTP_TLS=none` → lỗi; `COOKIE_SECURE=false` thì được;
  - `format!("{config:?}")` không chứa mật khẩu SMTP.

  Các test cũ dùng `COOKIE_SECURE=true` (hoặc bỏ trống, mặc định `true`) phải thêm `SMTP_TLS=starttls`. Chỉ thêm biến, không nới điều kiện test.
- [x] **Step 2: Test trước** (`email.rs`), dùng `tokio::net::TcpListener` giả một máy chủ SMTP không quảng cáo `STARTTLS`: gửi với `SmtpTls::StartTls` phải lỗi, và máy chủ giả **không nhận được** `AUTH`, `MAIL FROM` hay nội dung thư.
- [x] **Step 3:** Chạy test, xác nhận chúng thất bại đúng lý do.
- [x] **Step 4:** Thêm feature và viết code:

```rust
let builder = match settings.tls {
    SmtpTls::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(settings.host),
    SmtpTls::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(settings.host)
        .context("failed to set up TLS for SMTP")?,
    SmtpTls::Implicit => AsyncSmtpTransport::<Tokio1Executor>::relay(settings.host)
        .context("failed to set up TLS for SMTP")?,
};
let builder = builder.port(settings.port).timeout(Some(SMTP_TIMEOUT));
let builder = match settings.credentials {
    Some(c) => builder.credentials(Credentials::new(c.username.clone(), c.password.clone())),
    None => builder,
};
```

- [x] **Step 5:** `cargo tree -i native-tls` và `cargo tree -i aws-lc-rs` không tìm thấy gì. `cargo tree -d`: ghi lại crate trùng mới, nếu có. `docker build backend` chạy được.
- [x] **Step 6:** Chạy bản dev, xin đặt lại mật khẩu, thấy thư trong Mailpit như cũ.
- [ ] **Step 7: [Chủ dự án, khi đã có tài khoản SMTP]** Chạy backend trên máy với thông tin thật trong `backend/.env`, gửi một thư đặt lại mật khẩu tới hộp thư của mình. Đây là lần đầu nhánh `implicit` và đăng nhập được thử thật; chưa làm thì ghi "chưa kiểm chứng". Phải qua trước Task 9. **Chưa kiểm chứng (2027-01-01): chưa có tài khoản SMTP.**
- [x] **Step 8:** Cập nhật `.env.example`, `.claude/CLAUDE.md` §2.4, và dòng đầu `email.rs` (đang nói TLS để lại cho kế hoạch triển khai).
- [x] **Step 9: Commit** `feat(auth): send email over TLS with SMTP credentials`

## Task 4: Hai image production

**Files:** sửa `backend/Dockerfile`, `.gitattributes`; tạo `frontend/Dockerfile`, `frontend/.dockerignore`, `frontend/Caddyfile`.

- [x] **Step 1: Backend.** Đổi cả hai lệnh build sang `--bin datenaow --bin make_admin`. Trong bước stub thêm `mkdir -p src/bin && echo 'fn main() {}' > src/bin/make_admin.rs`, và `touch` cả tệp đó ở bước build thật (nếu không, Cargo có thể giữ binary rỗng). Chép `make_admin` vào `/usr/local/bin`. Sửa chú thích cũ trong Dockerfile.
- [x] **Step 2:** Kiểm tra binary là bản thật: `docker run --rm <image> make_admin` phải in `cách dùng: make_admin <email>` và thoát với mã 1.
- [x] **Step 3: Frontend.**

```dockerfile
# syntax=docker/dockerfile:1
# The production web server: Caddy with the built frontend. Build from frontend/.
FROM node:24.18.0-alpine AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM caddy:2.11.9-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/dist /srv
```

  `.dockerignore`: `node_modules`, `dist`, `test-results`, `playwright-report`, `blob-report`, `e2e/.state.json`, `.env*`. **Không** bỏ `e2e`: `tsconfig.json` tham chiếu `tsconfig.e2e.json`, nên `tsc -b` cần thư mục này.

- [x] **Step 4: `Caddyfile`:**

```caddyfile
{
	# No access log (P76). Error logs drop what may identify a person:
	# the query (invite codes, search text), headers and addresses.
	log default {
		format filter {
			wrap json
			fields {
				request>uri query {
					replace code REDACTED
					replace q REDACTED
				}
				request>headers delete
				request>remote_ip delete
				request>client_ip delete
			}
		}
	}
	# HTTP/3 needs 443/udp, which is not published.
	servers {
		protocols h1 h2
	}
}

{$SITE_ADDRESS} {
	encode zstd gzip

	header {
		Strict-Transport-Security "max-age={$HSTS_MAX_AGE:86400}"
		Content-Security-Policy "default-src 'self'; img-src 'self' blob: data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
		X-Content-Type-Options nosniff
		Referrer-Policy same-origin
		Permissions-Policy "geolocation=(self), camera=(), microphone=(), payment=()"
		X-Robots-Tag noindex
	}
	# On its own: a removal defers the whole block it is in.
	header -Server

	# One proxy only: no `trusted_proxies`, so a client's own
	# X-Forwarded-For is never passed on (P73).
	@backend path /api/* /media/*
	handle @backend {
		reverse_proxy backend:8080
	}

	# Hashed file names: cache for good, and 404 when one is missing.
	handle /assets/* {
		root * /srv
		header Cache-Control "public, max-age=31536000, immutable"
		file_server
	}

	handle {
		root * /srv
		header Cache-Control no-cache
		try_files {path} /index.html
		file_server
	}

	# Errors made by Caddy itself (a missing asset, the backend being down).
	# JSON errors of the backend pass through untouched.
	handle_errors {
		header Cache-Control no-store
		@api path /api/*
		handle @api {
			header Content-Type application/json
			respond `{"error":{"code":"unavailable","message":"Service unavailable"}}`
		}
		handle {
			respond "{err.status_code}"
		}
	}
}
```

  Tham số query hiện có (tìm trong code ngày 2027-01-01): `code`, `q` là nhạy cảm; `page`, `scope`, `from` và các bộ lọc admin thì không. Task này tìm lại một lần nữa. Khuôn JSON lỗi phải khớp `backend/src/shared/error.rs`; thử frontend khi backend tắt.

- [x] **Step 5:** `docker run --rm -e SITE_ADDRESS=localhost <image> caddy validate --config /etc/caddy/Caddyfile` báo hợp lệ.
- [x] **Step 6: Commit** `build: add production web image and ship make_admin`

## Task 5: Compose production và smoke test

**Files:** tạo `deploy/docker-compose.yml`, `deploy/.env.example`, `deploy/smoke.sh`; sửa `ci.yml`.

- [x] **Step 1: `deploy/docker-compose.yml`:**

```yaml
# Production stack (plan 5). Development uses ../docker-compose.yml instead.
# Every value marked `:?` must be set in .env next to this file.
name: datenaow-prod

x-logging: &logging
  driver: json-file
  options: { max-size: 10m, max-file: '5' }

services:
  web:
    image: ${WEB_IMAGE:-ghcr.io/dangvu1/datenaow-web}:${IMAGE_TAG:?}
    restart: unless-stopped
    ports:
      # IPv4 only (P73): IPv6 clients would all share Docker's address.
      - '0.0.0.0:80:80'
      - '0.0.0.0:443:443'
    environment:
      SITE_ADDRESS: https://${APP_DOMAIN:?}
      HSTS_MAX_AGE: ${HSTS_MAX_AGE:-86400}
    volumes:
      - caddy-data:/data        # certificates: keep across deploys
      - caddy-config:/config
    networks: [edge]
    depends_on:
      backend: { condition: service_healthy }
    healthcheck:
      # Caddy's own admin endpoint, reachable only inside the container.
      test: ['CMD', 'wget', '-q', '-O', '/dev/null', 'http://127.0.0.1:2019/config/']
      interval: 10s
      timeout: 5s
      retries: 6
    logging: *logging

  backend:
    image: ${BACKEND_IMAGE:-ghcr.io/dangvu1/datenaow-backend}:${IMAGE_TAG:?}
    restart: unless-stopped
    stop_grace_period: 20s
    environment:
      DATABASE_URL: postgres://datenaow:${POSTGRES_PASSWORD:?}@postgres:5432/datenaow
      # Same host as SITE_ADDRESS, or the WebSocket is refused (Origin).
      APP_BASE_URL: https://${APP_DOMAIN:?}
      JWT_SECRET: ${JWT_SECRET:?}
      KEYWORD_USER_SECRET: ${KEYWORD_USER_SECRET:?}
      COOKIE_SECURE: 'true'
      TRUST_PROXY: 'true'
      SMTP_HOST: ${SMTP_HOST:?}
      SMTP_PORT: ${SMTP_PORT:?}
      SMTP_TLS: ${SMTP_TLS:?}
      SMTP_USERNAME: ${SMTP_USERNAME:?}
      SMTP_PASSWORD: ${SMTP_PASSWORD:?}
      SMTP_FROM: ${SMTP_FROM:?}
      RUST_LOG: info
    volumes:
      - uploads:/app/uploads
    networks: [edge, data]
    depends_on:
      postgres: { condition: service_healthy }
    healthcheck:
      # The image has bash but no curl. Also covers the database.
      test:
        - CMD
        - bash
        - -c
        - >-
          exec 3<>/dev/tcp/127.0.0.1/8080 &&
          printf 'GET /api/v1/health HTTP/1.0\r\n\r\n' >&3 &&
          head -n 1 <&3 | grep -q ' 200 '
      interval: 10s
      timeout: 5s
      retries: 6
      start_period: 30s
    read_only: true
    tmpfs: [/tmp]
    cap_drop: [ALL]
    security_opt: ['no-new-privileges:true']
    logging: *logging

  postgres:
    image: postgres:18.7
    restart: unless-stopped
    stop_grace_period: 60s
    environment:
      POSTGRES_USER: datenaow
      POSTGRES_PASSWORD: ${POSTGRES_PASSWORD:?}
      POSTGRES_DB: datenaow
    volumes:
      - postgres-data:/var/lib/postgresql
    networks: [data]
    healthcheck:
      test: ['CMD-SHELL', 'pg_isready -h 127.0.0.1 -U datenaow -d datenaow']
      interval: 5s
      timeout: 5s
      retries: 10
    logging: *logging

networks:
  edge:
  data:
    internal: true

volumes:
  caddy-data:
  caddy-config:
  postgres-data:
  uploads:
```

- [x] **Step 2: `deploy/.env.example`:** mọi biến ở trên, để trống phần secret, và `IMAGE_TAG=` (do `deploy.sh` điền). `APP_DOMAIN` chỉ là tên miền, không có `https://`. Ghi cách tạo: `openssl rand -hex 32` cho `POSTGRES_PASSWORD` (chỉ hex vì nằm trong URL), `JWT_SECRET`, `KEYWORD_USER_SECRET`. Giá trị có ký tự `$` hoặc `#` đặt trong nháy đơn. `POSTGRES_PASSWORD` chỉ có tác dụng lúc tạo volume lần đầu.
- [x] **Step 3: `deploy/smoke.sh`:** nhận tên hai image và tag, tự tạo file env tạm với secret ngẫu nhiên, `APP_DOMAIN=localhost`, `HSTS_MAX_AGE=0` (nếu không, trình duyệt có thể ép `http://localhost:5173` sang HTTPS), `SMTP_TLS=starttls`, `SMTP_HOST=smtp.invalid`. Đặt `COMPOSE_PROJECT_NAME=datenaow-smoke` và `COMPOSE_ENV_FILES=<file tạm>`. `trap` chỉ dọn project `datenaow-smoke`; cờ `--keep` giữ stack lại và in hai biến đó để dùng tiếp. Kiểm tra (`curl -k`):
  1. `GET /api/v1/health` → 200; `GET http://localhost/` → chuyển sang HTTPS;
  2. `GET /` và `GET /date-plans/abc` → 200 HTML, `no-cache`, đủ header của P72;
  3. `GET /assets/khong-co.js` → 404, không phải HTML, **vẫn đủ header của P72**; một tệp `/assets/*` thật → `immutable`;
  4. `GET /api/v1/khong-co` → 404 JSON; `GET /media/places/x` → 404;
  5. đăng ký một tài khoản `@example.test` → `Set-Cookie` có `Secure`, `HttpOnly`, `SameSite=Strict`;
  6. **P73, hai máy khách.** Chạy hai container `curlimages/curl` trong mạng `datenaow-smoke_edge`, gọi `https://localhost` bằng `--connect-to localhost:443:web:443 -k`. Container A đăng nhập sai 6 lần cùng một email, mỗi lần một `X-Forwarded-For` giả khác nhau: lần 6 phải là 429. Container B, **cùng email**, khác IP: phải là 401. Nếu mọi người chung một IP (thiếu `TRUST_PROXY`), B nhận 429 và smoke đỏ. Giữ A và B sống cùng lúc để Docker không cấp lại cùng một IP;
  7. bắt tay WebSocket: `Origin` đúng → 101; `Origin` lạ → bị từ chối;
  8. `docker inspect` cho thấy `HostConfig.PortBindings` của `postgres` và `backend` rỗng;
  9. `docker compose exec backend make_admin` thoát với mã 1 và in cách dùng;
  10. dừng `backend`, gọi `/api/v1/places?q=CANARYLOG&code=MEO-AAAAAA` → 502 dạng JSON. Log của `web` **phải có** dòng lỗi chứa `REDACTED`, và **không có** `CANARYLOG` hay `MEO-AAAAAA`. Không có dòng lỗi nào thì bước này là thất bại, không phải đạt.
- [x] **Step 4:** Chạy `smoke.sh` trên máy. Cổng 80/443 bận thì báo rõ rồi dừng, không tắt chương trình khác.
- [x] **Step 5: Kiểm tra tay CSP.** Chạy `smoke.sh --keep`, mở `https://localhost` (chứng chỉ nội bộ của Caddy) ở cỡ 375×812 với hai tài khoản: trang chủ có mèo, buổi hẹn cùng chọn cập nhật tức thì, định vị, admin tải và xem trước ảnh. Console không có lỗi CSP. Cần nới CSP thì ghi lý do.
- [x] **Step 6:** Thêm job `smoke` vào `ci.yml`: build hai image bằng `docker/setup-buildx-action` và `docker/build-push-action` (`load: true`; `cache-from`/`cache-to` kiểu `gha` với `scope=backend` và `scope=web` riêng, `mode=max`, nếu không hai image ghi đè cache của nhau), rồi chạy `deploy/smoke.sh`. Trên `main`, sau khi smoke xanh: `docker save` cả hai image, nén, tải lên artifact giữ 1 ngày cho job `publish`.
- [x] **Step 7: Commit** `build: add production compose stack with smoke test`

## Task 6: Sao lưu và khôi phục

**Files:** tạo `deploy/backup.sh`, `deploy/restore-drill.sh`, `deploy/systemd/datenaow-backup.service`, `.timer`.

- [ ] **Step 1: `backup.sh`:**

```bash
#!/usr/bin/env bash
# Encrypted off-site backup of the database and the place photos (P80).
set -euo pipefail
umask 077
cd "$(dirname "$0")"

uploads="${COMPOSE_PROJECT_NAME:-datenaow-prod}_uploads"
# `docker run -v` would silently create a missing volume and back up nothing.
docker volume inspect "$uploads" > /dev/null

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The exit code of pg_dump is the check that matters; whether the dump can
# really be restored is proved by restore-drill.sh only.
docker compose exec -T postgres pg_dump -U datenaow -d datenaow -Fc > "$work/db.dump"
[[ -s $work/db.dump ]]

# Tests only: a local repository directory, mounted at the same path.
extra=()
if [[ -n ${RESTIC_LOCAL_REPO:-} ]]; then
  extra=(-v "$RESTIC_LOCAL_REPO:$RESTIC_LOCAL_REPO")
fi

restic() {
  docker run --rm --env-file "${BACKUP_ENV_FILE:-.env.backup}" --hostname datenaow \
    "${extra[@]}" \
    -v "$work:/backup/db:ro" \
    -v "$uploads:/backup/uploads:ro" \
    -v datenaow-restic-cache:/root/.cache/restic \
    restic/restic:0.20.0 "$@"
}

restic backup /backup --tag datenaow
restic forget --tag datenaow --group-by host,tags --keep-within 21d --prune --max-unused 0
echo "backup finished"

# The backup is done: a failed ping is a warning, not a failed backup.
if [[ -n ${BACKUP_PING_URL:-} ]]; then
  curl --fail --silent --show-error --max-time 10 "$BACKUP_PING_URL" > /dev/null \
    || echo "WARNING: could not reach BACKUP_PING_URL" >&2
fi
```

  `.env.backup` (quyền 600, không commit): `RESTIC_REPOSITORY`, `RESTIC_PASSWORD`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`. File này do `docker run --env-file` đọc, nên **không dùng dấu nháy** quanh giá trị (khác với `.env` của Compose). Tách khỏi `.env` để backend không bao giờ thấy khóa sao lưu. `BACKUP_PING_URL` đặt trong unit systemd.

- [ ] **Step 2: `restore-drill.sh`:** lấy snapshot mới nhất vào thư mục tạm, chạy container `postgres:18.7` tạm (tên riêng, không mở cổng, không dùng volume thật), `pg_restore --exit-on-error`, rồi in: phiên bản mới nhất trong `_sqlx_migrations`, số dòng của `users`, `couples`, `places`, `date_plans`, . Kiểm tra **từng tên ảnh** DB nhắc tới có tệp trong bản sao lưu; thiếu thì báo lỗi kèm số lượng, trừ khi lần drill sau sạch (ảnh bị đổi đúng lúc sao lưu). Tệp thừa chỉ cảnh báo. So số đếm là không đủ: có thể bằng nhau dù thiếu tệp. `trap` xóa container và thư mục tạm của chính nó. Chỉ in số đếm, không in nội dung.
- [ ] **Step 3: systemd:** `OnCalendar=*-*-* 03:30:00 Asia/Ho_Chi_Minh`, `Persistent=true`; service `Type=oneshot`.
- [ ] **Step 4: Thử trên máy** với `smoke.sh --keep` (hai biến Compose mà nó in ra), `RESTIC_LOCAL_REPO` là một thư mục tạm và `BACKUP_ENV_FILE` tạm: tạo dữ liệu có ảnh, sao lưu, xóa dữ liệu, chạy drill, số đếm khớp. Thử ca lỗi: sai mật khẩu restic, `postgres` đang tắt, volume ảnh không tồn tại → script thoát khác 0 và không đẩy bản nào.
- [ ] **Step 5: Commit** `feat(deploy): add encrypted backups and a restore drill`

## Task 7: Đẩy image và script triển khai

**Files:** sửa `ci.yml`; tạo `deploy/deploy.sh`.

- [x] **Step 1:** Thêm job `publish`: `needs: [backend, frontend, frontend-test, e2e, smoke]`, `if: github.event_name == 'push' && github.ref == 'refs/heads/main'`, `permissions: { contents: read, packages: write }`. Tải artifact của `smoke` bằng `actions/download-artifact`, `docker load`, đăng nhập bằng `docker login ghcr.io --password-stdin` với `GITHUB_TOKEN`, rồi đẩy `ghcr.io/dangvu1/datenaow-{backend,web}:${{ github.sha }}`. Job này không build gì và không chạy script nào của repo. So image ID trước và sau khi tải: phải trùng với image `smoke` đã thử.
- [x] **Step 2: `deploy.sh`** (thêm `deploy/.last-good` vào `.gitignore`). Bản dưới đây là bản gốc; `deploy/deploy.sh` trong repo mới là bản đúng, đã sửa sau khi thử và review:

```bash
#!/usr/bin/env bash
# Deploys the checked-out commit (P77-P79):
#   git fetch origin && git checkout --detach <commit> && ./deploy/deploy.sh
# Pass --with-migrations when it asks for it.
set -euo pipefail
# A failed query inside $(...) must stop the script, never look like an empty
# database: that would skip the backup.
shopt -s inherit_errexit
cd "$(dirname "$0")"
export LC_ALL=C

confirmed=${1:-}
[[ -z $(git status --porcelain) ]] || { echo "the checkout has local changes" >&2; exit 2; }
tag=$(git rev-parse HEAD)
last_good=$(cat .last-good 2> /dev/null || true)
# For this script's own compose calls; written to .env right before `up`.
export IMAGE_TAG=$tag

sql() {
  docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 -Atc "$1"
}
# Migration versions a commit ships, and those the database has.
shipped() {
  git -C .. ls-tree --name-only "$1" backend/migrations/ | sed -E 's#.*/([0-9]+)_.*#\1#' | sort
}
applied() {
  local exists
  exists=$(sql "SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
  case $exists in
    t) sql 'SELECT version FROM _sqlx_migrations' | sort ;;
    f) ;;
    *) echo "unexpected answer from the database: $exists" >&2; return 1 ;;
  esac
}
rollback_hint() {
  local now
  if [[ -z $last_good ]]; then
    echo "There is no earlier good version."
  elif ! now=$(applied); then
    echo "Could not read the migrations: check the database before any rollback."
  elif [[ -z $(comm -13 <(shipped "$last_good") <(echo "$now") | sed '/^$/d') ]]; then
    echo "Rollback possible: git checkout --detach $last_good && ./deploy/deploy.sh"
  else
    echo "NO rollback to $last_good: the database has newer migrations. Fix forward (docs/deployment.md)."
  fi
}

if [[ -z ${SKIP_PULL:-} ]]; then # set in local tests only
  docker compose pull
fi
docker compose up -d --wait postgres

before=$(applied)
unknown=$(comm -13 <(shipped "$tag") <(echo "$before") | sed '/^$/d')
if [[ -n $unknown ]]; then
  echo "REFUSED: the database has migrations this commit does not know; it would not start:" >&2
  echo "$unknown" >&2
  exit 3
fi
if [[ -n $before ]]; then
  new=$(comm -23 <(shipped "$tag") <(echo "$before"))
  if [[ -n $new && $confirmed != --with-migrations ]]; then
    echo "This commit adds migrations. Afterwards the running version cannot be restored:" >&2
    echo "$new" >&2
    echo "Nothing was changed. Run again with --with-migrations to go on." >&2
    exit 4
  fi
  ./backup.sh
fi

# So that every later `docker compose ...` typed by hand works.
sed -i "s/^IMAGE_TAG=.*/IMAGE_TAG=$tag/" .env
grep -qx "IMAGE_TAG=$tag" .env

if ! docker compose up -d --wait --wait-timeout 180; then
  docker compose logs --no-color --tail 50 backend >&2
  echo "FAILED to start $tag." >&2
  rollback_hint >&2
  exit 1
fi

base_url=$(docker compose exec -T backend printenv APP_BASE_URL)
if ! curl --fail --silent --show-error --retry 20 --retry-delay 6 --retry-all-errors \
  "$base_url/api/v1/health"; then
  echo "The containers run, but $base_url does not answer: check DNS, the firewall and" >&2
  echo "the certificate (docker compose logs web). $tag is NOT recorded as good." >&2
  rollback_hint >&2
  exit 1
fi
echo

echo "$tag" > .last-good
echo "deployed $tag (previous good version: ${last_good:-none})"
```

- [x] **Step 3: Thử trên máy**, trong một bản clone tạm với `deploy/.env` riêng, `COMPOSE_PROJECT_NAME=datenaow-deploytest`, `APP_DOMAIN=localhost`, `SKIP_PULL=1`, kho restic cục bộ. Image build tại chỗ, gắn tag là SHA commit thử. `CURL_CA_BUNDLE` trỏ tới CA gốc lấy từ volume `/data/caddy/pki/authorities/local/root.crt`; **không** thêm `-k` vào script. Các ca:
  1. lần đầu (DB trống): chạy được, không đòi sao lưu;
  2. A rồi B, không có migration mới, rồi quay lại A: được;
  3. C có thêm một migration thử: dừng với mã 4, không container nào đổi; thêm `--with-migrations` thì chạy;
  4. từ C quay lại B: bị từ chối với mã 3, app vẫn chạy bản C;
  5. D có migration nhưng backend không khởi động: thoát mã 1, in đúng "NO rollback", `.last-good` vẫn là bản trước;
  6. truy vấn DB thất bại (ví dụ đổi tên role trong clone): script dừng **trước khi** đổi gì, không coi là lần đầu;
  7. sau mỗi ca, `docker compose ps` và `docker compose exec backend make_admin` gõ tay chạy được.

  Migration thử và các commit thử chỉ nằm trong clone tạm.
- [x] **Step 4: Commit** `feat(deploy): add the deploy script` và `ci: publish the tested images`
- [x] **Step 5: [Chờ duyệt push và merge]** (xong 2027-01-01: PR #16, `f001a5c`; `publish` xanh, hai package đọc được khi chưa đăng nhập) Sau khi merge: job `publish` xanh. **[Chủ dự án]** đặt hai package ở chế độ public (O14 (a)). Kiểm tra từ máy chưa đăng nhập GHCR: `docker manifest inspect` chạy được.

## Task 8: Hướng dẫn vận hành

**Files:** tạo `docs/deployment.md`; sửa `README.md`, lộ trình, `.claude/CLAUDE.md` §0.2, §2.3, §2.4.

- [ ] **Step 1:** Viết `docs/deployment.md` (tiếng Anh), mỗi mục là lệnh chạy được kèm kết quả mong đợi:
  1. **Chuẩn bị:** VPS, tên miền, SMTP, kho sao lưu, trình quản lý mật khẩu.
  2. **DNS:** bản ghi A; không AAAA; không proxy của Cloudflare; SPF, DKIM, DMARC theo hướng dẫn của nhà cung cấp SMTP.
  3. **Máy chủ (P83):** người dùng thường, khóa SSH, tắt đăng nhập bằng mật khẩu **sau khi đã thử khóa ở cửa sổ thứ hai**, `ufw`, `unattended-upgrades`, swap, Docker từ kho chính thức. Ghi rõ: cổng do Docker mở không đi qua `ufw`, nên chỉ `web` được có `ports`.
  4. **Cài đặt:** `git clone` repo vào `/opt/datenaow`, tạo `deploy/.env` và `deploy/.env.backup` quyền 600. Tạo bucket B2 riêng tư với lifecycle **xóa tệp ẩn sau 7 ngày**, và khóa chỉ cho bucket đó, không có `deleteFiles`. `restic init`, bật timer. **Mất `RESTIC_PASSWORD` là mất mọi bản sao lưu**: lưu ở ngoài máy chủ.
  5. **Triển khai, quay lui** (P78, P79), cấp admin (P75), xem log.
  6. **Khôi phục thật** từng bước, kể cả sang máy chủ mới. Thư mục ảnh khôi phục sang volume mới phải `chown -R 10001`. Có cảnh báo: thao tác này ghi đè dữ liệu hiện tại. Kèm cách lấy lại tệp B2 đã bị ẩn trong 7 ngày.
  7. **Xoay secret:** `JWT_SECRET` (mọi access token hết hiệu lực, app tự làm mới), `KEYWORD_USER_SECRET` (kèm `TRUNCATE unrecognized_keywords CASCADE`), mật khẩu DB (`ALTER ROLE` trước rồi mới đổi `.env`), SMTP, khóa sao lưu.
  8. **Việc định kỳ:** hằng tháng cập nhật máy chủ và xem cảnh báo Dependabot; hằng quý chạy `restore-drill.sh`.
- [ ] **Step 2:** Một subagent `reviewer` đọc như người chưa từng triển khai và chỉ ra bước thiếu.
- [ ] **Step 3: Commit** `docs: add the deployment guide`

## Task 9: Triển khai lần đầu (Phần 2)

**Điều kiện (`docs/DECISIONS.md` #80):** luật sư đã trả lời các câu hỏi của kế hoạch 6 (O30), vì hạn nộp hồ sơ 60 ngày có thể tính từ người dùng thật đầu tiên.

Cần O15, O16, O18, O19 đã có. Chủ dự án chạy lệnh trên máy chủ; Claude hướng dẫn và đọc kết quả. Không dán secret vào chat.

- [ ] **Step 1: [Chủ dự án]** Làm theo `docs/deployment.md` mục 1-4.
- [ ] **Step 2: [Chủ dự án]** Checkout commit của `main`, chạy `./deploy/deploy.sh`, tạo tài khoản, `make_admin`.
- [ ] **Step 3: Kiểm tra từ bên ngoài:**
  - HTTPS hợp lệ, HTTP chuyển sang HTTPS;
  - quét cổng của chính máy chủ này: chỉ 22, 80, 443 mở;
  - email đặt lại mật khẩu đến hộp thư Gmail thật, không vào spam, SPF/DKIM/DMARC `pass`; link dùng được một lần;
  - **P73:** đăng nhập sai 5 lần từ mạng nhà rồi thử cùng email từ 4G: mạng nhà bị chặn, 4G thì không;
  - hai điện thoại thật (Android và iPhone): liên kết, buổi hẹn cùng chọn cập nhật tức thì, định vị, mèo.
- [ ] **Step 4:** `systemctl start datenaow-backup`, rồi `restore-drill.sh` trên máy chủ. Drill sạch. Kiểm tra khóa B2: `forget --prune` chạy được khi không có `deleteFiles`, tệp cũ chuyển sang trạng thái ẩn, và lifecycle đã đặt. Không chạy được thì dừng, hỏi chủ dự án.
- [ ] **Step 5:** Khởi động lại máy chủ: app tự chạy lại, timer còn bật.
- [ ] **Step 6: [Chủ dự án]** Nhập địa điểm và ý tưởng quà thật. Không nạp `dev_*.sql`.
- [ ] **Step 7:** Sau 2 tuần ổn định: `HSTS_MAX_AGE=31536000` trong `deploy/.env`, rồi `docker compose up -d web`.

## Task 10: Kiểm tra toàn bộ và review

Chạy sau Task 8 cho Phần 1; sau Task 9 thì bổ sung phần còn lại.

- [ ] **Step 1:** Toàn bộ kiểm tra §15, e2e, `smoke.sh`.
- [ ] **Step 2:** `code-reviewer` review cả nhánh, tập trung "Review Focus". Sửa rồi chạy lại.
- [ ] **Step 3:** Tìm trong diff: secret, tên miền, IP, email cá nhân.
- [ ] **Step 4:** Cập nhật `.claude/CLAUDE.md` §0.2. Báo cáo theo `CLAUDE.md` toàn cục §14, nói rõ phần nào chưa kiểm chứng trên máy chủ thật.

**Xong khi:** PR có lỗi bị CI chặn; `smoke.sh` xanh trên CI; image của `main` có trên GHCR; và (Phần 2) app chạy ở tên miền thật, email đến nơi, giới hạn đăng nhập theo IP thật, một lần khôi phục đã thành công.

---

## Phụ lục A: Dữ liệu cá nhân

**Đây là thông tin tra cứu, không phải tư vấn pháp lý.** Nguồn là bản dịch tiếng Anh không chính thức và bài tóm tắt của bên thứ ba; chưa đọc bản tiếng Việt chính thức. Một kết quả tìm kiếm có nhắc nghị định sửa đổi "392/2026/ND-CP", chưa kiểm tra.

- [Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15](https://vanban.chinhphu.vn/?pageid=27160&docid=214590&classid=1&typegroupid=3) có hiệu lực từ 2026-01-01. Nghị định 356/2025/NĐ-CP [thay Nghị định 13/2023](https://www.vietnam-briefing.com/news/vietnam-personal-data-protection-regulation-decree-356.html/).
- **Đồng ý (Điều 9)** phải tự nguyện, rõ ràng, theo từng mục đích và lưu lại được. Im lặng không phải đồng ý.
- **Vị trí lấy từ dịch vụ định vị** được xếp là dữ liệu nhạy cảm (Nghị định 356, Điều 4, theo nguồn thứ cấp). App có dùng định vị.
- **Chuyển dữ liệu ra nước ngoài (Điều 20):** hồ sơ đánh giá tác động trong 60 ngày từ lần chuyển đầu tiên. VPS, kho sao lưu hoặc dịch vụ email ở nước ngoài **có vẻ** thuộc phạm vi này (suy luận).
- **Miễn trừ cho doanh nghiệp nhỏ (Điều 38)** có vẻ **không áp dụng** khi trực tiếp xử lý dữ liệu nhạy cảm, và không nhắc tới Điều 20.
- **Chưa biết:** luật áp dụng thế nào cho một cá nhân tự vận hành app.

Cần hỏi người có chuyên môn trước khi mở rộng người dùng; nên hỏi trước cả khi chọn nơi đặt máy chủ (O15).

**Khoảng trống trong app** (đã tìm trong code ngày 2027-01-01): không có trang chính sách, không có bước đồng ý lúc đăng ký, không có chức năng xóa tài khoản hay tải dữ liệu. "Về người ấy" còn chứa dữ liệu của **người thứ ba** chưa dùng app.

**Đề xuất kế hoạch 6**, trước khi mở rộng người dùng: trang chính sách, đồng ý khi đăng ký, tự xóa tài khoản, nói rõ thời hạn giữ bản sao lưu (tối đa 30 ngày, #81). Trong lúc chạy thử, yêu cầu xóa được làm tay bằng SQL, có sao lưu trước; `docs/deployment.md` **không** kèm lệnh này cho tới khi có người kiểm tra thứ tự khóa ngoại.

## Phụ lục B: Việc cố ý để lại cho sau

- Object storage, nhiều instance, CDN, triển khai không gián đoạn.
- Staging, Prometheus/Grafana, gom log tập trung.
- Vai trò PostgreSQL riêng không phải superuser cho backend. Hiện `POSTGRES_USER` là superuser của DB; rủi ro giảm nhờ mạng `internal` và truy vấn có tham số, nhưng nên tách khi có dịp.
- IPv6 tới tận container (P73).
- Nợ kỹ thuật của kế hoạch 3 (Phụ lục B kế hoạch 4).
- Từ điển "vài trăm từ khóa" (spec §7.2): nội dung do chủ dự án soạn.
