<#
.SYNOPSIS
  安装仓库内的 git 钩子（core.hooksPath = .githooks）。

.DESCRIPTION
  钩子随仓库分发，克隆后执行一次即可生效：
    .\scripts\install-hooks.cmd
  仓库已把 core.hooksPath 指向 .githooks 时无需重复执行。
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

function Fail([string]$Text) {
  Write-Host "[hooks] 失败：$Text" -ForegroundColor Red
  exit 1
}

$gitPath = $null
$cmd = Get-Command git -ErrorAction SilentlyContinue
if ($cmd) { $gitPath = $cmd.Source }
if (-not $gitPath) {
  $candidates = @(
    'C:\Program Files\Git\cmd\git.exe',
    'C:\Program Files (x86)\Git\cmd\git.exe',
    (Join-Path $env:LOCALAPPDATA 'Programs\Git\cmd\git.exe')
  )
  foreach ($c in $candidates) {
    if (Test-Path -LiteralPath $c) { $gitPath = $c; break }
  }
}
if (-not $gitPath) { Fail '找不到 git。' }

$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
if (-not (Test-Path -LiteralPath (Join-Path $RepoRoot '.git'))) { Fail '当前目录不是 git 仓库。' }

$hookPath = Join-Path $RepoRoot '.githooks\pre-commit'
if (-not (Test-Path -LiteralPath $hookPath)) { Fail '.githooks\pre-commit 不存在。' }

& $gitPath -C $RepoRoot config core.hooksPath .githooks
if ($LASTEXITCODE -ne 0) { Fail '设置 core.hooksPath 失败。' }

Write-Host '[hooks] 已启用：core.hooksPath = .githooks' -ForegroundColor Green
Write-Host "[hooks] 生效钩子：$hookPath" -ForegroundColor Green
Write-Host '[hooks] 每次提交都会检查 VERSION 是否随改动一起升级。' -ForegroundColor Cyan
