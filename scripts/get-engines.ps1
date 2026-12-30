# Puts the engines in <dev>\tools\engines, beside this repository. Nothing is ever committed.
# It downloads only what is missing and refuses a file whose SHA-256 is not the expected one.
param([string]$Tools = (Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'tools'))
$ErrorActionPreference = 'Stop'
$repository = Split-Path $PSScriptRoot -Parent

$engines = @(
    @{
        Name  = 'ffmpeg'
        From  = 'https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.7z'
        Hash  = '835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c'
        Files = @(
            'ffmpeg-9.1-essentials_build/bin/ffmpeg.exe'
            'ffmpeg-9.1-essentials_build/bin/ffprobe.exe'
            'ffmpeg-9.1-essentials_build/LICENSE'
            'ffmpeg-9.1-essentials_build/README.txt'
        )
    }
    @{
        Name  = 'imagemagick'
        From  = 'https://github.com/ImageMagick/ImageMagick/releases/download/7.1.2-39/ImageMagick-7.1.2-39-portable-Q16-x64.7z'
        Hash  = '8b84337dbd326ee28c691b53e184c6014c7ec9b977c8001b82d34a0136ffcf4e'
        Files = @(
            'magick.exe', 'LICENSE.txt', 'NOTICE.txt'
            'colors.xml', 'configure.xml', 'english.xml', 'locale.xml', 'log.xml', 'mime.xml'
        )
    }
)

foreach ($engine in $engines) {
    $target = Join-Path $Tools "engines\$($engine.Name)"
    $archive = Join-Path $Tools "downloads\engines\$(Split-Path $engine.From -Leaf)"
    New-Item -ItemType Directory -Force (Split-Path $archive), $target | Out-Null

    if (-not (Test-Path $archive)) {
        Write-Output "Downloading $($engine.From)"
        Invoke-WebRequest $engine.From -OutFile $archive -UseBasicParsing
    }
    $hash = (Get-FileHash $archive -Algorithm SHA256).Hash
    if ($hash -ne $engine.Hash) { throw "$archive has the wrong SHA-256: $hash" }

    # Unpacked in an empty folder of its own. Only the files named above leave it.
    $unpacked = Join-Path $Tools "downloads\engines\unpacked-$PID-$($engine.Name)"
    New-Item -ItemType Directory $unpacked | Out-Null
    try {
        & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $unpacked $engine.Files
        if ($LASTEXITCODE -ne 0) { throw "Could not unpack $archive" }
        foreach ($file in $engine.Files) { Copy-Item (Join-Path $unpacked $file) $target -Force }
    }
    finally { Remove-Item $unpacked -Recurse -Force }
    Write-Output "$($engine.Name): SHA-256 is right, $($engine.Files.Count) files in $target"
}

# Quintray's own rules for ImageMagick replace the ones it comes with. The profiles are additions.
foreach ($file in 'policy.xml', 'display-p3.icc', 'srgb.icc') {
    Copy-Item (Join-Path $repository "crates\core\assets\$file") (Join-Path $Tools 'engines\imagemagick') -Force
}

# ImageMagick cannot start without this file from Microsoft, and a new Windows does not have it.
# The Visual C++ build tools bring it along, in the folder of files that may be passed on.
$openmp = Get-ChildItem (Join-Path $Tools 'VSBuildTools\VC\Redist\MSVC\*\x64\Microsoft.VC*.OpenMP\vcomp140.dll') |
    Sort-Object { [version]$_.VersionInfo.ProductVersion } | Select-Object -Last 1
if (-not $openmp) { throw 'vcomp140.dll is not in the Visual C++ build tools' }
$signature = Get-AuthenticodeSignature $openmp.FullName
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation,') {
    throw "$($openmp.FullName) is not signed by Microsoft"
}
Copy-Item $openmp.FullName (Join-Path $Tools 'engines\imagemagick') -Force
Write-Output "vcomp140.dll $($openmp.VersionInfo.FileVersion): signed by Microsoft"
