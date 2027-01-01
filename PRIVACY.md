# Privacy

FileWisp does not use the network. It has no telemetry, no ads, no account and no update check. This program will not
transfer any information to other networked systems unless specifically requested by the user or the person installing
or operating it.

## What is stored on your PC

These are in `%LOCALAPPDATA%\FileWisp`, and are not encrypted:

- **The index:** names, sizes, dates and folder structure of the files on your NTFS drives. File contents are never
  read.
- **Settings:** window position, options, and the folders you chose to hide.
- **An error log** of up to about 500 KB. It holds errors only, not file names or searches. It is never sent
  anywhere. If you want to attach it to a bug report, you do that yourself.

"Start with Windows", if you turn it on, adds one entry to your account in the Windows registry.

Your searches are not saved. When you save a result list, it is written only to the file you choose.

Accounts on the same PC that FileWisp is installed for can list the names of your files too, but not open them. See
[SECURITY.md](SECURITY.md#known-trade-off-on-shared-pcs).

## Removing it

Uninstalling deletes the program, the service, and the index, settings and log of the account that uninstalls it. Other
Windows accounts that used FileWisp keep their own `FileWisp` folder, which can be deleted by hand.

## Other programs

Opening a file, or choosing an entry in the right-click menu, starts other programs. They follow their own rules.
