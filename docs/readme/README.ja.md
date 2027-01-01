<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>名前を入力した瞬間に、PC の中のファイルが見つかります。</b> 無料で軽く、広告もインターネット接続もありません。Windows 10 と 11 に対応しています。</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **初期バージョンのため、まだ多くの不具合があります。** 修正を続けています。確認済みの不具合：Windows 10 で、ウィンドウの丸い角に細い明るい線が出て、影も不自然になります。

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
[简体中文](README.zh-Hans.md) ·
[繁體中文](README.zh-Hant.md) ·
**日本語** ·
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
  <img src="../screenshot-light.png" alt="検索結果を表示している FileWisp">
</picture>

## 入手方法

1. [ダウンロード ページ](https://github.com/beatdz/FileWisp/releases/latest)を開き、お使いの PC に合うファイルをダウンロードします。

   | お使いの PC | ファイル名の末尾 |
   |---|---|
   | ほとんどの PC (Intel または AMD) | `windows-x64.zip` |
   | 32 ビット版 Windows の古い PC | `windows-x86.zip` |
   | Snapdragon などの ARM チップを搭載した PC | `windows-arm64.zip` |

2. zip ファイルを開き、**FileWisp** をダブルクリックします。
3. 言語を選んでから、**インストール**か**一度だけ実行**を選びます。Windows の確認画面が表示されます。

> [!WARNING]
> **FileWisp にはまだコード署名がありません**。署名用の証明書にはお金がかかるためです。
> 「Windows によって PC が保護されました」と表示されることがあります。上のページからダウンロードしたファイルの場合だけ、
> 先に進んでください。**詳細情報**を押してから、**実行**を押します。
> ウイルス対策ソフトが警告を出すこともあります。ダウンロードしたファイルの確認方法: [ファイルを確認する](../../README.md#check-the-file)

## 使い方

- **名前の一部を入力します。** 結果はすぐに表示されます。どの言語でも、大文字と小文字やアクセント記号の違いは気にしなくて大丈夫です。
- **アイコンをクリックする**と、フォルダー、画像、ビデオ、音声、文書、圧縮ファイル、アプリだけを表示できます。
- **ダブルクリック**でファイルを開きます。そのほかの操作は、エクスプローラーと同じように**右クリック**で行います。
- **ライトとダークの切り替え、91 の言語、そのほかの設定**は **⋯** ボタンの中にあります。
- **ウィンドウを閉じても**、FileWisp は時計の近くで待機します。完全に止めるには、**終了**を選びます。

## 安全ですか?

- 読み取るのはファイルの名前、サイズ、日付だけです。中身を見ることはありません。
- インターネットは一切使いません。アカウントも追跡も広告もありません。
- 勝手にファイルを操作することはありません。移動や変更が起こるのは、あなたが操作したときだけです。削除するときは先に確認し、ごみ箱に移します。
- FileWisp を取り除くには、Windows の「設定」で**アンインストール**を選びます。あなたのファイルはそのまま残ります。

## AI が作りました。隠しません

FileWisp は AI が作った製品です。ユーザーの [beatdz](https://github.com/beatdz) がアイデアを出し、何を作るかを AI に伝えました。
その AI は Anthropic の Claude (Claude Code を使用) で、プログラムを Rust で書き、テスト、この文章、すべての翻訳も作りました。
ユーザーはアプリを試して指示を出しました。コードの全行を人が確認した、翻訳をネイティブ スピーカーが確認した、とは考えないでください。
修正のご指摘を歓迎します。

<!-- facts -->
**この GitHub ページも、この README も AI が書きました。** 人間の担当について、beatdz 本人の言葉は “ngồi chơi xơi nước”。直訳は「のんきに座って水を飲む」。まったく働かないのに、食べるに困らず恩恵も受けることを指すベトナム語の慣用句で、ふつうは怠け者やただ飯食いを皮肉って使います。

<table>
<tr><td>AI モデル</td><td>Claude Opus 5.6。翻訳の大部分は Claude Sonnet 5.6 で動く補助エージェントが担当</td></tr>
<tr><td>Effort 設定</td><td><code>xhigh</code>、すべての作業で使用</td></tr>
<tr><td>開始</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>完了（バージョン 0.0.1）</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>かかった時間</td><td>約 2 時間 37 分（最初の依頼からこのリリースまで）</td></tr>
<tr><td>費用</td><td>AI の利用量は約 91 米ドル。セッションの記録から Anthropic の公開 API 価格で換算した推定額で、請求額ではありません</td></tr>
</table>
<!-- /facts -->

**アイデアのもとは、voidtools の [Everything](https://www.voidtools.com) です**。ファイル検索がどれほど速くできるかを示したソフトです。
目指したのは、より速く、より軽く、より良いものでした。ただし、これは目標であって測定結果ではありません。FileWisp は新しいソフトで、
Everything との比較測定はしていません。また、Everything には FileWisp にできないことがたくさんあります。FileWisp には
Everything のコードは一切含まれておらず、voidtools とは何の関係もありません。

<!-- thanks -->
**voidtools の [Everything](https://www.voidtools.com) に感謝します。** アイデアをもらっただけでなく、製品としてもとても優れています。FileWisp を使う前に、ぜひ一度 Everything を試してみてください。寄付をお考えの場合は、FileWisp ではなく [voidtools に寄付](https://www.voidtools.com/donate/)してください。

<!-- star -->
そして、最初のスターを付けてくれた [beatdz](https://github.com/beatdz) にも感謝します。はい、このプロジェクトの持ち主本人です。😄

## くわしく

検索の書き方、制限事項、セキュリティ、ソースからのビルド方法、ライセンスは
[英語版の README](../../README.md#for-technical-users) にあります。FileWisp は MIT または Unlicense のもとで、どんな用途にも自由に使えます。
