<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Trova qualsiasi file del tuo PC non appena ne scrivi il nome.</b> Gratuito, piccolo, senza pubblicità e senza Internet. Per Windows 10 e 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Versione iniziale: ci sono ancora molti bug.** Le correzioni sono in arrivo. Noto finora: su Windows 10, una sottile linea chiara e un’ombra irregolare agli angoli arrotondati della finestra.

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
**Italiano** ·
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
  <img src="../screenshot-light.png" alt="FileWisp che mostra i risultati di una ricerca">
</picture>

## Come scaricarlo

1. Apri la [pagina di download](https://github.com/beatdz/FileWisp/releases/latest) e prendi il file adatto al tuo PC:

   | Il tuo PC | Il file finisce con |
   |---|---|
   | Quasi tutti i PC (Intel o AMD) | `windows-x64.zip` |
   | PC vecchio con Windows a 32 bit | `windows-x86.zip` |
   | PC con un chip Snapdragon o un altro chip ARM | `windows-arm64.zip` |

2. Apri il file zip e fai doppio clic su **FileWisp**.
3. Scegli la lingua, poi **Installa** o **Esegui una volta**. Windows ti chiede di confermare.

> [!WARNING]
> **FileWisp non ha ancora la firma del codice**, perché un certificato di firma costa. Windows potrebbe mostrare
> «Windows ha protetto il tuo PC». Continua solo se hai scaricato il file dalla pagina qui sopra: scegli **Ulteriori
> informazioni** e poi **Esegui comunque**. Anche alcuni antivirus potrebbero lamentarsi. Come controllare quello che hai
> scaricato: [Controlla il file](../../README.md#check-the-file).

## Come si usa

- **Scrivi una parte del nome.** I risultati appaiono subito. Accenti e maiuscole non contano, in nessuna lingua.
- **Fai clic su un’icona** per vedere solo cartelle, immagini, video, audio, documenti, file compressi o programmi.
- **Fai doppio clic** su un file per aprirlo. **Fai clic con il pulsante destro** per tutto il resto, come in Esplora file.
- **Tema chiaro o scuro, 91 lingue e tutto il resto** si trovano nel pulsante **⋯**.
- **Se chiudi la finestra**, FileWisp resta pronto vicino all’orologio. Per chiuderlo del tutto, scegli **Esci**.

## È sicuro?

- Legge solo il nome, la dimensione e la data dei tuoi file. Non guarda mai cosa contengono.
- Non usa mai Internet e non ci sono account, tracciamento né pubblicità.
- Non tocca mai i tuoi file di sua iniziativa. Vengono spostati o modificati solo quando lo fai tu; prima di eliminare
  chiede conferma e il file va nel Cestino.
- Per rimuoverlo, scegli **Disinstalla** nelle Impostazioni di Windows. I tuoi file restano come sono.

## Fatto da un’IA, senza nasconderlo

FileWisp è un prodotto fatto da un’IA. L’idea è di [beatdz](https://github.com/beatdz), che usa il programma e ha detto
all’IA cosa creare. L’IA, Claude di Anthropic (tramite Claude Code), ha scritto il programma in Rust, insieme ai test, a
questi testi e a tutte le traduzioni. beatdz ha provato il programma e ha dato le indicazioni. Non dare per scontato che
una persona abbia controllato ogni riga di codice, né che dei madrelingua abbiano controllato le traduzioni. Le
correzioni sono benvenute.

<!-- facts -->
**Anche questa pagina GitHub e questo README li ha scritti l’IA.** Con le parole di beatdz, la parte umana del lavoro è stata “ngồi chơi xơi nước”. Letteralmente “starsene seduti a oziare e bere acqua”, è un modo di dire vietnamita per chi non lavora affatto eppure mangia e gode dei benefici. Di solito è ironico e prende in giro pigri e scrocconi.

<table>
<tr><td>Modello di IA</td><td>Claude Opus 5.6. Agenti ausiliari con Claude Sonnet 5.6 hanno fatto la maggior parte delle traduzioni</td></tr>
<tr><td>Livello di impegno (effort)</td><td><code>xhigh</code>, per tutto il lavoro</td></tr>
<tr><td>Inizio</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Fine (versione 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Tempo impiegato</td><td>circa 2 h 37 min, dalla prima richiesta a questa versione</td></tr>
<tr><td>Costo</td><td>circa 91 USD di utilizzo dell’IA ai prezzi pubblici dell’API di Anthropic, calcolati dal registro della sessione. È una stima, non una fattura</td></tr>
</table>
<!-- /facts -->

**L’idea viene da [Everything](https://www.voidtools.com) di voidtools**, il programma che ha dimostrato quanto può essere
veloce la ricerca dei file. Il desiderio era avere qualcosa di più veloce, più leggero e migliore. Questo è l’obiettivo,
non il risultato di un test: FileWisp è nuovo, non è stato misurato a confronto con Everything, ed Everything sa fare
molte cose che FileWisp non sa fare. FileWisp non contiene codice di Everything e non ha alcun legame con voidtools.

<!-- thanks -->
**Grazie a [Everything](https://www.voidtools.com) di voidtools** per l’idea e per un prodotto molto valido. Vale davvero la pena provare Everything prima di usare FileWisp. Per fare una donazione, [donate a voidtools](https://www.voidtools.com/donate/) invece che a FileWisp.

<!-- star -->
E grazie a [beatdz](https://github.com/beatdz) per la primissima stella. Sì, è proprio l’account a cui appartiene questo progetto. 😄

## Altro

La sintassi di ricerca, i limiti, la sicurezza, la compilazione dal codice sorgente e la licenza si trovano nel
[README in inglese](../../README.md#for-technical-users). FileWisp è gratuito per qualsiasi uso, con licenza MIT o
Unlicense.
