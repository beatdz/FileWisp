<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Bilgisayarınızdaki herhangi bir dosyayı, adını yazar yazmaz bulun.</b> Ücretsiz, küçük, reklamsız, internetsiz. Windows 10 ve 11 için.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Erken sürüm: hâlâ çok sayıda hata var.** Düzeltmeler sürüyor. Şimdiye kadar bilinen: Windows 10’da pencerenin yuvarlak köşelerinde ince, açık renkli bir çizgi ve düzensiz bir gölge.

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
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
**Türkçe** ·
[العربية](README.ar.md) ·
[فارسی](README.fa.md) ·
[हिन्दी](README.hi.md) ·
[বাংলা](README.bn.md) ·
[Bahasa Indonesia](README.id.md) ·
[ไทย](README.th.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../screenshot-dark.png">
  <img src="../screenshot-light.png" alt="Arama sonuçlarını gösteren FileWisp">
</picture>

## Nasıl edinilir

1. [İndirme sayfasını](https://github.com/beatdz/FileWisp/releases/latest) açın ve bilgisayarınıza uygun dosyayı alın:

   | Bilgisayarınız | Dosya adının sonu |
   |---|---|
   | Hemen hemen her bilgisayar (Intel veya AMD) | `windows-x64.zip` |
   | 32 bit Windows kullanan eski bilgisayar | `windows-x86.zip` |
   | Snapdragon ya da başka bir ARM işlemcili bilgisayar | `windows-arm64.zip` |

2. Zip dosyasını açın ve **FileWisp**'e çift tıklayın.
3. Dilinizi seçin, ardından **Yükle** veya **Bir kez çalıştır** seçeneğine tıklayın. Windows sizden onay ister.

> [!WARNING]
> **FileWisp henüz kod imzalı değil**, çünkü imza sertifikası paralı. Windows, "Windows protected your PC"
> (yani "Windows bilgisayarınızı korudu") uyarısını gösterebilir. Yalnızca dosyayı yukarıdaki sayfadan indirdiyseniz devam edin:
> önce "More info" (Ek bilgi), sonra "Run anyway" (Yine de çalıştır) seçeneğine tıklayın.
> Bazı antivirüs programları da uyarı verebilir. İndirdiğiniz dosyayı nasıl kontrol edeceğiniz burada: [Dosyayı kontrol edin](../../README.md#check-the-file).

## Nasıl kullanılır

- **Adın bir bölümünü yazın.** Sonuçlar anında görünür. Hangi dilde olursa olsun, harf üstü işaretler ve büyük/küçük harf fark etmez.
- **Bir simgeye tıklayarak** yalnızca klasörleri, resimleri, videoları, ses dosyalarını, belgeleri, arşivleri veya programları görün.
- Bir dosyayı açmak için **çift tıklayın**. Diğer her şey için, Dosya Gezgini'nde olduğu gibi **sağ tıklayın**.
- **Açık ya da koyu tema, 91 dil ve diğer her şey** **⋯** düğmesinde.
- **Pencereyi kapattığınızda** FileWisp saatin yanında hazır bekler. Tamamen durdurmak için **Çıkış**'ı seçin.

## Güvenli mi?

- Yalnızca dosyalarınızın adlarını, boyutlarını ve tarihlerini okur. İçlerine asla bakmaz.
- İnterneti hiç kullanmaz; hesap açmak gerekmez, takip ve reklam yoktur.
- Dosyalarınıza kendiliğinden asla dokunmaz. Dosyalar yalnızca siz istediğinizde taşınır veya değişir; silmeden önce size sorar ve silinen dosya Geri Dönüşüm Kutusu'na gider.
- Programı kaldırmak için Windows Ayarları'nda **Kaldır**'ı seçin. Kendi dosyalarınız olduğu gibi kalır.

## Yapay zekâ yaptı, bunu saklamıyoruz

FileWisp, yapay zekâ tarafından yapılmış bir üründür. Fikir bir kullanıcıya, [beatdz](https://github.com/beatdz) adlı kullanıcıya ait; yapay zekâya ne yapması gerektiğini de bu kullanıcı söyledi. Yapay zekâ, yani Anthropic'in Claude'u (Claude Code aracılığıyla), programı Rust diliyle yazdı; testleri, bu metinleri ve bütün çevirileri de o hazırladı. Kullanıcı uygulamayı denedi ve yön verdi. Kodun her satırını bir insanın kontrol ettiğini ya da çevirileri ana dili o olan kişilerin gözden geçirdiğini varsaymayın. Düzeltmeleriniz memnuniyetle karşılanır.

<!-- facts -->
**Bu GitHub sayfasını ve bu README dosyasını bile yapay zekâ yazdı.** İşin insana düşen kısmını beatdz şöyle anlatıyor: “ngồi chơi xơi nước”. Kelimesi kelimesine “boş boş oturup su içmek” demek olan bu Vietnamca deyim, hiç çalışmadığı hâlde yiyip içen ve nimetlerden yararlanan kişiyi anlatır. Genellikle tembellerle ve hazıra konanlarla alay etmek için söylenir.

<table>
<tr><td>Yapay zekâ modeli</td><td>Claude Opus 5.6. Çevirilerin çoğunu Claude Sonnet 5.6 kullanan yardımcı ajanlar yaptı</td></tr>
<tr><td>Effort ayarı</td><td><code>xhigh</code>, işin tamamında</td></tr>
<tr><td>Başlangıç</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Bitiş (sürüm 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Harcanan süre</td><td>ilk istekten bu sürüme kadar yaklaşık 2 sa 37 dk</td></tr>
<tr><td>Maliyet</td><td>oturum kaydından, Anthropic’in herkese açık API fiyatlarıyla hesaplanan yaklaşık 91 ABD doları yapay zekâ kullanımı. Bu bir tahmindir, fatura değildir</td></tr>
</table>
<!-- /facts -->

**Fikir, voidtools'un [Everything](https://www.voidtools.com) programından geliyor**; dosya aramanın ne kadar hızlı olabileceğini gösteren program oydu. İstek, daha hızlı, daha hafif ve daha iyi bir şey yapmaktı. Bu bir hedeftir, test sonucu değil: FileWisp yeni bir program, Everything ile karşılaştırmalı olarak ölçülmedi ve Everything, FileWisp'in yapamadığı pek çok şeyi yapabiliyor. FileWisp, Everything'den hiçbir kod içermez ve voidtools ile hiçbir bağlantısı yoktur.

<!-- thanks -->
**voidtools’un [Everything](https://www.voidtools.com) programına teşekkürler:** hem fikir için hem de çok iyi bir ürün olduğu için. FileWisp’i kullanmadan önce Everything’i denemeye kesinlikle değer. Bağış yapmak isterseniz lütfen FileWisp yerine [voidtools’a bağış yapın](https://www.voidtools.com/donate/).

<!-- star -->
İlk yıldız için [beatdz](https://github.com/beatdz) hesabına da teşekkürler. Evet, bu projenin sahibi olan hesabın ta kendisi. 😄

## Daha fazlası

Arama yazım kuralları, sınırlar, güvenlik, kaynak koddan derleme ve lisans bilgileri [İngilizce README](../../README.md#for-technical-users) dosyasındadır. FileWisp, MIT ya da Unlicense lisansıyla her türlü kullanım için ücretsizdir.
