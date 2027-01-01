<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Temukan file apa pun di PC begitu Anda mengetik namanya.</b> Gratis, kecil, tanpa iklan, tanpa internet. Untuk Windows 10 dan 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Versi awal: masih banyak bug.** Perbaikan sedang dikerjakan. Yang sudah diketahui: di Windows 10, ada garis terang tipis dan bayangan yang tidak rata di sudut bulat jendela.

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
[Türkçe](README.tr.md) ·
[العربية](README.ar.md) ·
[فارسی](README.fa.md) ·
[हिन्दी](README.hi.md) ·
[বাংলা](README.bn.md) ·
**Bahasa Indonesia** ·
[ไทย](README.th.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../screenshot-dark.png">
  <img src="../screenshot-light.png" alt="FileWisp menampilkan hasil pencarian">
</picture>

## Unduh

1. Buka [halaman unduhan](https://github.com/beatdz/FileWisp/releases/latest), lalu ambil file yang cocok untuk PC Anda:

   | PC Anda | Nama file berakhiran |
   |---|---|
   | Hampir semua PC (Intel atau AMD) | `windows-x64.zip` |
   | PC lama dengan Windows 32-bit | `windows-x86.zip` |
   | PC dengan chip Snapdragon atau ARM lainnya | `windows-arm64.zip` |

2. Buka file zip, lalu klik dua kali **FileWisp**.
3. Pilih bahasa Anda, lalu pilih **Instal** atau **Jalankan sekali**. Windows akan meminta konfirmasi Anda.

> [!WARNING]
> **FileWisp belum memiliki tanda tangan digital (code signing)**, karena sertifikatnya berbayar. Windows mungkin
> menampilkan "Windows protected your PC". Lanjutkan hanya jika Anda mengunduh file dari halaman di atas: pilih
> **More info** (Info selengkapnya), lalu **Run anyway** (Tetap jalankan).
> Sebagian antivirus mungkin juga memberi peringatan. Cara memeriksa unduhan Anda: [Periksa file](../../README.md#check-the-file).

## Cara pakai

- **Ketik sebagian nama file.** Hasil langsung muncul. Aksen dan huruf besar/kecil tidak berpengaruh, dalam bahasa apa pun.
- **Klik ikon** untuk melihat folder, gambar, video, audio, dokumen, arsip, atau program saja.
- **Klik dua kali** untuk membuka file. **Klik kanan** untuk tindakan lainnya, seperti di File Explorer.
- **Tema terang atau gelap, 91 bahasa, dan pengaturan lainnya** ada di tombol **⋯**.
- **Menutup jendela** membuat FileWisp tetap siaga di dekat jam. Untuk menghentikannya sepenuhnya, pilih **Keluar**.

## Apakah aman?

- FileWisp hanya membaca nama, ukuran, dan tanggal file Anda. Isinya tidak pernah dilihat.
- Tidak pernah memakai internet, tanpa akun, tanpa pelacakan, tanpa iklan.
- Tidak pernah menyentuh file Anda atas kemauannya sendiri. File hanya dipindahkan atau diubah jika Anda yang
  melakukannya. Sebelum menghapus, FileWisp bertanya dulu, lalu memindahkan file ke Keranjang Sampah.
- Untuk menghapus FileWisp, pilih **Hapus instalan** di Pengaturan Windows. File Anda tetap utuh.

## Dibuat oleh AI, dan tidak disembunyikan

FileWisp adalah produk buatan AI. Seorang pengguna, [beatdz](https://github.com/beatdz), punya idenya dan memberi tahu
AI apa yang harus dibuat. AI tersebut, Claude dari Anthropic (lewat Claude Code), menulis program ini dengan Rust,
beserta pengujian, teks-teks ini, dan semua terjemahan. Pengguna mencoba aplikasinya dan memberi arahan. Jangan
menganggap sudah ada orang yang memeriksa setiap baris kode, atau penutur asli sudah memeriksa terjemahannya. Koreksi
dari Anda sangat diterima.

<!-- facts -->
**Bahkan halaman GitHub ini dan README ini pun ditulis oleh AI.** Untuk bagian manusianya, beatdz menyebutnya “ngồi chơi xơi nước”. Secara harfiah “duduk-duduk santai sambil minum air”, ini ungkapan Vietnam untuk orang yang tidak bekerja sama sekali tetapi tetap makan dan ikut menikmati hasilnya. Biasanya bernada sindiran bagi orang malas dan orang yang hanya menumpang hidup.

<table>
<tr><td>Model AI</td><td>Claude Opus 5.6. Sebagian besar terjemahan dikerjakan agen pembantu dengan Claude Sonnet 5.6</td></tr>
<tr><td>Setelan effort</td><td><code>xhigh</code>, untuk seluruh pekerjaan</td></tr>
<tr><td>Mulai</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Selesai (versi 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Waktu pengerjaan</td><td>sekitar 2 jam 37 menit, dari permintaan pertama sampai rilis ini</td></tr>
<tr><td>Biaya</td><td>sekitar 91 dolar AS pemakaian AI menurut harga API publik Anthropic, dihitung dari log sesi. Ini perkiraan, bukan tagihan</td></tr>
</table>
<!-- /facts -->

**Idenya berasal dari [Everything](https://www.voidtools.com) buatan voidtools**, program yang menunjukkan betapa cepatnya
pencarian file bisa dilakukan. Keinginannya adalah membuat sesuatu yang lebih cepat, lebih ringan, dan lebih baik. Itu
tujuan, bukan hasil uji: FileWisp masih baru, belum pernah diukur perbandingannya dengan Everything, dan Everything bisa
melakukan banyak hal yang tidak bisa dilakukan FileWisp. FileWisp tidak memuat kode apa pun dari Everything dan tidak
berhubungan dengan voidtools.

<!-- thanks -->
**Terima kasih kepada [Everything](https://www.voidtools.com) dari voidtools** atas idenya dan atas produk yang sangat bagus. Everything sangat layak dicoba sebelum Anda memakai FileWisp. Jika ingin berdonasi, silakan [berdonasi ke voidtools](https://www.voidtools.com/donate/), bukan ke FileWisp.

<!-- star -->
Terima kasih juga kepada [beatdz](https://github.com/beatdz) atas bintang pertamanya. Ya, itu memang akun pemilik proyek ini. 😄

## Selengkapnya

Sintaks pencarian, batasan, keamanan, cara membangun dari kode sumber, dan lisensi ada di
[README bahasa Inggris](../../README.md#for-technical-users). FileWisp bebas dipakai untuk keperluan apa pun, dengan
lisensi MIT atau Unlicense.
