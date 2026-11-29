param(
    [Parameter(Mandatory)][string]$Repository,
    [switch]$Silent
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$installer = Join-Path ([IO.Path]::GetTempPath()) ("dotlab-" + [Guid]::NewGuid() + ".exe")

try {
    if ($Repository -notmatch '^[\w.-]+/[\w.-]+$') { throw 'Invalid repository address.' }
    $manifest = "https://github.com/$Repository/releases/latest/download/latest.json"
    $response = Invoke-WebRequest -UseBasicParsing -Uri $manifest -TimeoutSec 30
    $json = if ($response.Content -is [byte[]]) {
        [Text.Encoding]::UTF8.GetString($response.Content)
    } else { $response.Content }
    $release = $json | ConvertFrom-Json
    $asset = $release.platforms.'windows-x86_64'
    $expected = $asset.sha256
    if ($expected -notmatch '^[0-9a-f]{64}$') { throw 'The release has no installer checksum.' }
    $repoPattern = [regex]::Escape($Repository)
    if ($asset.url -notmatch "^https://github\.com/$repoPattern/releases/download/[^/]+/dotlab-update-windows-x64\.exe$") {
        throw 'Invalid installer URL.'
    }
    Invoke-WebRequest -UseBasicParsing -Uri $asset.url -OutFile $installer -TimeoutSec 300
    if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $expected) {
        throw 'Installer checksum mismatch.'
    }
    $launch = @{ FilePath = $installer; PassThru = $true }
    if ($Silent) { $launch.ArgumentList = '/S' }
    $process = Start-Process @launch
    # Wait only for the installer. The setup wizard can start DOTLAB before exiting.
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "Installer exited with code $($process.ExitCode)." }
} catch {
    if (-not $Silent) {
        Add-Type -AssemblyName System.Windows.Forms
        [void][Windows.Forms.MessageBox]::Show($_.Exception.Message, 'DOTLAB')
    }
    exit 1
} finally {
    Remove-Item -LiteralPath $installer -Force -ErrorAction SilentlyContinue
}
