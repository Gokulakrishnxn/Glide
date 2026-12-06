# Glide shell integration for zsh: OSC 133 prompt/command marks, OSC 7 cwd,
# and the git branch for the context bar (Glide-private OSC 6973).
# See docs/ARCHITECTURE.md §3.2.

[[ -o interactive ]] || return 0
(( ${+__glide_integrated} )) && return 0
typeset -g __glide_integrated=1
typeset -gi __glide_running=0

autoload -Uz add-zsh-hook

# zsh marks output without a final newline with an inverse `%` before precmd
# runs, so the mark would land inside the block. Each block is its own
# terminal, so a missing newline is harmless there.
unsetopt PROMPT_SP

# Percent-encode a path for a file:// URL. Result in REPLY.
__glide_urlencode() {
  emulate -L zsh
  local LC_ALL=C str=$1 out= c hex
  local -i i
  for (( i = 1; i <= ${#str}; i++ )); do
    c=${str[i]}
    case $c in
      [a-zA-Z0-9/._~-]) out+=$c ;;
      *) printf -v hex '%%%02X' "'$c"; out+=$hex ;;
    esac
  done
  REPLY=$out
}

__glide_precmd() {
  local ret=$?
  emulate -L zsh
  if (( __glide_running )); then
    printf '\e]133;D;%d\a' $ret
    __glide_running=0
  fi
  __glide_urlencode $PWD
  printf '\e]7;file://%s%s\a' ${HOST} $REPLY
  local branch
  branch=$(command git symbolic-ref --short -q HEAD 2>/dev/null) \
    || branch=$(command git rev-parse --short HEAD 2>/dev/null) \
    || branch=
  printf '\e]6973;git=%s\a' ${branch//[[:cntrl:]]/}
  # A and B together: Glide hides the shell's prompt, so where B sits in it
  # does not matter, and themes that rebuild PS1 cannot drop it.
  printf '\e]133;A\a\e]133;B\a'
  return $ret
}

__glide_preexec() {
  __glide_running=1
  printf '\e]133;C\a'
}

# Run first in precmd so $? is the command's status and the marks come before
# anything other hooks print; run last in preexec so their output is dropped.
precmd_functions=(__glide_precmd ${precmd_functions:#__glide_precmd})
add-zsh-hook preexec __glide_preexec
