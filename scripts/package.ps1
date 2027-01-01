# Builds Polyonga and the files of a release in releases/: Polyonga-<version>-Setup.exe,
# Polyonga-<version>-Portable.zip and SHA256SUMS.txt.
param([switch]$NoInstaller)
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot
$output = Join-Path $root 'releases'
$stage = Join-Path $root 'target\package'
$platform = 'x86_64-pc-windows-msvc'
$version = (Select-String "$root\Cargo.toml" -Pattern '^version = "(.+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value

$compiler = @(
    (Get-Command iscc -ErrorAction SilentlyContinue).Source
    foreach ($number in 7, 6) {
        "$env:LOCALAPPDATA\Programs\Inno Setup $number\ISCC.exe"
        "${env:ProgramFiles(x86)}\Inno Setup $number\ISCC.exe"
        "$env:ProgramFiles\Inno Setup $number\ISCC.exe"
    }
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $compiler -and -not $NoInstaller) {
    throw 'Inno Setup was not found: https://jrsoftware.org/isinfo.php'
}

# Error messages contain the paths of source files. This keeps the name of the user
# and the folders of this computer out of the program. The last match counts.
$remap = "'--remap-path-prefix=$env:USERPROFILE=~', '--remap-path-prefix=$root=Polyonga'"
# The same for the C code of the encryption library.
$flags = $env:CFLAGS
$env:CFLAGS = "$flags /d1trimfile:$env:USERPROFILE\".Trim()
Push-Location $root
try {
    cargo build --release --locked -p polyonga --config "target.$platform.rustflags=[$remap]"
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
}
finally {
    Pop-Location
    $env:CFLAGS = $flags
}

$program = Join-Path $root 'target\release\polyonga.exe'
$found = (Get-Item $program).VersionInfo.ProductVersion
if ($found -ne $version) { throw "polyonga.exe says $found, but Cargo.toml says $version." }
$content = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($program))
if ($content.Contains("$env:USERPROFILE\")) { throw "polyonga.exe contains the folder $env:USERPROFILE." }

if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force "$stage\licenses", $output | Out-Null
Copy-Item $program $stage
Copy-Item "$root\LICENSE" "$stage\LICENSE.txt"
& "$PSScriptRoot\collect-licenses.ps1" "$stage\licenses\Rust packages.txt"

$portable = Join-Path $output "Polyonga-$version-Portable.zip"
$setup = Join-Path $output "Polyonga-$version-Setup.exe"
Compress-Archive "$stage\*" $portable -Force
$files = @($portable)
if (-not $NoInstaller) {
    & $compiler /Qp "/DAppVersion=$version" "/DSourceDir=$stage" "$root\installer.iss"
    if ($LASTEXITCODE -ne 0) { throw 'The installer could not be built.' }
    $files += $setup
}

Get-FileHash $files -Algorithm SHA256 |
    ForEach-Object { '{0}  {1}' -f $_.Hash.ToLower(), (Split-Path -Leaf $_.Path) } |
    Set-Content "$output\SHA256SUMS.txt" -Encoding ascii
Get-Content "$output\SHA256SUMS.txt"