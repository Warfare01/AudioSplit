# Construit AudioSplit en version publiée puis crée l'installateur Windows.
#
# Prérequis : Rust (cargo) et NSIS 3 (makensis, avec la langue française).
# Utilisation, depuis la racine du projet :
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1
#
# Résultat : dist\AudioSplit-<version>-setup.exe

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    # Une seule version fait foi : celle de Cargo.toml. Le script NSIS doit
    # porter exactement la même (vérifié ci-dessous).
    $cargoVersion = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    $nsisVersion = (Select-String -Path "installer\audiosplit.nsi" -Pattern '!define APP_VERSION "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    if (-not $cargoVersion -or -not $nsisVersion) {
        throw "Impossible de lire le numéro de version dans Cargo.toml ou installer\audiosplit.nsi."
    }
    if ($cargoVersion -ne $nsisVersion) {
        throw "Versions différentes : Cargo.toml = $cargoVersion, installer\audiosplit.nsi = $nsisVersion. Alignez-les avant de compiler."
    }

    Write-Host "1/2  Compilation de la version publiée (cargo build --release)..."
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "La compilation Rust a échoué."
    }

    $exe = Join-Path $root "target\release\audiosplit.exe"
    if (-not (Test-Path $exe)) {
        throw "L'exécutable $exe est introuvable."
    }

    $makensis = $null
    $cmd = Get-Command "makensis" -ErrorAction SilentlyContinue
    if ($cmd) { $makensis = $cmd.Source }
    if (-not $makensis) {
        foreach ($candidate in @(
            "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
            "$env:ProgramFiles\NSIS\makensis.exe"
        )) {
            if ($candidate -and (Test-Path $candidate)) { $makensis = $candidate; break }
        }
    }
    if (-not $makensis) {
        throw "NSIS est introuvable. Installez NSIS 3 (https://nsis.sourceforge.io/) puis relancez ce script."
    }

    $dist = Join-Path $root "dist"
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $output = Join-Path $dist "AudioSplit-$cargoVersion-setup.exe"
    if (Test-Path $output) { Remove-Item -Force $output }

    Write-Host "2/2  Création de l'installateur avec NSIS..."
    & $makensis (Join-Path $root "installer\audiosplit.nsi")
    if ($LASTEXITCODE -ne 0) {
        throw "NSIS n'a pas pu créer l'installateur."
    }
    if (-not (Test-Path $output)) {
        throw "L'installateur attendu est introuvable : $output"
    }

    Write-Host ""
    Write-Host "Installateur prêt : $output"
    Write-Host ("Taille : {0:N1} Mo" -f ((Get-Item $output).Length / 1MB))
} finally {
    Pop-Location
}
