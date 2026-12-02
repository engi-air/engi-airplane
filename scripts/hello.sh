#!/bin/bash
# Say hello with ANSI colors, echo an entered line, and offer retry or quit.

reset=$'\033[0m'
banner_color=$'\033[1;96m'
prompt_color=$'\033[33m'
message_color=$'\033[38;2;128;203;196m'
menu_color=$'\033[1;38;5;141m'
warning_color=$'\033[1;31m'
success_color=$'\033[32m'

trap 'printf "%s\n" "$reset"; exit 130' INT

printf '%sHello from Shell!%s\n' "$banner_color" "$reset"

while true; do
  printf '%sEnter a line: %s' "$prompt_color" "$reset"
  IFS= read -r line || exit 0
  printf '%sYou entered: %s%s\n' "$message_color" "$line" "$reset"

  while true; do
    printf '%sr retry, q quit: %s' "$menu_color" "$reset"
    if [[ -t 0 ]]; then
      IFS= read -r -s -n 1 choice || exit 0
      printf '\n'
    else
      IFS= read -r choice || exit 0
    fi

    case "$choice" in
      r|R) break ;;
      q|Q) printf '%sGoodbye!%s\n' "$success_color" "$reset"; exit 0 ;;
      *) printf '%sPress r or q.%s\n' "$warning_color" "$reset" ;;
    esac
  done
done
