# Junta los textos de licencia de las dependencias Rust que van adentro del .exe.
param([Parameter(Mandatory)][string]$Archivo)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
# cargo escribe en UTF-8 (nombres de autores con acentos)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$meta = cargo metadata --manifest-path (Join-Path $repo 'Cargo.toml') --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata falló.' }
# ConvertFrom-Json de Windows PowerShell no admite claves que solo difieren en mayúsculas (las hay en "features")
Add-Type -AssemblyName System.Web.Extensions
$json = [System.Web.Script.Serialization.JavaScriptSerializer]::new()
$json.MaxJsonLength = [int]::MaxValue
$meta = $json.DeserializeObject(($meta -join "`n"))

# Solo lo que se enlaza en el ejecutable: ni dependencias de compilación ni de tests
$nodos = @{}
foreach ($n in $meta['resolve']['nodes']) { $nodos[$n['id']] = $n }
$vistos = [Collections.Generic.HashSet[string]]::new()
$cola = [Collections.Generic.Queue[string]]::new()
foreach ($id in $meta['workspace_members']) { $cola.Enqueue($id) }
while ($cola.Count) {
    $id = $cola.Dequeue()
    if (-not $vistos.Add($id)) { continue }
    foreach ($d in $nodos[$id]['deps']) {
        if (@($d['dep_kinds'] | Where-Object { $null -eq $_['kind'] }).Count) { $cola.Enqueue($d['pkg']) }
    }
}

$texto = [Text.StringBuilder]::new()
[void]$texto.AppendLine('Dependencias de terceros incluidas en ChaosRDR2.exe')
$paquetes = $meta['packages'] | Where-Object { $vistos.Contains($_['id']) -and $_['source'] } | Sort-Object { $_['name'] }, { $_['version'] }
$apache = $null
foreach ($p in $paquetes) {
    [void]$texto.AppendLine("`r`n" + ('=' * 78))
    [void]$texto.AppendLine("$($p['name']) $($p['version']) - $($p['license'])")
    if ($p['repository']) { [void]$texto.AppendLine($p['repository']) }
    $dir = Split-Path $p['manifest_path'] -Parent
    $licencias = @(Get-ChildItem $dir -Recurse -Depth 2 -File | Where-Object { ($_.Name -match '^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE|OFL|UFL)|license.*\.txt$' -or ($_.Directory.Name -eq 'fonts' -and $_.Extension -eq '.txt')) -and $_.Extension -ne '.rs' })
    if (-not $apache) { $apache = $licencias | Where-Object Name -eq 'LICENSE-APACHE' | Select-Object -First 1 }
    if (-not $licencias) { [void]$texto.AppendLine("(el paquete no trae el texto; autores: $($p['authors'] -join ', '))") }
    foreach ($l in $licencias) {
        [void]$texto.AppendLine("`r`n--- $($l.Name) ---")
        [void]$texto.AppendLine([IO.File]::ReadAllText($l.FullName))
    }
}
# Algunos paquetes declaran Apache-2.0 sin traer el texto: va una vez acá
if (-not $apache) { throw 'No se encontró el texto de Apache 2.0.' }
[void]$texto.AppendLine("`r`n" + ('=' * 78))
[void]$texto.AppendLine('Texto de la licencia Apache 2.0, para los paquetes de arriba que no lo traen')
[void]$texto.AppendLine([IO.File]::ReadAllText($apache.FullName))
[IO.File]::WriteAllText($Archivo, $texto.ToString(), [Text.UTF8Encoding]::new($false))
Write-Host "$(@($paquetes).Count) dependencias en $Archivo"
