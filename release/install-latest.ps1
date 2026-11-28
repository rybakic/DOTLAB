param(
    [Parameter(Mandatory)][string]$Repository,
    [switch]$Silent
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$installer = Join-Path ([IO.Path]::GetTempPath()) ("rybaq-" + [Guid]::NewGuid() + ".exe")

try {
    if ($Repository -notmatch '^[\w.-]+/[\w.-]+$') { throw 'Invalid repository address.' }
    $api = "https://api.github.com/repos/$Repository/releases/latest"
    $release = Invoke-RestMethod -Uri $api -TimeoutSec 30 -Headers @{
        Accept = 'application/vnd.github+json'
        'User-Agent' = 'RQTool-Installer'
    }
    $assets = @($release.assets | Where-Object { $_.name -eq 'rqtool-windows-x64.exe' })
    if ($assets.Count -ne 1) { throw 'The latest release has no Windows x64 installer.' }
    $asset = $assets[0]
    if ($asset.digest -notmatch '^sha256:([0-9a-f]{64})$') {
        throw 'GitHub did not provide an installer checksum.'
    }
    $expected = $Matches[1]
    $repoPattern = [regex]::Escape($Repository)
    if ($asset.browser_download_url -notmatch "^https://github\.com/$repoPattern/releases/download/[^/]+/rqtool-windows-x64\.exe$") {
        throw 'Invalid installer URL.'
    }
    Invoke-WebRequest -UseBasicParsing -Uri $asset.browser_download_url -OutFile $installer -TimeoutSec 300
    if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $expected) {
        throw 'Installer checksum mismatch.'
    }
    $mode = if ($Silent) { '/S' } else { '/P' }
    $process = Start-Process -FilePath $installer -ArgumentList $mode -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Installer exited with code $($process.ExitCode)." }
} catch {
    if (-not $Silent) {
        Add-Type -AssemblyName System.Windows.Forms
        [void][Windows.Forms.MessageBox]::Show($_.Exception.Message, 'RQTool')
    }
    exit 1
} finally {
    Remove-Item -LiteralPath $installer -Force -ErrorAction SilentlyContinue
}
