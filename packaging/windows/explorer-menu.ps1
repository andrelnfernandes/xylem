<#
.SYNOPSIS
Adds "Open with Xylem" to the right-click menu of Windows Explorer, or
removes it.

.DESCRIPTION
The entry is for folders, the empty space of a folder, drives and files. A
folder opens as the root of the tree; a file opens its folder with the
cursor on it. Only the current user's part of the registry
(HKCU\Software\Classes) changes, so no administrator is needed. On Windows
11 the entry is under "Show more options".

Run it from the folder of the release:

    powershell -ExecutionPolicy Bypass -File explorer-menu.ps1

.PARAMETER Path
Where xy.exe is. Without it: beside this script, else the one on PATH.

.PARAMETER Uninstall
Removes the entry.
#>
param(
    [string]$Path,
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$root = [Microsoft.Win32.Registry]::CurrentUser

# Explorer gives a folder as "%V"; a drive is "C:\", and a backslash before
# a closing quote would turn it into a quote in xy's arguments, so folders
# go with "\." at the end ("C:\\." and "C:\Users\me\." open the same
# folders). A file never ends with a backslash.
$verbs = @(
    @{ Key = 'Software\Classes\Directory\shell\Xylem'; Arg = '"%V\."' },
    @{ Key = 'Software\Classes\Directory\Background\shell\Xylem'; Arg = '"%V\."' },
    @{ Key = 'Software\Classes\Drive\shell\Xylem'; Arg = '"%V\."' },
    @{ Key = 'Software\Classes\*\shell\Xylem'; Arg = '"%1"' }
)

if ($Uninstall) {
    foreach ($verb in $verbs) {
        $root.DeleteSubKeyTree($verb.Key, $false)
    }
    Write-Output 'Removed "Open with Xylem" from the Explorer menu.'
    return
}

if (-not $Path) {
    $beside = Join-Path $PSScriptRoot 'xy.exe'
    if (Test-Path -LiteralPath $beside -PathType Leaf) {
        $Path = $beside
    } else {
        $found = Get-Command xy.exe -CommandType Application -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($found) {
            $Path = $found.Source
        }
    }
}
if (-not $Path -or -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    throw 'xy.exe not found: put this script beside it, or give its path with -Path.'
}
$exe = (Resolve-Path -LiteralPath $Path).ProviderPath

foreach ($verb in $verbs) {
    $key = $root.CreateSubKey($verb.Key)
    $key.SetValue('', 'Open with Xylem')
    $key.SetValue('Icon', "`"$exe`"")
    $key.Close()
    $command = $root.CreateSubKey($verb.Key + '\command')
    $command.SetValue('', "`"$exe`" $($verb.Arg)")
    $command.Close()
}
Write-Output "Added `"Open with Xylem`" to the Explorer menu, running $exe."
