# Signs target\release\runlet.exe (or the file passed as -File) with the "Rahul (mrahulgfx)" code-signing
# certificate from the current user's certificate store, with an RFC 3161
# timestamp so the signature stays valid after the certificate expires.
param([string]$File = (Join-Path $PSScriptRoot 'target\release\runlet.exe'))
$ErrorActionPreference = 'Stop'
$subject = 'CN=Rahul (mrahulgfx)'
$exe = (Resolve-Path -LiteralPath $File).Path
$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $subject -and $_.NotAfter -gt (Get-Date) } |
    Sort-Object NotAfter -Descending | Select-Object -First 1
if (!$cert) { throw "No valid code-signing certificate for $subject in Cert:\CurrentUser\My" }
$signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' |
    Sort-Object FullName -Descending | Select-Object -First 1
if (!$signtool) { throw 'signtool.exe not found. Install the Windows SDK.' }
& $signtool.FullName sign /sha1 $cert.Thumbprint /s My /fd sha256 /tr http://timestamp.digicert.com /td sha256 /d (Get-Item $exe).VersionInfo.FileDescription /du https://github.com/mrahulgfx/runlet $exe
if ($LASTEXITCODE) { throw 'Signing failed' }
$sig = Get-AuthenticodeSignature $exe
"Signed by: $($sig.SignerCertificate.Subject)"
"Thumbprint: $($sig.SignerCertificate.Thumbprint)"
"Timestamped by: $($sig.TimeStamperCertificate.Subject)"
"Status on this PC: $($sig.Status)"
