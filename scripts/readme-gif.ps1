# Windows only. Use the built-in GIF encoder on the mock transfer frames.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore
$log = & node (Join-Path $PSScriptRoot 'readme-shots.mjs') --frames
if ($LASTEXITCODE -ne 0) { throw 'README screenshots failed' }
$frames = ($log | Where-Object { $_ -like 'Frames *' }) -replace '^Frames ', ''
$files = @(Get-ChildItem -LiteralPath $frames -Filter '*.png' | Sort-Object Name)
if ($files.Count -ne 22) { throw 'Missing transfer frames' }

# WPF drops animation delays. Keep each frame's local palette and add the timing explicitly.
$gif = [IO.MemoryStream]::new()
try {
    foreach ($file in $files) {
        $encoder = [Windows.Media.Imaging.GifBitmapEncoder]::new()
        $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create([uri]$file.FullName, 'None', 'OnLoad'))
        $stream = [IO.MemoryStream]::new()
        try {
            $encoder.Save($stream)
            $bytes = $stream.ToArray()
        } finally {
            $stream.Dispose()
        }
        if ($bytes[13] -ne 44 -or $bytes[-1] -ne 59) { throw 'Unexpected GIF header or trailer' }
        if ($gif.Length -eq 0) {
            $gif.Write($bytes, 0, 13)
            $gif.Write([byte[]](33,255,11) + [Text.Encoding]::ASCII.GetBytes('NETSCAPE2.0') + [byte[]](3,1,0,0,0), 0, 19)
        }
        $delay = [uint16]($file.BaseName.Split('-')[1])
        $gif.Write([byte[]](33,249,4,4,($delay -band 255),($delay -shr 8),0,0), 0, 8)
        $gif.Write($bytes, 13, $bytes.Length - 14)
    }
    $gif.WriteByte(59)
    $output = Join-Path $PSScriptRoot '../docs/media/send-to-deck.gif'
    [IO.File]::WriteAllBytes($output, $gif.ToArray())
    Write-Output $output
} finally {
    $gif.Dispose()
}
