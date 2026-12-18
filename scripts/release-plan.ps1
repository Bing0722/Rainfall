#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Before,
    [Parameter(Mandatory)][string]$After
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

# 只比较推送两端。新建分支没有旧版本，不能据此推断发生了升版。
if ($Before -eq ('0' * 40)) { return }
$previous = (git show "${Before}:VERSION" | Out-String).Trim()
$version = (git show "${After}:VERSION" | Out-String).Trim()
if ($version -ceq $previous) { return }
if ($version.Contains('+') -or [semver]$version -le [semver]$previous) {
    throw "Expected a version increase at $After ($previous -> $version)"
}

# 标签必须指向推送末端，不能复用中间提交上的同名标签。
$tag = "v$version"
if ((git tag --list $tag) -and (git rev-parse "$tag^{commit}") -ne (git rev-parse $After)) {
    throw "Tag $tag belongs to another commit"
}
$version
