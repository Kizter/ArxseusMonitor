fn main() {
    // tauri-build menanamkan ikon Windows ke resource exe, tetapi tidak
    // meminta Cargo menjalankan ulang build script saat berkas ikon berubah.
    // Tanpa baris ini, exe hasil build tetap memakai ikon lama.
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    println!("cargo:rerun-if-changed=icons/128x128.png");
    println!("cargo:rerun-if-changed=icons/128x128@2x.png");
    tauri_build::build()
}
