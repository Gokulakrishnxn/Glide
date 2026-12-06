# Glide shell integration bootstrap (zsh). See .zshenv.
#
# This is the last Glide file zsh reads: from here on ZDOTDIR is the user's
# again, so a login shell reads their own .zlogin and nested shells started
# from this one never see Glide's folder.

if (( ${+GLIDE_USER_ZDOTDIR} )); then ZDOTDIR=$GLIDE_USER_ZDOTDIR; else unset ZDOTDIR; fi
unset GLIDE_USER_ZDOTDIR
[[ -r ${ZDOTDIR:-$HOME}/.zshrc ]] && source ${ZDOTDIR:-$HOME}/.zshrc
[[ -r $GLIDE_INTEGRATION_DIR/glide.zsh ]] && source $GLIDE_INTEGRATION_DIR/glide.zsh
unset GLIDE_INTEGRATION_DIR
