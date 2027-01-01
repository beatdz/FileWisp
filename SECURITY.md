# Security

## Reporting a problem

Please do not open a public issue for a security problem. Use GitHub's private form instead:
[Report a vulnerability](https://github.com/beatdz/FileWisp/security/advisories/new).

Tell us the FileWisp version, your Windows version, and the steps that show the problem. This is a free project run in
spare time, so there is no fixed response time and no reward. Only the latest version gets fixes.

FileWisp was written by an AI assistant (see the [README](README.md)). It has not had an independent security audit.
Reports from people who read the code are especially welcome.

## What matters most

- Any way for a normal user to gain administrator or SYSTEM rights through the service, the helper or the installer.
- Any way to make the privileged part read file contents, write or delete files, or run something.
- Any way for another computer to reach it.
- Crashes caused by a damaged or hostile NTFS drive, or by a hostile program talking to the service.

Not treated as a vulnerability: the unsigned download, and the known trade-off described below.

## How the privileged part works

FileWisp has two parts. The window runs with your normal rights. A separate process with administrator rights reads the
file list. It is either the service (after **Install**) or a temporary helper (after **Run once**). Both run the same
code, in [src/svc.rs](src/svc.rs), [src/proto.rs](src/proto.rs) and [src/ntfs.rs](src/ntfs.rs).

What it does:

- It opens NTFS drives for reading, and reads the master file table and the change journal (USN journal).
- It sends names, sizes, dates and folder structure to the window. It does not read file contents.
- It makes one change to a drive: if a built-in NTFS drive has no change journal, it turns one on, with a size limit of
  32 MB. This is a standard Windows feature, and most drives already have it on. Nothing is written to external drives,
  mounted images or encrypted containers, and they are only opened for a moment at a time, so they can be ejected.

How it is limited:

- It talks only through a local named pipe, `\\.\pipe\FileWisp.v1`. Connections from other computers are refused.
- A request is always 18 bytes: one of three commands (list drives, read a drive, follow changes), a drive letter and a
  journal position. It accepts no paths, no file names and no commands to run.
- Only the accounts that installed FileWisp, administrators and the system may connect to the pipe or start the service.
  The list of accounts is kept in the registry, where only administrators can change it. The temporary helper serves
  only the account that started it.
- The window refuses a pipe that was not made by an administrator process, and connects in a mode that does not let the
  other side act with your rights.
- The service runs from Program Files, which normal users cannot change. They cannot stop it or change it. Its extra
  SYSTEM privileges are removed when it is installed.
- While it installs itself, the exe being copied is locked, and checked to be the one that is running, so that another
  program cannot swap it after you said Yes to Windows.
- It starts on demand and stops about a minute after the last window disconnects. The helper stops after about 30
  seconds.

## Known trade-off on shared PCs

Windows normally hides the contents of folders you have no permission to open. The master file table has no such limit.
So each account that FileWisp is installed for, and any program running in that account, can list the names, sizes and
dates of **all** files on the NTFS drives of that PC, including those of other accounts. It cannot open those files.
Installing always takes an administrator. Accounts that FileWisp was not installed for get nothing.

If file names must stay private even from the accounts that would use FileWisp, do not install it for them.

## Files from others

Showing a file in the results never opens it, with one exception: for programs, icons and shortcuts on this PC, the
window reads the icon out of the file. FileWisp reads shortcuts itself and ignores icons that are on a server or only in
the cloud, so a search never makes the PC connect anywhere. Right-clicking loads the same Explorer extensions as
Explorer does.

## Checking a download

The exe files are not code signed. See [Download](README.md#check-the-file) for how to check a file, and
[docs/SIGNING.md](docs/SIGNING.md) for why it is not signed yet.
