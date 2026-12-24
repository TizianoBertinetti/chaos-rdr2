# Compila ChaosMod.asi desde mod\codigo y lo deja en mod\ con sus licencias y el commit exacto.
# Antes: git submodule update --init, y el SDK de Script Hook RDR2 en mod\_sdk\rdr2_sdk.
# Para publicar: commitear y pushear mod\codigo, y correr esto de nuevo.
param(
    [string]$Salida = (Join-Path $env:TEMP 'chaosmod_build')
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$Fork = Join-Path $repo 'mod\codigo'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$msbuild = & $vswhere -latest -products * -find 'MSBuild\**\Bin\MSBuild.exe' | Select-Object -First 1
if (-not $msbuild) { throw 'No se encontró MSBuild (Visual Studio Build Tools).' }

& $msbuild (Join-Path $Fork 'ChaosMod.vcxproj') -nologo -v:minimal -m -t:Rebuild -p:Configuration=Release -p:Platform=x64 "-p:OutDir=$Salida\out\" "-p:IntDir=$Salida\obj\"
if ($LASTEXITCODE -ne 0) { throw 'MSBuild falló.' }

$mod = Join-Path $repo 'mod'
New-Item -ItemType Directory -Force (Join-Path $mod 'ChaosMod'), (Join-Path $mod 'licencias') | Out-Null
Copy-Item "$Salida\out\ChaosMod.asi" $mod -Force
Copy-Item (Join-Path $Fork 'dist\ChaosMod\config.json') (Join-Path $mod 'ChaosMod') -Force
Copy-Item (Join-Path $Fork 'LICENSE') (Join-Path $mod 'licencias\LICENSE-ChaosMod-GPL-3.0.txt') -Force
Copy-Item (Join-Path $Fork 'thirdparty\asio\asio\LICENSE_1_0.txt') (Join-Path $mod 'licencias\Asio-BSL-1.0.txt') -Force
Copy-Item (Join-Path $Fork 'thirdparty\websocketpp\COPYING') (Join-Path $mod 'licencias\WebSocketpp.txt') -Force
Copy-Item (Join-Path $Fork 'thirdparty\rapidjson\license.txt') (Join-Path $mod 'licencias\RapidJSON.txt') -Force

$commit = (git -C $Fork log -1 --format=%H -- .).Trim()
$cambios = git -C $Fork status --porcelain -- src ChaosMod.vcxproj dist thirdparty
# El enlace al código solo sirve si el commit ya está en origin (según las ramas remotas locales)
$pusheado = git -C $Fork branch -r --list 'origin/*' --contains $commit
$estado = if ($cambios) { 'con cambios sin commitear' } elseif (-not $pusheado) { 'commit sin pushear' } else { 'limpio' }
$hash = (Get-FileHash (Join-Path $mod 'ChaosMod.asi') -Algorithm SHA256).Hash.ToLower()
$origen = @(
    'ChaosMod.asi: edición de ChaosModRDR (clixff) modificada por Tiziano Bertinetti, GPL-3.0.'
    'Código fuente de este binario:'
    "https://github.com/TizianoBertinetti/chaos-rdr2/tree/$commit/mod/codigo"
    "commit: $commit"
    "estado: $estado"
    "sha256: $hash"
)
[IO.File]::WriteAllLines((Join-Path $mod 'ORIGEN.txt'), $origen, [Text.UTF8Encoding]::new($false))
if ($estado -ne 'limpio') { Write-Warning "mod\codigo: $estado. El enlace al código fuente NO sirve: no publiques con este binario." }
Write-Host "Mod actualizado en $mod ($hash)"
