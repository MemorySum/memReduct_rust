<#
.SYNOPSIS
  Draws the Mem Reduct application icon and packs it into a multi-size .ico.

.DESCRIPTION
  The artwork is generated from the application theme: a rounded square in the
  accent blue with three white bars, the memory usage meter shown in the app.
  Every size is stored as a 32-bit BMP entry, which every windres version reads.

.EXAMPLE
  pwsh -NoProfile -File tools\make-icon.ps1
  pwsh -NoProfile -File tools\make-icon.ps1 -PreviewDir target\icon-preview
#>

[CmdletBinding()]
param(
    [string]$Output = (Join-Path $PSScriptRoot '..\assets\memreduct.ico'),
    [string]$PreviewDir = '',
    [int[]]$Sizes = @(16, 24, 32, 48, 64, 128, 256)
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-RoundedPath {
    param([float]$X, [float]$Y, [float]$W, [float]$H, [float]$R)
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = [Math]::Min($R * 2, [Math]::Min($W, $H))
    $path.AddArc($X, $Y, $d, $d, 180, 90)
    $path.AddArc($X + $W - $d, $Y, $d, $d, 270, 90)
    $path.AddArc($X + $W - $d, $Y + $H - $d, $d, $d, 0, 90)
    $path.AddArc($X, $Y + $H - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function New-IconBitmap {
    param([int]$Size)

    $bitmap = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.Clear([System.Drawing.Color]::Transparent)

    $s = [float]$Size
    $radius = [Math]::Max(2.0, [Math]::Round($s * 0.22))

    # Background: the accent blue of the dark theme, light at the top.
    $background = New-RoundedPath 0 0 $s $s $radius
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        (New-Object System.Drawing.PointF(0, 0)),
        (New-Object System.Drawing.PointF(0, $s)),
        [System.Drawing.Color]::FromArgb(255, 0x4b, 0x8f, 0xf7),
        [System.Drawing.Color]::FromArgb(255, 0x1d, 0x4e, 0xd8))
    $graphics.FillPath($brush, $background)

    # A thin light rim keeps the shape readable on a dark taskbar.
    $rimWidth = [Math]::Max(1.0, [Math]::Round($s / 32.0))
    $inset = $rimWidth / 2.0
    $rim = New-RoundedPath $inset $inset ($s - $rimWidth) ($s - $rimWidth) ([Math]::Max(1.0, $radius - $inset))
    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(80, 255, 255, 255), $rimWidth)
    $graphics.DrawPath($pen, $rim)

    # Three bars: the memory usage meter, longest at the top.
    $boxLeft = [Math]::Round($s * 0.22)
    $boxWidth = [Math]::Round($s * 0.56)
    $barHeight = [Math]::Max(1.0, [Math]::Round($s * 0.115))
    $gap = [Math]::Max(1.0, [Math]::Round($s * 0.065))
    $total = $barHeight * 3 + $gap * 2
    $top = [Math]::Round(($s - $total) / 2.0)
    $widths = @(1.0, 0.70, 0.46)
    $alphas = @(255, 225, 180)
    # Antialiasing washes the bars out below 32 pixels: draw them crisp and
    # solid at the sizes the taskbar and the file list use.
    if ($Size -le 24) {
        $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::None
        $alphas = @(255, 255, 255)
    }
    for ($i = 0; $i -lt 3; $i++) {
        $width = [Math]::Max(1.0, [Math]::Round($boxWidth * $widths[$i]))
        $y = $top + $i * ($barHeight + $gap)
        $barBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb($alphas[$i], 255, 255, 255))
        if ($Size -le 24) {
            # A rounded end is a stair-step at this size: use a plain bar.
            $graphics.FillRectangle($barBrush, $boxLeft, $y, $width, $barHeight)
        } else {
            $bar = New-RoundedPath $boxLeft $y $width $barHeight ($barHeight / 2.0)
            $graphics.FillPath($barBrush, $bar)
            $bar.Dispose()
        }
        $barBrush.Dispose()
    }

    $pen.Dispose()
    $brush.Dispose()
    $background.Dispose()
    $rim.Dispose()
    $graphics.Dispose()
    return $bitmap
}

function ConvertTo-IconEntry {
    param([System.Drawing.Bitmap]$Bitmap)

    $width = $Bitmap.Width
    $height = $Bitmap.Height
    $maskRow = [int]([Math]::Ceiling($width / 32.0) * 4)
    $stream = New-Object System.IO.MemoryStream
    $writer = New-Object System.IO.BinaryWriter($stream)

    # BITMAPINFOHEADER: the stored height covers the colour data and the mask.
    $writer.Write([uint32]40)
    $writer.Write([int32]$width)
    $writer.Write([int32]($height * 2))
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]0)
    $writer.Write([uint32]0)
    $writer.Write([int32]0)
    $writer.Write([int32]0)
    $writer.Write([uint32]0)
    $writer.Write([uint32]0)

    # Colour data, bottom-up, as BGRA.
    for ($y = $height - 1; $y -ge 0; $y--) {
        for ($x = 0; $x -lt $width; $x++) {
            $pixel = $Bitmap.GetPixel($x, $y)
            $writer.Write([byte]$pixel.B)
            $writer.Write([byte]$pixel.G)
            $writer.Write([byte]$pixel.R)
            $writer.Write([byte]$pixel.A)
        }
    }

    # AND mask: one bit per pixel, transparent where the alpha channel is 0.
    for ($y = $height - 1; $y -ge 0; $y--) {
        $row = [byte[]]::new($maskRow)
        for ($x = 0; $x -lt $width; $x++) {
            if ($Bitmap.GetPixel($x, $y).A -eq 0) {
                # [int] rounds in PowerShell, so the byte index needs a floor.
                $byte = [int][Math]::Floor($x / 8)
                $row[$byte] = $row[$byte] -bor (0x80 -shr ($x % 8))
            }
        }
        $writer.Write($row)
    }

    $writer.Flush()
    $bytes = $stream.ToArray()
    $writer.Dispose()
    $stream.Dispose()
    return $bytes
}

$entries = @()
foreach ($size in $Sizes) {
    $bitmap = New-IconBitmap -Size $size
    # The cast keeps the array a byte[]: a function return is unrolled into
    # an object[], which BinaryWriter.Write would take for a single value.
    $entries += [pscustomobject]@{ Size = $size; Bitmap = $bitmap; Data = [byte[]](ConvertTo-IconEntry -Bitmap $bitmap) }
}

$outputPath = [System.IO.Path]::GetFullPath($Output)
$outputDir = Split-Path $outputPath -Parent
if (-not (Test-Path $outputDir)) { New-Item -ItemType Directory -Force -Path $outputDir | Out-Null }

$file = [System.IO.File]::Create($outputPath)
$writer = New-Object System.IO.BinaryWriter($file)
$writer.Write([uint16]0)
$writer.Write([uint16]1)
$writer.Write([uint16]$entries.Count)

$offset = 6 + 16 * $entries.Count
foreach ($entry in $entries) {
    $dimension = if ($entry.Size -ge 256) { 0 } else { $entry.Size }
    $writer.Write([byte]$dimension)
    $writer.Write([byte]$dimension)
    $writer.Write([byte]0)
    $writer.Write([byte]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]$entry.Data.Length)
    $writer.Write([uint32]$offset)
    $offset += $entry.Data.Length
}
foreach ($entry in $entries) { $writer.Write($entry.Data) }
$writer.Dispose()
$file.Dispose()

if ($PreviewDir) {
    if (-not (Test-Path $PreviewDir)) { New-Item -ItemType Directory -Force -Path $PreviewDir | Out-Null }
    foreach ($entry in $entries) {
        $entry.Bitmap.Save((Join-Path $PreviewDir ("icon-{0}.png" -f $entry.Size)), [System.Drawing.Imaging.ImageFormat]::Png)
    }
}

foreach ($entry in $entries) { $entry.Bitmap.Dispose() }

Write-Host ("wrote {0} ({1} bytes, sizes: {2})" -f $outputPath, (Get-Item $outputPath).Length, (($entries | ForEach-Object { $_.Size }) -join ', '))