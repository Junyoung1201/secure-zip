$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$form = [Windows.Forms.Form]::new()
$form.Text = 'Secure Zip'
$form.Font = [Drawing.Font]::new('Malgun Gothic', 10)
$form.FormBorderStyle = 'FixedDialog'
$form.StartPosition = 'CenterScreen'
$form.MinimizeBox = $false
$form.MaximizeBox = $false
$form.AutoScaleMode = 'Dpi'
$form.AutoScaleDimensions = [Drawing.SizeF]::new(96,96)
$form.BackColor = [Drawing.Color]::White

function New-Control($type, $text, $x, $y, $w, $h) {
    $control = New-Object "System.Windows.Forms.$type"
    $control.Text = $text
    $control.SetBounds($x, $y, $w, $h)
    $form.Controls.Add($control)
    return $control
}

if ($mode -eq 'progress') {
    $form.ClientSize = [Drawing.Size]::new(410, 140)
    $form.MinimizeBox = $true
    $status = New-Control Label '' 20 20 318 26
    $percent = New-Control Label '' 338 20 52 26
    $percent.TextAlign = 'TopRight'
    $bar = New-Control ProgressBar '' 20 52 370 16
    $cancel = New-Control Button '취소' 286 86 104 34
    $form.CancelButton = $cancel
    $cancel.DialogResult = 'None'
    $cancel.add_Click({
        if ($cancel.Enabled) {
            $cancel.Enabled = $false
            $status.Text = '취소하는 중…'
            $percent.Text = ''
            $bar.Style = 'Marquee'
            [Console]::Write('C')
            [Console]::Out.Flush()
        }
    })
    $form.add_FormClosing({
        param($sender, $eventArgs)
        if ($timer.Enabled) {
            $eventArgs.Cancel = $true
            $cancel.PerformClick()
        }
    })
    # Read the redirected UTF-8 stream asynchronously, independently of clicks.
    $reader = [IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)
    $script:pending = $reader.ReadLineAsync()
    $timer = [Windows.Forms.Timer]::new()
    $timer.Interval = 75
    $timer.add_Tick({
        while ($script:pending.IsCompleted) {
            $line = $script:pending.GetAwaiter().GetResult()
            if ($null -eq $line) {
                $timer.Stop()
                $form.Close()
                return
            }
            $script:pending = $reader.ReadLineAsync()
            if (!$cancel.Enabled) { continue }
            $number, $text = $line -split "`t", 2
            $status.Text = $text
            if ([int]$number -lt 0) {
                $bar.Style = 'Marquee'
                $percent.Text = ''
            } else {
                $bar.Style = 'Continuous'
                $bar.Value = [int]$number
                $percent.Text = "$number%"
            }
        }
    })
    $timer.Start()
    [void]$form.ShowDialog()
    $timer.Dispose()
    $reader.Dispose()
    $form.Dispose()
    return
}

$pack = $mode -eq 'pack'
if ($pack) {
    if ([int]$env:SECURE_ZIP_COUNT -gt 1) {
        $form.Text = "Secure Zip ($($env:SECURE_ZIP_COUNT)개 항목 압축)"
    }
    $label = New-Control Label '압축 형식' 20 23 95 26
    $formats = New-Control ComboBox '' 122 19 218 28
    $formats.DropDownStyle = 'DropDownList'
    $formats.Items.AddRange(@('ZIP','7z','RAR'))
    $formats.SelectedIndex = 0
    $split = New-Control CheckBox '분할 압축' 20 60 100 30
    $size = New-Control NumericUpDown '' 122 62 164 28
    $size.Maximum = 32768
    $size.Minimum = 1
    $size.Value = 100
    $unit = New-Control Label 'MiB' 296 65 48 24
    $encrypt = New-Control CheckBox '암호 설정' 20 60 160 28
    $firstLabel = New-Control Label '암호' 20 0 96 26
    $secondLabel = New-Control Label '암호 확인' 20 0 96 26
} else {
    $label = New-Control Label '압축 파일의 암호를 입력하세요.' 20 19 212 26
}
$reveal = New-Control CheckBox '암호 보기' 236 12 104 30
$reveal.Appearance = 'Button'
$reveal.TextAlign = 'MiddleCenter'
$reveal.UseVisualStyleBackColor = $true
$first = New-Control TextBox '' 20 52 320 28
$second = New-Control TextBox '' 20 86 320 28
foreach ($entry in @($first, $second)) {
    $entry.UseSystemPasswordChar = $true
    $entry.MaxLength = 1024
}
$warning = New-Control Label '' 20 0 324 28
$warning.ForeColor = [Drawing.Color]::Firebrick
$cancel = New-Control Button '취소' 132 0 96 34
$cancel.DialogResult = 'Cancel'
$action = if ($pack) { '압축하기' } else { '압축 풀기' }
$ok = New-Control Button $action 236 0 104 34
$ok.DialogResult = 'OK'
$ok.BackColor = [Drawing.Color]::FromArgb(0,98,191)
$ok.ForeColor = [Drawing.Color]::White
$ok.FlatStyle = 'Flat'
$form.AcceptButton = $ok
$form.CancelButton = $cancel

function Update-Dialog {
    $locked = !$pack -or $encrypt.Checked
    $y = 52
    if ($pack) {
        $seven = $formats.SelectedIndex -eq 1
        $split.Visible = $size.Visible = $unit.Visible = $seven
        $size.Enabled = $split.Checked
        $encrypt.Top = if ($seven) { 100 } else { 58 }
        $reveal.Top = $encrypt.Top - 1
        $y = $encrypt.Top + 39
        $firstLabel.Visible = $secondLabel.Visible = $locked
        $firstLabel.Top = $y + 3
        $secondLabel.Top = $y + 39
        $first.Left = $second.Left = 122
        $first.Width = $second.Width = 218
    }
    $first.Visible = $locked
    $second.Visible = $pack -and $locked
    $reveal.Visible = $locked
    if (!$locked) { $reveal.Checked = $false }
    if ($locked) {
        $first.Top = $y
        $y += 36
        if ($pack) {
            $second.Top = $y
            $y += 36
        }
    }
    $mismatch = $pack -and $locked -and ![string]::Equals($first.Text,$second.Text,[StringComparison]::Ordinal)
    $long = $locked -and [Text.Encoding]::UTF8.GetByteCount($first.Text) -gt 1024
    $warning.Text = if ($long) { '암호는 1,024바이트까지 입력하세요.' } else { '암호가 일치하지 않습니다.' }
    $warning.Visible = $long -or ($mismatch -and $second.Text.Length -gt 0)
    $warning.Top = $y
    if ($warning.Visible) { $y += 26 }
    $ok.Enabled = !$locked -or ($first.Text.Length -gt 0 -and !$mismatch -and !$long)
    $ok.Top = $cancel.Top = $y + 8
    $form.ClientSize = [Drawing.Size]::new(360, ($y + 60))
}

$reveal.add_CheckedChanged({
    $first.UseSystemPasswordChar = $second.UseSystemPasswordChar = !$reveal.Checked
    $reveal.Text = if ($reveal.Checked) { '암호 숨기기' } else { '암호 보기' }
})
$form.add_Deactivate({ $reveal.Checked = $false })
if ($pack) {
    $formats.add_SelectedIndexChanged({ Update-Dialog })
    $split.add_CheckedChanged({ Update-Dialog })
    $encrypt.add_CheckedChanged({ Update-Dialog; if ($encrypt.Checked) { $first.Select() } })
}
$first.add_TextChanged({ Update-Dialog })
$second.add_TextChanged({ Update-Dialog })
Update-Dialog
if (!$pack) { $form.ActiveControl = $first }
if ($form.ShowDialog() -eq 'OK') {
    if ($pack) {
        $ext = $formats.SelectedItem.ToLowerInvariant()
        $mib = if ($ext -eq '7z' -and $split.Checked) { [int]$size.Value } else { 0 }
        $secret = if ($encrypt.Checked) { $first.Text } else { '' }
        [Console]::Write("$ext`n$mib`n$secret")
    } else {
        [Console]::Write($first.Text)
    }
}
$form.Dispose()
