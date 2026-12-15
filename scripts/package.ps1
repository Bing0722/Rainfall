[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateNotNullOrEmpty()]
    [string]$OutputDirectory
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (!$PSBoundParameters.ContainsKey('OutputDirectory')) {
    $OutputDirectory = Join-Path $root 'dist\Rainfall'
}
$directory = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
$destination = Join-Path $directory 'Rainfall.exe'
$version = (Get-Content -LiteralPath (Join-Path $root 'VERSION') -Raw).Trim()
$source = $null

function Get-PackageDigest([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $file = [IO.File]::OpenRead($Path)
        try { return [BitConverter]::ToString($sha.ComputeHash($file)).Replace('-', '') }
        finally { $file.Dispose() }
    } finally { $sha.Dispose() }
}

# Use Cargo's actual artifact path, including custom target directories.
$encoding = [Console]::OutputEncoding
Push-Location -LiteralPath $root
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    cargo build --locked --profile lite --features lite --bin rainfall --message-format=json-render-diagnostics |
        ForEach-Object {
            if ($_ -match '"executable":"') {
                $artifact = $_ | ConvertFrom-Json
                if ($artifact.target.name -eq 'rainfall' -and $artifact.target.kind -contains 'bin') {
                    $source = $artifact.executable
                }
            }
        }
    if ($LASTEXITCODE -ne 0 -or !$source -or !(Test-Path -LiteralPath $source -PathType Leaf)) {
        throw 'Rainfall lite build failed. No package was published.'
    }
} finally {
    [Console]::OutputEncoding = $encoding
    Pop-Location
}

if ($source -eq $destination) { throw 'Choose a directory outside the Cargo build output.' }
[IO.Directory]::CreateDirectory($directory) | Out-Null
$temporary = Join-Path $directory ("Rainfall-{0}.tmp" -f [guid]::NewGuid())
try {
    [IO.File]::Copy($source, $temporary)
    $hash = Get-PackageDigest $source
    if ($hash -ne (Get-PackageDigest $temporary)) {
        throw 'Package verification failed.'
    }
    if ([IO.File]::Exists($destination)) {
        [IO.File]::Replace($temporary, $destination, [NullString]::Value)
    } else {
        [IO.File]::Move($temporary, $destination)
    }
} finally {
    if ([IO.File]::Exists($temporary)) { [IO.File]::Delete($temporary) }
}
Write-Host ("Rainfall Lite v{0} ({1:N2} MiB)" -f $version, ((Get-Item -LiteralPath $destination).Length / 1MB))
Write-Host "SHA-256: $hash"
Write-Output $destination
