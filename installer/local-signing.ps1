# Sign ui.exe on this PC so Windows grants it UIAccess without distributing a signing key.
# The certificate is created here, its public part is trusted on this machine only, and the
# private key is deleted right after signing so nothing else can be signed with it.
param(
    [Parameter(Mandatory)][string]$InstallDir,
    [switch]$Remove
)

$ErrorActionPreference = 'Stop'
$subject = 'CN=Azookey Local UIAccess Signing'

function Remove-LocalCertificates {
    foreach ($store in @('My', 'Root')) {
        Get-ChildItem -Path "Cert:\LocalMachine\$store" | Where-Object Subject -eq $subject | ForEach-Object {
            if ($_.HasPrivateKey) {
                Remove-Item -LiteralPath $_.PSPath -DeleteKey
            } else {
                Remove-Item -LiteralPath $_.PSPath
            }
        }
    }
}

Remove-LocalCertificates
if ($Remove) { exit 0 }

$ui = Join-Path $InstallDir 'ui.exe'
# A release signed with a publicly trusted certificate needs no local certificate.
if ((Get-AuthenticodeSignature -LiteralPath $ui).Status -eq 'Valid') { exit 0 }

$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject `
    -CertStoreLocation 'Cert:\LocalMachine\My' -KeyAlgorithm RSA -KeyLength 3072 `
    -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(30)
try {
    $public = Join-Path $env:TEMP "azookey-local-signing-$PID.cer"
    Export-Certificate -Cert $cert -FilePath $public | Out-Null
    try {
        Import-Certificate -FilePath $public -CertStoreLocation 'Cert:\LocalMachine\Root' | Out-Null
    } finally {
        Remove-Item -LiteralPath $public -Force
    }
    $result = Set-AuthenticodeSignature -LiteralPath $ui -Certificate $cert -HashAlgorithm SHA256
    if ($result.Status -ne 'Valid') { throw "Signing ui.exe failed: $($result.StatusMessage)" }
} catch {
    Remove-LocalCertificates
    throw
} finally {
    $key = "Cert:\LocalMachine\My\$($cert.Thumbprint)"
    if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key -DeleteKey }
}
