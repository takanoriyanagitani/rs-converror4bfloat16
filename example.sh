#!/bin/zsh

wsm="./converror4bfloat16.wasm"

run_wasi() {
	cat /dev/stdin |
		wasmtime \
			run \
			"${wsm}"
}

echo zero
printf '\0\0\0\0' | run_wasi
echo

echo 0.125
printf '0000 003e' | xxd -r -ps | run_wasi
echo

echo 0.001953125
printf '0000 003b' | xxd -r -ps | run_wasi
echo

echo 3.14
printf 'c3f5 4840' | xxd -r -ps | run_wasi
echo

echo 255
printf '0000 7f43' | xxd -r -ps | run_wasi
echo

echo 257
printf '0080 8043' | xxd -r -ps | run_wasi
echo

echo 16777216
printf '0000 804b' | xxd -r -ps | run_wasi
echo
