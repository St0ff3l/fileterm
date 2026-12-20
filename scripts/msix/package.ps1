param([Parameter(Mandatory)][ValidateSet('x64','arm64','bundle')] [string]$Target)
$ErrorActionPreference = 'Stop'
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
if ($version -notmatch '^[1-9]\d*\.\d+\.\d+$' -or ($version.Split('.') | Where-Object { [int]$_ -gt 65535 })) {
    throw "Expected a stable Windows version: $version"
}
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -cne "v$version") {
    throw 'Store version does not match release tag'
}
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (!$sdk) { throw 'Windows SDK MakeAppx missing' }
if ($Target -eq 'bundle') {
    New-Item -ItemType Directory store
    foreach ($arch in 'x64','arm64') { Get-Item "msix-packages/FileTerm-$version-$arch.msix" }
    & $sdk.FullName bundle /d msix-packages /p "store/FileTerm-$version.msixbundle" /bv "$version.0"
} else {
    $cpu = if ($Target -eq 'x64') { 'x86_64' } else { 'aarch64' }
    New-Item -ItemType Directory stage/Assets,msix-packages
    Copy-Item "apps/tauri/src-tauri/target/$cpu-pc-windows-msvc/release/fileterm.exe" stage
    (Get-Content "$PSScriptRoot/AppxManifest.xml" -Raw).Replace('@VERSION@', "$version.0").Replace('@ARCH@', $Target) |
        Set-Content stage/AppxManifest.xml -Encoding utf8
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Image]::FromFile((Resolve-Path 'apps/tauri/src-tauri/icons/app/shared/glass-light-1024.png').Path)
    foreach ($size in 44,50,150) {
        $name = if ($size -eq 50) { 'StoreLogo' } else { "Square$size" }
        $bitmap = [Drawing.Bitmap]::new($icon, $size, $size)
        $bitmap.Save("$PWD/stage/Assets/$name.png", [Drawing.Imaging.ImageFormat]::Png)
        $bitmap.Dispose()
    }
    $icon.Dispose()
    & $sdk.FullName pack /d stage /p "msix-packages/FileTerm-$version-$Target.msix"
}
if ($LASTEXITCODE -ne 0) { throw "MakeAppx failed: $Target" }

if ($Target -eq 'bundle') {
    $zip = [IO.Compression.ZipFile]::OpenRead("$PWD/store/FileTerm-$version.msixbundle")
    try {
        $reader = [IO.StreamReader]::new($zip.GetEntry('AppxMetadata/AppxBundleManifest.xml').Open())
        try { [xml]$manifest = $reader.ReadToEnd() } finally { $reader.Dispose() }
        $architectures = $manifest.Bundle.Packages.Package | Where-Object Type -eq 'application' |
            Select-Object -ExpandProperty Architecture | Sort-Object
        if ($manifest.Bundle.Identity.Name -cne 'St0ff3l.FileTerm' -or
            $manifest.Bundle.Identity.Version -ne "$version.0" -or
            ($architectures -join ',') -ne 'arm64,x64') {
            throw 'Unexpected Microsoft Store bundle identity, version or architectures'
        }
    } finally { $zip.Dispose() }
}
