<#
.SYNOPSIS
    Collecte statique 100 % lecture seule du poste Windows ShopBot (SB3) pour FabSBP M1.
.DESCRIPTION
    Niveau d'autorite materielle : LEVEL 0 — OFFLINE / PASSIVE ONLY.
    - N'ouvre AUCUN port COM ni canal USB.
    - Ne modifie AUCUN parametre, pilote ni fichier Windows.
    - Ne copie AUCUN fichier binaire proprietaire (.exe, .dll, .sys).
    Cree un sous-dossier "resultat-windows-sb3" dans le repertoire du script.
#>

$ErrorActionPreference = "Continue"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$OutDir    = Join-Path $ScriptDir "resultat-windows-sb3"
$InfDir    = Join-Path $OutDir "03-inf-pilotes"
$CfgDir    = Join-Path $OutDir "04-config-et-macros"
$SbpDir    = Join-Path $OutDir "05-corpus-sbp"

New-Item -ItemType Directory -Force -Path $OutDir, $InfDir, $CfgDir, $SbpDir | Out-Null

$SysReport = Join-Path $OutDir "01-systeme-et-usb.txt"
$Sb3Report = Join-Path $OutDir "02-inventaire-sb3.txt"

function Write-Section($Path, $Title) {
    Add-Content -Path $Path -Value ""
    Add-Content -Path $Path -Value ("=" * 72)
    Add-Content -Path $Path -Value $Title
    Add-Content -Path $Path -Value ("=" * 72)
}

Write-Host "[FabSBP M1] Collecte statique lecture seule en cours..." -ForegroundColor Cyan

# --- 1. Systeme et peripheriques USB / COM / FTDI / ShopBot ---
"FabSBP M1 — Rapport systeme & USB (lecture seule)" | Set-Content -Path $SysReport -Encoding UTF8
"Date : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')" | Add-Content -Path $SysReport

Write-Section $SysReport "Version Windows & Architecture"
try {
    $os = Get-WmiObject Win32_OperatingSystem
    "Caption      : $($os.Caption)"       | Add-Content -Path $SysReport
    "Version      : $($os.Version)"       | Add-Content -Path $SysReport
    "Architecture : $($os.OSArchitecture)"| Add-Content -Path $SysReport
} catch {
    "Erreur lecture Win32_OperatingSystem : $_" | Add-Content -Path $SysReport
}

Write-Section $SysReport "Peripheriques PnP (ShopBot, FTDI, VID_0403, Ports COM)"
try {
    $pnp = Get-WmiObject Win32_PnPEntity | Where-Object {
        $_.Name -match "ShopBot|FTDI|USB Serial|COM\d+" -or
        $_.PNPDeviceID -match "VID_0403|FTDIBUS|SHOPBOT" -or
        $_.Manufacturer -match "FTDI|ShopBot"
    }
    if ($pnp) {
        foreach ($d in $pnp) {
            "---" | Add-Content -Path $SysReport
            "Name         : $($d.Name)"         | Add-Content -Path $SysReport
            "Status       : $($d.Status)"       | Add-Content -Path $SysReport
            "Manufacturer : $($d.Manufacturer)" | Add-Content -Path $SysReport
            "Service      : $($d.Service)"      | Add-Content -Path $SysReport
            "Class        : $($d.PNPClass)"     | Add-Content -Path $SysReport
            "PNPDeviceID  : $($d.PNPDeviceID)"  | Add-Content -Path $SysReport
        }
    } else {
        "Aucun peripherique ShopBot/FTDI/COM detecte (verifier que le controleur est branche et sous tension)." | Add-Content -Path $SysReport
    }
} catch {
    "Erreur lecture Win32_PnPEntity : $_" | Add-Content -Path $SysReport
}

Write-Section $SysReport "Pilotes signes associes (ShopBot / FTDI)"
try {
    $drv = Get-WmiObject Win32_PnPSignedDriver | Where-Object {
        $_.DeviceName -match "ShopBot|FTDI|USB Serial" -or
        $_.DeviceID -match "VID_0403|FTDIBUS" -or
        $_.DriverProviderName -match "FTDI|ShopBot"
    }
    if ($drv) {
        foreach ($r in $drv) {
            "---" | Add-Content -Path $SysReport
            "DeviceName     : $($r.DeviceName)"         | Add-Content -Path $SysReport
            "DeviceID       : $($r.DeviceID)"           | Add-Content -Path $SysReport
            "DriverProvider : $($r.DriverProviderName)" | Add-Content -Path $SysReport
            "DriverVersion  : $($r.DriverVersion)"      | Add-Content -Path $SysReport
            "DriverDate     : $($r.DriverDate)"         | Add-Content -Path $SysReport
            "InfName        : $($r.InfName)"            | Add-Content -Path $SysReport
        }
    } else {
        "Aucun pilote signe FTDI/ShopBot remonte via Win32_PnPSignedDriver." | Add-Content -Path $SysReport
    }
} catch {
    "Erreur lecture Win32_PnPSignedDriver : $_" | Add-Content -Path $SysReport
}

# --- 2. Inventaire SB3 (metadonnees seulement, jamais de copie de binaire) ---
"FabSBP M1 — Inventaire statique SB3 & SbParts (lecture seule)" | Set-Content -Path $Sb3Report -Encoding UTF8
"Date : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')" | Add-Content -Path $Sb3Report

$CandidateInstallDirs = @(
    "C:\Program Files (x86)\ShopBot",
    "C:\Program Files\ShopBot",
    "C:\ShopBot"
)

Write-Section $Sb3Report "Repertoires d'installation ShopBot trouves"
$FoundInstallDirs = @()
foreach ($dir in $CandidateInstallDirs) {
    if (Test-Path $dir) {
        $FoundInstallDirs += $dir
        "TROUVE : $dir" | Add-Content -Path $Sb3Report
    }
}
if ($FoundInstallDirs.Count -eq 0) {
    "Aucun dossier standard trouve dans C:\Program Files*\ShopBot." | Add-Content -Path $Sb3Report
}

Write-Section $Sb3Report "Versions des executables et DLL (metadonnees seulement — aucun binaire copie)"
foreach ($dir in $FoundInstallDirs) {
    Get-ChildItem -Path $dir -Recurse -Include *.exe, *.dll -ErrorAction SilentlyContinue | ForEach-Object {
        $vi = $_.VersionInfo
        "$($_.FullName) | FileVersion=$($vi.FileVersion) | ProductVersion=$($vi.ProductVersion) | Product=$($vi.ProductName) | Size=$($_.Length)" |
            Add-Content -Path $Sb3Report
    }
}

# Verification presence ftd2xx.dll dans System32 / SysWOW64 (metadonnees seules)
Write-Section $Sb3Report "Presence de ftd2xx.dll dans Windows (metadonnees seulement)"
foreach ($sysDll in @("C:\Windows\System32\ftd2xx.dll", "C:\Windows\SysWOW64\ftd2xx.dll")) {
    if (Test-Path $sysDll) {
        $item = Get-Item $sysDll
        "$sysDll | FileVersion=$($item.VersionInfo.FileVersion) | Size=$($item.Length)" | Add-Content -Path $Sb3Report
    } else {
        "$sysDll : absent" | Add-Content -Path $Sb3Report
    }
}

# --- 3. Copie des fichiers texte .inf dans Drivers (pour lire VID/PID exacts) ---
Write-Section $Sb3Report "Fichiers .inf copies (texte seul)"
$InfCount = 0
foreach ($dir in $FoundInstallDirs) {
    Get-ChildItem -Path $dir -Recurse -Filter *.inf -ErrorAction SilentlyContinue | ForEach-Object {
        $InfCount++
        $destName = ("{0:D2}_{1}" -f $InfCount, $_.Name)
        Copy-Item -Path $_.FullName -Destination (Join-Path $InfDir $destName) -Force
        "COPIE INF : $($_.FullName) -> $destName" | Add-Content -Path $Sb3Report
    }
}

# --- 4. Copie des fichiers texte de configuration & macros (.sbc, .ini, C*.sbp, Custom\*.sbp) ---
$CandidateDataDirs = @(
    "C:\SbParts",
    "C:\ProgramData\ShopBot"
) + $FoundInstallDirs

Write-Section $Sb3Report "Fichiers de configuration et macros texte copies (.sbc, .ini, macros .sbp)"
$AllowedTextExt = @(".sbc", ".ini", ".cfg")
foreach ($root in $CandidateDataDirs) {
    if (-not (Test-Path $root)) { continue }
    $safeRootName = ($root -replace "[:\\ ]+", "_").Trim("_")
    $subOut = Join-Path $CfgDir $safeRootName

    Get-ChildItem -Path $root -Recurse -ErrorAction SilentlyContinue | Where-Object {
        (-not $_.PSIsContainer) -and (
            ($AllowedTextExt -contains $_.Extension.ToLower()) -or
            ($_.Extension.ToLower() -eq ".sbp" -and (
                $_.FullName -match "\\SbParts\\" -or
                $_.Name -match "^(C\d+|Custom\d+|MTC|my_).*\.sbp$"
            ))
        )
    } | ForEach-Object {
        $rel = $_.FullName.Substring($root.Length).TrimStart("\")
        $target = Join-Path $subOut $rel
        $targetParent = Split-Path -Parent $target
        New-Item -ItemType Directory -Force -Path $targetParent | Out-Null
        Copy-Item -Path $_.FullName -Destination $target -Force
        "COPIE CFG/MACRO : $($_.FullName)" | Add-Content -Path $Sb3Report
    }
}

Write-Host ""
Write-Host "[OK] Collecte terminee dans : $OutDir" -ForegroundColor Green
Write-Host "Pense a copier 3 a 5 fichiers .sbp reels de l'atelier dans : $SbpDir" -ForegroundColor Yellow
