param([string]$Destination="$PSScriptRoot\..\..\dist")
$ErrorActionPreference="Stop"
$Destination = [IO.Path]::GetFullPath($Destination)
$src=Join-Path $env:TEMP 'ZooTycoonCoop-OpenZT-v012'
if(!(Test-Path "$src\.git")) {
    git clone --depth 1 --branch v0.1.2 https://github.com/openzt1/openzt.git $src
    if($LASTEXITCODE -ne 0){throw 'Could not fetch OpenZT'}
}
$mod=Join-Path $src 'openzt\src'
Copy-Item "$PSScriptRoot\coop.rs" "$mod\coop.rs"
New-Item -ItemType Directory -Path "$mod\coop" -Force | Out-Null
Copy-Item "$PSScriptRoot\ui.rs" "$mod\coop\ui.rs"
Copy-Item "$PSScriptRoot\net.rs" "$mod\coop\net.rs"
Set-Location $src
if ((git rev-parse HEAD) -ne '41f6c130c58f4a65da91c594fe83c0a2bf63ca16'){throw 'OpenZT version mismatch'}
$lib=(git show HEAD:openzt/src/lib.rs) -join "`n"
$lib=$lib.Replace("mod roofs;", "mod roofs;`nmod coop;").Replace("roofs::init();","roofs::init();`n        crate::coop::init();")
if(!$lib.Contains('mod coop;')){throw 'Missing module'}
$lib=$lib.Replace('if cfg!(feature = "command-console") {','if false {').Replace('unsafe { FreeConsole()? };','').Replace('unsafe { AllocConsole()? };','')
$lib=$lib.Replace("use windows::Win32::System::Console::{AllocConsole, FreeConsole};","")
Set-Content "$mod\lib.rs" $lib
$roof=(git show HEAD:openzt/src/roofs.rs) -join "`n"
$roof=$roof.Replace('if result != 0 && entity_ptr != 0 {','if result != 0 && entity_ptr != 0 { crate::coop::capture(entity_ptr,_pos,_rotation);')
Set-Content "$mod\roofs.rs" $roof
cargo build --manifest-path openzt-dll/Cargo.toml --lib --target=i686-pc-windows-msvc --release *> "$env:TEMP\ztn-build.log"
Get-Content "$env:TEMP\ztn-build.log" -Tail 15
if($LASTEXITCODE -ne 0){throw 'Build failed'}
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
Copy-Item "$src\target\i686-pc-windows-msvc\release\openzt.dll" "$Destination\res-openzt.dll"
Set-Location "$PSScriptRoot\..\.."
