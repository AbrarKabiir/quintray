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
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w, uint message, IntPtr a, IntPtr b);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, int[] leftTopRightBottom);
    [DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    const uint Move = 1, Down = 2, Up = 4, NoSize = 1, NoActivate = 16;
    static readonly IntPtr OnTop = (IntPtr)(-1), NotOnTop = (IntPtr)(-2);

    // A real drag, in one second. The pointer stays where it is. The target comes under it, and on
    // top of that a small window that starts the drag and then gets out of the way.
    public static string Drop(IntPtr target, DataObject data) {
        var was = new int[4];
        GetWindowRect(target, was);
        var at = Cursor.Position;
        var answer = "no answer";
        var start = new Form {
            FormBorderStyle = FormBorderStyle.None, ShowInTaskbar = false, TopMost = true,
            StartPosition = FormStartPosition.Manual, Opacity = 0.8,
        };
        start.SetBounds(at.X - 30, at.Y - 30, 60, 60);
        SetWindowPos(target, OnTop, at.X - 300, at.Y - 300, 0, 0, NoSize | NoActivate);
        var hand = start.Handle;
        var steps = new Thread(() => {
            Thread.Sleep(200);
            mouse_event(Down, 0, 0, 0, IntPtr.Zero);
            Thread.Sleep(200);
            SetWindowPos(hand, OnTop, -900, -900, 0, 0, NoSize | NoActivate);
            for (var i = 0; i < 4; i++) {
                Thread.Sleep(100);
                mouse_event(Move, i % 2 == 0 ? 1 : -1, 0, 0, IntPtr.Zero);
            }
            Thread.Sleep(100);
            mouse_event(Up, 0, 0, 0, IntPtr.Zero);
            // If nothing has begun, nobody waits for ever.
            Thread.Sleep(3000);
            try { start.BeginInvoke((Action)start.Close); } catch (InvalidOperationException) { }
        }) { IsBackground = true };
        start.MouseDown += (o, e) => {
            answer = start.DoDragDrop(data, DragDropEffects.Copy).ToString();
            start.Close();
        };
        start.Shown += (o, e) => steps.Start();
        start.ShowDialog();
        SetWindowPos(target, NotOnTop, was[0], was[1], 0, 0, NoSize | NoActivate);
        return answer;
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
        $answer = [Hand]::Drop((Get-Process -Id $order.id).MainWindowHandle, (New-FileList $order.paths))
        if ($answer -ne 'Copy') { throw "the drop ended with: $answer" }
    }
    'close' {
        if (-not (Get-Process -Id $order.id).CloseMainWindow()) { throw 'it has no window' }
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
            [void][Console]::In.ReadLine()
        } finally {
            if ($before.GetFormats().Count) { [Windows.Forms.Clipboard]::SetDataObject($before, $true) }
            else { [Windows.Forms.Clipboard]::Clear() }
        }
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
