# Makes the release files in dist\ from exe files that are already built. It does not build anything.
# Works in Windows PowerShell 5.1 and PowerShell 7.
#
#   cargo build --release --locked --target x86_64-pc-windows-msvc
#   cargo build --release --locked --target i686-pc-windows-msvc
#   cargo build --release --locked --target aarch64-pc-windows-msvc
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dist = Join-Path $root 'dist'
$utf8 = New-Object Text.UTF8Encoding $false

$version = [regex]::Match([IO.File]::ReadAllText("$root\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
if (-not $version) { throw 'No version in Cargo.toml' }

# The text of this version in CHANGELOG.md, up to the next "## " heading.
$log = [IO.File]::ReadAllText("$root\CHANGELOG.md") -replace "`r"
$notes = [regex]::Match($log, '(?ms)^## ' + [regex]::Escape($version) + '\b[^\n]*\n(.*?)(?=^## |\z)').Groups[1].Value.Trim()
if (-not $notes) { throw "CHANGELOG.md has no section for $version" }

$builds = @(
    @{ Name = 'x64'; Triple = 'x86_64-pc-windows-msvc'; Machine = 0x8664 }
    @{ Name = 'x86'; Triple = 'i686-pc-windows-msvc'; Machine = 0x014C }
    @{ Name = 'arm64'; Triple = 'aarch64-pc-windows-msvc'; Machine = 0xAA64 }
)
foreach ($b in $builds) {
    $exe = Join-Path $root "target\$($b.Triple)\release\FileWisp.exe"
    if (-not (Test-Path $exe)) { throw "Not built yet: $exe" }

    # Catch a wrong or stale exe before anyone downloads it.
    $bytes = [IO.File]::ReadAllBytes($exe)
    $machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3C) + 4)
    if ($machine -ne $b.Machine) { throw "$exe is not a $($b.Name) program" }
    $info = (Get-Item $exe).VersionInfo
    if ($info.ProductVersion -ne $version) { throw "$exe says version '$($info.ProductVersion)', Cargo.toml says '$version'" }
    if ([Text.Encoding]::ASCII.GetString($bytes) -match '(?i)vcruntime\d+\.dll') { throw "$exe needs the Visual C++ runtime. Build it with +crt-static" }
}

# Only remove what this script makes.
if (Test-Path $dist) { Remove-Item "$dist\FileWisp-*.zip", "$dist\FileWisp-*.exe", "$dist\SHA256SUMS.txt", "$dist\RELEASE_NOTES.md" -ErrorAction SilentlyContinue }
New-Item -ItemType Directory -Force $dist | Out-Null

$docs = 'README.md', 'LICENSE', 'LICENSE-MIT', 'UNLICENSE', 'THIRD-PARTY.md' | ForEach-Object { Join-Path $root $_ }
$sums = ''
foreach ($b in $builds) {
    $exe = Join-Path $root "target\$($b.Triple)\release\FileWisp.exe"
    $name = Join-Path $dist "FileWisp-$version-windows-$($b.Name)"
    Copy-Item $exe "$name.exe"
    Compress-Archive -Path (@($exe) + $docs) -DestinationPath "$name.zip"
    foreach ($f in "$name.exe", "$name.zip") {
        $sums += (Get-FileHash $f -Algorithm SHA256).Hash.ToLower() + '  ' + (Split-Path $f -Leaf) + "`n"
    }
}
[IO.File]::WriteAllText("$dist\SHA256SUMS.txt", $sums, $utf8)

$footer = [IO.File]::ReadAllText("$root\.github\release-footer.md") -replace "`r"
# GitHub shows every line break in release notes, so join wrapped lines.
$text = "$notes`n`n$footer" -replace '(?<!\n)\n(?![\n#-]) *', ' '
[IO.File]::WriteAllText("$dist\RELEASE_NOTES.md", $text.Trim() + "`n", $utf8)

Write-Host $sums
