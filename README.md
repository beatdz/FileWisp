<p align="center"><img src="docs/icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Find any file on your PC the moment you type its name.</b> Free, small, no ads, no internet. For Windows 10 and 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="docs/vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Early version: it still has many bugs.** Fixes are on the way. Known so far: on Windows 10, a thin light line and an uneven shadow at the rounded corners of the window.

[Tiếng Việt](docs/readme/README.vi.md) ·
[简体中文](docs/readme/README.zh-Hans.md) ·
[繁體中文](docs/readme/README.zh-Hant.md) ·
[日本語](docs/readme/README.ja.md) ·
[한국어](docs/readme/README.ko.md) ·
[Español](docs/readme/README.es.md) ·
[Português (Brasil)](docs/readme/README.pt-BR.md) ·
[Français](docs/readme/README.fr.md) ·
[Deutsch](docs/readme/README.de.md) ·
[Italiano](docs/readme/README.it.md) ·
[Русский](docs/readme/README.ru.md) ·
[Українська](docs/readme/README.uk.md) ·
[Polski](docs/readme/README.pl.md) ·
[Türkçe](docs/readme/README.tr.md) ·
[العربية](docs/readme/README.ar.md) ·
[فارسی](docs/readme/README.fa.md) ·
[हिन्दी](docs/readme/README.hi.md) ·
[বাংলা](docs/readme/README.bn.md) ·
[Bahasa Indonesia](docs/readme/README.id.md) ·
[ไทย](docs/readme/README.th.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-dark.png">
  <img src="docs/screenshot-light.png" alt="FileWisp showing search results">
</picture>

## Get it

1. Open the [download page](https://github.com/beatdz/FileWisp/releases/latest) and take the file for your PC:

   | Your PC | File ends with |
   |---|---|
   | Almost every PC (Intel or AMD) | `windows-x64.zip` |
   | Old PC with 32-bit Windows | `windows-x86.zip` |
   | PC with a Snapdragon or other ARM chip | `windows-arm64.zip` |

2. Open the zip and double-click **FileWisp**.
3. Choose your language, then choose **Install** or **Run once**. Windows asks you to confirm.

> [!WARNING]
> **FileWisp is not code signed yet**, because a signing certificate costs money. Windows may show "Windows protected
> your PC". Only go on if you downloaded the file from the page above: choose **More info**, then **Run anyway**.
> Some antivirus programs may complain too. How to check your download: [Check the file](#check-the-file).

## Use it

- **Type a part of the name.** Results appear at once. Accents and capitals do not matter, in any language.
- **Click an icon** to see only folders, pictures, videos, audio, documents, archives or programs.
- **Double-click** a file to open it. **Right-click** for everything else, as in Explorer.
- **Light or dark, 91 languages, and the rest** are behind the **⋯** button.
- **Closing the window** keeps FileWisp ready near the clock. To stop it completely, choose **Exit**.

## Is it safe?

- It reads only the names, sizes and dates of your files. It never looks inside them.
- It never uses the internet, and there is no account, no tracking and no ads.
- It never touches your files on its own. They move or change only when you do it, and deleting asks first and goes to
  the Recycle Bin.
- To remove it, choose **Uninstall** in Windows Settings. Your own files stay as they are.

## Made by AI, and not hidden

FileWisp is a product made by AI. A user, [beatdz](https://github.com/beatdz), had the idea and told the AI what to
build. The AI, Claude from Anthropic (through Claude Code), wrote the program in Rust, together with the tests, these
texts and all translations. The user tried the app and gave directions. Do not assume that a person has checked every
line of code, or that native speakers have checked the translations. Corrections are welcome.

<!-- facts -->
**Even this GitHub page and this README were written by the AI.** beatdz’s own words for the human part of the job: “ngồi chơi xơi nước”. Literally “sitting around and sipping water”, it is a Vietnamese idiom for doing no work at all and still being fed and enjoying the benefits. It is usually said mockingly, about lazy people and freeloaders.

<table>
<tr><td>AI model</td><td>Claude Opus 5.6. Helpers running Claude Sonnet 5.6 did most of the translating</td></tr>
<tr><td>Effort setting</td><td><code>xhigh</code>, for all of the work</td></tr>
<tr><td>Started</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Finished (version 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Time spent</td><td>about 2 h 37 min, from the first request to this release</td></tr>
<tr><td>Cost</td><td>about US$91 of AI usage at Anthropic’s public API prices, worked out from the session log. It is an estimate, not a bill</td></tr>
</table>
<!-- /facts -->

**The idea comes from [Everything](https://www.voidtools.com) by voidtools**, the program that showed how fast file
search can be. The wish was for something faster, lighter and better. That is the goal, not a test result: FileWisp is
new, it has not been measured against Everything, and Everything can do many things that FileWisp cannot. FileWisp
contains no code from Everything and has no connection with voidtools.

<!-- thanks -->
**Thank you to [Everything](https://www.voidtools.com) and voidtools** for the idea and for a very good product. It is well worth trying Everything before you use FileWisp. If you would like to donate, please [donate to voidtools](https://www.voidtools.com/donate/) instead of FileWisp.

<!-- star -->
And thank you to [beatdz](https://github.com/beatdz) for the very first star. Yes, that is the same account that owns this project. 😄

---

# For technical users

## Search syntax

The syntax is close to that of voidtools Everything. Press <kbd>F1</kbd> in the app for the same list.

| Type this | To find |
|---|---|
| `holiday photo` | both words, in any order |
| `"my report"` | exactly this phrase |
| `jpg\|png` | either one |
| `report !draft` | "report" without "draft" |
| `*.pdf` `img_??.jpg` | `*` is anything, `?` is one character |
| `d: report` | only on drive D |
| `projects\ notes` | inside folders whose path matches |
| `ext:jpg;png` | by extension |
| `size:>10mb` `size:1mb..5mb` | by size |
| `dm:today` `dm:7d` `dm:2026-12` `dm:>2026-12-01` | by date modified |
| `file:` `folder:` | only files, only folders |
| `pic:` `video:` `audio:` `doc:` `zip:` `exe:` | by type |

## What it cannot do

- FAT32 and exFAT drives (most USB sticks), ReFS drives and network drives are not searched. Only NTFS drives are.
- No regular expressions, and no search inside files.
- Copying, moving and deleting work with up to 10,000 items at a time. With more, FileWisp says so and does nothing.
- Files whose names Windows itself cannot handle, such as names that end in a dot, are found but cannot be opened or
  changed from FileWisp.
- Screen readers cannot read the result list yet.

## Why it asks for administrator permission

FileWisp is fast because it reads the file list that Windows keeps for each NTFS drive (the master file table), then
follows the drive's change journal. Windows allows that only with administrator permission. The window itself always
runs without it. You choose one of two ways:

- **Install** asks once. It copies the app to Program Files and adds a small Windows service that runs as LocalSystem,
  only while FileWisp is open.
- **Run once** asks each time and installs nothing. A temporary helper does the same job and stops when you close the
  app.

**The one thing it may change on a drive:** if a built-in NTFS drive has no change journal, FileWisp turns it on, with
a limit of 32 MB. It is a standard part of Windows, and most drives have it already. Nothing is ever written to
external drives. One without a journal is read again at each start, and later changes on it show up only then.

**On a shared PC:** each account that installs FileWisp, and administrators, can list the names of all files on the
NTFS drives, including files in folders that the account cannot open. Other accounts cannot. More in
[SECURITY.md](SECURITY.md).

## Check the file

In PowerShell, in the download folder:

```powershell
Get-FileHash .\FileWisp-*.zip
```

The result must match the line for that file in `SHA256SUMS.txt` on the same release page. With the
[GitHub CLI](https://cli.github.com) you can also check that GitHub built the file from this source code:

```powershell
gh attestation verify .\FileWisp-<version>-windows-x64.zip -R beatdz/FileWisp
```

This shows that the file is the one published here. It does not prove that the program is safe. On Windows 11 PCs with
Smart App Control turned on, unsigned apps may be blocked with no way around it. What we are doing about signing is
explained in [docs/SIGNING.md](docs/SIGNING.md).

## Processors

| Build | Needs | Tested on |
|---|---|---|
| x64 | any 64-bit Intel or AMD processor; AVX2 is used if it is there | a real PC, and GitHub's servers |
| x86 | any processor that runs Windows 10 | automatic tests only |
| arm64 | any processor that runs Windows 11 on ARM | automatic tests on GitHub's ARM servers only |

No graphics card is needed. The window is drawn by the processor, and only when something changes.

## Speed and memory

Measured on one PC with a pre-release build, so treat these as an example, not a promise: Intel i5-12400F, 32 GB of
RAM, 13.8 million files and folders on three NTFS drives.

<table>
<tr><td>A typical name search</td><td>about 6 ms</td></tr>
<tr><td>Private memory while open</td><td>about 10 to 20 MB</td></tr>
<tr><td>CPU while hidden</td><td>near 0%</td></tr>
<tr><td>First indexing</td><td>about 15 seconds, and briefly about 880 MB of RAM</td></tr>
</table>

First indexing takes time and memory in proportion to the number of files, so most PCs need much less.

## Privacy

No network access, no telemetry, no ads, no account. Details are in [PRIVACY.md](PRIVACY.md).

## Build from source

You need [Rust](https://rustup.rs) with the MSVC toolchain, and the "Desktop development with C++" workload of the
Visual Studio Build Tools.

```powershell
git clone https://github.com/beatdz/FileWisp
cd FileWisp
cargo test
cargo build --release --target x86_64-pc-windows-msvc
```

The exe is then in `target\x86_64-pc-windows-msvc\release`. More in [CONTRIBUTING.md](CONTRIBUTING.md).

## Help out

Fixing a translation is the easiest way to help: each language is one text file in [lang](lang). See
[CONTRIBUTING.md](CONTRIBUTING.md). Bugs and ideas go to [Issues](https://github.com/beatdz/FileWisp/issues), security
problems to [SECURITY.md](SECURITY.md).

## Credits and licence

- Idea and directions: [beatdz](https://github.com/beatdz)
- Code, texts and translations: Claude, an AI by [Anthropic](https://www.anthropic.com)
- Inspiration: [Everything](https://www.voidtools.com) by voidtools
- Built with [Rust](https://www.rust-lang.org), [windows-rs](https://github.com/microsoft/windows-rs) by Microsoft, and
  [Unicode](https://www.unicode.org) data. Details are in [THIRD-PARTY.md](THIRD-PARTY.md).

Free for any use, including commercial, with no fee and no need to ask. Choose the [Unlicense](UNLICENSE) (public
domain) or the [MIT licence](LICENSE-MIT).
