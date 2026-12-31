# Fetches the checked Windows build and puts it on GitHub as a draft release. Nothing is public until you press Publish.
# Needs: GitHub CLI signed in (gh auth login) and Git for Windows. About 5 GB of free space.
param([string]$Run = '53014066924', [string]$Commit = 'c917585d05d4f704c0ec58734c1cb1a2c93ef91f', [string]$Tag = 'v0.1.0')
$ErrorActionPreference = 'Stop'
$repo = 'Semel-0421/Fantasy-Economic-Simulator'
$openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe'
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
foreach ($tool in 'gh', $tar, $openssl) {
    if (!(Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Missing: $tool" }
}
$work = Join-Path $PSScriptRoot "build-$Run"
New-Item -Force -ItemType Directory $work | Out-Null

function Step([string]$what, [scriptblock]$do) {
    Write-Host $what
    & $do
    if ($LASTEXITCODE) { throw "Failed: $what" }
}
if (!(Test-Path "$work\build.tar.enc")) {
    Step 'Downloading the build...' { gh run download $Run -R $repo -n sealed-build -D $work }
}
Step 'Opening the build...' {
    & $openssl pkeyutl -decrypt -inkey "$PSScriptRoot\key.pem" -pkeyopt rsa_padding_mode:oaep -in "$work\pass.enc" -out "$work\pass"
    if (!$LASTEXITCODE) { [IO.File]::WriteAllText("$work\pass", [IO.File]::ReadAllText("$work\pass").Trim()) }
    if (!$LASTEXITCODE) { & $openssl enc -d -aes-256-ctr -pbkdf2 -pass "file:$work\pass" -in "$work\build.tar.enc" -out "$work\build.tar" }
    if (!$LASTEXITCODE) { & $tar -xf "$work\build.tar" -C $work }
}
$setup = "$work\FES-V44-Plan4-Setup.exe"
$hash = (Get-FileHash -Algorithm SHA256 $setup).Hash
if (!(Select-String -Quiet -SimpleMatch "$hash  FES-V44-Plan4-Setup.exe" "$work\SHA256SUMS.txt")) { throw 'The installer does not match its checksum' }
Step 'Creating the draft release...' {
    gh release create $Tag $setup "$work\SHA256SUMS.txt" -R $repo --draft --target $Commit --title $Tag --notes-file "$PSScriptRoot\release-notes.md"
}
Write-Host "Done. Installer: $setup"
