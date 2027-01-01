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

/// Startup file of Git Bash. It reads the files that an interactive shell would read and
/// then marks the prompts and the commands as the script of PowerShell does. A command
/// typed after a space, which bash is told to leave out of its history, is sent empty.
pub const BASH: &str = r#"export CHERE_INVOKING=1
[ -f /etc/profile ] && . /etc/profile
if [ -f ~/.bash_profile ]; then . ~/.bash_profile
elif [ -f ~/.bash_login ]; then . ~/.bash_login
elif [ -f ~/.profile ]; then . ~/.profile
elif [ -f ~/.bashrc ]; then . ~/.bashrc
fi

HISTCONTROL=${HISTCONTROL//ignoredups/}
HISTCONTROL=${HISTCONTROL//ignoreboth/ignorespace}

__otter_prompt() {
    local status=$?
    printf '\e]133;D;%s\e\\\e]9;9;%s\e\\\e]133;A\e\\' "$status" "$(builtin pwd -W)"
    return $status
}

__otter_number() {
    local HISTTIMEFORMAT= entry
    entry=$(builtin history 1)
    read -r entry _ <<< "$entry"
    printf '%s' "${entry%\*}"
}

__otter_command() {
    local HISTTIMEFORMAT= line= number
    number=$(__otter_number)
    if [ "$number" != "$__otter_seen" ]; then
        line=$(builtin history 1 | sed '1s/^ *[0-9]*[* ] //')
    fi
    printf '\e]133;C;%s\e\\' "$(printf '%s' "$line" | od -An -v -tx1 | tr -d ' \n')"
}

PROMPT_COMMAND="__otter_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND};__otter_seen=\$(__otter_number)"
PS0='$(__otter_command)'"$PS0"
"#;
