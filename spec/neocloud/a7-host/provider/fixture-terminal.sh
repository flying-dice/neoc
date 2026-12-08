#!/bin/sh
# The operator-selected terminal fixture: a fixed, tiny command. It is not a shell, it runs nothing a person types.
# `bg` starts one fixed background `sleep` that ignores SIGHUP, in this session's process group; `winch` is what a resize makes visible.
trap 'echo "winch: $(stty size)"' WINCH
echo "a7-fixture ready"
while :; do
	if IFS= read -r line; then
		case "$line" in
			size) echo "size: $(stty size)" ;;
			uid) echo "uid: $(id -u)" ;;
			bg) ( trap '' HUP; exec sleep 300 ) & echo "bg: $!" ;;
			exit) echo "bye"; exit 3 ;;
			*) echo "echo:$line" ;;
		esac
	else
		sleep 0.05 # a trapped signal (the resize's SIGWINCH) interrupted read; a hung-up terminal ends this command by SIGHUP
	fi
done
