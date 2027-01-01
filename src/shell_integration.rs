//! What PowerShell runs after the profile of the user so that Otter learns where each
//! command starts and ends.

/// Wraps the prompt and the line reader of PowerShell, keeping what they did, to write the
/// marks of OSC 133: `D` with the result of the last command and `A` before each prompt,
/// and `C` before a command runs.
pub const POWERSHELL: &str = r#"
Import-Module PSReadLine -ErrorAction Ignore
$global:OtterPrompt = $function:prompt
function global:prompt {
    $succeeded = $?
    $code = if ($succeeded) { 0 } else { 1 }
    if (-not $succeeded) { Write-Error 'failed' -ErrorAction Ignore }
    $text = & $global:OtterPrompt
    $escape = [char]27
    "$escape]133;D;$code$escape\$escape]133;A$escape\$text"
}
if ($function:PSConsoleHostReadLine) {
    $global:OtterReadLine = $function:PSConsoleHostReadLine
    function global:PSConsoleHostReadLine {
        $line = & $global:OtterReadLine
        if ("$line".Trim()) { [Console]::Write("$([char]27)]133;C$([char]27)\") }
        $line
    }
}
"#;
