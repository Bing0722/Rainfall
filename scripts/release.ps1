<#
.SYNOPSIS
  版本号升级 + 自动提交 + 可选标签（Rainfall 专用发布脚本）。

.DESCRIPTION
  1. 读取仓库根 VERSION（版本的唯一来源）
  2. 按 -Bump 计算新版本；auto 固定升级 patch
  3. 同步 Cargo.toml（[package] / [workspace.package] 的 version）
  4. 在 CHANGELOG.md 插入本次条目（含变更文件清单）
  5. 同步 Cargo.lock → 暂存 → 提交；指定 -Tag 时打 vX.Y.Z 注释标签

  默认只做本地提交，不推送、不打标签；需要推送时加 -Push。

.EXAMPLE
  .\scripts\release.ps1 -Message "fix(engine): 校验短写并回滚进度"

.EXAMPLE
  .\scripts\release.ps1 -Bump minor -Message "feat(engine): 支持段级续传" -Push

.EXAMPLE
  .\scripts\release.ps1 -Bump patch -Message "docs: 补充架构说明" -DryRun
#>
[CmdletBinding()]
param(
  [ValidateSet('auto', 'patch', 'minor', 'major')]
  [string]$Bump = 'auto',

  [Parameter(Mandatory = $true)]
  [string]$Message,

  # 只提交指定路径（相对仓库根）；省略则提交全部改动
  [string[]]$Path,

  [switch]$Push,

  # 打 vX.Y.Z 标签。默认不打：常规工作单元只提交，标签留给可交付的发布点。
  [switch]$Tag,

  # 显式表示"本次不打标签"。保留旧写法兼容，默认已是此行为。
  [switch]$NoTag,

  [switch]$SkipChecks,
  [switch]$AllowEmpty,
  [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# ---------------------------------------------------------------- 基础工具

function Fail([string]$Text) {
  Write-Host "[release] 失败：$Text" -ForegroundColor Red
  exit 1
}
function Info([string]$Text) { Write-Host "[release] $Text" -ForegroundColor Cyan }
function Ok([string]$Text) { Write-Host "[release] $Text" -ForegroundColor Green }
function Warn([string]$Text) { Write-Host "[release] $Text" -ForegroundColor Yellow }

function Resolve-Exe([string]$Name, [string[]]$Fallbacks = @()) {
  $cmd = Get-Command $Name -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  foreach ($candidate in $Fallbacks) {
    if (Test-Path -LiteralPath $candidate) { return $candidate }
  }
  return $null
}

function Write-Utf8NoBom([string]$FilePath, [string]$Text) {
  $dir = Split-Path -Parent $FilePath
  if ($dir -and -not (Test-Path -LiteralPath $dir)) {
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
  }
  $utf8 = New-Object System.Text.UTF8Encoding($false)
  [System.IO.File]::WriteAllText($FilePath, $Text, $utf8)
}

function Read-Utf8([string]$FilePath) {
  return [System.IO.File]::ReadAllText($FilePath, [System.Text.Encoding]::UTF8)
}

# ---------------------------------------------------------------- 环境定位

$git = Resolve-Exe 'git' @(
  'C:\Program Files\Git\cmd\git.exe',
  'C:\Program Files (x86)\Git\cmd\git.exe',
  (Join-Path $env:LOCALAPPDATA 'Programs\Git\cmd\git.exe')
)
if (-not $git) { Fail '找不到 git，请安装 Git for Windows 或把 git 加入 PATH。' }

$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path

# 简单函数（无 param 块）才能把 --list、-F 这类参数原样收进 $args
function Git {
  # git 会把 warning 写到 stderr；Windows PowerShell 5.1 会把它当错误记录，
  # 配合 $ErrorActionPreference='Stop' 会导致误终止，这里局部降级并转成纯文本。
  $previous = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try {
    $raw = & $git -C $RepoRoot @args 2>&1
    $code = $LASTEXITCODE
    $text = @($raw | ForEach-Object { "$_" })
    return @{ Code = $code; Output = $text }
  }
  finally {
    $ErrorActionPreference = $previous
  }
}

if (-not (Test-Path -LiteralPath (Join-Path $RepoRoot '.git'))) {
  if ($DryRun) {
    Warn '.git 不存在（DryRun 下不初始化）。'
  }
  else {
    Info '未检测到仓库，正在初始化本地 git（分支 main）…'
    & $git -C $RepoRoot init -b main | Out-Null
    if ($LASTEXITCODE -ne 0) { Fail 'git init 失败。' }
    Ok 'git 仓库已初始化。'
  }
}

# ---------------------------------------------------------------- 提交信息校验

$conventional = '^(feat|fix|docs|refactor|perf|test|build|ci|style|chore|revert)(\([^)]+\))?(!)?: .+$'
if ($Message.Trim() -notmatch $conventional) {
  Fail @'
提交标题必须符合 Conventional Commits：
  <type>(<scope>): <说明>
  type ∈ feat/fix/docs/refactor/perf/test/build/ci/style/chore/revert
示例：fix(engine): 校验短写并回滚进度
破坏性变更在 type/scope 后加 !，例如 feat(storage)!: schema 升级到 v2
'@
}

$firstLine = ($Message -split "`r?`n")[0].Trim()
$extraBody = ((($Message -split "`r?`n") | Select-Object -Skip 1) -join "`n").Trim()
$isBreaking = $firstLine -match '^[a-z]+(\([^)]+\))?!:'
$type = ($firstLine -split '[(!:]')[0]

# ---------------------------------------------------------------- 版本计算

$versionFile = Join-Path $RepoRoot 'VERSION'
if (Test-Path -LiteralPath $versionFile) {
  $currentVersion = (Read-Utf8 $versionFile).Trim()
}
else {
  $currentVersion = '0.0.0'
  Warn 'VERSION 不存在，按 0.0.0 起算。'
}

if ($currentVersion -notmatch '^(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.\-]+)?$') {
  Fail "VERSION 内容不是合法语义化版本：'$currentVersion'"
}
$vMajor = [int]$Matches[1]; $vMinor = [int]$Matches[2]; $vPatch = [int]$Matches[3]

$effectiveBump = $Bump
if ($Bump -eq 'auto') {
  $effectiveBump = 'patch'
}
switch ($effectiveBump) {
  'major' { $vMajor += 1; $vMinor = 0; $vPatch = 0 }
  'minor' { $vMinor += 1; $vPatch = 0 }
  'patch' { $vPatch += 1 }
}
$newVersion = "$vMajor.$vMinor.$vPatch"
$tagName = "v$newVersion"

Info "版本：$currentVersion -> $newVersion（$effectiveBump，类型 $type）"

$tagList = Git tag --list $tagName
if ($Tag -and $tagList.Code -eq 0 -and (($tagList.Output -join '') -replace '\s', '') -eq $tagName) {
  Fail "标签 $tagName 已存在，拒绝覆盖。请指定更高版本，例如 -Bump minor。"
}

# ---------------------------------------------------------------- 变更预检

$status = Git status --porcelain
if ($status.Code -ne 0) { Fail "git status 失败：$($status.Output -join "`n")" }
$hasChanges = @($status.Output | Where-Object { "$_".Trim() -ne '' }).Count -gt 0
$indexCheck = Git diff --cached --quiet
if ($indexCheck.Code -ne 0) {
  Fail '暂存区已有内容。请先处理现有暂存内容，再运行发布脚本，避免混入其他工作单元。'
}
if (-not $hasChanges -and -not $AllowEmpty) {
  if ($DryRun) {
    Warn '工作区没有可提交的改动，无需发布。'
    exit 0
  }
  Fail '工作区没有可提交的改动。确需空提交时加 -AllowEmpty。'
}

# ---------------------------------------------------------------- 质量检查

if (-not $SkipChecks) {
  $cargo = Resolve-Exe 'cargo' @((Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'))
  if ($cargo -and (Test-Path -LiteralPath (Join-Path $RepoRoot 'Cargo.toml'))) {
    Info '运行 cargo fmt --all --check …'
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
      & $cargo fmt --all --check --manifest-path (Join-Path $RepoRoot 'Cargo.toml')
      $fmtCode = $LASTEXITCODE
    }
    finally { $ErrorActionPreference = $previous }
    if ($fmtCode -ne 0) { Fail 'cargo fmt --check 未通过，先执行 cargo fmt。' }
    Ok '格式检查通过。'
  }
  else {
    Warn '未检测到 Cargo 工程，跳过 cargo 检查。'
  }
}

# ---------------------------------------------------------------- 同步 Cargo.toml

$manifestPath = Join-Path $RepoRoot 'Cargo.toml'
if (Test-Path -LiteralPath $manifestPath) {
  $lines = (Read-Utf8 $manifestPath) -split "`n"
  $section = ''
  $changed = $false
  for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match '^\s*\[(.+?)\]\s*$') { $section = $Matches[1].Trim(); continue }
    if (($section -eq 'package' -or $section -eq 'workspace.package') -and
        $lines[$i] -match '^\s*version\s*=\s*"') {
      $lines[$i] = ($lines[$i] -replace '^(\s*version\s*=\s*")[^"]*(".*)$', "`${1}$newVersion`${2}")
      $changed = $true
    }
  }
  if ($changed) {
    if ($DryRun) { Info "（DryRun）将把 Cargo.toml 版本改为 $newVersion" }
    else { Write-Utf8NoBom $manifestPath ($lines -join "`n"); Ok "Cargo.toml 版本已同步为 $newVersion。" }
  }
  else {
    Warn 'Cargo.toml 中未找到 version 字段，跳过同步。'
  }
}

if (-not $DryRun) { Write-Utf8NoBom $versionFile "$newVersion`n" }

# Cargo metadata refreshes local workspace package versions without upgrading dependencies.
if (-not $DryRun -and (Test-Path -LiteralPath $manifestPath)) {
  $cargo = Resolve-Exe 'cargo' @((Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'))
  if (-not $cargo) { Fail '找不到 cargo，无法同步 Cargo.lock。' }
  & $cargo metadata --offline --format-version 1 --manifest-path $manifestPath | Out-Null
  if ($LASTEXITCODE -ne 0) { Fail 'Cargo.lock 同步失败，未执行暂存或提交。' }
}

# ---------------------------------------------------------------- 暂存与变更清单

function Get-StagedNameStatus {
  $r = Git diff --cached --name-status
  if ($r.Code -ne 0) { Fail "读取暂存区失败：$($r.Output -join "`n")" }
  $list = New-Object System.Collections.Generic.List[string]
  foreach ($line in $r.Output) {
    $t = "$line".TrimEnd()
    if ($t -ne '') { $list.Add($t) }
  }
  # 逐项输出；调用方必须用 @() 收集，否则单元素会被展开成裸字符串
  return $list.ToArray()
}

function Split-Entries($entries) {
  $a = New-Object System.Collections.Generic.List[string]
  $m = New-Object System.Collections.Generic.List[string]
  $d = New-Object System.Collections.Generic.List[string]
  foreach ($entry in $entries) {
    $parts = "$entry" -split "`t"
    if ($parts.Count -lt 2) { continue }
    $code = $parts[0].Substring(0, 1)
    $file = if ($code -eq 'R' -and $parts.Count -ge 3) { $parts[2] } else { $parts[1] }
    switch ($code) {
      'A' { $a.Add($file) }
      'D' { $d.Add($file) }
      default { $m.Add($file) }
    }
  }
  return @{ Added = $a; Modified = $m; Deleted = $d }
}

function Format-Entry([string]$Counts, $Groups) {
  $lines = New-Object System.Collections.Generic.List[string]
  $lines.Add("## [$newVersion] - $date")
  $lines.Add('')
  if ($extraBody) { $lines.Add($extraBody); $lines.Add('') }
  $lines.Add("- $firstLine")
  $lines.Add('')
  $lines.Add("变更文件：$Counts")
  $lines.Add('')
  $max = 40
  $all = New-Object System.Collections.Generic.List[string]
  foreach ($f in $Groups.Added) { $all.Add("- 新增 ``$f``") }
  foreach ($f in $Groups.Modified) { $all.Add("- 修改 ``$f``") }
  foreach ($f in $Groups.Deleted) { $all.Add("- 删除 ``$f``") }
  if ($all.Count -gt $max) {
    $rest = $all.Count - $max
    $all = $all.GetRange(0, $max)
    $all.Add("- …其余 $rest 个文件")
  }
  foreach ($l in $all) { $lines.Add($l) }
  return ($lines -join "`n")
}

function Upsert-ChangelogEntry([string]$EntryText) {
  if (Test-Path -LiteralPath $changelogPath) { $cur = Read-Utf8 $changelogPath }
  else { $cur = "# 更新日志`n`n## [Unreleased]`n" }

  $blockPattern = "(?ms)^## \[$([regex]::Escape($newVersion))\] - .*?(?=^## \[|\z)"
  if ($cur -match $blockPattern) {
    return [regex]::Replace($cur, $blockPattern, ($EntryText.TrimEnd() + "`n`n"), 1)
  }
  if ($cur -match '(?m)^## \[Unreleased\]\s*$') {
    return [regex]::Replace($cur, '(?m)^## \[Unreleased\]\s*$',
      ("## [Unreleased]`n`n" + $EntryText.TrimEnd() + "`n"), 1)
  }
  return $cur.TrimEnd() + "`n`n" + $EntryText.TrimEnd() + "`n"
}

$changelogPath = Join-Path $RepoRoot 'CHANGELOG.md'
$date = (Get-Date).ToString('yyyy-MM-dd')

if ($DryRun) {
  # DryRun 不改变暂存区：直接读工作区状态生成预览
  $preview = New-Object System.Collections.Generic.List[string]
  foreach ($line in $status.Output) {
    $t = "$line".TrimEnd()
    if ($t -eq '') { continue }
    $code = $t.Substring(0, 2)
    $file = $t.Substring(3).Trim('"')
    $kind = if ($code -match '^\?\?') { "A`t$file" }
            elseif ($code -match 'D') { "D`t$file" }
            else { "M`t$file" }
    $preview.Add($kind)
  }
  $groups = Split-Entries $preview
  $counts = "新增 $($groups.Added.Count)、修改 $($groups.Modified.Count)、删除 $($groups.Deleted.Count)"
  Info '（DryRun）将写入 CHANGELOG 条目：'
  Write-Host (Format-Entry $counts $groups) -ForegroundColor DarkGray
  $body = @("版本：$currentVersion -> $newVersion（$effectiveBump）", "变更：$counts")
  Info '（DryRun）将提交的信息：'
  Write-Host ($firstLine + "`n`n" + ($body -join "`n")) -ForegroundColor DarkGray
  if ($Tag) { Info "（DryRun）将创建标签：$tagName" }
  else { Info "（DryRun）不打标签（常规工作单元）；需要发布点时加 -Tag。" }
  Ok 'DryRun 结束，未落盘。'
  exit 0
}

if ($Path) {
  # 指定路径时，版本文件也必须随本次发布一起提交，否则版本号会遗留到下次提交
  $add = Git add --all -- @Path
  if ($add.Code -eq 0) {
    $versionPaths = @('VERSION')
    if (Test-Path -LiteralPath $manifestPath) { $versionPaths += 'Cargo.toml' }
    if (Test-Path -LiteralPath (Join-Path $RepoRoot 'Cargo.lock')) { $versionPaths += 'Cargo.lock' }
    $add = Git add -- @versionPaths
  }
}
else {
  $add = Git add --all
}
if ($add.Code -ne 0) { Fail "git add 失败：$($add.Output -join "`n")" }

$staged = @(Get-StagedNameStatus)
if ($staged.Count -eq 0 -and -not $AllowEmpty) {
  Fail '暂存区为空：没有可提交的改动（可能全部被 .gitignore 忽略）。'
}

# 第一版条目（此时 CHANGELOG 自身尚未暂存）
$groups1 = Split-Entries $staged
$counts1 = "新增 $($groups1.Added.Count)、修改 $($groups1.Modified.Count)、删除 $($groups1.Deleted.Count)"
Write-Utf8NoBom $changelogPath (Upsert-ChangelogEntry (Format-Entry $counts1 $groups1))
$addLog = Git add -- CHANGELOG.md
if ($addLog.Code -ne 0) { Fail '暂存 CHANGELOG.md 失败。' }

# 第二版条目：把 CHANGELOG 自身计入，保持清单准确
$staged = @(Get-StagedNameStatus)
$groups2 = Split-Entries $staged
$counts2 = "新增 $($groups2.Added.Count)、修改 $($groups2.Modified.Count)、删除 $($groups2.Deleted.Count)"
Write-Utf8NoBom $changelogPath (Upsert-ChangelogEntry (Format-Entry $counts2 $groups2))
$addLog = Git add -- CHANGELOG.md
if ($addLog.Code -ne 0) { Fail '暂存 CHANGELOG.md 失败。' }
Ok "CHANGELOG.md 已更新（$counts2）。"

# ---------------------------------------------------------------- 组装提交信息

$bodyLines = New-Object System.Collections.Generic.List[string]
if ($extraBody) { $bodyLines.Add($extraBody); $bodyLines.Add('') }
$bodyLines.Add("版本：$currentVersion -> $newVersion（$effectiveBump）")
$bodyLines.Add("变更：新增 $($groups2.Added.Count) · 修改 $($groups2.Modified.Count) · 删除 $($groups2.Deleted.Count)")
if ($isBreaking) {
  $bodyLines.Add('')
  $bodyLines.Add("BREAKING CHANGE: 见 CHANGELOG.md 的 [$newVersion] 段落")
}
$commitMessage = $firstLine + "`n`n" + ($bodyLines -join "`n")

# ---------------------------------------------------------------- 提交与打标签

$msgFile = Join-Path ([System.IO.Path]::GetTempPath()) ('rainfall-commit-' + [Guid]::NewGuid().ToString('N') + '.txt')
Write-Utf8NoBom $msgFile $commitMessage

try {
  $commit = Git commit -F $msgFile
  if ($commit.Code -ne 0) { Fail "git commit 失败：$($commit.Output -join "`n")" }
  $short = (Git log -1 --pretty=format:%h).Output -join ''
  Ok "已提交 $short  $firstLine"

  if ($Tag) {
    # 变量名不能叫 $tag：PowerShell 变量名大小写不敏感，会覆盖 [switch]$Tag 参数
    $tagResult = Git tag -a $tagName -m "$tagName - $firstLine"
    if ($tagResult.Code -ne 0) { Fail "打标签失败：$($tagResult.Output -join "`n")" }
    Ok "已创建标签 $tagName（发布点）"
  }
  else {
    Info "未打标签。这是常规工作单元提交；需要发布点时加 -Tag。"
  }

  if ($Push) {
    $branch = (($(Git rev-parse --abbrev-ref HEAD).Output) -join '').Trim()
    $remote = @((Git remote).Output | Where-Object { "$_".Trim() -ne '' })
    if ($remote.Count -eq 0) { Fail '未配置远程仓库，无法推送。先执行 git remote add origin <url>。' }
    $p1 = Git push -u origin $branch
    if ($p1.Code -ne 0) { Fail "推送分支失败：$($p1.Output -join "`n")" }
    if ($Tag) {
      $p2 = Git push origin $tagName
      if ($p2.Code -ne 0) { Fail "推送标签失败：$($p2.Output -join "`n")" }
    }
    Ok "已推送到 $($remote[0])/$branch"
  }
  else {
    Info "未推送。需要时执行：git push -u origin <branch>"
  }
}
finally {
  if (Test-Path -LiteralPath $msgFile) { Remove-Item -LiteralPath $msgFile -Force -ErrorAction SilentlyContinue }
}

Ok "完成：v$newVersion"
