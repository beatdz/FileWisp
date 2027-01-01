# Code signing

**Today the FileWisp exe files are not signed.** This page explains what signing would fix, which free or cheap ways
exist, and what this project plans to do. The pages linked here were read on 2 January 2027. Prices and rules change,
so check them again before acting.

## The short version

| Option | Cost | Open to FileWisp now? | Removes "unknown publisher"? | Removes the SmartScreen warning? |
|---|---|---|---|---|
| GitHub attestation | Free | Yes, set up | No | No |
| winget | Free | Yes, not tried | No | Not confirmed |
| SignPath Foundation | Free | Unlikely until the project is known | Yes, shows "SignPath Foundation" | Not at once |
| OSSign | Free | No: applications suspended, and 6 months of history needed | Yes, shows an OSSign name | Not at once |
| Necessary Code Signing | Free | No: does not take new projects | Yes, shows "Necessary Innovations AB" | Not at once |
| Microsoft Store (MSIX) | Free | Very unlikely, because of the service | Yes | Yes |
| Certum Open Source | 49 EUR for the cloud version | Yes, for a person | Yes, shows that person's name | Not at once |
| Azure Artifact Signing | About 10 USD a month | Depends on the country | Yes | Not at once |

**Plan:** publish unsigned with checksums and GitHub attestations, list the app on winget, build up real users, then
apply to SignPath Foundation. [Details below](#what-to-do-and-in-which-order).

## Three different problems

Signing is often sold as one fix. There are three separate questions:

1. **Who published this?** An unsigned exe shows "Unknown publisher" when it asks for administrator permission. Any
   trusted code signing certificate fixes this.
2. **Does SmartScreen know this file?** SmartScreen looks at the reputation of the file and of its publisher. Microsoft
   says a newly signed file can still show a warning until it has enough downloads, which "can take several weeks and
   hundreds of clean installs". Expensive EV certificates no longer skip this. A signature still helps, because
   reputation carries over between versions. Unsigned files start from zero with every version.
   ([SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation))
3. **Was this exe really built from this source code?** This is called provenance. An ordinary signature does not prove
   it. A GitHub attestation does.

There is no form to ask for SmartScreen reputation for home users, according to the same Microsoft page. It also says
that Smart App Control on Windows 11 blocks unsigned files that have no good reputation.

Wrong **antivirus** detections are another matter. A developer can report those to Microsoft for free through the
[file submission page](https://www.microsoft.com/en-us/wdsi/filesubmission), choosing "Software developer" and
"Incorrectly detected".

## Free options

### GitHub attestations (Sigstore)

- **Cost:** free for public repositories.
  ([GitHub docs](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations))
- **Fixes:** provenance. Anyone can check which workflow and which commit made the zip. GitHub itself points out that
  this is "not a guarantee that an artifact is secure".
  ([About attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations))
- **Does not fix:** Windows does not look at it, so the warnings stay.
- **In this repository:** done. [release.yml](../.github/workflows/release.yml) attests every zip. To check one:

  ```powershell
  gh attestation verify .\FileWisp-<version>-windows-x64.zip -R beatdz/FileWisp
  ```

### winget

- **Cost:** free. Submit a manifest as a pull request to
  [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs).
- **Fixes:** people can install with one command, and winget checks the SHA-256 value. The
  [policies](https://github.com/microsoft/winget-pkgs/blob/master/doc/Policies.md) and
  [validation guide](https://github.com/microsoft/winget-pkgs/blob/master/doc/Validation.md) do not ask for a
  signature, but every package is scanned by several antivirus engines and must install without questions. We have not
  confirmed whether an install through winget avoids the SmartScreen prompt.
- **Steps:**
  1. Publish the release, so that the zip has a fixed address.
  2. Run `wingetcreate new <zip address>`, or write the manifest by hand.
  3. Use installer type `zip` with a nested `exe`, the silent switch `--install`, scope `machine`, and
     `ElevationRequirement: elevationRequired`, which the guide asks for when an installer adds a service.
  4. Allow local manifests with `winget settings --enable LocalManifestFiles`, test with
     `winget install --manifest <folder>`, then open the pull request.

  `FileWisp.exe --install` installs without showing a window. These steps have not been tried yet. An uninstall through
  winget would show FileWisp's own question, because there is no silent uninstall command yet.

### SignPath Foundation

The best known free programme. The private key stays with SignPath, and the publisher shown is "SignPath Foundation".
Rules: [signpath.org/terms](https://signpath.org/terms) (marked as a draft). Form:
[signpath.org/apply](https://signpath.org/apply).

| Rule | FileWisp |
|---|---|
| OSI-approved licence, no commercial dual licensing, no closed parts | Meets it. MIT and the Unlicense are both free. |
| Already released in the form to be signed, and maintained | After the first release |
| For programs, "a certain verifiable reputation" | **Does not meet it yet.** No number is given. |
| No features that "circumvent security measures" or harm users' privacy | **Needs explaining.** The service lets the accounts it is installed for list all file names. See [SECURITY.md](../SECURITY.md). |
| System changes are announced, and there is an uninstaller | Meets it |
| Built in a way that can be verified, each release approved by hand | Builds run on GitHub Actions. Approval would be added. |
| Two-factor login for all team members, on GitHub and SignPath | The owner must turn it on |
| Named authors, reviewers and approvers | Possible. The terms do not say whether one person may hold all roles. |
| A "Code signing policy" section on the home page | To add when applying |

- **AI-written code:** the terms do not mention it. Say it openly in the application anyway.
- **How strict is the reputation rule?** In 2026 one project was
  [turned down](https://zenn.dev/shm_7ec/articles/signpath-oss-code-signing?locale=en) because it lacked independent
  reviews, articles and discussions, and was invited to apply again later. Another
  [reports the same result](https://github.com/tieo/ruscal/blob/master/docs/SIGNING.md). These are reports from
  applicants, not official statements.
- **Steps when the time comes:**
  1. Turn on two-factor login.
  2. Add a "Code signing policy" section to the README. It needs the sentence "Free code signing provided by
     SignPath.io, certificate by SignPath Foundation", the names for each role, and a link to
     [PRIVACY.md](../PRIVACY.md). Do not add that sentence before the project is accepted.
  3. Apply, with links to independent reviews and discussions.
  4. After approval, add SignPath's
     [signing step](https://docs.signpath.io/trusted-build-systems/github) to `release.yml`. It must come after the
     exe files are built and before they are zipped and attested, because signing changes the file.

### OSSign

Free signing by volunteers, with an OSSign certificate. The [home page](https://ossign.org) says applications are
suspended because of a large backlog. The [project rules](https://docs.ossign.org/project-rules.html) ask for at least
6 months of regular activity, "absolute and non-negotiable", and an active user base. AI-written code is judged case by
case, and the author must be able to show that they understand it.

### Necessary Code Signing

Free signing by a Swedish company, at [sign.necessary.nu](https://sign.necessary.nu). It says it only signs
"established, widely used open source tools", and turns down new projects and "AI-generated utilities with no
maintenance history". It also asks for proof of identity and address.

### Microsoft Store

- **Cost:** [no registration fee](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account)
  for individuals or companies. An ID document and a selfie are needed.
- **MSIX package:** Microsoft signs it for free, and users see no SmartScreen warning.
  ([Signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options))
- **The obstacle:** FileWisp needs a LocalSystem service or a helper with administrator rights.
  - Microsoft says about both capabilities a LocalSystem service needs: "In most cases, the use of this capability won't
    be approved."
    ([Capabilities](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations),
    `packagedServices` and `localSystemServices`)
  - The capability for asking for administrator rights, `allowElevation`, is described on the same page as meant for
    partners and enterprises and approved "under strict criteria".
  - [Store policy](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) 10.2.4 says depending on
    non-Microsoft NT services is generally not allowed.
- **Plain exe or msi:** the Store accepts these, but
  [only if they are already signed](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/app-package-requirements)
  with a trusted certificate. That does not solve the problem.

Microsoft can approve such a request, so this is unlikely rather than impossible.

## Paid options

### Certum Open Source certificate

- **Cost:** [49 EUR](https://shop.certum.eu/open-source-code-signing-on-simplysign.html) for the cloud version. The page
  does not say how long it lasts. Check that before buying.
- **Who:** [individuals only](https://support.certum.eu/en/code-signing-required-documents/), after an identity check.
  The project must be public and show clearly that the buyer is connected to it.
- **Keep in mind:** the certificate shows "Open Source Developer" and **the buyer's real name** to everyone who looks at
  the file.
- **Signing:** the cloud version needs a phone app for access codes, so releases would probably have to be signed by
  hand on a PC.

### Azure Artifact Signing (formerly Trusted Signing)

- **Cost:** [about 9.99 USD a month](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options).
  [Free and trial Azure accounts](https://learn.microsoft.com/en-us/azure/artifact-signing/faq) are not accepted.
- **Who:** individuals only in the **USA and Canada**. Organizations also in the EU, the UK, Australia, New Zealand,
  Japan, South Korea, Singapore, Switzerland, Norway and Israel, according to the
  [setup guide](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart). Another Microsoft page gives a
  shorter list.
- **Signing:** works from GitHub Actions without a hardware key.

## What to do, and in which order

1. **Now, free:** publish through GitHub Actions, so that every zip has a checksum and an attestation. Say clearly that
   the files are unsigned.
2. **Right after the release, free:** scan both zips with Microsoft Defender, and report any wrong detection to
   Microsoft. Then submit FileWisp to winget.
3. **In the next months, free:** keep making releases, answer issues, and collect links to independent reviews and
   discussions. SignPath looks at exactly this.
4. **Then, free:** apply to SignPath Foundation. Try OSSign too if it accepts applications again and the project is at
   least 6 months old.
5. **Only if the warnings keep too many people away:** pay for a certificate. Azure is the easiest to automate where it
   is available. Certum is open to individuals, but shows the buyer's real name.

Never use a self-signed certificate for public downloads, and never ask users to install one. To Windows it is no better
than no signature, and trusting a stranger's certificate is a risk for them.
