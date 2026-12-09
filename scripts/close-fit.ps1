# Graceful close shared by build.ps1 and real-check.ps1. Never force-kills.
# Sends one WM_CLOSE to Fit's own main window (not to a dialog, where WM_CLOSE means "Keep open"),
# waits, and when Fit refuses, prints the reason Fit wrote to debug.log.
if (-not ('FitWindows' -as [type])) {
    Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class FitWindows {
    delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    public static List<IntPtr> Find(uint processId, string title) {
        var found = new List<IntPtr>();
        EnumWindows((hwnd, _) => {
            uint pid; GetWindowThreadProcessId(hwnd, out pid);
            if (pid != processId) return true;
            var text = new StringBuilder(256); GetWindowText(hwnd, text, 256);
            var kind = new StringBuilder(256); GetClassName(hwnd, kind, 256);
            if (text.ToString() == title && kind.ToString() != "#32770") found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@
}

function Close-Fit {
    param([System.Diagnostics.Process]$Process, [string]$LogFile, [string]$Title = 'Fit Steam Importer', [int]$Seconds = 20)
    $sent = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    $windows = [FitWindows]::Find([uint32]$Process.Id, $Title)
    if ($windows.Count -eq 0) { throw "Fit (PID $($Process.Id)) has no main window yet, so it cannot be asked to close. Wait for it to open, then try again." }
    Write-Host "Asking Fit (PID $($Process.Id)) to close..."
    foreach ($window in $windows) { [void][FitWindows]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
    if ($Process.WaitForExit($Seconds * 1000)) { Write-Host 'Fit closed.'; return }
    $reason = $null
    if (Test-Path $LogFile) {
        $reason = Get-Content -LiteralPath $LogFile -Tail 200 | Where-Object { $_ -match '^\[(\d+)\] (Close held: .*)$' -and [int64]$Matches[1] -ge $sent } | ForEach-Object { $_ -replace '^\[\d+\] ', '' } | Select-Object -Last 1
    }
    if ($reason) { throw "Fit refused to close. $reason. Answer the question in Fit (Close anyway or Keep open) or let the change finish, then run this again." }
    throw "Fit did not close within $Seconds seconds and logged no reason. Nothing was changed; check debug.log ($LogFile)."
}
