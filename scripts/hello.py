#!/usr/bin/env python3
"""Say hello with ANSI colors, echo an entered line, and offer retry or quit."""

import os
import sys

RESET = "\033[0m"
BANNER_COLOR = "\033[1;96m"
PROMPT_COLOR = "\033[33m"
MESSAGE_COLOR = "\033[38;2;128;203;196m"
MENU_COLOR = "\033[1;38;5;141m"
WARNING_COLOR = "\033[1;31m"
SUCCESS_COLOR = "\033[32m"


def read_choice():
    prompt = f"{MENU_COLOR}r retry, q quit: {RESET}"
    if not sys.stdin.isatty():
        return input(prompt).strip().lower()

    if os.name == "nt":
        import msvcrt

        print(prompt, end="", flush=True)
        choice = msvcrt.getwch()
        if choice == "\x03":
            raise KeyboardInterrupt
    else:
        import termios
        import tty

        descriptor = sys.stdin.fileno()
        settings = termios.tcgetattr(descriptor)
        try:
            tty.setcbreak(descriptor)
            print(prompt, end="", flush=True)
            choice = sys.stdin.read(1)
        finally:
            termios.tcsetattr(descriptor, termios.TCSADRAIN, settings)

    print()
    if not choice or choice == "\x04":
        raise EOFError
    return choice.lower()


def main():
    print(f"{BANNER_COLOR}Hello from Python!{RESET}")
    while True:
        line = input(f"{PROMPT_COLOR}Enter a line: {RESET}")
        print(f"{MESSAGE_COLOR}You entered: {line}{RESET}")
        while True:
            choice = read_choice()
            if choice == "r":
                break
            if choice == "q":
                print(f"{SUCCESS_COLOR}Goodbye!{RESET}")
                return
            print(f"{WARNING_COLOR}Press r or q.{RESET}")


if __name__ == "__main__":
    try:
        main()
    except EOFError:
        print(RESET)
    except KeyboardInterrupt:
        print(RESET)
        sys.exit(130)
