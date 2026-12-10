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
    [DllImport("user32.dll", SetLastError = true)] public static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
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

# WebView2 processes that belong to a Fit process (its browser process and that one's children).
function Get-FitWebView([int]$ProcessId) {
    $all = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -ErrorAction SilentlyContinue)
    $browsers = @($all | Where-Object { $_.ParentProcessId -eq $ProcessId })
    $ids = @($browsers | ForEach-Object { $_.ProcessId })
    return @($browsers) + @($all | Where-Object { $ids -contains $_.ParentProcessId })
}

# A Fit whose WebView2 never started a page renderer is stuck at startup: its window is blank and
# Tauri is still waiting for the webview, so it never reaches the code that handles a close.
function Test-StuckWebView([object[]]$WebView) {
    $WebView = @($WebView | Where-Object { $_ })
    return ($WebView.Count -gt 0 -and -not ($WebView | Where-Object { $_.CommandLine -match '--type=renderer' }))
}
function Test-FitStuckAtStartup([int]$ProcessId) { Test-StuckWebView @(Get-FitWebView $ProcessId) }

# Waits until a launched Fit has a page renderer, not just a window handle. False when it never does.
function Wait-FitReady([System.Diagnostics.Process]$Process, [int]$Seconds = 30) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline -and -not $Process.HasExited) {
        $Process.Refresh()
        if ($Process.MainWindowHandle -ne 0 -and (Get-FitWebView $Process.Id | Where-Object { $_.CommandLine -match '--type=renderer' })) { return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

# After a close, the old WebView2 browser can still hold the app's WebView2 data folder for a moment.
# Launching into that folder too early can leave the new Fit blank and stuck, so wait for it to go.
function Wait-FitWebViewGone([int[]]$BrowserIds, [int]$Seconds = 20) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $deadline) {
        if (-not ($BrowserIds | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })) { return $true }
        Start-Sleep -Milliseconds 250
    }
    Write-Warning "Fit's previous WebView2 processes ($($BrowserIds -join ', ')) were still running after $Seconds s."
    return $false
}

function Close-Fit {
    param([System.Diagnostics.Process]$Process, [string]$LogFile, [string]$Title = 'Fit Steam Importer', [int]$Seconds = 20)
    $sent = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    $windows = [FitWindows]::Find([uint32]$Process.Id, $Title)
    if ($windows.Count -eq 0) { throw "Fit (PID $($Process.Id)) has no main window yet, so it cannot be asked to close. Wait for it to open, then try again." }
    $browsers = @(Get-FitWebView $Process.Id | ForEach-Object { $_.ProcessId })
    Write-Host "Asking Fit (PID $($Process.Id)) to close..."
    foreach ($window in $windows) {
        $posted = [FitWindows]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
        $why = if ($posted) { '' } else { " (error $([System.Runtime.InteropServices.Marshal]::GetLastWin32Error()))" }
        Write-Host ("  WM_CLOSE to hwnd 0x{0:X} (visible {1}, minimized {2}): {3}{4}" -f $window.ToInt64(), [FitWindows]::IsWindowVisible($window), [FitWindows]::IsIconic($window), $(if ($posted) { 'posted' } else { 'not posted' }), $why)
    }
    if ($Process.WaitForExit($Seconds * 1000)) {
        Write-Host 'Fit closed.'
        if ($browsers.Count) { [void](Wait-FitWebViewGone $browsers) }
        return
    }
    if (Test-FitStuckAtStartup $Process.Id) {
        throw "Fit (PID $($Process.Id)) is stuck at startup: its WebView2 never started a page, so the window is blank and cannot handle a close. Nothing was changed. Close it yourself (right-click it in the taskbar and choose Close window, or end it in Task Manager), then run this again."
    }
    $reason = $null
    $logs = @($LogFile) + @(Get-ChildItem -LiteralPath (Join-Path (Split-Path $LogFile) 'logs') -Filter 'fit.*.log' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1 | ForEach-Object FullName)
    foreach ($file in $logs) {
        if (-not (Test-Path -LiteralPath $file)) { continue }
        $found = Get-Content -LiteralPath $file -Tail 200 | Where-Object { ($_ -match '^\[(\d+)\] (Close held: .*)$' -and [int64]$Matches[1] -ge $sent) -or ($_ -match '^(\S+Z)\s+INFO (Close held: .*)$' -and [DateTimeOffset]::Parse($Matches[1]).ToUnixTimeSeconds() -ge $sent) } | ForEach-Object { $Matches[2] } | Select-Object -Last 1
        if ($found) { $reason = $found }
    }
    if ($reason) { throw "Fit refused to close. $reason. Answer the question in Fit (Close anyway or Keep open) or let the change finish, then run this again." }
    throw "Fit did not close within $Seconds seconds and logged no reason. Nothing was changed; check debug.log ($LogFile)."
}
