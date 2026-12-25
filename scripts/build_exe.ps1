<#
.SYNOPSIS
    3-Stage Pure Rust Release Build for Classroom Manager v4.0.0 (zero Python / zero PyInstaller).
    Outputs:
      - dist\ClassroomTeacher.exe
      - dist\ClassroomStudent.exe
      - dist\ClassroomManagerSetup.exe (embeds both EXEs + setup_firewall.ps1)
#>
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    $Dist = Join-Path $Root "dist"
    New-Item -ItemType Directory -Force -Path $Dist | Out-Null

    Write-Host "=== [1/3] Сборка ClassroomTeacher.exe и ClassroomStudent.exe (release) ===" -ForegroundColor Cyan
    cargo build --release -p cm-teacher -p cm-student
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed for teacher/student (exit $LASTEXITCODE)" }

    Copy-Item -Force (Join-Path $Root "target\release\ClassroomTeacher.exe") (Join-Path $Dist "ClassroomTeacher.exe")
    Copy-Item -Force (Join-Path $Root "target\release\ClassroomStudent.exe") (Join-Path $Dist "ClassroomStudent.exe")

    $tSize = (Get-Item (Join-Path $Dist "ClassroomTeacher.exe")).Length
    $sSize = (Get-Item (Join-Path $Dist "ClassroomStudent.exe")).Length
    Write-Host ("  Teacher: {0:N2} МБ | Student: {1:N2} МБ" -f ($tSize/1MB), ($sSize/1MB)) -ForegroundColor Green

    Write-Host "=== [2/3] Сборка ClassroomManagerSetup.exe (встраивание бинарников) ===" -ForegroundColor Cyan
    cargo build --release -p cm-installer
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed for installer (exit $LASTEXITCODE)" }

    Copy-Item -Force (Join-Path $Root "target\release\ClassroomManagerSetup.exe") (Join-Path $Dist "ClassroomManagerSetup.exe")
    $iSize = (Get-Item (Join-Path $Dist "ClassroomManagerSetup.exe")).Length
    Write-Host ("  Setup:   {0:N2} МБ" -f ($iSize/1MB)) -ForegroundColor Green

    if ($iSize -le ($tSize + $sSize)) {
        throw "ClassroomManagerSetup.exe ($iSize bytes) did not embed Teacher ($tSize) + Student ($sSize)!"
    }

    Write-Host "=== [3/3] Готово! Артефакты сохранены в dist\ ===" -ForegroundColor Cyan
    Get-ChildItem $Dist -Filter "*.exe" | Select-Object Name, @{N="Size_MB";E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
}
finally {
    Pop-Location
}
