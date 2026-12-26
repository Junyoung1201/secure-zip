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

if ($pack) {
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
    $label = New-Control Label '압축 파일의 암호를 입력하세요.' 20 18 320 26
}
$first = New-Control TextBox '' 20 46 320 28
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
    $y = 46
    if ($pack) {
        $seven = $formats.SelectedIndex -eq 1
        $split.Visible = $size.Visible = $unit.Visible = $seven
        $size.Enabled = $split.Checked
        $encrypt.Top = if ($seven) { 100 } else { 58 }
        $y = $encrypt.Top + 36
        $firstLabel.Visible = $secondLabel.Visible = $locked
        $firstLabel.Top = $y + 3
        $secondLabel.Top = $y + 39
        $first.Left = $second.Left = 122
        $first.Width = $second.Width = 218
    }
    $first.Visible = $locked
    $second.Visible = $pack -and $locked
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
