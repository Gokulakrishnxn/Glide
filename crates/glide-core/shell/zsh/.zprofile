# Glide shell integration bootstrap (zsh). See .zshenv.

__glide_zdotdir=$ZDOTDIR
if (( ${+GLIDE_USER_ZDOTDIR} )); then ZDOTDIR=$GLIDE_USER_ZDOTDIR; else unset ZDOTDIR; fi
[[ -r ${ZDOTDIR:-$HOME}/.zprofile ]] && source ${ZDOTDIR:-$HOME}/.zprofile
if (( ${+ZDOTDIR} )); then GLIDE_USER_ZDOTDIR=$ZDOTDIR; else unset GLIDE_USER_ZDOTDIR; fi
ZDOTDIR=$__glide_zdotdir
unset __glide_zdotdir
