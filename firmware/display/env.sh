# Source before building the display crates in Git Bash: bindgen needs libclang
# from the ESP toolchain (installed with `espup install --targets esp32s3`).
ESP_CLANG="$HOME/.rustup/toolchains/esp/xtensa-esp32-elf-clang/esp-clang/bin"
export LIBCLANG_PATH="$ESP_CLANG"
export PATH="$ESP_CLANG:$PATH"
