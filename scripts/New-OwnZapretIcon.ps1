# Р“РµРЅРµСЂРёСЂСѓРµС‚ РёРєРѕРЅРєСѓ OwnZapret: С‰РёС‚ СЃ С‚СЂРµС‰РёРЅРѕР№ (РѕР±С…РѕРґ Р±Р»РѕРєРёСЂРѕРІРєРё).
# Р—Р°РїСѓСЃРє: powershell -ExecutionPolicy Bypass -File scripts\New-OwnZapretIcon.ps1
Add-Type -AssemblyName System.Drawing

$outDir = Join-Path $PSScriptRoot '..\native\assets'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$sizes = @(256, 128, 64, 48, 32, 24, 16)
$master = 256

function New-MasterBitmap([bool]$compact = $false) {
    $bmp = New-Object System.Drawing.Bitmap($master, $master, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    # Р¤РѕРЅ: СЃРєСЂСѓРіР»С‘РЅРЅС‹Р№ РєРІР°РґСЂР°С‚ РІ С†РІРµС‚Рµ РїР°РЅРµР»Рё РїСЂРёР»РѕР¶РµРЅРёСЏ
    $bgPath = New-Object System.Drawing.Drawing2D.GraphicsPath
    $r = if ($compact) { 40 } else { 48 }
    $bgPath.AddArc(4, 4, $r, $r, 180, 90)
    $bgPath.AddArc(($master - 4 - $r), 4, $r, $r, 270, 90)
    $bgPath.AddArc(($master - 4 - $r), ($master - 4 - $r), $r, $r, 0, 90)
    $bgPath.AddArc(4, ($master - 4 - $r), $r, $r, 90, 90)
    $bgPath.CloseFigure()
    $bgBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 24, 27, 31))
    $g.FillPath($bgBrush, $bgPath)

    # Р©РёС‚: РІ РєРѕРјРїР°РєС‚РЅРѕРј РІР°СЂРёР°РЅС‚Рµ РєСЂСѓРїРЅРµРµ, С‡С‚РѕР±С‹ С‡РёС‚Р°Р»СЃСЏ РІ 16px
    $shield = New-Object System.Drawing.Drawing2D.GraphicsPath
    $left = if ($compact) { 42.0 } else { 60.0 }
    $right = if ($compact) { 214.0 } else { 196.0 }
    $top = if ($compact) { 34.0 } else { 44.0 }
    $corner = if ($compact) { 40.0 } else { 34.0 }
    $shoulder = if ($compact) { 158.0 } else { 150.0 }
    $tip = if ($compact) { 224.0 } else { 212.0 }
    $cx = 128.0
    $shield.AddArc([single]$left, [single]$top, [single]$corner, [single]$corner, 180, 90)
    $shield.AddLine([single]($left + $corner / 2), [single]$top, [single]($right - $corner / 2), [single]$top)
    $shield.AddArc([single]($right - $corner), [single]$top, [single]$corner, [single]$corner, 270, 90)
    $shield.AddLine([single]$right, [single]($top + $corner / 2), [single]$right, [single]$shoulder)
    $shield.AddBezier([single]$right, [single]$shoulder, [single]$right, [single]($shoulder + 26), [single]($right - 30), [single]($tip - 12), [single]$cx, [single]$tip)
    $shield.AddBezier([single]$cx, [single]$tip, [single]($left + 30), [single]($tip - 12), [single]$left, [single]($shoulder + 26), [single]$left, [single]$shoulder)
    $shield.AddLine([single]$left, [single]$shoulder, [single]$left, [single]($top + $corner / 2))
    $shield.CloseFigure()

    $shieldBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 70, 140, 110))
    $g.FillPath($shieldBrush, $shield)

    if (-not $compact) {
        $edge = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 94, 205, 165), 4)
        $g.DrawPath($edge, $shield)
    }

    # РўСЂРµС‰РёРЅР°: РјРѕР»РЅРёСЏ, РїСЂРѕР±РёРІР°СЋС‰Р°СЏ С‰РёС‚
    $crackWidth = if ($compact) { 20 } else { 13 }
    $crackPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 240, 245, 250), $crackWidth)
    $crackPen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Miter
    $crackPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $crackPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pts = [System.Drawing.PointF[]]@(
        (New-Object System.Drawing.PointF(120, 18)),
        (New-Object System.Drawing.PointF(108, 104)),
        (New-Object System.Drawing.PointF(140, 116)),
        (New-Object System.Drawing.PointF(112, 166)),
        (New-Object System.Drawing.PointF(132, 220))
    )
    $g.DrawLines($crackPen, $pts)

    $g.Dispose()
    return $bmp
}

function ConvertTo-PngBytes([System.Drawing.Bitmap]$bitmap) {
    $ms = New-Object System.IO.MemoryStream
    $bitmap.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bytes = $ms.ToArray()
    $ms.Dispose()
    Write-Output -NoEnumerate ([byte[]]$bytes)
}

# РљР°РґСЂ РІ С„РѕСЂРјР°С‚Рµ DIB (BMP Р±РµР· С„Р°Р№Р»РѕРІРѕРіРѕ Р·Р°РіРѕР»РѕРІРєР°): 32bpp XOR + 1bpp AND-РјР°СЃРєР°.
function ConvertTo-DibBytes([System.Drawing.Bitmap]$bitmap) {
    $size = $bitmap.Width
    $rect = New-Object System.Drawing.Rectangle(0, 0, $size, $size)
    $data = $bitmap.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $stride = $data.Stride
    $buffer = New-Object byte[] ($stride * $size)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $buffer, 0, $buffer.Length)
    $bitmap.UnlockBits($data)

    $ms = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($ms)
    $maskStride = [int]([math]::Floor((($size + 31) / 32)) * 4)
    $imageSize = $size * $size * 4 + $maskStride * $size
    $bw.Write([UInt32]40)          # biSize
    $bw.Write([Int32]$size)        # biWidth
    $bw.Write([Int32]($size * 2))  # biHeight: XOR + AND
    $bw.Write([UInt16]1)           # biPlanes
    $bw.Write([UInt16]32)          # biBitCount
    $bw.Write([UInt32]0)           # biCompression = BI_RGB
    $bw.Write([UInt32]$imageSize)
    $bw.Write([Int32]0); $bw.Write([Int32]0)
    $bw.Write([UInt32]0); $bw.Write([UInt32]0)
    # РЎС‚СЂРѕРєРё СЃРЅРёР·Сѓ РІРІРµСЂС…
    for ($y = $size - 1; $y -ge 0; $y--) {
        $bw.Write($buffer, $y * $stride, $size * 4)
    }
    # AND-РјР°СЃРєР°: 0 = РЅРµРїСЂРѕР·СЂР°С‡РЅС‹Р№ РїРёРєСЃРµР»СЊ
    $emptyMask = New-Object byte[] ($maskStride * $size)
    $bw.Write($emptyMask, 0, $emptyMask.Length)
    $bw.Flush()
    $bytes = $ms.ToArray()
    $ms.Dispose()
    Write-Output -NoEnumerate ([byte[]]$bytes)
}

$masterBmp = New-MasterBitmap
$compactBmp = New-MasterBitmap -compact $true
$masterBmp.Save((Join-Path $outDir 'icon.png'), [System.Drawing.Imaging.ImageFormat]::Png)

$frames = New-Object System.Collections.ArrayList
foreach ($size in $sizes) {
    if ($size -eq $master) {
        # 256x256 С…СЂР°РЅРёРј РєР°Рє PNG (С‚Р°Рє РґРµР»Р°СЋС‚ РІСЃРµ СЃРѕРІСЂРµРјРµРЅРЅС‹Рµ .ico)
        [void]$frames.Add([byte[]](ConvertTo-PngBytes $masterBmp))
        continue
    }
    $source = if ($size -le 32) { $compactBmp } else { $masterBmp }
    $scaled = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($scaled)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.DrawImage($source, 0, 0, $size, $size)
    $g.Dispose()
    [void]$frames.Add([byte[]](ConvertTo-DibBytes $scaled))
    $scaled.Dispose()
}
$masterBmp.Dispose()
$compactBmp.Dispose()

# ICO: Р·Р°РіРѕР»РѕРІРѕРє + Р·Р°РїРёСЃРё РєР°С‚Р°Р»РѕРіР° + PNG-РєР°РґСЂС‹
$ico = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($ico)
$bw.Write([UInt16]0)                 # reserved
$bw.Write([UInt16]1)                 # type: icon
$bw.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $size = $sizes[$i]
    $dim = if ($size -ge 256) { 0 } else { $size }
    $bw.Write([Byte]$dim)
    $bw.Write([Byte]$dim)
    $bw.Write([Byte]0)               # palette
    $bw.Write([Byte]0)               # reserved
    $bw.Write([UInt16]1)             # planes
    $bw.Write([UInt16]32)            # bpp
    $bw.Write([UInt32]$frames[$i].Length)
    $bw.Write([UInt32]$offset)
    $offset += $frames[$i].Length
}
foreach ($frame in $frames) {
    $data = [byte[]]$frame
    $bw.Write($data, 0, $data.Length)
}
$bw.Flush()
[System.IO.File]::WriteAllBytes((Join-Path $outDir 'icon.ico'), $ico.ToArray())
$bw.Dispose()

Write-Host ("icon.ico: {0} bytes, sizes {1}" -f (Get-Item (Join-Path $outDir 'icon.ico')).Length, ($sizes -join ','))
