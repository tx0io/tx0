# Installs tx0 on Windows from its GitHub releases: https://github.com/tx0io/tx0
#
#   irm https://tx0.io/install.ps1 | iex
#
# $env:TX0_VERSION       a version to install, such as 0.1.0 (default: the latest release)
# $env:TX0_INSTALL_DIR   where to put tx0.exe (default: ~\.local\bin)
# $env:TX0_DOWNLOAD_BASE a mirror to download from instead of the GitHub releases (needs
#                        TX0_VERSION); the files are read from <base>/v<version>/, laid out
#                        as on the release page
#
# The archive is checked against its published SHA-256 sum before anything is installed.
# Nothing is written outside the install directory, and no administrator rights are needed.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

& {
    $repo = 'https://github.com/tx0io/tx0'

    # The system's architecture, not the process's: an x64 PowerShell under emulation on
    # Windows on ARM still installs the native build.
    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
    $target = if ($arch -eq 'ARM64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }

    if ($env:TX0_VERSION) {
        $tag = 'v' + $env:TX0_VERSION.TrimStart('v')
    } elseif ($env:TX0_DOWNLOAD_BASE) {
        throw "tx0: TX0_DOWNLOAD_BASE needs TX0_VERSION, the version to install"
    } else {
        $latest = Invoke-RestMethod -Uri 'https://api.github.com/repos/tx0io/tx0/releases/latest' -Headers @{ 'User-Agent' = 'tx0-install' }
        $tag = $latest.tag_name
        if (-not $tag) { throw "tx0: could not find the latest release at $repo/releases" }
    }

    $name = "tx0-$tag-$target"
    $base = if ($env:TX0_DOWNLOAD_BASE) { $env:TX0_DOWNLOAD_BASE.TrimEnd('/') } else { "$repo/releases/download" }
    $base = "$base/$tag"
    $dir = if ($env:TX0_INSTALL_DIR) { $env:TX0_INSTALL_DIR } else { Join-Path $HOME '.local\bin' }
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("tx0-install-" + [System.Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null

    try {
        Write-Host "tx0: downloading tx0 $($tag.TrimStart('v')) for $target"
        $zip = Join-Path $tmp "$name.zip"
        $sum = Join-Path $tmp "$name.zip.sha256"
        try {
            Invoke-WebRequest -Uri "$base/$name.zip" -OutFile $zip -UseBasicParsing
            Invoke-WebRequest -Uri "$base/$name.zip.sha256" -OutFile $sum -UseBasicParsing
        } catch {
            throw "tx0: could not download $name.zip from $base"
        }

        $want = ((Get-Content -Raw $sum).Trim() -split '\s+')[0].ToLowerInvariant()
        $got = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLowerInvariant()
        if (-not $want -or $want -ne $got) {
            throw "tx0: the SHA-256 sum of $name.zip does not match the published one; nothing was installed"
        }

        Expand-Archive -Path $zip -DestinationPath $tmp -Force
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        Copy-Item -Path (Join-Path $tmp "$name\tx0.exe") -Destination (Join-Path $dir 'tx0.exe') -Force
        Write-Host "tx0: installed tx0 $($tag.TrimStart('v')) to $(Join-Path $dir 'tx0.exe')"

        $path = [Environment]::GetEnvironmentVariable('Path', 'User')
        if (-not (($path -split ';') -contains $dir)) {
            Write-Host "tx0: $dir is not on your PATH. To add it for your user, run:"
            Write-Host ""
            Write-Host "    [Environment]::SetEnvironmentVariable('Path', `"$dir;`" + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')"
            Write-Host ""
            Write-Host "and open a new terminal."
        }
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}
