fn main() {
    #[cfg(not(any(target_family = "wasm", target_os = "android")))]
    omni_gpui::desktop()
}
