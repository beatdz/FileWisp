## Before you download

**The exe files are not code signed.** Windows SmartScreen and some antivirus programs may warn about them or block
them. Check your file before you run it:

- `Get-FileHash .\FileWisp-*` in PowerShell must give the value listed in `SHA256SUMS.txt`.
- `gh attestation verify <file> -R beatdz/FileWisp` checks that GitHub Actions built the file from this source code.

Use `windows-x64` on almost every PC, `windows-x86` on 32-bit Windows, and `windows-arm64` on a PC with an ARM chip such
as Snapdragon. The `.exe` runs as it is. The `.zip` holds the same program together with the README and the licences.

**Made by AI.** A user, beatdz, had the idea and told the AI what to build. Claude Opus 5.6, an AI by Anthropic, wrote the
code, tests and documents at `xhigh` effort, and helpers running Claude Sonnet 5.6 did most of the translating. Dates,
time spent and cost are in the README. Do not assume that a person has checked every line of code, or that native
speakers have checked the translations.

Thank you to [Everything](https://www.voidtools.com) and voidtools for the idea and for a very good product, well worth
trying before you use FileWisp. If you would like to donate, please
[donate to voidtools](https://www.voidtools.com/donate/) instead of FileWisp. FileWisp has no connection with voidtools.

Free for any use, under MIT or the Unlicense.
