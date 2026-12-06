# Glide shell integration bootstrap (zsh). Do not edit: rewritten on every launch.
#
# Glide starts zsh with ZDOTDIR pointing at this folder so it can add its hooks
# after the user's own config. Each file here sources the user's real file with
# ZDOTDIR set back to the user's value, so their config behaves exactly as
# usual. GLIDE_USER_ZDOTDIR holds the user's ZDOTDIR (unset if they had none).
#
# Files are sourced at the top level, not inside a function, so `typeset` in
# the user's config stays global.

__glide_zdotdir=$ZDOTDIR
if (( ${+GLIDE_USER_ZDOTDIR} )); then ZDOTDIR=$GLIDE_USER_ZDOTDIR; else unset ZDOTDIR; fi
[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && source ${ZDOTDIR:-$HOME}/.zshenv

if [[ -o interactive ]]; then
  # Remember what the user's .zshenv left, then keep reading Glide's files.
  if (( ${+ZDOTDIR} )); then GLIDE_USER_ZDOTDIR=$ZDOTDIR; else unset GLIDE_USER_ZDOTDIR; fi
  ZDOTDIR=$__glide_zdotdir
else
  unset GLIDE_USER_ZDOTDIR GLIDE_INTEGRATION_DIR
fi
unset __glide_zdotdir
