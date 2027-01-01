<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>输入文件名，立刻找到电脑里的任何文件。</b> 免费、小巧、没有广告、不联网。适用于 Windows 10 和 11。</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **这是早期版本，仍有许多错误。** 正在继续修复。目前已知：在 Windows 10 上，窗口圆角处有一条细亮线，阴影也不均匀。

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
**简体中文** ·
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
  <img src="../screenshot-light.png" alt="FileWisp 正在显示搜索结果">
</picture>

## 下载

1. 打开[下载页面](https://github.com/beatdz/FileWisp/releases/latest)，下载适合你电脑的文件：

   | 你的电脑 | 文件名结尾 |
   |---|---|
   | 几乎所有电脑（Intel 或 AMD） | `windows-x64.zip` |
   | 使用 32 位 Windows 的旧电脑 | `windows-x86.zip` |
   | 使用 Snapdragon 或其他 ARM 芯片的电脑 | `windows-arm64.zip` |

2. 打开下载的 zip 文件，双击 **FileWisp**。
3. 选择你的语言，然后选择**安装**或**运行一次**。Windows 会请你确认。

> [!WARNING]
> **FileWisp 还没有代码签名**，因为签名证书要花钱。Windows 可能会显示“Windows 已保护你的电脑”。
> 只有当文件是从上面的页面下载的，才可以继续：点击**更多信息**，再点击**仍要运行**。
> 有些杀毒软件也可能报警。如何检查下载的文件：[检查文件](../../README.md#check-the-file)。

## 使用方法

- **输入名称的一部分。** 结果马上出现。任何语言都不区分大小写，也不用管重音符号。
- **点击图标**，可以只看文件夹、图片、视频、音频、文档、压缩包或程序。
- **双击**打开文件。其他操作请**右键单击**，和在文件资源管理器里一样。
- **浅色或深色主题、91 种语言以及其他设置**都在 **⋯** 按钮里。
- **关闭窗口**后，FileWisp 仍在时钟旁边待命。要完全关闭，请选择**退出**。

## 安全吗？

- 它只读取文件的名称、大小和日期，绝不查看文件里的内容。
- 它从不使用互联网，不用账户，不跟踪，没有广告。
- 它不会擅自动你的文件。只有你自己操作时，文件才会移动或改变。删除前会先询问，删掉的文件进入回收站。
- 要卸载，请在 Windows 的“设置”中选择**卸载**。你自己的文件原样保留。

## 由 AI 制作，毫不隐瞒

FileWisp 是一款由 AI 制作的产品。用户 [beatdz](https://github.com/beatdz) 提出想法，并告诉 AI 要做什么。
这个 AI 是 Anthropic 的 Claude（通过 Claude Code），它用 Rust 编写了程序，还有测试、这些文字和所有翻译。
用户试用了软件并给出指示。请不要以为每一行代码都有人检查过，也不要以为翻译经过了母语者校对。欢迎指正。

<!-- facts -->
**就连这个 GitHub 页面和这份 README 也是 AI 写的。** 至于人的那部分工作，beatdz 自己的说法是 “ngồi chơi xơi nước”。这句越南语俗语字面意思是“闲坐着喝水”，指什么活都不干，却照样有吃有享。它通常带有讽刺意味，用来挖苦懒人和吃闲饭的人。

<table>
<tr><td>AI 模型</td><td>Claude Opus 5.6。大部分翻译由运行 Claude Sonnet 5.6 的辅助代理完成</td></tr>
<tr><td>Effort 设置</td><td><code>xhigh</code>，全部工作均使用此设置</td></tr>
<tr><td>开始</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>完成（0.0.1 版）</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>用时</td><td>约 2 小时 37 分钟，从第一个要求到本次发布</td></tr>
<tr><td>费用</td><td>约 91 美元的 AI 用量，根据会话日志按 Anthropic 公开的 API 价格折算。这是估算，不是账单</td></tr>
</table>
<!-- /facts -->

**创意来自 voidtools 的 [Everything](https://www.voidtools.com)**，这款软件让人看到文件搜索可以有多快。
当初的愿望是做出更快、更轻、更好的工具。这只是目标，不是测试结果：FileWisp 是一款新软件，没有和 Everything
做过对比测试，而且 Everything 能做很多 FileWisp 做不到的事。FileWisp 不包含任何来自 Everything 的代码，
和 voidtools 没有任何关系。

<!-- thanks -->
**感谢 voidtools 的 [Everything](https://www.voidtools.com)** 带来的灵感，它也是一款非常出色的产品。在使用 FileWisp 之前，很值得先体验一下 Everything。如果你想捐款，请[捐给 voidtools](https://www.voidtools.com/donate/)，而不是 FileWisp。

<!-- star -->
还要感谢 [beatdz](https://github.com/beatdz) 点亮了第一颗星。没错，就是本项目的主人自己点的。😄

## 更多

搜索语法、限制、安全、从源代码构建以及许可证，请看[英文 README](../../README.md#for-technical-users)。
FileWisp 可以免费用于任何用途，采用 MIT 或 Unlicense 许可。
