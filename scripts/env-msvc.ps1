# Sets MSVC Build Tools and Windows 10 SDK environment variables for Rust/Tauri builds
# Needed when vswhere.exe cannot discover VS Build Tools (e.g. inside restricted environments)
$msvcRoot = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207"
$winSdkRoot = "C:\Program Files (x86)\Windows Kits\10"
$winSdkVer = "10.0.26100.0"

$pathsToAdd = @(
    "$msvcRoot\bin\Hostx64\x64",
    "$winSdkRoot\bin\$winSdkVer\x64"
)

foreach ($p in $pathsToAdd) {
    if ((Test-Path $p) -and ($env:PATH -notlike "*$p*")) {
        $env:PATH = "$p;$env:PATH"
    }
}

$libPaths = @(
    "$msvcRoot\lib\x64",
    "$winSdkRoot\Lib\$winSdkVer\ucrt\x64",
    "$winSdkRoot\Lib\$winSdkVer\um\x64"
)
$existingLib = if ($env:LIB) { $env:LIB } else { "" }
$env:LIB = (($libPaths | Where-Object { Test-Path $_ }) -join ";") + $(if ($existingLib) { ";$existingLib" } else { "" })

$includePaths = @(
    "$msvcRoot\include",
    "$winSdkRoot\Include\$winSdkVer\ucrt",
    "$winSdkRoot\Include\$winSdkVer\um",
    "$winSdkRoot\Include\$winSdkVer\shared"
)
$existingInclude = if ($env:INCLUDE) { $env:INCLUDE } else { "" }
$env:INCLUDE = (($includePaths | Where-Object { Test-Path $_ }) -join ";") + $(if ($existingInclude) { ";$existingInclude" } else { "" })

$env:VCToolsInstallDir = "$msvcRoot\"
$env:WindowsSdkDir = "$winSdkRoot\"
$env:WindowsSDKVersion = "$winSdkVer\"
