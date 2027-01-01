<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Znajdź każdy plik na komputerze, gdy tylko zaczniesz wpisywać jego nazwę.</b> Mały, darmowy program bez reklam i bez internetu. Dla Windows 10 i 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Wczesna wersja: ma jeszcze wiele błędów.** Poprawki są w przygotowaniu. Znane do tej pory: w Windows 10 cienka jasna linia i nierówny cień przy zaokrąglonych rogach okna.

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
**Polski** ·
[Türkçe](README.tr.md) ·
[العربية](README.ar.md) ·
[فارسی](README.fa.md) ·
[हिन्दी](README.hi.md) ·
[বাংলা](README.bn.md) ·
[Bahasa Indonesia](README.id.md) ·
[ไทย](README.th.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../screenshot-dark.png">
  <img src="../screenshot-light.png" alt="FileWisp pokazuje wyniki wyszukiwania">
</picture>

## Jak pobrać

1. Otwórz [stronę pobierania](https://github.com/beatdz/FileWisp/releases/latest) i pobierz plik dla swojego komputera:

   | Twój komputer | Nazwa pliku kończy się na |
   |---|---|
   | Prawie każdy komputer (Intel lub AMD) | `windows-x64.zip` |
   | Stary komputer z 32-bitowym systemem Windows | `windows-x86.zip` |
   | Komputer z procesorem Snapdragon lub innym ARM | `windows-arm64.zip` |

2. Otwórz plik zip i kliknij dwukrotnie **FileWisp**.
3. Wybierz język, a potem **Zainstaluj** albo **Uruchom raz**. Windows poprosi Cię o potwierdzenie.

> [!WARNING]
> **FileWisp nie ma jeszcze podpisu cyfrowego**, ponieważ certyfikat do podpisywania kosztuje. Windows może pokazać okno
> „System Windows ochronił ten komputer”. Idź dalej tylko wtedy, gdy plik pochodzi ze strony podanej wyżej:
> wybierz **Więcej informacji**, a potem **Uruchom mimo to**.
> Niektóre programy antywirusowe też mogą ostrzegać. Jak sprawdzić pobrany plik: [Sprawdzanie pliku](../../README.md#check-the-file).

## Jak używać

- **Wpisz część nazwy.** Wyniki pojawiają się od razu. Wielkość liter i znaki nad literami nie mają znaczenia, w żadnym języku.
- **Kliknij ikonę**, aby zobaczyć tylko foldery, obrazy, wideo, muzykę, dokumenty, archiwa lub programy.
- **Kliknij plik dwukrotnie**, aby go otworzyć. **Prawy przycisk myszy** daje całą resztę, jak w Eksploratorze.
- **Jasny lub ciemny motyw, 91 języków i cała reszta** kryją się pod przyciskiem **⋯**.
- **Po zamknięciu okna** FileWisp czeka w gotowości obok zegara. Aby całkiem go wyłączyć, wybierz **Zakończ**.

## Czy to bezpieczne?

- Program odczytuje tylko nazwy, rozmiary i daty Twoich plików. Nigdy nie zagląda do ich zawartości.
- Nigdy nie korzysta z internetu: nie ma w nim kont, śledzenia ani reklam.
- Nigdy sam nie rusza Twoich plików. Są przenoszone lub zmieniane tylko wtedy, gdy Ty to robisz, a przed usunięciem program pyta o zgodę i przenosi plik do Kosza.
- Aby usunąć program, wybierz **Odinstaluj** w Ustawieniach systemu Windows. Twoje pliki pozostaną bez zmian.

## Program zrobiła sztuczna inteligencja i nie jest to ukrywane

FileWisp to produkt stworzony przez sztuczną inteligencję. Pomysł należy do użytkownika [beatdz](https://github.com/beatdz), który mówił sztucznej inteligencji, co ma zbudować. Sztuczna inteligencja Claude firmy Anthropic (przez Claude Code) napisała program w języku Rust, a także testy, te teksty i wszystkie tłumaczenia. Użytkownik wypróbowywał program i dawał wskazówki. Nie zakładaj, że człowiek sprawdził każdą linijkę kodu ani że tłumaczenia sprawdziły osoby, dla których to język ojczysty. Poprawki są mile widziane.

<!-- facts -->
**Nawet tę stronę GitHub i ten plik README napisała sztuczna inteligencja.** Ludzką część pracy beatdz opisuje słowami “ngồi chơi xơi nước”. Dosłownie „siedzieć bezczynnie i popijać wodę”: to wietnamski idiom o kimś, kto w ogóle nie pracuje, a mimo to ma co jeść i korzysta z efektów. Zwykle mówi się tak kpiąco o leniach i darmozjadach.

<table>
<tr><td>Model AI</td><td>Claude Opus 5.6. Większość tłumaczeń wykonali pomocniczy agenci korzystający z Claude Sonnet 5.6</td></tr>
<tr><td>Ustawienie effort</td><td><code>xhigh</code>, dla całej pracy</td></tr>
<tr><td>Początek</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Koniec (wersja 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Czas pracy</td><td>około 2 godz. 37 min, od pierwszego polecenia do tego wydania</td></tr>
<tr><td>Koszt</td><td>około 91 USD za użycie AI według publicznych cen API firmy Anthropic, obliczone na podstawie dziennika sesji. To szacunek, a nie rachunek</td></tr>
</table>
<!-- /facts -->

**Pomysł pochodzi od programu [Everything](https://www.voidtools.com) od voidtools**, który pokazał, jak szybkie może być wyszukiwanie plików. Chodziło o to, by powstało coś szybszego, lżejszego i lepszego. To cel, a nie wynik testów: FileWisp jest nowy, nie porównano go z Everything w pomiarach, a Everything potrafi wiele rzeczy, których FileWisp nie potrafi. FileWisp nie zawiera kodu z Everything i nie ma żadnego związku z voidtools.

<!-- thanks -->
**Dziękujemy [Everything](https://www.voidtools.com) od voidtools** za pomysł i za bardzo dobry produkt. Naprawdę warto wypróbować Everything, zanim zaczniesz używać FileWisp. Aby przekazać darowiznę, [wesprzyj voidtools](https://www.voidtools.com/donate/) zamiast FileWisp.

<!-- star -->
Dziękujemy też [beatdz](https://github.com/beatdz) za pierwszą gwiazdkę. Tak, to samo konto, do którego należy ten projekt. 😄

## Więcej informacji

Składnia wyszukiwania, ograniczenia, bezpieczeństwo, budowanie ze źródeł i licencja są opisane w [angielskim pliku README](../../README.md#for-technical-users). Z FileWisp można korzystać za darmo w dowolnym celu, na licencji MIT lub Unlicense.
