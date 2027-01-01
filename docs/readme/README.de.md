<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Finden Sie jede Datei auf Ihrem PC, sobald Sie ihren Namen tippen.</b> Kostenlos, klein, ohne Werbung und ohne Internet. Für Windows 10 und 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Frühe Version: Sie enthält noch viele Fehler.** Korrekturen sind in Arbeit. Bisher bekannt: unter Windows 10 eine dünne helle Linie und ein ungleichmäßiger Schatten an den abgerundeten Fensterecken.

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
[简体中文](README.zh-Hans.md) ·
[繁體中文](README.zh-Hant.md) ·
[日本語](README.ja.md) ·
[한국어](README.ko.md) ·
[Español](README.es.md) ·
[Português (Brasil)](README.pt-BR.md) ·
[Français](README.fr.md) ·
**Deutsch** ·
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
  <img src="../screenshot-light.png" alt="FileWisp mit Suchergebnissen">
</picture>

## Herunterladen

1. Öffnen Sie die [Download-Seite](https://github.com/beatdz/FileWisp/releases/latest) und laden Sie die Datei für Ihren PC herunter:

   | Ihr PC | Dateiname endet auf |
   |---|---|
   | Fast jeder PC (Intel oder AMD) | `windows-x64.zip` |
   | Älterer PC mit 32-Bit-Windows | `windows-x86.zip` |
   | PC mit Snapdragon oder einem anderen ARM-Chip | `windows-arm64.zip` |

2. Öffnen Sie die ZIP-Datei und doppelklicken Sie auf **FileWisp**.
3. Wählen Sie Ihre Sprache und dann **Installieren** oder **Einmal ausführen**. Windows bittet Sie um Bestätigung.

> [!WARNING]
> **FileWisp ist noch nicht digital signiert**, weil ein Signaturzertifikat Geld kostet. Vielleicht zeigt Windows
> „Der Computer wurde durch Windows geschützt“ an. Machen Sie nur weiter, wenn Sie die Datei von der oben genannten
> Seite heruntergeladen haben: Wählen Sie **Weitere Informationen** und dann **Trotzdem ausführen**. Auch manche
> Virenschutzprogramme können sich melden. So prüfen Sie Ihren Download: [Datei prüfen](../../README.md#check-the-file).

## Benutzen

- **Tippen Sie einen Teil des Namens.** Die Ergebnisse erscheinen sofort. Akzente und Groß-/Kleinschreibung spielen keine Rolle, in keiner Sprache.
- **Klicken Sie auf ein Symbol**, um nur Ordner, Bilder, Videos, Audiodateien, Dokumente, Archive oder Programme zu sehen.
- **Doppelklicken** Sie auf eine Datei, um sie zu öffnen. Ein **Rechtsklick** zeigt alles Weitere, wie im Explorer.
- **Hell oder dunkel, 91 Sprachen und alles Übrige** finden Sie hinter der Schaltfläche **⋯**.
- **Wenn Sie das Fenster schließen**, bleibt FileWisp neben der Uhr bereit. Um es ganz zu beenden, wählen Sie **Beenden**.

## Ist das sicher?

- Es liest nur Name, Größe und Datum Ihrer Dateien. Es schaut nie hinein.
- Es nutzt nie das Internet, und es gibt kein Konto, kein Tracking und keine Werbung.
- Es fasst Ihre Dateien nie von sich aus an. Sie werden nur verschoben oder geändert, wenn Sie das tun; vor dem Löschen
  wird nachgefragt, und die Datei kommt in den Papierkorb.
- Zum Entfernen wählen Sie in den Windows-Einstellungen **Deinstallieren**. Ihre eigenen Dateien bleiben, wie sie sind.

## Von einer KI gemacht, und das ganz offen

FileWisp ist ein Produkt, das von einer KI gemacht wurde. Die Idee hatte jemand, der das Programm selbst nutzt:
[beatdz](https://github.com/beatdz). Von dort kam auch die Vorgabe, was die KI bauen soll. Die KI, Claude von Anthropic
(über Claude Code), hat das Programm in Rust geschrieben, zusammen mit den Tests, diesen Texten und allen Übersetzungen.
beatdz hat das Programm ausprobiert und die Richtung vorgegeben. Gehen Sie nicht davon aus, dass ein Mensch jede
Codezeile geprüft hat oder dass Muttersprachler die Übersetzungen geprüft haben. Korrekturen sind willkommen.

<!-- facts -->
**Sogar diese GitHub-Seite und dieses README hat die KI geschrieben.** Den menschlichen Teil der Arbeit beschreibt beatdz so: “ngồi chơi xơi nước”. Wörtlich „herumsitzen und Wasser trinken“, ist das eine vietnamesische Redewendung für jemanden, der gar nicht arbeitet und trotzdem versorgt wird und mitgenießt. Sie ist meist spöttisch gemeint und zielt auf Faulenzer und Schmarotzer.

<table>
<tr><td>KI-Modell</td><td>Claude Opus 5.6. Den größten Teil der Übersetzungen haben Hilfsagenten mit Claude Sonnet 5.6 gemacht</td></tr>
<tr><td>Effort-Einstellung</td><td><code>xhigh</code>, für die gesamte Arbeit</td></tr>
<tr><td>Beginn</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Ende (Version 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Zeitaufwand</td><td>etwa 2 Std. 37 Min., von der ersten Anfrage bis zu dieser Version</td></tr>
<tr><td>Kosten</td><td>etwa 91 US-Dollar KI-Nutzung zu den öffentlichen API-Preisen von Anthropic, berechnet aus dem Sitzungsprotokoll. Das ist eine Schätzung, keine Rechnung</td></tr>
</table>
<!-- /facts -->

**Die Idee stammt von [Everything](https://www.voidtools.com) von voidtools**, dem Programm, das gezeigt hat, wie schnell
eine Dateisuche sein kann. Gewünscht war etwas Schnelleres, Leichteres und Besseres. Das ist das Ziel, kein
Testergebnis: FileWisp ist neu, wurde nicht im Vergleich mit Everything gemessen, und Everything kann vieles, was
FileWisp nicht kann. FileWisp enthält keinen Code von Everything und hat nichts mit voidtools zu tun.

<!-- thanks -->
**Danke an [Everything](https://www.voidtools.com) von voidtools** für die Idee und für ein sehr gutes Produkt. Es lohnt sich sehr, Everything auszuprobieren, bevor Sie FileWisp verwenden. Wenn Sie spenden möchten, [spenden Sie bitte an voidtools](https://www.voidtools.com/donate/) statt an FileWisp.

<!-- star -->
Und danke an [beatdz](https://github.com/beatdz) für den allerersten Stern. Ja, das ist genau das Konto, dem dieses Projekt gehört. 😄

## Mehr

Suchsyntax, Grenzen, Sicherheit, das Kompilieren aus dem Quellcode und die Lizenz finden Sie in der
[englischen README](../../README.md#for-technical-users). FileWisp darf für jeden Zweck kostenlos genutzt werden, unter
der MIT-Lizenz oder der Unlicense.
