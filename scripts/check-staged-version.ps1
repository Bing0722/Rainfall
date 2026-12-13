$ErrorActionPreference = 'Stop'
function Parse-Version([string]$Value) {
  if ($Value -notmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$') {
    throw 'VERSION must be a semantic version.'
  }
  $parts = @($Matches[1], $Matches[2], $Matches[3])
  $pre = ''
  if ($Matches.ContainsKey(4)) { $pre = $Matches[4] }
  foreach ($item in ($pre -split '\.')) {
    if ($item -match '^0\d+$') { throw 'Invalid numeric prerelease identifier.' }
  }
  return @{ Core = $parts; Pre = $pre }
}
function Compare-Version([string]$Left, [string]$Right) {
  $a = Parse-Version $Left
  $b = Parse-Version $Right
  for ($i = 0; $i -lt 3; $i++) {
    $cmp = ([bigint]$a.Core[$i]).CompareTo([bigint]$b.Core[$i])
    if ($cmp -ne 0) { return $cmp }
  }
  if ($a.Pre -eq $b.Pre) { return 0 }
  if (-not $a.Pre) { return 1 }
  if (-not $b.Pre) { return -1 }
  $ap = $a.Pre -split '\.'; $bp = $b.Pre -split '\.'
  for ($i = 0; $i -lt [Math]::Min($ap.Count, $bp.Count); $i++) {
    $an = $ap[$i] -match '^\d+$'; $bn = $bp[$i] -match '^\d+$'
    if ($an -and $bn) { $cmp = ([bigint]$ap[$i]).CompareTo([bigint]$bp[$i]) }
    elseif ($an -ne $bn) { if ($an) { return -1 }; return 1 }
    else { $cmp = [string]::CompareOrdinal($ap[$i], $bp[$i]) }
    if ($cmp -ne 0) { return $cmp }
  }
  return $ap.Count.CompareTo($bp.Count)
}
function Read-Index([string]$Path) {
  $value = & git show ":$Path" 2>$null
  if ($LASTEXITCODE -ne 0) { throw "Missing staged file: $Path" }
  return ($value -join "`n")
}
try {
  $version = (Read-Index 'VERSION').Trim()
  $null = Parse-Version $version
  $previous = & git show HEAD:VERSION 2>$null
  if ($LASTEXITCODE -eq 0 -and (Compare-Version $version (($previous -join '').Trim())) -le 0) {
    throw 'VERSION must increase.'
  }
  $changed = @(& git diff --cached --name-only)
  if ('CHANGELOG.md' -notin $changed) { throw 'CHANGELOG.md must be updated.' }
  $log = Read-Index 'CHANGELOG.md'
  if ($log -notmatch "(?m)^## \[$([regex]::Escape($version))\] - ") {
    throw 'CHANGELOG.md must contain the staged version.'
  }
  $paths = @(& git ls-files --cached)
  if ('Cargo.toml' -in $paths) {
    $manifest = Read-Index 'Cargo.toml'
    $rootSection = [regex]::Match($manifest, '(?ms)^\[workspace\.package\]\s*\n(.*?)(?=^\[|\z)')
    if (-not $rootSection.Success) {
      $rootSection = [regex]::Match($manifest, '(?ms)^\[package\]\s*\n(.*?)(?=^\[|\z)')
    }
    if ($rootSection.Groups[1].Value -notmatch "(?m)^version\s*=\s*`"$([regex]::Escape($version))`"\s*$") {
      throw 'Cargo.toml and VERSION differ.'
    }
    foreach ($path in $paths | Where-Object { $_ -like 'crates/*/Cargo.toml' }) {
      $child = Read-Index $path
      if ($child -notmatch '(?m)^version\.workspace\s*=\s*true\s*$' -or
          $child -match '(?m)^version\s*=') { throw "$path must inherit the workspace version." }
    }
    $lock = Read-Index 'Cargo.lock'
    foreach ($block in ($lock -split '\[\[package\]\]')) {
      if ($block -match '(?m)^name = "rainfall(?:_[^"]+)?"\s*$' -and
          $block -notmatch "(?m)^version = `"$([regex]::Escape($version))`"\s*$") {
        throw 'Cargo.lock and VERSION differ.'
      }
    }
  }
} catch {
  Write-Host "[hook] $($_.Exception.Message)" -ForegroundColor Red
  exit 1
}
exit 0
