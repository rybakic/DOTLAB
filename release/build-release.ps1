param([Parameter(Mandatory)][string]$Tag)

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$version = (Get-Content "$project/frontend/src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json).version
if ($Tag -cne "v$version" -or $version -notmatch '^\d+\.\d+\.\d+$') {
    throw 'The tag must match the stable version in tauri.conf.json.'
}
if ($env:DOTLAB_RELEASE_REPOSITORY -notmatch '^[\w.-]+/[\w.-]+$' -or
    -not $env:DOTLAB_UPDATER_PUBLIC_KEY -or -not $env:TAURI_SIGNING_PRIVATE_KEY) {
    throw 'Set the GitHub release repository, Tauri public key, and signing private key.'
}

$override = @{
    bundle = @{ createUpdaterArtifacts = $true }
    plugins = @{ updater = @{ pubkey = $env:DOTLAB_UPDATER_PUBLIC_KEY } }
} | ConvertTo-Json -Depth 5

$config = Join-Path ([IO.Path]::GetTempPath()) ("dotlab-release-" + [Guid]::NewGuid() + ".json")
[IO.File]::WriteAllText($config, $override)
Push-Location "$project/frontend"
try {
    npx.cmd --yes @tauri-apps/cli@2 build --bundles nsis --config $config
    if ($LASTEXITCODE) { throw 'Tauri build failed.' }
} finally {
    Pop-Location
    Remove-Item -LiteralPath $config
}

$bundle = "$project/frontend/src-tauri/target/release/bundle/nsis"
$installer = Get-ChildItem -LiteralPath $bundle -Filter "*_${version}_x64-setup.exe"
if (@($installer).Count -ne 1) { throw "Expected one x64 installer in $bundle." }
$assetName = 'dotlab-update-windows-x64.exe'
Copy-Item -LiteralPath $installer.FullName -Destination "$PSScriptRoot/$assetName"
Copy-Item -LiteralPath "$($installer.FullName).sig" -Destination "$PSScriptRoot/$assetName.sig"
$metadata = @{
    version = $version
    pub_date = [DateTime]::UtcNow.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'")
    platforms = @{
        'windows-x86_64' = @{
            signature = (Get-Content "$PSScriptRoot/$assetName.sig" -Raw).Trim()
            sha256 = (Get-FileHash -LiteralPath "$PSScriptRoot/$assetName" -Algorithm SHA256).Hash.ToLowerInvariant()
            url = "https://github.com/$env:DOTLAB_RELEASE_REPOSITORY/releases/download/$Tag/$assetName"
        }
    }
}
$metadata | ConvertTo-Json -Depth 5 | Set-Content "$PSScriptRoot/latest.json" -Encoding utf8

$makensis = Get-ChildItem -LiteralPath "$env:LOCALAPPDATA/tauri" -Directory |
    Where-Object { $_.Name -like 'NSIS*' } |
    Sort-Object LastWriteTime -Descending |
    ForEach-Object { Join-Path $_.FullName 'makensis.exe' } |
    Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Select-Object -First 1
if (-not $makensis) { throw 'Tauri NSIS compiler was not found.' }
Push-Location $PSScriptRoot
try {
    & $makensis /INPUTCHARSET UTF8 "/DREPOSITORY=$env:DOTLAB_RELEASE_REPOSITORY" bootstrap.nsi
    if ($LASTEXITCODE) { throw 'Online installer build failed.' }
} finally {
    Pop-Location
}
