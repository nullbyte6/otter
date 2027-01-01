//! What PowerShell runs after the profile of the user so that Otter learns where each
//! command starts and ends.

/// Wraps the prompt and the line reader of PowerShell, keeping what they did, to write the
/// marks of OSC 133: `D` with the result of the last command and `A` before each prompt,
/// and `C`, with the command in hexadecimal, before it runs. It also tells the folder with
/// OSC 9;9.
pub const POWERSHELL: &str = r#"
Import-Module PSReadLine -ErrorAction Ignore
$global:OtterPrompt = $function:prompt
function global:prompt {
    $succeeded = $?
    $code = if ($succeeded) { 0 } else { 1 }
    if (-not $succeeded) { Write-Error 'failed' -ErrorAction Ignore }
    $text = & $global:OtterPrompt
    $escape = [char]27
    $folder = if ($PWD.Provider.Name -eq 'FileSystem') { "$escape]9;9;$($PWD.ProviderPath)$escape\" }
    "$escape]133;D;$code$escape\$folder$escape]133;A$escape\$text"
}
if ($function:PSConsoleHostReadLine) {
    $global:OtterReadLine = $function:PSConsoleHostReadLine
    function global:PSConsoleHostReadLine {
        $line = & $global:OtterReadLine
        if ("$line".Trim()) {
            $hex = [Convert]::ToHexString([Text.Encoding]::UTF8.GetBytes($line))
            [Console]::Write("$([char]27)]133;C;$hex$([char]27)\")
        }
        $line
    }
}
"#;
