$ErrorActionPreference = "Stop"
$spRoot = $PSScriptRoot
$fixtureDir = Join-Path $spRoot "tmp\fixture"
New-Item -ItemType Directory -Force -Path $fixtureDir | Out-Null

# 1. File fixture
"SKIFF_SP03_FILE_TOKEN_9481`nKorean line: 스키프 파일 읽기 검증" | Out-File -FilePath (Join-Path $fixtureDir "hello.txt") -Encoding utf8

# 2. Image fixture (240x100 PNG with bright blue background and crisp white text "SKIFF42")
Add-Type -AssemblyName System.Drawing
$bmp = New-Object System.Drawing.Bitmap 240, 100
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.Clear([System.Drawing.Color]::FromArgb(25, 45, 180))
$font = New-Object System.Drawing.Font("Consolas", 28, [System.Drawing.FontStyle]::Bold)
$brush = [System.Drawing.Brushes]::White
$g.DrawString("SKIFF42", $font, $brush, 25, 25)
$g.Dispose()
$font.Dispose()
$bmp.Save((Join-Path $fixtureDir "sample.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

# 3. Copy MCP echo server into fixture
Copy-Item -Force (Join-Path $spRoot "echo-mcp.mjs") (Join-Path $fixtureDir "echo-mcp.mjs")

# 4. Initialize disposable git repo inside fixture
if (-not (Test-Path (Join-Path $fixtureDir ".git"))) {
    git -C $fixtureDir init -b main | Out-Null
    git -C $fixtureDir config user.name "Skiff Fixture"
    git -C $fixtureDir config user.email "fixture@local.test"
    git -C $fixtureDir add hello.txt sample.png echo-mcp.mjs | Out-Null
    git -C $fixtureDir commit -m "chore: sp03 fixture" | Out-Null
}

Write-Output "SP-03 fixture ready at $fixtureDir"
