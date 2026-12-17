#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Before,
    [Parameter(Mandatory)][string]$After
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

# 仅沿主线比较，避免把合并进来的开发分支中间版本再次发布。
if ($Before -eq ('0' * 40)) {
    # 新建分支没有基线，不能把整个历史当成本次发布。
    $Before = git rev-parse "$After^"
}
$previous = (git show "${Before}:VERSION" | Out-String).Trim()
foreach ($sha in (git rev-list --first-parent --reverse "$Before..$After" -- VERSION)) {
    $version = (git show "${sha}:VERSION" | Out-String).Trim()
    if ($version -ceq $previous) { continue }
    if ($version.Contains('+') -or [semver]$version -le [semver]$previous) {
        throw "Expected a version increase at $sha ($previous -> $version)"
    }
    $previous = $version
    $tag = "v$version"
    $target = git tag --list $tag
    if ($target -and (git rev-parse "$tag^{commit}") -ne $sha) {
        throw "Tag $tag belongs to another commit"
    }
    [pscustomobject]@{ sha = $sha; version = $version }
}
