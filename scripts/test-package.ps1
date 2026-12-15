$ErrorActionPreference = 'Stop'
$package = Join-Path $PSScriptRoot 'package.cmd'
$root = Join-Path ([IO.Path]::GetTempPath()) ('rainfall-package-' + [guid]::NewGuid().ToString('N'))
$name = 'Rainfall ' + [char]0x8f7b + [char]0x91cf
$output = Join-Path $root $name
$exe = Join-Path $output 'Rainfall.exe'
$settings = Join-Path $output 'settings.json'
$database = Join-Path $output 'tasks.db'
$downloads = Join-Path $output 'Downloads'
$sample = Join-Path $downloads 'sample.txt'
New-Item -ItemType Directory -Path $root | Out-Null
Push-Location -LiteralPath $root
try {
    & $package $name
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $exe -PathType Leaf) -or
        @(Get-ChildItem -LiteralPath $output -Force).Count -ne 1) { throw 'Expected only Rainfall.exe' }
    $length = (Get-Item -LiteralPath $exe).Length
    New-Item -ItemType Directory -Path $downloads | Out-Null
    foreach ($path in @($settings, $database, $sample)) { [IO.File]::WriteAllText($path, 'keep') }
    [IO.File]::WriteAllText($exe, 'old')
    & $package $output
    if ($LASTEXITCODE -ne 0 -or (Get-Item -LiteralPath $exe).Length -ne $length) {
        throw 'Executable was not refreshed'
    }
    foreach ($path in @($settings, $database, $sample)) {
        if ([IO.File]::ReadAllText($path) -ne 'keep') { throw "Overwrote $path" }
    }
    # Windows PowerShell wraps the expected stderr in a NativeCommandError.
    $ErrorActionPreference = 'Continue'
    try { & $package $name extra *> $null }
    finally { $ErrorActionPreference = 'Stop' }
    if ($LASTEXITCODE -eq 0) { throw 'Unexpected second argument accepted' }
    Write-Host 'Package checks passed.'
} finally {
    Pop-Location
    foreach ($path in @($sample, $settings, $database, $exe)) {
        if ([IO.File]::Exists($path)) { [IO.File]::Delete($path) }
    }
    foreach ($path in @($downloads, $output, $root)) {
        if ([IO.Directory]::Exists($path)) { [IO.Directory]::Delete($path) }
    }
}
