# Does what a person does outside the page: drags files, answers dialogs, copies, looks at Explorer.
# Called by windows.ts. The order arrives as JSON in base64, so every file name survives.
param([Parameter(Mandatory)][string]$Encoded)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$order = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($Encoded)) | ConvertFrom-Json

Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public static class Hand {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr w, uint message, IntPtr a, string b);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w, uint message, IntPtr a, IntPtr b);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string kind, string title);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint id);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point at);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr w, uint which);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint what, IntPtr extra);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, int[] leftTopRightBottom);
    [DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    const uint Move = 1, Down = 2, Up = 4, NoSize = 1, NoActivate = 16;
    static readonly IntPtr OnTop = (IntPtr)(-1), NotOnTop = (IntPtr)(-2);

    // The program has more windows, small ones that nobody sees.
    public static IntPtr WindowOf(uint id) {
        for (var window = IntPtr.Zero; ;) {
            window = FindWindowExW(IntPtr.Zero, window, "Tauri Window", null);
            if (window == IntPtr.Zero) throw new Exception("the program has no window");
            uint owner;
            GetWindowThreadProcessId(window, out owner);
            if (owner == id) return window;
        }
    }

    // Windows lets only the program with the last input do this, so it presses a key without a name.
    public static void Front(IntPtr target) {
        const byte nameless = 0xE8;
        for (var i = 0; i < 20 && GetForegroundWindow() != target; i++) {
            keybd_event(nameless, 0, 0, IntPtr.Zero);
            keybd_event(nameless, 0, 2, IntPtr.Zero);
            SetForegroundWindow(target);
            Thread.Sleep(50);
        }
        if (GetForegroundWindow() != target) throw new Exception("another window stays in front");
    }

    // A real drag, in one second. The pointer stays where it is. The target comes under it, and on
    // top of that a small window that starts the drag and then gets out of the way. Both follow the
    // pointer, because somebody may be using it.
    public static string Drop(IntPtr target, DataObject data) {
        var was = new int[4];
        GetWindowRect(target, was);
        var at = Cursor.Position;
        var answer = "no answer";
        var missed = false;
        var start = new Form {
            FormBorderStyle = FormBorderStyle.None, ShowInTaskbar = false, TopMost = true,
            StartPosition = FormStartPosition.Manual, Opacity = 0.8,
        };
        start.SetBounds(at.X - 30, at.Y - 30, 60, 60);
        var hand = start.Handle;
        Action<IntPtr, int> follow = (window, by) => {
            var now = Cursor.Position;
            SetWindowPos(window, OnTop, now.X - by, now.Y - by, 0, 0, NoSize | NoActivate);
        };
        follow(target, 300);
        var steps = new Thread(() => {
            for (var i = 0; i < 20; i++) {
                follow(hand, 30);
                Thread.Sleep(10);
            }
            mouse_event(Down, 0, 0, 0, IntPtr.Zero);
            Thread.Sleep(200);
            SetWindowPos(hand, OnTop, -900, -900, 0, 0, NoSize | NoActivate);
            for (var i = 0; i < 40; i++) {
                Thread.Sleep(10);
                follow(target, 300);
                if (i % 10 == 0) mouse_event(Move, i % 20 == 0 ? 1 : -1, 0, 0, IntPtr.Zero);
            }
            Thread.Sleep(50);
            mouse_event(Up, 0, 0, 0, IntPtr.Zero);
            // If nothing has begun, nobody waits for ever.
            Thread.Sleep(3000);
            try { start.BeginInvoke((Action)start.Close); } catch (InvalidOperationException) { }
        }) { IsBackground = true };
        // Somebody may have moved the pointer on. Then nothing is let go, least of all over a window
        // of theirs, which would take the file.
        start.QueryContinueDrag += (o, e) => {
            const int leftButton = 1;
            const uint root = 2;
            if ((e.KeyState & leftButton) != 0) return;
            var over = GetAncestor(WindowFromPoint(Cursor.Position), root);
            e.Action = over == target ? DragAction.Drop : DragAction.Cancel;
            missed = over != target;
        };
        start.MouseDown += (o, e) => {
            answer = start.DoDragDrop(data, DragDropEffects.Copy).ToString();
            start.Close();
        };
        start.Shown += (o, e) => steps.Start();
        start.ShowDialog();
        SetWindowPos(target, NotOnTop, was[0], was[1], 0, 0, NoSize | NoActivate);
        return missed ? "missed" : answer;
    }
}
'@
[void][Hand]::SetProcessDPIAware()

function Wait-For([scriptblock]$Look, [string]$What) {
    for ($i = 0; $i -lt 100; $i++) {
        $found = & $Look
        if ($found) { return $found }
        Start-Sleep -Milliseconds 100
    }
    throw "waited 10 s for $What"
}

function New-FileList($Paths) {
    $list = New-Object Collections.Specialized.StringCollection
    foreach ($path in $Paths) { [void]$list.Add($path) }
    $data = New-Object Windows.Forms.DataObject
    $data.SetFileDropList($list)
    return $data
}

function Get-Dialog([int]$Id) {
    $of = [Windows.Automation.AutomationElement]
    $is = [Windows.Automation.PropertyCondition]
    $both = New-Object Windows.Automation.AndCondition(
        (New-Object $is($of::ProcessIdProperty, $Id)),
        (New-Object $is($of::ClassNameProperty, '#32770')))
    # A dialog hangs below the window that it belongs to.
    return $of::RootElement.FindFirst([Windows.Automation.TreeScope]::Children, $both), `
        $of::RootElement.FindFirst([Windows.Automation.TreeScope]::Descendants, $both) |
        Where-Object { $_ } | Select-Object -First 1
}

function Get-Part($Window, [string]$Id, [string]$Class) {
    $of = [Windows.Automation.AutomationElement]
    $is = [Windows.Automation.PropertyCondition]
    $both = New-Object Windows.Automation.AndCondition(
        (New-Object $is($of::AutomationIdProperty, $Id)),
        (New-Object $is($of::ClassNameProperty, $Class)))
    return $Window.FindFirst([Windows.Automation.TreeScope]::Descendants, $both)
}

if (-not $order.do) { throw "no order" }
switch ($order.do) {
    'drop' {
        # Only a drag that never reached the window is tried again. A refusal is an answer.
        for ($i = 0; $i -lt 8; $i++) {
            $answer = [Hand]::Drop([Hand]::WindowOf($order.id), (New-FileList $order.paths))
            if ($answer -notin 'missed', 'no answer') { break }
        }
        if ($answer -ne 'Copy') { throw "the drop ended with: $answer" }
    }
    'close' {
        $close = 0x10
        [void][Hand]::PostMessageW([Hand]::WindowOf($order.id), $close, 0, 0)
    }
    'front' {
        [Hand]::Front([Hand]::WindowOf($order.id))
    }
    'look' {
        [Hand]::IsIconic([Hand]::WindowOf($order.id))
    }
    'restore' {
        $restore = 9
        [void][Hand]::ShowWindow([Hand]::WindowOf($order.id), $restore)
    }
    'minimise' {
        $minimise = 6
        [void][Hand]::ShowWindow([Hand]::WindowOf($order.id), $minimise)
    }
    'answer' {
        $dialog = Wait-For { Get-Dialog $order.id } 'the dialog'
        $name = Wait-For { Get-Part $dialog $order.field 'Edit' } 'the field for the name'
        $setText, $click = 0x0C, 0xF5
        [void][Hand]::SendMessageW($name.Current.NativeWindowHandle, $setText, 0, $order.text)
        $ok = Wait-For { Get-Part $dialog $order.button 'Button' } 'the button'
        $title = $dialog.Current.Name
        [void][Hand]::PostMessageW($ok.Current.NativeWindowHandle, $click, 0, 0)
        [void](Wait-For { -not (Get-Dialog $order.id) } 'the dialog to close')
        $title
    }
    # Closes every dialog that is open and says how many there were.
    'dismiss' {
        $count = 0
        while ($dialog = Get-Dialog $order.id) {
            $count++
            $window = $dialog.Current.NativeWindowHandle
            [void][Hand]::PostMessageW($window, 0x10, 0, 0)
            [void](Wait-For { $now = Get-Dialog $order.id; -not $now -or $now.Current.NativeWindowHandle -ne $window } 'the dialog to close')
        }
        $count
    }
    # Reads a message of Windows and presses its only button.
    'message' {
        $dialog = Wait-For { Get-Dialog $order.id } 'the message'
        $ok = Wait-For { Get-Part $dialog '2' 'Button' } 'its button'
        $dialog.Current.Name
        (Get-Part $dialog '65535' 'Static').Current.Name
        [void][Hand]::PostMessageW($ok.Current.NativeWindowHandle, 0xF5, 0, 0)
    }
    # Copies something, waits until the test has used it, then puts back what was there.
    'copy' {
        $before = New-Object Windows.Forms.DataObject
        $had = [Windows.Forms.Clipboard]::GetDataObject()
        foreach ($format in 'UnicodeText', 'HTML Format', 'Rich Text Format', 'FileDrop', 'Bitmap') {
            if ($had -and $had.GetDataPresent($format)) { $before.SetData($format, $had.GetData($format)) }
        }
        try {
            if ($order.picture) {
                $picture = New-Object Drawing.Bitmap $order.picture
                [Windows.Forms.Clipboard]::SetImage($picture)
            } elseif ($order.text) {
                [Windows.Forms.Clipboard]::SetText($order.text)
            } else {
                [Windows.Forms.Clipboard]::SetDataObject((New-FileList $order.paths), $true)
            }
            'copied'
            # Windows asks the owner of the clipboard before another program may write to it, and that
            # program waits for the answer. So this one has to listen.
            if ($order.hangs) { [void][Console]::In.ReadLine() }
            else {
                $end = [Console]::OpenStandardInput().ReadAsync((New-Object byte[] 1), 0, 1)
                while (-not $end.IsCompleted) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }
            }
        } finally {
            # Whoever was waiting comes first, and then it is tried for two seconds.
            [Windows.Forms.Application]::DoEvents()
            if ($before.GetFormats().Count) { [Windows.Forms.Clipboard]::SetDataObject($before, $true, 20, 100) }
            else { [Windows.Forms.Clipboard]::Clear() }
        }
    }
    'copied' {
        [Console]::OutputEncoding = [Text.Encoding]::UTF8
        [Windows.Forms.Clipboard]::GetText()
    }
    # Which files are marked in the Explorer window of this folder? Then only that window is closed.
    'explorer' {
        $shell = New-Object -ComObject Shell.Application
        $mine = Wait-For {
            $shell.Windows() | Where-Object {
                $_.Document -and $_.Document.Folder -and $_.Document.Folder.Self.Path -eq $order.folder -and
                $_.Document.SelectedItems().Count -gt 0
            } | Select-Object -First 1
        } "Explorer to show $($order.folder)"
        $mine.Document.SelectedItems() | ForEach-Object { $_.Path }
        $mine.Quit()
    }
}
