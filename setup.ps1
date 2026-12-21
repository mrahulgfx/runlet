[CmdletBinding(SupportsShouldProcess)]
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'
$folder = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\Runlet'
$exe = Join-Path $folder 'runlet.exe'
$license = Join-Path $folder 'Lucide-LICENSE.txt'
# A release zip has runlet.exe beside this script; a source checkout builds it into target.
$source = Join-Path $PSScriptRoot 'runlet.exe'
if (!(Test-Path -LiteralPath $source)) { $source = Join-Path $PSScriptRoot 'target\release\runlet.exe' }
$links = @{
    (Join-Path ([Environment]::GetFolderPath('Programs')) 'Runlet.lnk') = ''
    (Join-Path ([Environment]::GetFolderPath('Startup')) 'Runlet.lnk') = '--background'
}
$shell = New-Object -ComObject WScript.Shell
foreach ($path in $links.Keys) {
    if ((Test-Path -LiteralPath $path) -and $shell.CreateShortcut($path).TargetPath -ne $exe) {
        throw "Another application owns $path"
    }
}
if ($Uninstall) {
    if (!$PSCmdlet.ShouldProcess($exe, 'Remove Runlet and its shortcuts')) { return }
    Get-Process -Name runlet -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process
    foreach ($path in (@($links.Keys) + @($exe, $license))) {
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
    }
    return
}
if (!(Test-Path -LiteralPath $source)) { throw 'Build first with cargo build --release' }
if (!$PSCmdlet.ShouldProcess($exe, 'Install Runlet with Start menu and sign-in shortcuts')) { return }
Get-Process -Name runlet -ErrorAction SilentlyContinue | Where-Object { $_.Path -in @($source, $exe) } | Stop-Process
New-Item -ItemType Directory -Path $folder -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets\Lucide-LICENSE.txt') -Destination $license -Force
Copy-Item -LiteralPath $source -Destination $exe -Force
foreach ($path in $links.Keys) {
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $exe
    $link.WorkingDirectory = $HOME
    $link.Arguments = $links[$path]
    # Naming the icon makes the Start menu re-read it instead of a cached copy.
    $link.IconLocation = "$exe,0"
    $link.Save()
}
# Explorer caches exe icons by path; drop the stale copy so Start and the taskbar update.
ie4uinit.exe -ClearIconCache
ie4uinit.exe -show
Start-Process -FilePath $exe -WorkingDirectory $HOME -ArgumentList '--background' -WindowStyle Hidden



