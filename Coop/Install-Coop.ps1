# Run from the game directory with Zoo Tycoon closed.
param(
    [string]$Package = 'ZooTycoonCoop-v4-refresh.zip',
    [string]$GameDirectory = (Get-Location).Path
)
$ErrorActionPreference = 'Stop'
$game = (Resolve-Path -LiteralPath $GameDirectory).Path
if (!(Test-Path -LiteralPath (Join-Path $game 'zoo.exe') -PathType Leaf)) {
    throw 'Choose the folder containing zoo.exe.'
}
function Test-TargetZooRunning {
    $executable = Join-Path $game 'zoo.exe'
    foreach ($process in Get-Process zoo -ErrorAction SilentlyContinue) {
        if (!$process.Path -or $process.Path -eq $executable) { return $true }
    }
    return $false
}
if (Test-TargetZooRunning) {
    throw 'Save your game and close Zoo Tycoon before installing.'
}
$archive = (Resolve-Path -LiteralPath $Package).Path
$files = 'res-openzt.dll', 'langcoop.dll', 'dlupdate/coopmenu.ztd', 'ZooRelay.exe'
$backup = Join-Path $game ('CoopBackup-' + (Get-Date -Format 'yyyyMMdd-HHmmssfff'))
$stage = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ('ZooCoop-' + [guid]::NewGuid()))
$copied = [System.Collections.Generic.List[string]]::new()
$zip = [IO.Compression.ZipFile]::OpenRead($archive)
try {
    foreach ($file in $files) {
        $entry = $zip.GetEntry($file)
        if (!$entry -or $entry.Length -eq 0) { throw "Package is missing $file." }
        $target = Join-Path $stage.FullName $file
        New-Item -ItemType Directory -Force -Path (Split-Path $target) | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $target)
    }
    foreach ($file in $files) {
        $target = Join-Path $game $file
        if (Test-Path -LiteralPath $target) {
            $previous = Join-Path $backup $file
            New-Item -ItemType Directory -Force -Path (Split-Path $previous) | Out-Null
            Copy-Item -LiteralPath $target -Destination $previous
        }
    }
    if (Test-TargetZooRunning) {
        throw 'Zoo Tycoon opened during installation. Close it and retry.'
    }
    foreach ($file in $files) {
        $target = Join-Path $game $file
        New-Item -ItemType Directory -Force -Path (Split-Path $target) | Out-Null
        $copied.Add($file)
        Copy-Item -LiteralPath (Join-Path $stage.FullName $file) -Destination $target -Force
    }
    Write-Output "Installed co-op in $game"
    if (Test-Path -LiteralPath $backup) { Write-Output "Previous mod files saved in $backup" }
} catch {
    foreach ($file in $copied) {
        $previous = Join-Path $backup $file
        $target = Join-Path $game $file
        if (Test-Path -LiteralPath $previous) {
            Copy-Item -LiteralPath $previous -Destination $target -Force
        } elseif (Test-Path -LiteralPath $target) {
            Remove-Item -LiteralPath $target
        }
    }
    throw
} finally {
    $zip.Dispose()
    foreach ($file in $files) {
        $staged = Join-Path $stage.FullName $file
        if (Test-Path -LiteralPath $staged) { Remove-Item -LiteralPath $staged }
    }
    $subdir = Join-Path $stage.FullName 'dlupdate'
    if (Test-Path -LiteralPath $subdir) { Remove-Item -LiteralPath $subdir }
    Remove-Item -LiteralPath $stage.FullName
}
