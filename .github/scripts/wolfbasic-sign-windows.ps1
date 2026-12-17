# Signs Wolf Basic Windows binaries and installer with Azure Artifact Signing.
# Ported directly from WolfViewer's .github/scripts/wolfviewer-sign-windows.ps1.
#
#   prepare   fetch signtool + the Artifact Signing dlib and write metadata.json
#   sign      sign the supplied PE files and verify Authenticode signature + timestamp

param(
    [Parameter(Mandatory)]
    [ValidateSet('prepare', 'sign')]
    [string]$Stage,

    [string[]]$Files = @()
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# Exact pinned tool packages from WolfViewer (inspected sha256 hashes).
$Packages = @(
    @{ Id = 'microsoft.windows.sdk.buildtools'; Version = '10.0.28000.2705'
       Sha256 = '8bfdfb6ca2633f531cf80b5fa22512ba61a394d7988f0970db83baadc67929ed' },
    @{ Id = 'microsoft.artifactsigning.client'; Version = '1.0.128'
       Sha256 = '74bd7d27e6ce1051409c38d9b46bc8df0400ecd643d51ffbf2ac00869061e40b' }
)

$Root     = Join-Path $env:RUNNER_TEMP 'artifact-signing'
$SignTool = Join-Path $Root 'microsoft.windows.sdk.buildtools\bin\10.0.28000.0\x64\signtool.exe'
$Dlib     = Join-Path $Root 'microsoft.artifactsigning.client\bin\x64\Azure.CodeSigning.Dlib.dll'
$Metadata = Join-Path $Root 'metadata.json'

function Get-Required([string]$Name) {
    $v = [Environment]::GetEnvironmentVariable($Name)
    if ([string]::IsNullOrWhiteSpace($v)) { throw "environment variable $Name is not set" }
    return $v
}

function Assert-Signed([string]$File) {
    $want = Get-Required 'SIGNING_SUBJECT_CN'
    $sig  = Get-AuthenticodeSignature -LiteralPath $File
    if ($sig.Status -ne 'Valid') { throw "$File signature is $($sig.Status): $($sig.StatusMessage)" }
    $cn = $sig.SignerCertificate.GetNameInfo(
        [System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false)
    if ($cn -ne $want) { throw "$File is signed by '$cn', expected '$want'" }
    if ($null -eq $sig.TimeStamperCertificate) { throw "$File has no timestamp" }
    Write-Host "signed OK: $File ($cn)"
}

switch ($Stage) {
    'prepare' {
        New-Item -ItemType Directory -Force -Path $Root | Out-Null
        foreach ($p in $Packages) {
            $zip = Join-Path $Root "$($p.Id).zip"
            $url = "https://api.nuget.org/v3-flatcontainer/$($p.Id)/$($p.Version)/$($p.Id).$($p.Version).nupkg"
            Invoke-WebRequest -Uri $url -OutFile $zip
            $got = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
            if ($got -ne $p.Sha256) { throw "$($p.Id) $($p.Version) sha256 is $got, expected $($p.Sha256)" }
            Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $Root $p.Id) -Force
        }
        foreach ($f in $SignTool, $Dlib) {
            if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { throw "$f missing after extraction" }
        }

        [ordered]@{
            Endpoint               = Get-Required 'ARTIFACT_SIGNING_ENDPOINT'
            CodeSigningAccountName = Get-Required 'ARTIFACT_SIGNING_ACCOUNT'
            CertificateProfileName = Get-Required 'ARTIFACT_SIGNING_PROFILE'
            CorrelationId          = "$env:GITHUB_REPOSITORY run $env:GITHUB_RUN_ID attempt $env:GITHUB_RUN_ATTEMPT"
            ExcludeCredentials     = @(
                'ManagedIdentityCredential', 'WorkloadIdentityCredential', 'SharedTokenCacheCredential',
                'VisualStudioCredential', 'VisualStudioCodeCredential', 'AzurePowerShellCredential',
                'AzureDeveloperCliCredential', 'InteractiveBrowserCredential')
        } | ConvertTo-Json | Set-Content -LiteralPath $Metadata -Encoding utf8

        Write-Host "Artifact Signing tools and metadata prepared in $Root"
    }

    'sign' {
        if ($Files.Count -eq 0) { throw "No files supplied to -Stage sign" }
        foreach ($f in $Files) {
            if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { throw "cannot sign $f - it does not exist" }
        }
        foreach ($f in $SignTool, $Dlib, $Metadata) {
            if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { throw "missing $f - run -Stage prepare first" }
        }
        & $SignTool sign /v /debug /fd SHA256 /tr 'http://timestamp.acs.microsoft.com' /td SHA256 `
            /dlib $Dlib /dmdf $Metadata @Files
        if ($LASTEXITCODE -ne 0) { throw "signtool exited with $LASTEXITCODE" }
        foreach ($f in $Files) { Assert-Signed $f }
    }
}
