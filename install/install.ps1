# ViceSave installer. Read this before you run it.
#
# What it does, in order:
#   1. Looks for your game: larp, larp-amd, GIMZZY's build, Nerr, Vodka or MiniXS. It checks a running
#      game first, then searches your Desktop, Downloads, Documents, Games and drives a few folders deep.
#      It only reads while searching.
#   2. Shows you what it found and asks "Install ViceSave there? (Y/N)". Nothing changes before you say Y.
#   3. Copies at most three files into that game (below). It never deletes anything.
#
# No admin rights, no internet, no registry, nothing outside the game's folders.
#
# It copies:
#   mods\ViceSave.asi          always (the mod)
#   mods\ViceHook.dll          only if there isn't one (Kerosene's is kept if you have it)
#   xinput1_4.dll (loader)     only if there isn't one: larp's bin folder, or beside vodka.exe. MiniXS
#                              needs none. A different one already there is only replaced if you say yes,
#                              after a copy is put in ViceSave-backup.
# Uninstall: delete mods\ViceSave.asi and the mods\ViceSave folder. Leave ViceHook and the loader if another
# mod (Kerosene) uses them; otherwise delete them too.
param([string]$Target = "", [switch]$Yes)
$ErrorActionPreference = "Stop"
# The zip's own layout: bin\xinput1_4.dll, mods\ViceHook.dll, mods\ViceSave.asi.
$Asi = Join-Path $PSScriptRoot "mods\ViceSave.asi"
$Hook = Join-Path $PSScriptRoot "mods\ViceHook.dll"
$Loader = Join-Path $PSScriptRoot "bin\xinput1_4.dll"

function Say($text) { Write-Host $text }

# One install target: where mods go, where the loader goes ("" = none needed), and its name.
function Layout($kind, $root) {
    switch ($kind) {
        "larp"   { [pscustomobject]@{ Kind = "larp";   Root = $root; Mods = (Join-Path $root "mods"); Loader = (Join-Path $root "bin") } }
        "vodka"  { [pscustomobject]@{ Kind = "Vodka";  Root = $root; Mods = (Join-Path $root "mods"); Loader = $root } }
        "minixs" { [pscustomobject]@{ Kind = "MiniXS"; Root = $root; Mods = $root; Loader = "" } }
    }
}

# What a folder or file is: a larp folder (bin\larp.exe), Nerr (runtime\bin\larp.exe), Vodka (vodka.exe),
# or MiniXS (MiniXS.exe: its mods live in %LOCALAPPDATA%\larp\mods).
function Classify($path) {
    if (-not $path) { return $null }
    $path = $path.Trim('"')
    if (Test-Path $path -PathType Leaf) {
        $name = Split-Path $path -Leaf
        $dir = Split-Path $path -Parent
        if ($name -ieq "vodka.exe" -or $name -ieq "vodka-launcher.exe") { return Layout "vodka" $dir }
        if ($name -ieq "MiniXS.exe") { return Layout "minixs" (Join-Path $env:LOCALAPPDATA "larp\mods") }
        if ($name -ieq "larp.exe" -and (Split-Path $dir -Leaf) -ieq "bin") { return Classify (Split-Path $dir -Parent) }
        return Classify $dir
    }
    if (-not (Test-Path $path -PathType Container)) { return $null }
    if (Test-Path (Join-Path $path "bin\larp.exe")) { return Layout "larp" $path }
    if (Test-Path (Join-Path $path "runtime\bin\larp.exe")) { return Layout "larp" (Join-Path $path "runtime") }
    if (Test-Path (Join-Path $path "vodka.exe")) { return Layout "vodka" $path }
    if (Test-Path (Join-Path $path "MiniXS.exe")) { return Layout "minixs" (Join-Path $env:LOCALAPPDATA "larp\mods") }
    if ((Split-Path $path -Leaf) -ieq "bin" -and (Test-Path (Join-Path $path "larp.exe"))) { return Classify (Split-Path $path -Parent) }
    return $null
}

function Find-Games {
    $found = @()
    # A running game or launcher says exactly where it is.
    foreach ($p in Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^(larp|vodka|vodka-launcher|MiniXS)$' }) {
        try { $found += Classify $p.Path } catch {}
    }
    # MiniXS's mods folder exists once MiniXS has run.
    $mx = Join-Path $env:LOCALAPPDATA "larp\mods"
    if (Test-Path $mx) { $found += Layout "minixs" $mx }
    # The usual places, a few folders deep.
    $roots = @("$env:USERPROFILE\Desktop", "$env:USERPROFILE\Downloads", "$env:USERPROFILE\Documents", "$env:USERPROFILE\Games", $env:USERPROFILE)
    $roots += Get-PSDrive -PSProvider FileSystem -ErrorAction SilentlyContinue | Where-Object { $_.Free -ne $null } | ForEach-Object { $_.Root }
    foreach ($r in $roots | Select-Object -Unique) {
        if (-not (Test-Path $r)) { continue }
        Get-ChildItem -Path $r -Recurse -Depth 4 -File -Include larp.exe, vodka.exe, MiniXS.exe -ErrorAction SilentlyContinue |
            ForEach-Object { $c = Classify $_.FullName; if ($c) { $found += $c } }
    }
    $found | Where-Object { $_ } | Sort-Object Mods -Unique
}

function Same-File($a, $b) {
    (Test-Path $a) -and (Test-Path $b) -and ((Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash)
}

function Install($t) {
    Say ""
    Say "Installing into $($t.Kind): $($t.Root)"
    New-Item -ItemType Directory -Force -Path $t.Mods | Out-Null
    Copy-Item $Asi (Join-Path $t.Mods "ViceSave.asi") -Force
    Say "  mods\ViceSave.asi             installed"

    $vh = Join-Path $t.Mods "ViceHook.dll"
    if (Test-Path $vh) { Say "  mods\ViceHook.dll             kept (already there, e.g. Kerosene's)" }
    else { Copy-Item $Hook $vh; Say "  mods\ViceHook.dll             installed" }

    if ($t.Loader) {
        New-Item -ItemType Directory -Force -Path $t.Loader | Out-Null
        $ld = Join-Path $t.Loader "xinput1_4.dll"
        $ours = $Loader
        $where = if ($t.Kind -eq "Vodka") { "xinput1_4.dll (beside vodka.exe)" } else { "bin\xinput1_4.dll" }
        if (-not (Test-Path $ld)) { Copy-Item $ours $ld; Say "  $where   installed (the loader)" }
        elseif (Same-File $ld $ours) { Say "  $where   already there" }
        else {
            Say "  $where is already there, from another mod (Kerosene's loader works too)."
            $a = if ($Yes) { "y" } else { Read-Host "  Keep it? Y = keep (recommended), N = replace it with ViceSave's" }
            if ($a -match '^[Nn]') {
                $bk = Join-Path $t.Root "ViceSave-backup"
                New-Item -ItemType Directory -Force -Path $bk | Out-Null
                Copy-Item $ld (Join-Path $bk "xinput1_4.dll") -Force
                Copy-Item $ours $ld -Force
                Say "  replaced; the old one is in ViceSave-backup"
            } else { Say "  kept" }
        }
    } else {
        Say "  no loader needed: $($t.Kind) loads its mods folder itself"
    }
    Say ""
    Say "Done. Start the game as usual and press Page Down to save. The first press or two set ViceSave up."
}

Say "ViceSave installer"
Say "------------------"
Say "(You should have read install.ps1 before running this. Close this window now if you haven't.)"
foreach ($f in $Asi, $Hook, $Loader) {
    if (-not (Test-Path $f)) { Say "$f is missing: extract the whole zip first, then run install.bat from there."; exit 1 }
}

$targets = @()
if ($Target) {
    $t = Classify $Target
    if (-not $t) { Say "That isn't a larp, larp-amd, GIMZZY, Nerr, Vodka or MiniXS game folder: $Target"; exit 1 }
    $targets = @($t)
} else {
    Say "Looking for your game (larp, larp-amd, GIMZZY's build, Nerr, Vodka, MiniXS)..."
    $targets = @(Find-Games)
}

while ($targets.Count -eq 0) {
    Say ""
    Say "Couldn't find it. Drag the file you start the game with (larp.exe, vodka.exe, MiniXS.exe, or its"
    Say "launcher) or its folder onto this window, then press Enter. Or just Enter to stop."
    $p = Read-Host "Game"
    if (-not $p) { exit 1 }
    $t = Classify $p
    if ($t) { $targets = @($t) } else { Say "That isn't a game folder ViceSave knows." }
}

if ($targets.Count -gt 1) {
    Say ""
    Say "Found more than one:"
    for ($i = 0; $i -lt $targets.Count; $i++) { Say ("  [{0}] {1}: {2}" -f ($i + 1), $targets[$i].Kind, $targets[$i].Root) }
    $n = Read-Host "Which one? (number)"
    if (-not ($n -as [int]) -or [int]$n -lt 1 -or [int]$n -gt $targets.Count) { Say "Nothing installed."; exit 1 }
    $pick = $targets[[int]$n - 1]
} else {
    $pick = $targets[0]
    Say ""
    Say "Found $($pick.Kind): $($pick.Root)"
    if (-not $Yes) {
        $a = Read-Host "Install ViceSave there? (Y/N)"
        if ($a -notmatch '^[Yy]') { Say "Nothing installed."; exit 1 }
    }
}

if (Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^(larp|vodka|MiniXS)$' }) {
    Say ""
    Say "The game is running. Close it first, then run install.bat again."
    exit 1
}
Install $pick
