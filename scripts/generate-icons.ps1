param(
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\src-tauri\icons')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$output = [IO.Path]::GetFullPath($OutputDirectory)
[IO.Directory]::CreateDirectory($output) | Out-Null

function New-QuantDingerBitmap([int]$Size) {
    $bitmap = [System.Drawing.Bitmap]::new($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.Clear([System.Drawing.Color]::Transparent)

    $scale = $Size / 256.0
    $margin = [single](12 * $scale)
    $diameter = [single]($Size - (2 * $margin))
    $bounds = [System.Drawing.RectangleF]::new($margin, $margin, $diameter, $diameter)
    $round = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $radius = [single](52 * $scale)
    $diameterArc = $radius * 2
    $round.AddArc($bounds.X, $bounds.Y, $diameterArc, $diameterArc, 180, 90)
    $round.AddArc($bounds.Right - $diameterArc, $bounds.Y, $diameterArc, $diameterArc, 270, 90)
    $round.AddArc($bounds.Right - $diameterArc, $bounds.Bottom - $diameterArc, $diameterArc, $diameterArc, 0, 90)
    $round.AddArc($bounds.X, $bounds.Bottom - $diameterArc, $diameterArc, $diameterArc, 90, 90)
    $round.CloseFigure()

    $background = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        $bounds,
        [System.Drawing.Color]::FromArgb(255, 16, 34, 65),
        [System.Drawing.Color]::FromArgb(255, 8, 19, 38),
        135.0
    )
    $graphics.FillPath($background, $round)

    $glow = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        [System.Drawing.RectangleF]::new(0, 0, $Size, $Size),
        [System.Drawing.Color]::FromArgb(24, 104, 215, 255),
        [System.Drawing.Color]::FromArgb(6, 73, 110, 255),
        35.0
    )
    $graphics.FillPath($glow, $round)

    $gridPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(24, 146, 196, 255), [single](1.4 * $scale))
    foreach ($offset in 72, 128, 184) {
        $graphics.DrawLine($gridPen, [single](36 * $scale), [single]($offset * $scale), [single](220 * $scale), [single]($offset * $scale))
    }

    $chartPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(255, 100, 232, 255), [single](19 * $scale))
    $chartPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $chartPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $chartPen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $chart = [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(49 * $scale, 165 * $scale),
        [System.Drawing.PointF]::new(94 * $scale, 118 * $scale),
        [System.Drawing.PointF]::new(132 * $scale, 148 * $scale),
        [System.Drawing.PointF]::new(198 * $scale, 77 * $scale)
    )
    $graphics.DrawLines($chartPen, $chart)

    $qPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(255, 229, 240, 255), [single](15 * $scale))
    $qPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $qPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $graphics.DrawArc($qPen, [single](126 * $scale), [single](137 * $scale), [single](84 * $scale), [single](66 * $scale), 15, 155)
    $qPenEnd = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(255, 229, 240, 255), [single](14 * $scale))
    $qPenEnd.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $qPenEnd.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $graphics.DrawLine($qPenEnd, [single](165 * $scale), [single](172 * $scale), [single](201 * $scale), [single](205 * $scale))

    $dotBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 121, 247, 205))
    $graphics.FillEllipse($dotBrush, [single](185 * $scale), [single](64 * $scale), [single](27 * $scale), [single](27 * $scale))

    $qPen.Dispose()
    $qPenEnd.Dispose()
    $chartPen.Dispose()
    $gridPen.Dispose()
    $dotBrush.Dispose()
    $glow.Dispose()
    $background.Dispose()
    $round.Dispose()
    $graphics.Dispose()
    return $bitmap
}

$source = New-QuantDingerBitmap 512
try {
    foreach ($entry in @{
        'icon.png' = 512
        '128x128@2x.png' = 256
        '128x128.png' = 128
        '32x32.png' = 32
    }.GetEnumerator()) {
        $resized = [System.Drawing.Bitmap]::new($entry.Value, $entry.Value, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $g = [System.Drawing.Graphics]::FromImage($resized)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $g.DrawImage($source, 0, 0, $entry.Value, $entry.Value)
        $g.Dispose()
        $resized.Save((Join-Path $output $entry.Key), [System.Drawing.Imaging.ImageFormat]::Png)
        $resized.Dispose()
    }

    $iconBitmap = New-QuantDingerBitmap 256
    try {
        $iconHandle = $iconBitmap.GetHicon()
        try {
            $icon = [System.Drawing.Icon]::FromHandle($iconHandle)
            $stream = [IO.File]::Create((Join-Path $output 'icon.ico'))
            try {
                $icon.Save($stream)
            } finally {
                $stream.Dispose()
                $icon.Dispose()
            }
        } finally {
            Add-Type -Namespace Native -Name IconCleanup -MemberDefinition '[DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr handle);'
            [Native.IconCleanup]::DestroyIcon($iconHandle) | Out-Null
        }
    } finally {
        $iconBitmap.Dispose()
    }
} finally {
    $source.Dispose()
}

Get-ChildItem -LiteralPath $output -File | Select-Object Name, Length
