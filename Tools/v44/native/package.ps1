# Run after node build.cjs and cargo build --release --locked.
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$compiler = Join-Path $env:SystemRoot 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
$game = (Resolve-Path 'target/release/fes-v44-shell.exe').Path
$folder = New-Item -Force -ItemType Directory -Path 'target/package'
$installer = Join-Path $folder.FullName 'FES-V44-Plan4-Setup.exe'
& $compiler /nologo /codepage:65001 /target:winexe /platform:x64 /optimize+ /win32icon:icons/icon.ico "/resource:$game,fes-v44-shell.exe" "/out:$installer" Setup.cs
if ($LASTEXITCODE) { throw 'Unable to compile the installer' }
$check = Start-Process -FilePath $installer -ArgumentList '/verify' -WindowStyle Hidden -Wait -PassThru
if ($check.ExitCode) { throw 'Isolated installation or removal failed' }
Get-FileHash -Algorithm SHA256 -LiteralPath $installer,$game | ForEach-Object {
    "$($_.Hash)  $(Split-Path -Leaf $_.Path)"
} | Set-Content -Encoding ascii -LiteralPath (Join-Path $folder.FullName 'SHA256SUMS.txt')
Get-Content -LiteralPath (Join-Path $folder.FullName 'SHA256SUMS.txt')
