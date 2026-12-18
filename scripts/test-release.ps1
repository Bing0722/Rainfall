$ErrorActionPreference = 'Stop'
$parent = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$name = 'rainfall-release-test-' + [guid]::NewGuid().ToString('N')
$root = Join-Path $parent $name
New-Item -ItemType Directory -Path $root | Out-Null
$entered = $false
try {
  Copy-Item $PSScriptRoot (Join-Path $root 'scripts') -Recurse
  Set-Content (Join-Path $root 'VERSION') '0.1.0'
  Set-Content (Join-Path $root 'CHANGELOG.md') "# Changes`n`n## [Unreleased]"
  Set-Content (Join-Path $root 'Cargo.toml') "[workspace]`n[package]`nname = `"rainfall`"`nversion = `"0.1.0`"`nedition = `"2024`""
  New-Item -ItemType Directory -Path (Join-Path $root 'src') | Out-Null
  Set-Content (Join-Path $root 'src/main.rs') 'fn main() {}'
  function Check-Exit([int]$Expected, [string]$Label) {
    if (($Expected -eq 0) -ne ($LASTEXITCODE -eq 0)) { throw $Label }
  }
  Push-Location -LiteralPath $root
  $entered = $true
  git init -q
  git config user.name Test
  git config user.email test@example.invalid
  cargo generate-lockfile --offline
  Check-Exit 0 'fixture lock'
  git add .
  git commit -qm 'chore: fixture'
  Check-Exit 0 'fixture commit'
  Set-Content change.txt 'release test'
  & .\scripts\release.cmd -Message 'fix(process): Verify version synchronization' -Path change.txt
  Check-Exit 0 'release integration'
  if ((Get-Content Cargo.lock -Raw) -notmatch 'version = "0.1.1"') { throw 'lock synchronization' }
  if (@(git status --porcelain).Count -ne 0) { throw 'dirty release' }
  $cases = @(
    @{ Message = 'feat(process): Daily feature'; Bump = 'auto'; Version = '0.1.2' },
    @{ Message = 'feat(process)!: Compatibility change'; Bump = 'auto'; Version = '0.1.3' },
    @{ Message = 'feat(process): Large milestone'; Bump = 'minor'; Version = '0.2.0' },
    @{ Message = 'feat(release): Stable release'; Bump = 'major'; Version = '1.0.0' }
  )
  foreach ($case in $cases) {
    Set-Content change.txt $case.Message
    & .\scripts\release.ps1 -Message $case.Message -Bump $case.Bump -Path change.txt
    Check-Exit 0 'version policy'
    if ((Get-Content VERSION -Raw).Trim() -ne $case.Version) { throw 'unexpected version tier' }
  }
  # 多次升版后再提交一次说明，发布点仍须选推送末端。
  git commit --allow-empty -qm 'docs: final notes'
  Check-Exit 0 'fixture tip'
  $plan = @(pwsh -NoProfile -File scripts/release-plan.ps1 -Before HEAD~6 -After HEAD)
  Check-Exit 0 'multi-commit push'
  if ($plan.Count -ne 1 -or $plan[0] -ne '1.0.0') { throw 'expected only the final version' }
  $plan = @(pwsh -NoProfile -File scripts/release-plan.ps1 -Before HEAD~1 -After HEAD)
  Check-Exit 0 'unchanged push'
  if ($plan.Count) { throw 'unchanged push must not publish' }
  git tag v1.0.0 HEAD~1
  Check-Exit 0 'fixture tag'
  pwsh -NoProfile -Command 'try { ./scripts/release-plan.ps1 -Before HEAD~2 -After HEAD } catch { if ($_.Exception.Message -like ''*belongs to another commit*'') { exit 0 }; throw }; exit 1'
  Check-Exit 0 'tag must point at push tip'
  Write-Host 'PASS: only publish the upgraded push tip'
  Set-Content extra.txt 'staged'
  git add extra.txt
  $before = Get-Content VERSION -Raw
  & .\scripts\release.cmd -Message 'fix(process): Verify index isolation' -Path change.txt
  Check-Exit 1 'index isolation'
  if ((Get-Content VERSION -Raw) -ne $before) { throw 'version mutated before rejection' }
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-staged-version.ps1
  Check-Exit 1 'unchanged version'
  Set-Content VERSION '1.0.1'
  (Get-Content Cargo.toml -Raw).Replace('1.0.0', '1.0.1') | Set-Content Cargo.toml
  Add-Content CHANGELOG.md "`n## [1.0.1] - 2026-12-13"
  git add VERSION Cargo.toml CHANGELOG.md
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-staged-version.ps1
  Check-Exit 1 'stale lock'
  cargo metadata --offline --format-version 1 | Out-Null
  Check-Exit 0 'metadata refresh'
  git add Cargo.lock
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check-staged-version.ps1
  Check-Exit 0 'consistent version'
  Write-Host 'PASS: version tiers, release, lock refresh, index isolation, staged version validation'
} finally {
  if ($entered) { Pop-Location }
  $item = Get-Item -LiteralPath $root -Force
  if ($item.FullName -ne (Join-Path $parent $name) -or $item.LinkType -or
      (Get-ChildItem -LiteralPath $root -Force -Recurse -Attributes ReparsePoint)) {
    throw "Unexpected release fixture path: $root"
  }
  Remove-Item -LiteralPath $item.FullName -Recurse -Force
}
