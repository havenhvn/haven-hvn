fn main() {
    // Link with the RandomX library
    println!("cargo:rustc-link-lib=randomx");

    // Link with the C++ standard library used by RandomX
    println!("cargo:rustc-link-lib=stdc++");

    // Default install location for librandomx; adjust if needed
    println!("cargo:rustc-link-search=native=/usr/local/lib");
}
