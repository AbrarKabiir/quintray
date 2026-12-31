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
    @{
        Name  = 'qpdf'
        From  = 'https://github.com/qpdf/qpdf/releases/download/v12.4.4/qpdf-12.4.4-msvc64.zip'
        Hash  = '1923ff288877af3ed67dcf3cfa2ef17eebb7e7b230f6775beeb2aa85dbd6cdad'
        # The Visual C++ files come from Microsoft, with permission to pass them on.
        Files = @(
            'qpdf-12.4.4-msvc64/bin/qpdf.exe', 'qpdf-12.4.4-msvc64/bin/qpdf30.dll'
            'qpdf-12.4.4-msvc64/bin/msvcp140.dll', 'qpdf-12.4.4-msvc64/bin/vcruntime140.dll'
            'qpdf-12.4.4-msvc64/bin/vcruntime140_1.dll'
        )
    }
    @{
        # Without the parts that run JavaScript and XFA forms.
        Name  = 'pdfium'
        From  = 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8244/pdfium-win-x64.tgz'
        Hash  = '10b05c6add7e0cdc5d675321b794215356c3ec48bff410c673d62a83538b798b'
        Files = @('bin/pdfium.dll', 'LICENSE', 'licenses')
    }
    @{
        # An installer. It is unpacked and never run, so nothing in Windows changes.
        Name  = 'tesseract'
        From  = 'https://github.com/tesseract-ocr/tesseract/releases/download/5.5.6/tesseract-ocr-w64-setup-5.5.6.20261219.exe'
        Hash  = '094084a2c183be3b2d834ae5e15a942ebb85695ea164b1364e50d650c931d7e8'
        Files = @(
            'tesseract.exe', 'doc/LICENSE', 'doc/sbom.spdx.json'
            'libLerc.dll', 'libarchive-13.dll', 'libb2-1.dll', 'libbrotlicommon.dll', 'libbrotlidec.dll'
            'libbz2-1.dll', 'libc++.dll', 'libcurl-4.dll', 'libdeflate.dll', 'libgif-7.dll', 'libiconv-2.dll'
            'libidn2-0.dll', 'libintl-8.dll', 'libjpeg-8.dll', 'libleptonica-6.dll', 'liblz4.dll'
            'liblzma-5.dll', 'libopenjp2-7.dll', 'libpng16-16.dll', 'libpsl-5.dll', 'libsharpyuv-0.dll'
            'libssh2-1.dll', 'libtesseract-5.dll', 'libtiff-6.dll', 'libunistring-5.dll', 'libwebp-7.dll'
            'libwebpmux-3.dll', 'libz-1.dll', 'libzstd.dll', 'zlib1.dll'
            'tessdata/pdf.ttf'
        )
    }
)

# The "best" languages of Tesseract, all from one commit. Each is a single file.
$languages = @{
    eng = '8280aed0782fe27257a68ea10fe7ef324ca0f8d85bd2fd145d1c2b560bcb66ba'
    ben = '1cd0129288d1f74f6661c35e638e487bd146a66bb732ecd9e011e48dcb0df623'
    osd = '9cf5d576fcc47564f11265841e5ca839001e7e6f38ff7f7aacf46d15a96b00ff'
}
$best = 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/62367fe704461011109aafb29855b0ebb74b6f3d'

$downloads = Join-Path $Tools 'downloads\engines'
New-Item -ItemType Directory -Force $downloads | Out-Null

# Downloads a file once. Returns where it is, if its SHA-256 is the expected one.
function Get-Checked([string]$From, [string]$Hash) {
    $file = Join-Path $downloads (Split-Path $From -Leaf)
    if (-not (Test-Path $file)) {
        Write-Host "Downloading $From"
        Invoke-WebRequest $From -OutFile $file -UseBasicParsing
    }
    $found = (Get-FileHash $file -Algorithm SHA256).Hash
    if ($found -ne $Hash) { throw "$file has the wrong SHA-256: $found" }
    $file
}

# Windows can open every archive here except an installer. For that one 7-Zip is needed, unpacked too.
$sevenZip = Join-Path $downloads '7zip-26.07\7z.exe'
if (-not (Test-Path $sevenZip)) {
    $small = Get-Checked 'https://github.com/ip7z/7zip/releases/download/26.07/7zr.exe' '62eaefc9b69b9e9946438f552ba465521988c10611ed5e703e6bbb15747f2beb'
    $whole = Get-Checked 'https://github.com/ip7z/7zip/releases/download/26.07/7z2607-x64.exe' '8e060d5a418d7f546bfe731676c8eccf7955f529f17b15a33bf4059200c37e49'
    & $small x "-o$(Split-Path $sevenZip)" $whole | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Could not unpack 7-Zip' }
}

foreach ($engine in $engines) {
    $target = Join-Path $Tools "engines\$($engine.Name)"
    New-Item -ItemType Directory -Force $target | Out-Null
    $archive = Get-Checked $engine.From $engine.Hash

    # Unpacked in an empty folder of its own. Only the files named above leave it.
    $unpacked = Join-Path $downloads "unpacked-$PID-$($engine.Name)"
    New-Item -ItemType Directory $unpacked | Out-Null
    try {
        if ($archive -like '*.exe') { & $sevenZip x "-o$unpacked" $archive | Out-Null }
        else { & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $unpacked $engine.Files }
        if ($LASTEXITCODE -ne 0) { throw "Could not unpack $archive" }
        foreach ($file in $engine.Files) {
            # Tesseract looks for its data in a folder with this name.
            $place = if ($file -like 'tessdata/*') { Join-Path $target 'tessdata' } else { $target }
            New-Item -ItemType Directory -Force $place | Out-Null
            Copy-Item (Join-Path $unpacked $file) $place -Recurse -Force
        }
    }
    finally { Remove-Item $unpacked -Recurse -Force }
    Write-Output "$($engine.Name): SHA-256 is right, $($engine.Files.Count) files in $target"
}

foreach ($language in $languages.Keys) {
    $file = Get-Checked "$best/$language.traineddata" $languages[$language]
    Copy-Item $file (Join-Path $Tools 'engines\tesseract\tessdata') -Force
    Write-Output "$language`: SHA-256 is right"
}

# qpdf has the same licence as Tesseract, but its zip only names it.
Copy-Item (Join-Path $Tools 'engines\tesseract\LICENSE') (Join-Path $Tools 'engines\qpdf\LICENSE') -Force

# Quintray's own rules for ImageMagick replace the ones it comes with. The profiles are additions.
foreach ($file in 'policy.xml', 'display-p3.icc', 'srgb.icc') {
    Copy-Item (Join-Path $repository "crates\core\assets\$file") (Join-Path $Tools 'engines\imagemagick') -Force
}

# Tesseract understands paths in every script only when Windows is told so by this file beside it.
Copy-Item (Join-Path $repository 'crates\core\assets\tesseract.exe.manifest') (Join-Path $Tools 'engines\tesseract') -Force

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
