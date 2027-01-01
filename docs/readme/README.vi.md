<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Gõ tên là thấy ngay file trên máy.</b> Miễn phí, gọn nhẹ, không quảng cáo, không dùng mạng. Dành cho Windows 10 và 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Bản đầu tiên, còn nhiều lỗi.** Đang sửa tiếp. Lỗi đã biết: trên Windows 10, góc bo của cửa sổ có vạch sáng mảnh và bóng đổ không đều.

[English](../../README.md) ·
**Tiếng Việt** ·
[简体中文](README.zh-Hans.md) ·
[繁體中文](README.zh-Hant.md) ·
[日本語](README.ja.md) ·
[한국어](README.ko.md) ·
[Español](README.es.md) ·
[Português (Brasil)](README.pt-BR.md) ·
[Français](README.fr.md) ·
[Deutsch](README.de.md) ·
[Italiano](README.it.md) ·
[Русский](README.ru.md) ·
[Українська](README.uk.md) ·
[Polski](README.pl.md) ·
[Türkçe](README.tr.md) ·
[العربية](README.ar.md) ·
[فارسی](README.fa.md) ·
[हिन्दी](README.hi.md) ·
[বাংলা](README.bn.md) ·
[Bahasa Indonesia](README.id.md) ·
[ไทย](README.th.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../screenshot-dark.png">
  <img src="../screenshot-light.png" alt="FileWisp đang hiện kết quả tìm kiếm">
</picture>

## Tải về

1. Mở [trang tải về](https://github.com/beatdz/FileWisp/releases/latest) rồi tải file hợp với máy của bạn:

   | Máy của bạn | Tên file kết thúc bằng |
   |---|---|
   | Hầu hết máy tính (Intel hoặc AMD) | `windows-x64.zip` |
   | Máy cũ dùng Windows 32-bit | `windows-x86.zip` |
   | Máy dùng chip Snapdragon hoặc chip ARM khác | `windows-arm64.zip` |

2. Mở file zip vừa tải, rồi bấm đúp vào **FileWisp**.
3. Chọn ngôn ngữ, sau đó chọn **Cài vào máy** hoặc **Chạy một lần**. Windows sẽ hỏi để bạn xác nhận.

> [!WARNING]
> **FileWisp chưa được ký số (code signing)**, vì chứng chỉ ký số phải mất tiền mua. Windows có thể hiện dòng
> "Windows protected your PC". Chỉ làm tiếp nếu bạn đã tải file từ đúng trang ở trên: bấm **More info** (Thông tin
> thêm), rồi bấm **Run anyway** (Vẫn chạy).
> Một số phần mềm diệt virus cũng có thể cảnh báo. Cách kiểm tra file đã tải: [Kiểm tra file](../../README.md#check-the-file).

## Cách dùng

- **Gõ một phần tên file.** Kết quả hiện ra ngay. Không cần gõ dấu, không cần phân biệt chữ hoa chữ thường, ngôn ngữ nào cũng vậy.
- **Bấm vào biểu tượng** để chỉ xem thư mục, ảnh, video, âm thanh, tài liệu, file nén hoặc chương trình.
- **Bấm đúp** để mở file. **Bấm chuột phải** để làm những việc khác, giống như trong File Explorer.
- **Giao diện sáng hoặc tối, 91 ngôn ngữ và các tùy chọn khác** nằm trong nút **⋯**.
- **Đóng cửa sổ** thì FileWisp vẫn chờ sẵn cạnh đồng hồ. Muốn tắt hẳn, hãy chọn **Thoát**.

## Có an toàn không?

- FileWisp chỉ đọc tên, dung lượng và ngày tháng của các file. Không bao giờ xem nội dung bên trong.
- Không bao giờ dùng mạng, không cần tài khoản, không theo dõi, không quảng cáo.
- Không tự ý đụng vào file của bạn. File chỉ bị di chuyển hay thay đổi khi chính bạn làm. Khi xóa, FileWisp hỏi trước rồi đưa file vào Thùng Rác.
- Muốn gỡ, hãy gỡ FileWisp trong Cài đặt của Windows rồi chọn **Gỡ khỏi máy**. File của bạn vẫn còn nguyên.

## Làm bằng AI, và không giấu

FileWisp là sản phẩm do AI làm ra. Một người dùng, [beatdz](https://github.com/beatdz), đưa ra ý tưởng và bảo AI cần
làm những gì. AI ở đây là Claude của Anthropic (qua Claude Code), đã viết chương trình bằng Rust, cùng các bài kiểm
thử, những dòng chữ này và tất cả bản dịch. Người dùng đã thử ứng dụng và đưa ra chỉ dẫn. Đừng nghĩ rằng đã có người
kiểm tra từng dòng code, hay người bản xứ đã kiểm tra các bản dịch. Rất mong bạn góp ý để sửa.

<!-- facts -->
**Đến cả trang GitHub này và README này cũng do AI viết.** Còn beatdz, theo đúng lời của chính mình, chỉ “ngồi chơi xơi nước” thôi.

<table>
<tr><td>Mô hình AI</td><td>Claude Opus 5.6. Phần lớn việc dịch do các trợ lý phụ chạy Claude Sonnet 5.6 làm</td></tr>
<tr><td>Mức effort</td><td><code>xhigh</code>, cho toàn bộ công việc</td></tr>
<tr><td>Bắt đầu</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Kết thúc (bản 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Thời gian làm</td><td>khoảng 2 giờ 37 phút, từ yêu cầu đầu tiên đến bản phát hành này</td></tr>
<tr><td>Chi phí</td><td>khoảng 91 USD tiền dùng AI, quy đổi theo giá API công khai của Anthropic từ nhật ký phiên làm việc. Đây là ước tính, không phải hoá đơn</td></tr>
</table>
<!-- /facts -->

**Ý tưởng đến từ [Everything](https://www.voidtools.com) của voidtools**, phần mềm đã cho thấy việc tìm file có thể nhanh
đến mức nào. Mong muốn là làm ra một thứ nhanh hơn, nhẹ hơn và tốt hơn. Đó là mục tiêu, không phải kết quả đo được:
FileWisp còn mới, chưa được đo so sánh với Everything, và Everything làm được nhiều việc mà FileWisp không làm được.
FileWisp không chứa đoạn code nào của Everything và không liên quan gì đến voidtools.

<!-- thanks -->
**Xin cảm ơn [Everything](https://www.voidtools.com) của voidtools** vì ý tưởng và vì một sản phẩm rất tốt. Everything rất đáng để bạn trải nghiệm trước khi dùng FileWisp. Nếu bạn muốn donate (ủng hộ tiền), hãy [donate cho voidtools](https://www.voidtools.com/donate/) thay vì cho FileWisp nhé.

<!-- star -->
Và cảm ơn [beatdz](https://github.com/beatdz) đã tặng ngôi sao đầu tiên. Vâng, chính là chủ dự án này tự tặng đấy. 😄

## Xem thêm

Cú pháp tìm kiếm, các giới hạn, bảo mật, cách tự build từ mã nguồn và giấy phép có trong
[README tiếng Anh](../../README.md#for-technical-users). FileWisp được dùng tự do cho mọi mục đích, theo giấy phép MIT
hoặc Unlicense.
