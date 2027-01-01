<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>輸入檔名，立刻找到電腦裡的任何檔案。</b> 免費、小巧、沒有廣告、不連網路。適用於 Windows 10 和 11。</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **這是早期版本，仍有許多錯誤。** 正在繼續修正。目前已知：在 Windows 10 上，視窗圓角處有一條細亮線，陰影也不均勻。

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
[简体中文](README.zh-Hans.md) ·
**繁體中文** ·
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
  <img src="../screenshot-light.png" alt="FileWisp 正在顯示搜尋結果">
</picture>

## 下載

1. 開啟[下載頁面](https://github.com/beatdz/FileWisp/releases/latest)，下載適合您電腦的檔案：

   | 您的電腦 | 檔名結尾 |
   |---|---|
   | 幾乎所有電腦（Intel 或 AMD） | `windows-x64.zip` |
   | 使用 32 位元 Windows 的舊電腦 | `windows-x86.zip` |
   | 使用 Snapdragon 或其他 ARM 晶片的電腦 | `windows-arm64.zip` |

2. 開啟下載的 zip 檔，按兩下 **FileWisp**。
3. 選擇您的語言，再選擇**安裝**或**執行一次**。Windows 會請您確認。

> [!WARNING]
> **FileWisp 還沒有程式碼簽章**，因為簽章憑證需要付費。Windows 可能會顯示「Windows 已保護您的電腦」。
> 只有當檔案是從上面的頁面下載的，才可以繼續：按一下**其他資訊**，再按**仍要執行**。
> 有些防毒軟體也可能發出警告。如何檢查下載的檔案：[檢查檔案](../../README.md#check-the-file)。

## 使用方法

- **輸入名稱的一部分。** 結果立刻出現。任何語言都不分大小寫，也不用理會重音符號。
- **按一下圖示**，可以只看資料夾、圖片、影片、音訊、文件、壓縮檔或程式。
- **按兩下**開啟檔案。其他操作請**按右鍵**，就像在檔案總管一樣。
- **淺色或深色主題、91 種語言和其他設定**都在 **⋯** 按鈕裡。
- **關閉視窗**後，FileWisp 仍在時鐘旁待命。要完全關閉，請選擇**結束**。

## 安全嗎？

- 它只讀取檔案的名稱、大小和日期，絕不查看檔案裡面的內容。
- 它絕不使用網際網路，不需要帳戶，不追蹤，沒有廣告。
- 它不會自行更動您的檔案。只有在您自己操作時，檔案才會移動或變更。刪除前會先詢問，刪掉的檔案會進資源回收筒。
- 要移除，請在 Windows 的「設定」中選擇**解除安裝**。您自己的檔案維持原樣。

## 由 AI 製作，毫不隱瞞

FileWisp 是由 AI 製作的產品。使用者 [beatdz](https://github.com/beatdz) 提出構想，並告訴 AI 要做什麼。
這個 AI 是 Anthropic 的 Claude（透過 Claude Code），它用 Rust 寫出程式，以及測試、這些文字和所有翻譯。
使用者試用了程式並給予指示。請不要以為每一行程式碼都有人檢查過，也不要以為翻譯經過母語人士校對。歡迎指正。

<!-- facts -->
**就連這個 GitHub 頁面和這份 README 也是 AI 寫的。** 至於人的那部分工作，beatdz 自己的說法是 “ngồi chơi xơi nước”。這句越南語俗語字面意思是「閒坐著喝水」，指什麼事都不做，卻照樣有吃有享。它通常帶有諷刺意味，用來挖苦懶人和吃閒飯的人。

<table>
<tr><td>AI 模型</td><td>Claude Opus 5.6。大部分翻譯由執行 Claude Sonnet 5.6 的輔助代理完成</td></tr>
<tr><td>Effort 設定</td><td><code>xhigh</code>，全部工作皆使用此設定</td></tr>
<tr><td>開始</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>完成（0.0.1 版）</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>花費時間</td><td>約 2 小時 37 分鐘，從第一個要求到這次發行</td></tr>
<tr><td>費用</td><td>約 91 美元的 AI 用量，依工作階段記錄按 Anthropic 公開的 API 價格換算。這是估算，不是帳單</td></tr>
</table>
<!-- /facts -->

**構想來自 voidtools 的 [Everything](https://www.voidtools.com)**，這套軟體讓人看到檔案搜尋可以有多快。
當初的期望是做出更快、更輕、更好的工具。這只是目標，不是測試結果：FileWisp 是新軟體，還沒有和 Everything
做過比較測試，而且 Everything 能做到許多 FileWisp 做不到的事。FileWisp 不含任何來自 Everything 的程式碼，
和 voidtools 沒有任何關係。

<!-- thanks -->
**感謝 voidtools 的 [Everything](https://www.voidtools.com)** 帶來的靈感，它也是一款非常出色的產品。在使用 FileWisp 之前，很值得先體驗一下 Everything。如果你想捐款，請[捐給 voidtools](https://www.voidtools.com/donate/)，而不是 FileWisp。

<!-- star -->
也要感謝 [beatdz](https://github.com/beatdz) 點亮了第一顆星。沒錯，就是本專案的主人自己點的。😄

## 更多

搜尋語法、限制、安全性、從原始碼建置以及授權條款，請看[英文版 README](../../README.md#for-technical-users)。
FileWisp 可以免費用於任何用途，採用 MIT 或 Unlicense 授權。
