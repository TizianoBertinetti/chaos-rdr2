# Corre los tests, compila y arma dist\ChaosRDR2-<versión>.zip con su SHA-256.
#   -Publicacion  falla si el mod no corresponde a un commit limpio de mod\codigo (la usa el workflow).
#   -Etiqueta     falla si no coincide con la versión del Cargo.toml.
# Firma opcional: CHAOS_PFX (ruta a un .pfx fuera del repo) y CHAOS_PFX_PASSWORD.
# Usa Windows PowerShell (powershell, no pwsh): avisos.ps1 depende de .NET Framework.
#Requires -PSEdition Desktop
param([switch]$Publicacion, [string]$Etiqueta)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
Set-Location $repo

function Correr([scriptblock]$comando) {
    & $comando
    if ($LASTEXITCODE -ne 0) { throw "Falló: $comando" }
}

$toml = Get-Content Cargo.toml -Raw
if ($toml -notmatch '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') { throw 'No se encontró la versión en Cargo.toml.' }
$version = $Matches[1]
if ($Etiqueta -and $Etiqueta -ne "v$version") { throw "La etiqueta $Etiqueta no coincide con la versión $version." }
if (-not (Select-String -Path CHANGELOG.md -SimpleMatch "## [$version]" -Quiet)) { throw "CHANGELOG.md no tiene la versión $version." }

$origen = Get-Content mod\ORIGEN.txt -Raw -Encoding UTF8
$hash = (Get-FileHash mod\ChaosMod.asi -Algorithm SHA256).Hash.ToLower()
if ($origen -notmatch "sha256: $hash") { throw 'mod\ChaosMod.asi no coincide con mod\ORIGEN.txt: corré scripts\actualizar-mod.ps1.' }
if ($origen -notmatch '(?m)^estado: limpio\r?$') {
    $aviso = 'El mod se compiló con cambios sin commitear o sin pushear: el enlace al código fuente no sirve (GPL-3.0).'
    if ($Publicacion) { throw $aviso }
    Write-Warning "$aviso Este paquete NO se puede publicar."
}

# Que el .asi sea el del código actual: un arreglo sin recompilar saldría publicado con el mod viejo.
if ($Publicacion) {
    if ($origen -notmatch '(?m)^commit: ([0-9a-f]{40})') { throw 'mod\ORIGEN.txt no dice de qué commit salió el mod.' }
    git diff --quiet $Matches[1] HEAD -- mod/codigo/src mod/codigo/thirdparty mod/codigo/ChaosMod.vcxproj mod/codigo/dist
    if ($LASTEXITCODE -ne 0) { throw 'El código del mod cambió después de compilar mod\ChaosMod.asi: corré scripts\actualizar-mod.ps1.' }
}

Correr { cargo test --workspace --locked }
# Sin rutas de esta PC (usuario de Windows, carpeta del proyecto) adentro del .exe.
# CARGO_ENCODED_RUSTFLAGS admite rutas con espacios y pisa a .cargo/config.toml: por eso repite crt-static.
# Si hay varios prefijos que coinciden, gana el último.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$flags = '-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$env:USERPROFILE=~",
    "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$repo=."
# El código C de las dependencias (aws-lc-sys) guarda sus rutas con __FILE__: /d1trimfile les saca el principio.
$antes = $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS, $env:CC_SHELL_ESCAPED_FLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
# aws-lc-sys compila con los nombres cortos 8.3 (CARGO~1): se recortan las dos formas.
$cargoCorto = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($cargoHome).ShortPath
$recortes = ($cargoHome, $cargoCorto, $repo | Select-Object -Unique | ForEach-Object { "'/d1trimfile:$_\'" }) -join ' '
$env:CFLAGS = "$($antes[1]) $recortes".Trim()
$env:CC_SHELL_ESCAPED_FLAGS = '1'
try { Correr { cargo build --release --locked } }
finally { $env:CARGO_ENCODED_RUSTFLAGS, $env:CFLAGS, $env:CC_SHELL_ESCAPED_FLAGS = $antes }
$objetivo = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo 'target' }

$nombre = "ChaosRDR2-$version"
$dist = Join-Path $repo 'dist'
$carpeta = Join-Path $dist $nombre
if (Test-Path $carpeta) { Remove-Item $carpeta -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $carpeta 'ChaosMod'), (Join-Path $carpeta 'licencias') | Out-Null

Copy-Item (Join-Path $objetivo 'release\ChaosRDR2.exe') $carpeta
$binario = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes((Join-Path $carpeta 'ChaosRDR2.exe')))
foreach ($ruta in $env:USERPROFILE, $cargoHome, $cargoCorto, $repo) {
    if ($binario.IndexOf($ruta, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "ChaosRDR2.exe lleva adentro la ruta $ruta." }
}
Copy-Item mod\ChaosMod.asi $carpeta
Copy-Item mod\ChaosMod\config.json (Join-Path $carpeta 'ChaosMod')
Copy-Item LEEME.txt, LICENSE, THIRD-PARTY.md, CHANGELOG.md $carpeta
Copy-Item mod\licencias\*, mod\ORIGEN.txt, core\assets\fonts\*-OFL.txt (Join-Path $carpeta 'licencias')
& (Join-Path $PSScriptRoot 'avisos.ps1') -Archivo (Join-Path $carpeta 'licencias\dependencias-rust.txt')

if ($env:CHAOS_PFX -and (Test-Path $env:CHAOS_PFX)) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" | Sort-Object FullName | Select-Object -Last 1
    if (-not $signtool) { throw 'Hay certificado pero no se encontró signtool.exe.' }
    Correr { & $signtool.FullName sign /fd SHA256 /f $env:CHAOS_PFX /p $env:CHAOS_PFX_PASSWORD /tr http://timestamp.digicert.com /td SHA256 (Join-Path $carpeta 'ChaosRDR2.exe') (Join-Path $carpeta 'ChaosMod.asi') }
    # Firmar cambia los bytes del .asi: ORIGEN.txt del paquete tiene que dar el hash de lo que se entrega
    $firmado = (Get-FileHash (Join-Path $carpeta 'ChaosMod.asi') -Algorithm SHA256).Hash.ToLower()
    [IO.File]::AppendAllText((Join-Path $carpeta 'licencias\ORIGEN.txt'), "El sha256 de arriba es el del .asi antes de firmar.`r`nsha256 del ChaosMod.asi firmado (el de este paquete): $firmado`r`n", [Text.UTF8Encoding]::new($false))
} else {
    Write-Warning 'PAQUETE SIN FIRMAR (no hay CHAOS_PFX): Windows SmartScreen va a avisar al abrirlo.'
}

$zip = Join-Path $dist "$nombre.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $carpeta -DestinationPath $zip
$suma = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$suma  $nombre.zip`n", [Text.UTF8Encoding]::new($false))
Write-Host "$zip`nSHA-256: $suma"
